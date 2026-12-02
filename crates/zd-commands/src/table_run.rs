//! Run on a table (decision 0117, decision 8): its steps in order, each its own command logged as any (`solid.interrogate`,
//! `reserves.run`, `table.script`), so the run log and the views that read it see each as they always have, joined as
//! one undo. A step refused takes the steps before it back off, so the table is as it was. Run never reads an input
//! again: that is Refresh's.

use zd_core::{Body, ObjectId, RunStep};

use crate::{CommandError, RunRecord, Session};

impl Session {
    /// Runs a table's steps in order as one undo; the runs' records, none for a table with no steps. With `only` (a
    /// block or strip, `["Pit", "3", "B1"]`), only the reserves dataflow runs, on those blocks, as Run again did.
    pub fn run_table(&mut self, table: ObjectId, only: &[String]) -> Result<Vec<RunRecord>, CommandError> {
        let object = self.project().object(table).ok_or(CommandError::MissingObject(table))?;
        let Body::Table(t) = &object.body else {
            return Err(CommandError::WrongKind { id: table, expected: zd_core::ObjectKind::Table, found: object.kind() });
        };
        let name = object.name.clone();
        let steps = t.steps.clone();
        // A table saved before setups runs from the run that made it, as Run again did.
        if steps.is_empty() && crate::builtin::setup_of(self.project(), self.log(), table).is_ok() {
            return self.run_reserves_step(table, only).map(|r| vec![r]);
        }
        if !only.is_empty() {
            if !steps.iter().any(|s| matches!(s, RunStep::Reserves(_))) {
                return Err(CommandError::Invalid(format!("{name} has no reserves dataflow to run on some of its blocks")));
            }
            return self.run_reserves_step(table, only).map(|r| vec![r]);
        }
        crate::builtin::check_steps(self.project(), &steps).map_err(|e| CommandError::Invalid(format!("{name}'s steps: {e}")))?;
        let since = self.undo_steps();
        let mut ran: Vec<RunRecord> = Vec::new();
        // With no reserves dataflow, its rows are read again from its own solids once Interrogate has written to them
        // (decision 0117, decision 4): before the first step that isn't Interrogate, or after the last.
        let reads_solids = t.solids_in().is_some() && !steps.iter().any(|s| matches!(s, RunStep::Reserves(_)));
        let read_at = steps.iter().position(|s| !matches!(s, RunStep::Interrogate(_))).unwrap_or(steps.len());
        let read = |s: &mut Session| s.run("table.read_solids", serde_json::json!({ "table": table }));
        for (i, step) in steps.iter().enumerate() {
            if reads_solids && i == read_at {
                match read(self) {
                    Ok(record) => ran.push(record),
                    Err(e) => return Err(self.take_back(ran.len(), &name, i, "reading its solids", e)),
                }
            }
            let done = match step {
                RunStep::Interrogate(s) => {
                    let solids = self.table_solids(table);
                    if solids.is_empty() {
                        Err(CommandError::Invalid("there are no solids to interrogate: take solids in first".into()))
                    } else {
                        self.run("solid.interrogate", crate::builtin::interrogate_params(s, &solids))
                    }
                }
                RunStep::Reserves(_) => self.run_reserves_step(table, &[]),
                // Each row dataflow runs on its rows in the reserves run, after final (Reserves case plan, decision 2).
                RunStep::Rows(_) => continue,
                RunStep::Script(s) => self.run("table.script", crate::builtin::script_params(table, s)),
            };
            match done {
                Ok(record) => ran.push(record),
                Err(e) => return Err(self.take_back(ran.len(), &name, i, step.kind_words(), e)),
            }
        }
        if reads_solids && read_at == steps.len() {
            match read(self) {
                Ok(record) => ran.push(record),
                Err(e) => return Err(self.take_back(ran.len(), &name, steps.len(), "reading its solids", e)),
            }
        }
        if ran.len() > 1
            && let Some(last) = ran.last()
        {
            self.join_undo(since, last.run);
        }
        Ok(ran)
    }

    /// Takes the runs a Run made back off after one was refused, and says which.
    fn take_back(&mut self, runs: usize, name: &str, step: usize, what: &str, e: CommandError) -> CommandError {
        for _ in 0..runs {
            self.undo();
        }
        CommandError::Invalid(format!("{name} step {} ({what}) was refused, so nothing it ran is kept: {e}", step + 1))
    }

    /// The reserves dataflow run into the table in place, from its setup.
    fn run_reserves_step(&mut self, table: ObjectId, only: &[String]) -> Result<RunRecord, CommandError> {
        let p = crate::builtin::rerun_params(self.project(), self.log(), table, only)?;
        let params = serde_json::to_value(&p).map_err(|e| CommandError::Invalid(e.to_string()))?;
        self.run("reserves.run", params)
    }

    /// The solids a table's solids input picks now, by its ranges.
    fn table_solids(&self, table: ObjectId) -> Vec<ObjectId> {
        let project = self.project();
        let Some(object) = project.object(table) else { return Vec::new() };
        let Body::Table(t) = &object.body else { return Vec::new() };
        let Some(input) = t.solids_in() else { return Vec::new() };
        let ranges = zd_core::Ranges::of(t, &object.attributes);
        input.blocks.resolve_in(project.objects(), &ranges)
    }
}
