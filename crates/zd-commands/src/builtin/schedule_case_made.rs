//! A case taken further (decision 0137, CL3): played on the pit, or made a scenario of its own. Both write the case's
//! changes into the setup's tables as the case's own run had them ([`super::schedule_case_rows`]), so what's played and what
//! the new scenario digs are what the case came to.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Body, Change, ColumnValues, ObjectId, ObjectKind, Project, RunId, Schedule, Table, is_owned_part};

use super::schedule::{DUMPS_TABLE, OUTPUT_TABLE, OutputOf, SCHEDULES_LAYER, filled_change, keep_put_on, output_attributes, output_table, share_kept};
use super::schedule_case_rows::{CaseChange, CaseRows, Trial};
use super::schedule_case_swaps::kept_parts;
use super::schedule_cases::{Ran, Tried, rows_of};
use super::schedule_held::{SetupCache, SetupParts};
use super::schedule_named::part_words;
use super::schedule_results::result_tables;
use super::schedule_setup::{SETUP_PARTS, free_name, owned_by, part_of, set_part};
use super::schedule_tree::names_parameter_table;
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The changes a case of a scenario makes, by its name; none for the scenario as it is, which is a case with no name.
pub(super) fn changes_of(project: &Project, id: ObjectId, case: &str) -> Result<Vec<CaseChange>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    if case.trim().is_empty() {
        return Ok(Vec::new());
    }
    let (_, cases) = rows_of(project, s).map_err(|e| format!("{}: {e}", o.name))?;
    let found: Option<CaseRows> = cases.into_iter().find(|c| c.name.eq_ignore_ascii_case(case.trim()));
    found.map(|c| c.changes).ok_or_else(|| format!("{} has no case {}", o.name, case.trim()))
}

/// The table a trial has for a part, where a change wrote it.
fn written<'a>(trial: &'a Trial, was: &SetupParts, part: &str) -> Option<&'a Arc<Table>> {
    trial.parts.part(part).filter(|now| was.part(part).is_none_or(|was| !Arc::ptr_eq(was, now)))
}

/// The project as it would be had one of a scenario's cases been typed into its setup and run: its tables as the case has
/// them and its output the case's own. Everything that reads a run reads it off this, and nothing is saved.
pub fn schedule_case_played(held: &SetupCache, project: &Project, id: ObjectId, case: &str) -> Result<Project, String> {
    let changes = changes_of(project, id, case)?;
    let tried = Tried::new(held, project, id)?;
    let name = &tried.schedule.name;
    let named = |e: String| format!("{name}, {}: {e}", case.trim());
    let (trial, _) = tried.trial(&changes).map_err(named)?;
    let ran = tried.run_trial(&trial).map_err(named)?;
    as_if_run(&tried, &trial, &ran)
}

/// The project with a trial's tables in the setup's place and what it ran as the scenario's own output.
pub(super) fn as_if_run(tried: &Tried, trial: &Trial, ran: &Ran) -> Result<Project, String> {
    let (project, id, name) = (tried.project, tried.schedule.id, &tried.schedule.name);
    let Body::Schedule(was) = &tried.schedule.body else { unreachable!("read above") };
    let mut writes: Vec<Change> = Vec::new();
    let mut setup = with_settings(was, trial);
    for part in kept_parts() {
        let Some(t) = written(trial, &tried.parts, part) else { continue };
        // The table it uses in place of the scenario's own is read where it is, with any change the case makes to it.
        let reads = trial.used.get(part).or_else(|| part_of(was, part).and_then(|id| project.object(id)));
        let id = match reads {
            Some(o) => {
                if !matches!(&o.body, Body::Table(own) if Arc::ptr_eq(own, t)) {
                    writes.push(Change::revise_body(o, Body::Table(t.clone())));
                }
                o.id
            }
            None => {
                let new = ObjectId::new();
                writes.push(Change::CreateAs { id: new, name: format!("{name} {part}"), layer: layer_of(project, tried), attributes: Default::default(), body: Body::Table(t.clone()) });
                new
            }
        };
        set_part(&mut setup, part, Some(id))?;
    }
    for (pid, o) in &trial.swapped {
        let now = project.object(*pid).ok_or_else(|| format!("no object {pid}"))?;
        writes.push(Change::revise_body(now, o.body.clone()));
    }
    if setup != **was {
        writes.push(Change::revise_body(tried.schedule, Body::Schedule(Arc::new(setup.clone()))));
    }
    let failed = |e: zd_core::ProjectError| format!("{name}: {e}");
    let mut out = project.clone();
    out.apply(RunId::new(), writes).map_err(failed)?;

    let of = OutputOf { name, table_object: trial.used.get("table").unwrap_or(tried.table_object), project: &out, setup: &setup, schedule: Some(id) };
    let attributes = output_attributes(&of, &ran.ready, &ran.done, ran.trucks.as_ref());
    let mut output = output_table(&ran.ready, &ran.done);
    let earlier = result_tables(out.objects(), name).into_iter().find(|r| r.what == OUTPUT_TABLE).and_then(|r| out.object(r.id));
    if let Some(Body::Table(t)) = earlier.map(|o| &o.body) {
        keep_put_on(&mut output, t);
    }
    let body = Body::Table(Arc::new(output));
    let layer = if was.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { was.layer.clone() };
    let output = match earlier {
        Some(o) => Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(attributes), body: Some(body) },
        None => Change::Create { name: format!("{name} {OUTPUT_TABLE}"), layer: layer.clone(), attributes, body },
    };
    let filled = result_tables(out.objects(), name).into_iter().find(|r| r.what == DUMPS_TABLE).and_then(|r| out.object(r.id));
    let filled = filled_change(&ran.ready, &ran.done, name, Some(id), &layer, filled).map_err(|e| format!("{name}: {e}"))?;
    out.apply(RunId::new(), std::iter::once(output).chain(filled).collect()).map_err(failed)?;
    Ok(out)
}

/// The layer a scenario is on.
fn layer_of(project: &Project, tried: &Tried) -> String {
    project.layer(tried.schedule.layer).map(|l| l.name.clone()).unwrap_or_default()
}

/// A scenario's own settings as a trial has them.
fn with_settings(was: &Schedule, trial: &Trial) -> Schedule {
    let mut now = was.clone();
    if now.truck_limit != trial.parts.truck_limit {
        now.truck_limit = trial.parts.truck_limit;
    }
    if super::schedule::share_of(was) != trial.parts.truck_share {
        now.truck_share = share_kept(trial.parts.truck_share).into();
    }
    now
}

/// `schedule.make_case_scenario`: one of a scenario's cases made a scenario of its own, its changes made in its setup.
pub struct MakeCaseScenario;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MakeCaseScenarioParams {
    pub schedule: ObjectId,
    /// The case, by name.
    pub case: String,
    /// The new scenario's name.
    pub name: String,
}

impl Command for MakeCaseScenario {
    type Params = MakeCaseScenarioParams;
    const NAME: &'static str = "schedule.make_case_scenario";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a scenario's case a scenario of its own: a copy of each part it owns with the case's changes made in it, its own copy of a shared calendar, downtime or parameter table the case changes, and the same other inputs. Its levers come along, the cases stay",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The scenario the case belongs to")],
            params: vec![Field::new("case", FieldType::Text, "The case, by name"), Field::new("name", FieldType::Text, "The new scenario's name")],
            outputs: vec![Field::object("schedule", ObjectKind::Schedule, "The new scenario")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(from) = &o.body else { return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() }) };
        for (_, id) in from.parts() {
            let _ = inputs.object(id);
        }
        let project = inputs.project();
        let (name, case) = (p.name.trim(), p.case.trim());
        let invalid = |e: String| CommandError::Invalid(e);
        if name.is_empty() {
            return Err(invalid("give the scenario a name".into()));
        }
        if inputs.objects().any(|o| o.name.eq_ignore_ascii_case(name)) {
            return Err(invalid(format!("there's already something called {name}: name the scenario something else")));
        }
        if case.is_empty() {
            return Err(invalid(format!("say which of {}'s cases: as it is it's a scenario already", o.name)));
        }
        let changes = changes_of(project, p.schedule, case).map_err(invalid)?;
        if changes.is_empty() {
            return Err(invalid(format!("{case} has no changes yet, so it's {} as it is: copy that", o.name)));
        }
        let tried = Tried::new(inputs.setups(), project, p.schedule).map_err(invalid)?;
        let (trial, _) = tried.trial(&changes).map_err(|e| invalid(format!("{}, {case}: {e}", o.name)))?;
        for used in trial.used.values() {
            let _ = inputs.object(used.id);
        }
        let scheduled = trial.used.get("table").unwrap_or(tried.table_object);

        // A parameter table is every scenario's, so one the case changes is copied for this one, and the cells naming it
        // name the copy. A formula reads it by its id, which a copy isn't, so one that does is refused.
        let mut copies: Vec<(ObjectId, String, String)> = Vec::new();
        let mut writes: Vec<Change> = Vec::new();
        let mut own: Vec<String> = Vec::new();
        for (id, changed) in &trial.swapped {
            let copy = free_name(inputs, &format!("{}, {name}", changed.name));
            let by_formula = |t: &Table| t.calculated.iter().any(|c| c.reads_parameters(*id) || c.script.contains(&format!("\"{}\"", changed.name)));
            let part = SETUP_PARTS.iter().map(|(part, _)| *part).find(|part| table_now(project, from, &trial, &tried.parts, part).is_some_and(|t| by_formula(&t)));
            if let Some(what) = part.map(|p| part_words(p).to_string()).or_else(|| by_formula(&trial.parts.table).then(|| scheduled.name.clone())) {
                return Err(invalid(format!("{case} changes {}, which a formula in {what} reads: a scenario of its own would need another formula. Change {} on its own page, or take that change out of the case", changed.name, changed.name)));
            }
            writes.push(Change::Create { name: copy.clone(), layer: inputs.layer_name(changed), attributes: changed.attributes.clone(), body: changed.body.clone() });
            own.push(copy.clone());
            copies.push((*id, changed.name.clone(), copy));
        }

        let me = ObjectId::new();
        let mut schedule = with_settings(from, &trial);
        let mut said: Vec<&str> = Vec::new();
        for part in kept_parts() {
            let used = trial.used.get(part);
            let changed = written(&trial, &tried.parts, part).is_some();
            let Some(was) = used.or_else(|| part_of(from, part).and_then(|id| project.object(id))) else {
                // A sort or a grouping a path brought with it, where the scenario had no table of them.
                if let Some(t) = trial.parts.part(part).filter(|_| changed) {
                    let new = ObjectId::new();
                    writes.push(Change::CreateAs { id: new, name: free_name(inputs, &format!("{name} {part}")), layer: inputs.layer_name(o), attributes: owned_by(me, Default::default()), body: Body::Table(t.clone()) });
                    set_part(&mut schedule, part, Some(new)).map_err(invalid)?;
                    said.push(part_words(part));
                }
                continue;
            };
            if part == "cases" {
                set_part(&mut schedule, part, None).map_err(invalid)?;
                continue;
            }
            let mut body = table_now(project, from, &trial, &tried.parts, part).map_or_else(|| was.body.clone(), Body::Table);
            let mut renamed = false;
            for (id, old, new) in &copies {
                if names_parameter_table(&body, *id, old) {
                    body = naming_the_copy(&body, old, new);
                    renamed = true;
                }
            }
            if changed {
                said.push(part_words(part));
            }
            let new = ObjectId::new();
            let (attributes, table_name) = if is_owned_part(part) {
                (owned_by(me, was.attributes.clone()), free_name(inputs, &format!("{name} {part}")))
            } else if used.is_some() && !renamed && matches!((&was.body, &body), (Body::Table(a), Body::Table(b)) if Arc::ptr_eq(a, b)) {
                // What it uses is another input scenarios share, so it's picked and not copied.
                set_part(&mut schedule, part, Some(was.id)).map_err(invalid)?;
                continue;
            } else if part != "table" && (changed || renamed) {
                let copy = free_name(inputs, &format!("{}, {name}", was.name));
                own.push(copy.clone());
                (was.attributes.clone(), copy)
            } else {
                continue;
            };
            writes.push(Change::CreateAs { id: new, name: table_name, layer: inputs.layer_name(was), attributes, body });
            set_part(&mut schedule, part, Some(new)).map_err(invalid)?;
        }
        let mut attributes = o.attributes.clone();
        attributes.insert("made from".into(), AttrValue::Text(format!("{}, {case}", o.name)));
        writes.push(Change::CreateAs { id: me, name: name.to_string(), layer: inputs.layer_name(o), attributes, body: Body::Schedule(Arc::new(schedule)) });
        let what = if said.is_empty() { String::new() } else { format!(", changed in its {}", said.join(", ")) };
        let copied = if own.is_empty() { String::new() } else { format!("; {} its own cop{}", own.join(", "), if own.len() == 1 { "y" } else { "ies" }) };
        Ok(Outcome::new(writes).message(format!("made {name} from {}'s case {case}{what}{copied}; {}'s cases stay with it", o.name, o.name)))
    }
}

/// A part's table as the case has it: the trial's where a case may change that part, else the project's own.
fn table_now(project: &Project, s: &Schedule, trial: &Trial, was: &SetupParts, part: &str) -> Option<Arc<Table>> {
    written(trial, was, part).cloned().or_else(|| match &project.object(part_of(s, part)?)?.body {
        Body::Table(t) => Some(t.clone()),
        _ => None,
    })
}

/// A table whose cells name a parameter table by another name: `Area settings › lag_days`, whole or after a field.
fn naming_the_copy(body: &Body, old: &str, new: &str) -> Body {
    let Body::Table(t) = body else { return body.clone() };
    let renamed = |w: &str| -> Option<String> {
        let at = w.find(['›', '>'])?;
        let (before, rest) = w.split_at(at);
        let named = before.trim();
        zd_sched::ParamRef::read(w)?;
        let (field, table) = if named.eq_ignore_ascii_case(old) { ("", named) } else { named.split_once(':').map(|(f, t)| (f, t.trim())).filter(|(_, t)| t.eq_ignore_ascii_case(old))? };
        debug_assert!(table.eq_ignore_ascii_case(old));
        Some(if field.is_empty() { format!("{new} {rest}") } else { format!("{field}: {new} {rest}") })
    };
    let mut out = (**t).clone();
    for c in &mut out.columns {
        if let ColumnValues::Text(v) = &mut c.values {
            for w in v.iter_mut().flatten() {
                if let Some(now) = renamed(w) {
                    *w = now;
                }
            }
        }
    }
    Body::Table(Arc::new(out))
}
