//! Run on a table (decision 0117, decision 8): its steps in order, each its own command logged as any (`solid.interrogate`,
//! `reserves.run`, `table.read_solids`, `table.script`), so the run log and the views that read it see each as they always
//! have, joined as one undo. A step refused takes the steps before it back off, so the table is as it was. Run never
//! reads an input again: that is Refresh's.
//!
//! [`table_run_steps`] says what a Run will run, in order, before anything runs: the app runs them one at a time with its
//! progress and Cancel between them (Build a table plan, workstream 2b), and [`Session::run_table`] runs the same list.

use serde::Serialize;
use zd_core::{Body, ObjectId, RunStep};

use crate::{CommandError, LogEntry, RunRecord, Session};

/// One run a table's Run makes: the command and its settings, the step of the table's list it is (none for reading its
/// solids, which Run does itself), and what it is in words.
#[derive(Debug, Clone, Serialize)]
pub struct PlannedRun {
    pub command: String,
    pub params: serde_json::Value,
    pub step: Option<usize>,
    pub what: String,
}

/// What Run on a table will run, in order (decision 0117, decision 8). With `only` (a block or strip,
/// `["Pit", "3", "B1"]`), only its reserves dataflow, on those blocks, as Run again did. With no reserves dataflow and solids taken in, its rows are read again from its own solids
/// once Interrogate has written to them: before the first step that isn't Interrogate, or after the last. Each row
/// dataflow runs in the reserves run, after final (Reserves case plan, decision 2). Interrogate reads its coal solids
/// only, as Make a table did, and a block with no volume is measured before the reserves dataflow reads one. Refused before anything runs where a step can't: its steps out of order, or Interrogate
/// with no solids, or no coal among them.
pub fn table_run_steps(project: &zd_core::Project, log: &[LogEntry], table: ObjectId, only: &[String]) -> Result<Vec<PlannedRun>, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(t) = &object.body else {
        return Err(CommandError::WrongKind { id: table, expected: zd_core::ObjectKind::Table, found: object.kind() });
    };
    let name = &object.name;
    // Its row dataflows run in the reserves run, after final: said with it.
    let rows: Vec<String> = t
        .steps
        .iter()
        .filter_map(|s| match s {
            RunStep::Rows(r) => Some(project.object(r.dataflow).map_or_else(|| r.dataflow.to_string(), |o| o.name.clone())),
            _ => None,
        })
        .collect();
    let reserves = |only: &[String], step: Option<usize>| -> Result<PlannedRun, CommandError> {
        let p = crate::builtin::rerun_params(project, log, table, only)?;
        let params = serde_json::to_value(&p).map_err(|e| CommandError::Invalid(e.to_string()))?;
        let what = if rows.is_empty() || !only.is_empty() { "the reserves dataflow".to_string() } else { format!("the reserves dataflow, its row steps after final with it ({})", rows.join(", ")) };
        Ok(PlannedRun { command: "reserves.run".into(), params, step, what })
    };
    let steps = &t.steps;
    let at = steps.iter().position(|s| matches!(s, RunStep::Reserves(_)));
    if !only.is_empty() {
        let at = at.ok_or_else(|| CommandError::Invalid(format!("{name} has no reserves dataflow to run on some of its blocks")))?;
        return Ok(vec![reserves(only, Some(at))?]);
    }
    crate::builtin::check_steps(project, steps).map_err(|e| CommandError::Invalid(format!("{name}'s steps: {e}")))?;
    let reads_solids = t.solids_in().is_some() && at.is_none();
    let read_at = steps.iter().position(|s| !matches!(s, RunStep::Interrogate(_))).unwrap_or(steps.len());
    let read = || PlannedRun { command: "table.read_solids".into(), params: serde_json::json!({ "table": table }), step: None, what: "reading its solids".into() };
    let mut planned = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        if reads_solids && i == read_at {
            planned.push(read());
        }
        match step {
            RunStep::Interrogate(s) => {
                let all = table_solids(project, table);
                if all.is_empty() {
                    return Err(CommandError::Invalid(format!("{name} step {} (Interrogate): there are no solids to interrogate: take solids in first", i + 1)));
                }
                let solids = coal_of(project, &all);
                if solids.is_empty() {
                    return Err(CommandError::Invalid(format!("{name} step {} (Interrogate): none of its {} solids is coal: Interrogate reads seam grids into coal blocks only", i + 1, all.len())));
                }
                planned.push(PlannedRun { command: "solid.interrogate".into(), params: crate::builtin::interrogate_params(s, &solids), step: Some(i), what: step.kind_words().into() });
            }
            RunStep::Reserves(r) => {
                let solids = unmeasured(project, r, &table_solids(project, table));
                if !solids.is_empty() {
                    let params = serde_json::json!({ "solids": solids });
                    planned.push(PlannedRun { command: "solid.measure".into(), params, step: Some(i), what: "measuring its solids".into() });
                }
                planned.push(reserves(&[], Some(i))?);
            }
            RunStep::Rows(_) => {}
            RunStep::Script(s) => planned.push(PlannedRun { command: "table.script".into(), params: crate::builtin::script_params(table, s), step: Some(i), what: step.kind_words().into() }),
        }
    }
    if reads_solids && read_at == steps.len() {
        planned.push(read());
    }
    Ok(planned)
}

/// The solids a table's solids input picks now, by its ranges.
fn table_solids(project: &zd_core::Project, table: ObjectId) -> Vec<ObjectId> {
    let Some(object) = project.object(table) else { return Vec::new() };
    let Body::Table(t) = &object.body else { return Vec::new() };
    let Some(input) = t.solids_in() else { return Vec::new() };
    let ranges = zd_core::Ranges::of(t);
    input.blocks.resolve_in(project.objects(), &ranges)
}

/// The solids a reserves dataflow reads a measured volume off that have none yet (decision 0161): measured before it runs, as
/// `solid.measure` does, so a planner needn't. One with a volume is left as it is, whoever wrote it.
fn unmeasured(project: &zd_core::Project, step: &zd_core::ReservesStep, solids: &[ObjectId]) -> Vec<ObjectId> {
    let Some(Body::Dataflow(d)) = project.object(step.dataflow).map(|o| &o.body) else { return Vec::new() };
    let measured = d.fields.iter().filter(|f| f.field.kind == zd_reserves::FieldKind::Volume).any(|f| {
        let source = step.sources.get(&f.field.name).unwrap_or(&f.source);
        matches!(source, zd_core::FieldSource::Attribute { attribute } if attribute.eq_ignore_ascii_case("volume"))
    });
    if !measured {
        return Vec::new();
    }
    let none = |id: &ObjectId| project.object(*id).is_some_and(|o| zd_core::attribute_ci(&o.attributes, "volume").is_none());
    solids.iter().copied().filter(none).collect()
}

/// The coal among these solids, as Make a table picked them (decision 0116): those whose `material` is coal, where any
/// carries a material; every one where none does. A waste block is never written a seam's qualities.
fn coal_of(project: &zd_core::Project, solids: &[ObjectId]) -> Vec<ObjectId> {
    let material = |id: &ObjectId| match project.object(*id).and_then(|o| o.attributes.get("material")) {
        Some(zd_core::AttrValue::Text(t)) => t.trim().to_lowercase(),
        _ => String::new(),
    };
    if solids.iter().all(|id| material(id).is_empty()) {
        return solids.to_vec();
    }
    solids.iter().filter(|id| material(id) == "coal").copied().collect()
}

impl Session {
    /// Runs a table's steps in order as one undo ([`table_run_steps`]); the runs' records, none for a table with nothing
    /// to run. A step refused takes the runs before it back off and says which step.
    pub fn run_table(&mut self, table: ObjectId, only: &[String]) -> Result<Vec<RunRecord>, CommandError> {
        let name = self.project().object(table).map(|o| o.name.clone()).unwrap_or_default();
        let planned = table_run_steps(self.project(), self.log(), table, only)?;
        let since = self.undo_steps();
        let mut ran: Vec<RunRecord> = Vec::new();
        for p in &planned {
            match self.run(&p.command, p.params.clone()) {
                Ok(record) => ran.push(record),
                Err(e) => {
                    for _ in 0..ran.len() {
                        self.undo();
                    }
                    let at = p.step.map_or_else(String::new, |s| format!(" step {}", s + 1));
                    return Err(CommandError::Invalid(format!("{name}{at} ({}) was refused, so nothing it ran is kept: {e}", p.what)));
                }
            }
        }
        if ran.len() > 1
            && let Some(last) = ran.last()
        {
            self.join_undo(since, last.run);
        }
        Ok(ran)
    }
}
