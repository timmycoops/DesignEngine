//! Building a table (decision 0117, the Build Plan's "Build a table plan", workstream 1): `table.new` makes an empty table,
//! `table.add_field` lays out its schema before any data, and `table.add_step`, `table.set_step`, `table.move_step` and
//! `table.remove_step` keep its list of steps. Each writes the table's next revision, undone as one. Run runs the steps
//! (`Session::run_table`).

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::TableIn;
use zd_core::{Basis, Body, Change, ColumnKind, ColumnValues, FieldRule, ObjectId, ObjectKind, RunStep, Table, TableColumn};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The layer a new table goes on unless given.
fn tables_layer() -> String {
    super::TABLES_LAYER.into()
}

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a zd_core::Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

fn revised(object: &zd_core::Object, table: Table) -> Change {
    Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(table))) }
}

/// The first free name `New table 1`, `New table 2`… among the project's objects.
pub fn new_table_name(project: &zd_core::Project) -> String {
    let taken: std::collections::BTreeSet<String> = project.objects().map(|o| o.name.to_lowercase()).collect();
    (1..).map(|n| format!("New table {n}")).find(|n| !taken.contains(&n.to_lowercase())).expect("a free number")
}

/// `table.new`: an empty table, no fields, inputs or steps (decision 0117, decision 1).
pub struct NewTable;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTableParams {
    /// Its name; `New table 1` (2, 3…) unless given.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default = "tables_layer")]
    pub layer: String,
}

impl Command for NewTable {
    type Params = NewTableParams;
    const NAME: &'static str = "table.new";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make an empty table: no fields, inputs or steps yet, each added on the table in any order",
            inputs: Vec::new(),
            params: vec![Field::new("name", FieldType::Text, "Its name; New table 1 (2, 3…) unless given"), Field::new("layer", FieldType::Text, "Layer for the table")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The new table, empty")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let name = match p.name.as_deref().map(str::trim) {
            Some("") => return Err(CommandError::Invalid("give the new table a name, or none for New table 1".into())),
            Some(n) => {
                if inputs.objects().any(|o| o.name.eq_ignore_ascii_case(n)) {
                    return Err(CommandError::Invalid(format!("there's already something called {n}: name the table something else")));
                }
                n.to_string()
            }
            None => new_table_name(inputs.project()),
        };
        let change = Change::Create { name: name.clone(), layer: p.layer.clone(), attributes: zd_core::Attributes::new(), body: Body::Table(Arc::new(Table::default())) };
        Ok(Outcome::new(vec![change]).message(format!("made {name}, an empty table: add its fields, inputs and steps")))
    }
}

/// `table.add_field`: a field added to a table's schema by hand (decision 0117, decision 5), empty in every row, before
/// or after any data.
pub struct AddField;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddFieldParams {
    pub table: ObjectId,
    pub name: String,
    /// Numbers, or words.
    #[serde(default)]
    pub words: bool,
    #[serde(default)]
    pub unit: String,
    /// Source (from its inputs), Entered (typed in) or Written (by a step); Written unless given. A calculated field is
    /// put on by `table.calculate`.
    #[serde(default)]
    pub kind: ColumnKind,
    #[serde(default)]
    pub basis: Option<Basis>,
    /// How it adds up.
    #[serde(default)]
    pub rule: Option<FieldRule>,
}

impl Command for AddField {
    type Params = AddFieldParams;
    const NAME: &'static str = "table.add_field";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Add a field to a table's schema, empty in every row: its kind, unit, basis and how it adds up",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("name", FieldType::Text, "The field's name"),
                Field::new("words", FieldType::Bool, "Words, not numbers"),
                Field::new("unit", FieldType::Text, "Its unit"),
                Field::new("kind", FieldType::Text, "source, entered or written; written unless given"),
                Field::new("basis", FieldType::Text, "in situ, air dried or as received"),
                Field::new("rule", FieldType::Text, "How it adds up"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the field added at the end")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("give the field a name".into()));
        }
        if table.column(name).is_some() || table.calculated.iter().any(|c| c.name == name) {
            return Err(CommandError::Invalid(format!("{} already has a field {name}", object.name)));
        }
        if p.kind == ColumnKind::Calculated {
            return Err(CommandError::Invalid("a calculated field is worked out by a formula: put it on with a formula".into()));
        }
        if p.words && (p.rule.is_some() || p.basis.is_some()) {
            return Err(CommandError::Invalid(format!("{name} is words: words have no basis and don't add up")));
        }
        let rows = table.rows();
        let values = if p.words { ColumnValues::Text(vec![None; rows]) } else { ColumnValues::Number(vec![None; rows]) };
        let column = TableColumn { name: name.to_string(), unit: p.unit.trim().to_string(), rule: p.rule.clone(), basis: p.basis, kind: p.kind, values };
        let mut next = table.clone();
        next.columns.push(column);
        next.check().map_err(CommandError::Invalid)?;
        let kind = match p.kind {
            ColumnKind::Source => "from its inputs",
            ColumnKind::Entered => "typed in",
            _ => "written by a step",
        };
        Ok(Outcome::new(vec![revised(object, next)]).message(format!("{}: field {name} added, {kind}, empty in {rows} row{}", object.name, if rows == 1 { "" } else { "s" })))
    }
}

/// Whether a table's steps run in an order that works (decision 0117, decision 7): at most one reserves dataflow, its row
/// dataflows after it, and each step's object of its kind.
pub fn check_steps(project: &zd_core::Project, steps: &[RunStep]) -> Result<(), String> {
    let reserves = steps.iter().filter(|s| matches!(s, RunStep::Reserves(_))).count();
    if reserves > 1 {
        return Err("a table has one reserves dataflow at most: it makes the rows the other steps work on".into());
    }
    let at = steps.iter().position(|s| matches!(s, RunStep::Reserves(_)));
    if let Some(i) = steps.iter().position(|s| matches!(s, RunStep::Rows(_)))
        && at.is_none_or(|r| i < r)
    {
        return Err("a row dataflow runs on the rows the reserves dataflow makes: put it after the reserves dataflow".into());
    }
    let named = |id: ObjectId| project.object(id).map_or_else(|| id.to_string(), |o| o.name.clone());
    let is = |id: ObjectId, kind: ObjectKind| project.object(id).is_some_and(|o| o.kind() == kind);
    let flow = |id: ObjectId| match project.object(id).map(|o| &o.body) {
        Some(Body::Dataflow(d)) => Some(d.clone()),
        _ => None,
    };
    for step in steps {
        match step {
            RunStep::Interrogate(i) if !is(i.model, ObjectKind::SeamModel) => return Err(format!("Interrogate reads a seam model, and {} isn't one", named(i.model))),
            RunStep::Reserves(r) => match flow(r.dataflow) {
                None => return Err(format!("{} isn't a dataflow", named(r.dataflow))),
                Some(d) if d.add_on || d.rows => return Err(format!("{} isn't a reserves dataflow (it's an add-on or a row dataflow)", named(r.dataflow))),
                Some(_) if r.model.is_none() && r.stack.iter().all(|h| h.trim().is_empty()) => return Err("the reserves dataflow orders each column by a seam model, or by a stack of horizons top down: give one".into()),
                Some(_) => {}
            },
            RunStep::Rows(row) => match flow(row.dataflow) {
                Some(d) if d.rows => {}
                _ => return Err(format!("{} isn't a row dataflow", named(row.dataflow))),
            },
            RunStep::Script(s) if !is(s.script, ObjectKind::Script) => return Err(format!("{} isn't a script", named(s.script))),
            _ => {}
        }
    }
    Ok(())
}

/// The steps in a planner's words: `Interrogate, the reserves dataflow, a script`.
fn steps_words(steps: &[RunStep]) -> String {
    if steps.is_empty() {
        return "no steps".into();
    }
    steps.iter().map(RunStep::kind_words).collect::<Vec<_>>().join(", ")
}

/// `table.add_step`: a step put in a table's list (decision 0117, decision 7), at the end unless placed.
pub struct AddStep;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddStepParams {
    pub table: ObjectId,
    pub step: RunStep,
    /// Where it goes, counting from 0; the end unless given.
    #[serde(default)]
    pub at: Option<usize>,
}

impl Command for AddStep {
    type Params = AddStepParams;
    const NAME: &'static str = "table.add_step";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Add a step to a table: Interrogate, its reserves dataflow, a row dataflow or a script, run in order by Run",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("step", FieldType::Text, "The step: {kind: interrogate | reserves | rows | script, …}"), Field::new("at", FieldType::Integer, "Where it goes, from 0; the end unless given")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the step added")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let at = p.at.unwrap_or(table.steps.len());
        if at > table.steps.len() {
            return Err(CommandError::Invalid(format!("{} has {} steps: a step goes at {} at most", object.name, table.steps.len(), table.steps.len())));
        }
        let mut next = table.clone();
        next.steps.insert(at, p.step.clone());
        check_steps(inputs.project(), &next.steps).map_err(CommandError::Invalid)?;
        read_step(inputs, &p.step)?;
        let matched = match_reserves_levels(inputs, &mut next, &p.step)?;
        let mut said = format!("{}: {} added as step {}; its steps: {}", object.name, p.step.kind_words(), at + 1, steps_words(&next.steps));
        if let Some(m) = matched {
            said.push_str(&format!("; {m}"));
        }
        Ok(Outcome::new(vec![revised(object, next.clone())]).message(said))
    }
}

/// A reserves step matched to the table's levels (decision 0118, decision 5): its dataflow writes a row a leaf of its own
/// levels, each a column named by the level's attribute, so a table level of the same name with case ignored takes the
/// dataflow's spelling (Strip becomes strip), its words following. What doesn't match is said now, not found at Run: a
/// table level the dataflow hasn't (left empty by a run), a dataflow level the table hasn't (a words field it can make a
/// level). Nothing for a table with no levels set, or another kind of step.
fn match_reserves_levels(inputs: &Inputs<'_>, table: &mut zd_core::Table, step: &RunStep) -> Result<Option<String>, CommandError> {
    let RunStep::Reserves(r) = step else { return Ok(None) };
    if table.levels.is_empty() {
        return Ok(None);
    }
    let flow = match &inputs.object(r.dataflow)?.body {
        Body::Dataflow(d) => d.clone(),
        _ => return Ok(None),
    };
    let theirs: Vec<String> = flow.levels.iter().map(|l| l.attribute.clone()).collect();
    let mut renamed = Vec::new();
    let mut lacking = Vec::new();
    for level in table.levels.clone() {
        match theirs.iter().find(|a| a.eq_ignore_ascii_case(&level.name)) {
            Some(a) if *a == level.name => {}
            Some(a) => {
                table.rename_column(&level.name, a).map_err(|e| CommandError::Invalid(format!("the table's level {} can't take its dataflow's name {a}: {e}", level.name)))?;
                renamed.push(format!("{} as {a}", level.name));
            }
            None => lacking.push(level.name.clone()),
        }
    }
    let adds: Vec<&String> = theirs.iter().filter(|a| !table.levels.iter().any(|l| l.name.eq_ignore_ascii_case(a))).collect();
    let mut said = vec![format!("its dataflow's levels {}", theirs.join(" › "))];
    if !renamed.is_empty() {
        said.push(format!("the table's {} by its spelling", renamed.join(", ")));
    }
    if !lacking.is_empty() {
        said.push(format!("{} {} none of its, so a run leaves {} empty", lacking.join(", "), if lacking.len() == 1 { "is" } else { "are" }, if lacking.len() == 1 { "it" } else { "them" }));
    }
    if !adds.is_empty() {
        let names: Vec<&str> = adds.iter().map(|a| a.as_str()).collect();
        said.push(format!("it writes {} too, a words field until made a level", names.join(", ")));
    }
    Ok(Some(said.join("; ")))
}

/// The objects a step names, read as the run's inputs.
fn read_step(inputs: &Inputs<'_>, step: &RunStep) -> Result<(), CommandError> {
    let ids: Vec<ObjectId> = match step {
        RunStep::Interrogate(i) => vec![i.model],
        RunStep::Reserves(r) => [Some(r.dataflow), r.model].into_iter().flatten().chain(r.add_ons.iter().flatten().copied()).chain(r.tables.iter().flatten().copied()).collect(),
        RunStep::Rows(row) => std::iter::once(row.dataflow).chain(row.tables.iter().flatten().copied()).collect(),
        RunStep::Script(s) => std::iter::once(s.script).chain(s.parameters.iter().copied()).collect(),
    };
    ids.into_iter().try_for_each(|id| inputs.object(id).map(|_| ()))
}

/// `table.set_step`: a step of a table's list changed in place.
pub struct SetStep;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetStepParams {
    pub table: ObjectId,
    /// Which step, counting from 0.
    pub at: usize,
    pub step: RunStep,
}

impl Command for SetStep {
    type Params = SetStepParams;
    const NAME: &'static str = "table.set_step";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Change one of a table's steps in place",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "Which step, from 0"), Field::new("step", FieldType::Text, "The step as it is now")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the step changed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let mut next = table.clone();
        let slot = next.steps.get_mut(p.at).ok_or_else(|| CommandError::Invalid(format!("{} has no step {}", object.name, p.at + 1)))?;
        *slot = p.step.clone();
        check_steps(inputs.project(), &next.steps).map_err(CommandError::Invalid)?;
        read_step(inputs, &p.step)?;
        let matched = match_reserves_levels(inputs, &mut next, &p.step)?;
        let mut said = format!("{}: step {} changed, {}", object.name, p.at + 1, p.step.kind_words());
        if let Some(m) = matched {
            said.push_str(&format!("; {m}"));
        }
        Ok(Outcome::new(vec![revised(object, next)]).message(said))
    }
}

/// `table.move_step`: a step moved to another place in a table's list.
pub struct MoveStep;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveStepParams {
    pub table: ObjectId,
    pub from: usize,
    pub to: usize,
}

impl Command for MoveStep {
    type Params = MoveStepParams;
    const NAME: &'static str = "table.move_step";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Move one of a table's steps to another place in its list",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("from", FieldType::Integer, "The step, from 0"), Field::new("to", FieldType::Integer, "Where it goes, from 0")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its steps in their new order")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let n = table.steps.len();
        if p.from >= n || p.to >= n {
            return Err(CommandError::Invalid(format!("{} has {n} step{}", object.name, if n == 1 { "" } else { "s" })));
        }
        let mut next = table.clone();
        let step = next.steps.remove(p.from);
        next.steps.insert(p.to, step);
        check_steps(inputs.project(), &next.steps).map_err(CommandError::Invalid)?;
        Ok(Outcome::new(vec![revised(object, next.clone())]).message(format!("{}: its steps now {}", object.name, steps_words(&next.steps))))
    }
}

/// `table.remove_step`: a step taken out of a table's list. What it wrote stays until Run.
pub struct RemoveStep;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveStepParams {
    pub table: ObjectId,
    pub at: usize,
}

impl Command for RemoveStep {
    type Params = RemoveStepParams;
    const NAME: &'static str = "table.remove_step";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take a step out of a table's list; what it wrote stays until the table runs again",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "The step, from 0")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the step taken out")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if p.at >= table.steps.len() {
            return Err(CommandError::Invalid(format!("{} has no step {}", object.name, p.at + 1)));
        }
        let mut next = table.clone();
        let gone = next.steps.remove(p.at);
        check_steps(inputs.project(), &next.steps).map_err(CommandError::Invalid)?;
        Ok(Outcome::new(vec![revised(object, next.clone())]).message(format!("{}: {} taken out; its steps now {}", object.name, gone.kind_words(), steps_words(&next.steps))))
    }
}

/// The settings `solid.interrogate` runs an Interrogate step with, on these solids.
pub fn interrogate_params(step: &zd_core::InterrogateStep, solids: &[ObjectId]) -> serde_json::Value {
    let mut p = serde_json::json!({ "solids": solids, "model": step.model, "variables": step.variables, "weights": step.weights, "prefix": step.prefix });
    if let Some(seam) = &step.seam_attribute {
        p["seam_attribute"] = serde_json::Value::String(seam.clone());
    }
    p
}

/// The settings `table.script` runs a script step with: its columns put on the table.
pub fn script_params(table: ObjectId, step: &zd_core::ScriptStep) -> serde_json::Value {
    serde_json::json!({ "table": table, "script": step.script, "parameters": step.parameters, "into": "columns" })
}

/// A table as the Tables front screen lists it (decision 0117, decision 3): its name, its levels top down, its rows, its
/// inputs and steps in words, and when a run last wrote it.
#[derive(Debug, Clone, Serialize)]
pub struct TableListed {
    pub id: ObjectId,
    pub name: String,
    pub levels: Vec<String>,
    pub rows: usize,
    /// Its inputs in a planner's words, in order: `solids`, `a CSV`, `rows by hand`.
    pub inputs: Vec<String>,
    /// Its steps in a planner's words, in order.
    pub steps: Vec<String>,
    /// When a run last wrote it (its reserves dataflow, reading its solids, a script), milliseconds since 1970; none if
    /// nothing has run on it in this project's log.
    pub last_run_unix_ms: Option<u64>,
    /// How many checks it keeps (0117, workstream 4), the names of those failing now, and how many can't tell.
    pub checks: usize,
    pub checks_failing: Vec<String>,
    pub checks_cant_tell: usize,
    /// Whether a schedule can map it (0117, workstream 5), the short words of what's missing, and the whole in words.
    pub schedule_ready: bool,
    pub schedule_missing: Vec<String>,
    pub schedule_said: String,
    /// `calendars` or `downtime` for one of those, which opens as a plain grid (decision 0147); none for any other.
    pub plain: Option<&'static str>,
}

/// The commands that run a table: what "last run" counts.
const RUNS_A_TABLE: [&str; 3] = ["reserves.run", "table.read_solids", "table.script"];

/// When a run last wrote the table `id` (its reserves dataflow, reading its solids, a script), as the Tables list says;
/// none if nothing has run on it in this project's log.
pub fn last_run(log: &[crate::LogEntry], id: ObjectId) -> Option<u64> {
    log.iter()
        .filter_map(|e| match e {
            crate::LogEntry::Run(r) if RUNS_A_TABLE.contains(&r.command.as_str()) && r.refused.is_none() && r.outputs.iter().any(|o| o.id == id) => Some(r.started_unix_ms),
            _ => None,
        })
        .next_back()
}

/// Every table of the project but the Objects table's own and a schedule's own parts and results (0130, decision 1:
/// they're listed under their scenario), in the project's order (decision 0117, decision 3).
pub fn tables_list(project: &zd_core::Project, log: &[crate::LogEntry]) -> Vec<TableListed> {
    let mut last: std::collections::HashMap<ObjectId, u64> = std::collections::HashMap::new();
    for e in log {
        if let crate::LogEntry::Run(r) = e
            && RUNS_A_TABLE.contains(&r.command.as_str())
            && r.refused.is_none()
        {
            for o in &r.outputs {
                last.insert(o.id, r.started_unix_ms);
            }
        }
    }
    // Its checks worked out now, as they're shown everywhere (never stored).
    let checked = |id| crate::table_checks::table_checks(project, id).unwrap_or_default();
    project
        .objects()
        .filter_map(|o| match &o.body {
            Body::Table(t) if !t.objects && !schedule_owns(project, o) => {
                let checks = if t.checks.is_empty() { Vec::new() } else { checked(o.id) };
                let failing = checks.iter().filter(|c| c.outcome == crate::table_checks::CheckOutcome::Fails).count();
                let ready = crate::table_ready::table_ready(t, failing);
                Some(TableListed {
                id: o.id,
                name: o.name.clone(),
                levels: t.level_names(),
                rows: t.rows(),
                inputs: t.inputs.iter().map(|i| TableIn::kind_words(i).to_string()).collect(),
                steps: t.steps.iter().map(|s| RunStep::kind_words(s).to_string()).collect(),
                last_run_unix_ms: last.get(&o.id).copied(),
                checks: t.checks.len(),
                checks_failing: checks.iter().filter(|c| c.outcome == crate::table_checks::CheckOutcome::Fails).map(|c| c.check.name.clone()).collect(),
                checks_cant_tell: checks.iter().filter(|c| c.outcome == crate::table_checks::CheckOutcome::CantTell).count(),
                schedule_ready: ready.ready,
                schedule_missing: ready.missing,
                schedule_said: ready.said,
                plain: super::schedule_setup::plain_part(project, o.id, t),
            })
            }
            _ => None,
        })
        .collect()
}

/// Whether an object is a schedule's own (0130): a part of its setup, or a table its run wrote.
pub fn schedule_owns(project: &zd_core::Project, o: &zd_core::Object) -> bool {
    zd_core::recipe::owner_of(&o.attributes).and_then(|id| project.object(id)).is_some_and(|s| matches!(s.body, Body::Schedule(_)))
}

/// An input as the Build tab shows it (decision 0117, decision 6): what it is in words, what its rows say in the
/// `input` column, where it reads from, how many rows it gave, and whether Refresh reads it again here (a CSV from a file)
/// or by Take in again (solids).
#[derive(Debug, Clone, Serialize)]
pub struct TableInputView {
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub rows: usize,
    /// `csv` (read again from its file), `solids` (Take in again), or empty.
    pub refresh: String,
    /// How it fills each of the table's levels, its rows with a word there and without (decision 0118). A reserves table's own
    /// solids: how many have each, as its dataflow will read them (decision 0160).
    pub levels: Vec<super::LevelFill>,
    /// What a reserves table's solids have to fill a level with, where that isn't the table's own fields.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// Whether a column can be picked to fill a level (solids and a CSV read before 0124).
    pub picks: bool,
    /// Whether it's a CSV read through a mapping (decision 0124), which Its mapping… opens: its mapping says how each
    /// level is filled. A CSV read before 0124 opens its guess, its picks kept.
    pub mapped: bool,
    /// Whether Its mapping… can open it: a CSV read from a file.
    pub mappable: bool,
}

/// A step as the Build tab shows it: its kind in words, what it names, and the step itself as `table.set_step` takes it.
#[derive(Debug, Clone, Serialize)]
pub struct TableStepView {
    pub kind: String,
    pub detail: String,
    pub step: RunStep,
}

/// A table's inputs and steps for its Build tab, names filled in (decision 0117, decision 2).
#[derive(Debug, Clone, Serialize)]
pub struct BuildView {
    pub table: ObjectId,
    pub name: String,
    pub rows: usize,
    pub inputs: Vec<TableInputView>,
    pub steps: Vec<TableStepView>,
}

/// How an input's rows fill the table's levels (decision 0118): the column picked for a level, else the input's column of
/// the level's name, case ignored, where it says what columns it gave (a CSV); each level's rows with a word and without.
fn input_fills(t: &zd_core::Table, input: &TableIn, label: &str, labels: Option<&[Option<String>]>, first: bool) -> Vec<super::LevelFill> {
    let mine: Vec<usize> = match labels {
        Some(l) => (0..t.rows()).filter(|&i| l[i].as_deref() == Some(label)).collect(),
        None if first => (0..t.rows()).collect(),
        None => Vec::new(),
    };
    let given: &[String] = match input {
        TableIn::Csv(c) => &c.columns,
        _ => &[],
    };
    t.levels
        .iter()
        .map(|level| {
            let words: Vec<String> = t.column(&level.name).map_or_else(Vec::new, |c| match &c.values {
                zd_core::ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
                zd_core::ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
            });
            let filled = mine.iter().filter(|&&i| words.get(i).is_some_and(|w| !w.trim().is_empty())).count();
            let from = input.level_picks().and_then(|p| p.get(&level.name)).cloned().or_else(|| given.iter().find(|c| c.eq_ignore_ascii_case(&level.name)).cloned());
            super::LevelFill { level: level.name.clone(), from, filled, without: mine.len() - filled }
        })
        .collect()
}

/// How a reserves table's own solids fill its levels (decision 0160), and whether they say what's coal: how many have each under
/// its own name, and what was picked to fill it. A level none has that the run gave words to (benches, say) is the run's.
fn solids_fill(project: &zd_core::Project, t: &zd_core::Table, s: &zd_core::SolidsIn) -> (Vec<super::LevelFill>, Vec<String>) {
    let Some(own) = s.own_layer else { return Default::default() };
    let solids: Vec<&zd_core::Object> = project.objects().filter(|o| o.layer == own && matches!(o.body, Body::Solid(_))).map(|o| o.as_ref()).collect();
    let columns: std::collections::BTreeSet<&str> = solids.iter().flat_map(|o| o.attributes.iter().map(|(k, _)| k)).collect();
    let worked = |level: &str| t.column(level).is_some_and(|c| matches!(&c.values, zd_core::ColumnValues::Text(v) if v.iter().flatten().any(|w| !w.trim().is_empty())));
    let words = super::template_structure::BLOCK_WORDS.into_iter().filter(|w| !t.is_level(w)).filter(|w| *w == "material" || s.levels.contains_key(*w));
    let fills = t.levels.iter().map(|l| l.name.as_str()).chain(words).filter_map(|level| {
        let filled = solids.iter().filter(|o| zd_core::attribute_ci(&o.attributes, level).is_some()).count();
        let from = s.levels.get(level).cloned().or_else(|| (filled > 0).then(|| level.to_string()));
        (from.is_some() || !worked(level)).then(|| super::LevelFill { level: level.to_string(), from, filled, without: solids.len() - filled })
    });
    (fills.collect(), columns.into_iter().map(str::to_string).collect())
}

/// A table's Build tab: its inputs with the rows each gave, and its steps, each in words.
pub fn table_build_view(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId) -> Result<BuildView, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(t) = &object.body else {
        return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() });
    };
    let named = |id: ObjectId| crate::gone::name_now_or_last(project, log, id, "something since deleted");
    let layer = |id: zd_core::LayerId| project.layer(id).map_or_else(|| "a layer since deleted".to_string(), |l| l.name.clone());
    let labels: Option<Vec<Option<String>>> = t.column(zd_core::INPUT_COLUMN).map(|c| match &c.values {
        zd_core::ColumnValues::Text(v) => v.clone(),
        zd_core::ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string())).collect(),
    });
    let reserves = t.has_setup();
    let inputs = t
        .inputs
        .iter()
        .enumerate()
        .map(|(i, input)| {
            let label = input.label();
            let rows = match (&labels, reserves) {
                // A reserves table's rows are its run's, made from its solids: a row a block, seam and bench.
                (_, true) if matches!(input, TableIn::Solids(_)) => t.rows(),
                (_, true) => 0,
                (Some(l), false) => l.iter().filter(|w| w.as_deref() == Some(label.as_str())).count(),
                (None, false) if i == 0 => t.rows(),
                (None, false) => 0,
            };
            let (detail, refresh) = match input {
                TableIn::Solids(s) => {
                    let on = s.own_layer.map(layer);
                    let n = s.blocks.resolve_in(project.objects(), &zd_core::Ranges::of(t)).len();
                    let from = s.taken_from.as_ref().map(|f| f.layers.iter().map(|l| layer(*l)).collect::<Vec<_>>().join(", ")).filter(|f| !f.is_empty());
                    let mut words = format!("{n} solid{}", if n == 1 { "" } else { "s" });
                    if let Some(on) = on {
                        words.push_str(&format!(" on {on}"));
                    }
                    if let Some(from) = from {
                        words.push_str(&format!(", taken in from {from}"));
                    }
                    (words, if s.own_layer.is_some() { "solids" } else { "" })
                }
                TableIn::Table(m) => (format!("{} through a mapping, read each time it runs", named(m.table)), ""),
                TableIn::Csv(c) if c.file.is_empty() => ("pasted in".to_string(), ""),
                TableIn::Csv(c) => (c.file.clone(), "csv"),
                TableIn::ByHand => ("typed in".to_string(), ""),
            };
            let (levels, columns) = match input {
                TableIn::Solids(s) if reserves => solids_fill(project, t, s),
                _ if reserves => Default::default(),
                _ => (input_fills(t, input, &label, labels.as_deref(), i == 0), Vec::new()),
            };
            let mapped = matches!(input, TableIn::Csv(c) if c.mapping.is_some());
            let mappable = matches!(input, TableIn::Csv(c) if !c.file.is_empty());
            TableInputView { kind: input.kind_words().to_string(), label, detail, rows, refresh: refresh.to_string(), levels, columns, picks: input.level_picks().is_some() && !mapped, mapped, mappable }
        })
        .collect();
    let steps = t
        .steps
        .iter()
        .map(|step| {
            let detail = match step {
                RunStep::Interrogate(s) => format!("against {}", named(s.model)),
                RunStep::Reserves(r) => {
                    let mut words = named(r.dataflow);
                    match (r.model, r.stack.is_empty()) {
                        (Some(m), _) => words.push_str(&format!(", each column ordered by {}", named(m))),
                        (None, false) => words.push_str(&format!(", ordered by the stack {}", r.stack.join(", "))),
                        _ => {}
                    }
                    words
                }
                RunStep::Rows(row) if row.range.is_empty() => format!("{}, on every row", named(row.dataflow)),
                RunStep::Rows(row) => format!("{}, on some rows", named(row.dataflow)),
                RunStep::Script(s) => named(s.script),
            };
            TableStepView { kind: step.kind_words().to_string(), detail, step: step.clone() }
        })
        .collect();
    Ok(BuildView { table, name: object.name.clone(), rows: t.rows(), inputs, steps })
}
