//! Ranges on a table (Table model workstream 3, decision 0113): saved, renamed and deleted, each one undo and logged as
//! any run is; a table's old filters made ranges as a project opens; what a range holds now; and the ranges a run used
//! that have changed since, so the table says it's out of date (decision 9).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::ranges::{self, Range};
use zd_core::{Body, Change, Object, ObjectId, ObjectKind, Project, Table};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, LogEntry, Outcome, RunRecord, RunStatus};

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

fn revise(object: &Object, table: Table) -> Change {
    Change::revise_body(object, Body::Table(Arc::new(table)))
}

/// A range of the table by id or name, or refused naming it.
fn range_named<'a>(object: &Object, table: &'a Table, item: &str) -> Result<&'a Range, CommandError> {
    ranges::find(&table.ranges, item).ok_or_else(|| CommandError::Invalid(format!("{} has no range {item}", object.name)))
}

/// A name no other range of the table has, case aside: refused where one has.
pub(crate) fn free_name(object: &Object, table: &Table, name: &str, not: Option<ObjectId>) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::Invalid("a range needs a name".into()));
    }
    if ObjectId::parse(name).is_some() {
        return Err(CommandError::Invalid(format!("{name} reads as an id: give the range a name")));
    }
    if table.ranges.iter().any(|r| Some(r.id) != not && r.name.eq_ignore_ascii_case(name)) {
        return Err(CommandError::Invalid(format!("{} has a range {name} already", object.name)));
    }
    Ok(name.to_string())
}

/// The ranges a table's words are kept in today, with where: its Input, each row dataflow's range, each step of its own
/// dataflows, each row of its own parameters (0157), each other range. For a delete refused (decision 4) and for what's out of date (decision 9).
pub fn range_uses(project: &Project, object: &Object, table: &Table) -> Vec<(ObjectId, String)> {
    let mut uses = Vec::new();
    let mut add = |words: &BTreeMap<String, String>, at: String| {
        for id in ranges::reached(&table.ranges, words) {
            uses.push((id, at.clone()));
        }
    };
    if let Some(s) = &table.setup() {
        add(&s.blocks.filter, "its Input".into());
        for row in &s.row_dataflows {
            let name = project.object(row.dataflow).map_or_else(|| "a row dataflow".to_string(), |o| o.name.clone());
            add(&row.range, format!("{name}'s range"));
        }
    }
    for o in project.objects().filter(|o| zd_core::recipe::owner_of(&o.attributes) == Some(object.id)) {
        if let Body::Dataflow(d) = &o.body {
            for step in &d.steps {
                if let Some(f) = &step.formula {
                    add(&f.when, format!("{}'s step {}", o.name, step.step));
                }
            }
        }
        if let Body::ParameterTable(t) = &o.body {
            for (i, r) in t.rows.iter().enumerate() {
                add(&r.when, format!("{} row {}", o.name, i + 1));
            }
        }
    }
    for v in &table.views {
        add(&v.when, format!("view {}", v.name));
    }
    for c in &table.charts {
        add(&c.when, format!("chart {}", c.name));
    }
    for c in &table.checks {
        add(&c.when, format!("check {}", c.name));
    }
    // A check on another table held against this one's total, over this one's rows (workstream 4).
    for o in project.objects() {
        if let Body::Table(t) = &o.body {
            for c in &t.checks {
                if let Some(zd_core::CheckAgainst::Table { table: other, when, .. }) = &c.against
                    && *other == object.id
                {
                    add(when, format!("{}'s check {}", o.name, c.name));
                }
            }
        }
    }
    for r in &table.ranges {
        add(&r.words, format!("range {}", r.name));
    }
    uses
}

/// `range.save`: a range made, or one of the table's changed, by its words or the nodes picked (decisions 1, 3 and 5).
pub struct SaveRange;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRangeParams {
    pub table: ObjectId,
    /// The range changed, by id or name; none makes a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    pub name: String,
    /// Its words, in the filter's syntax (decision 0088), ranges named by name or id: `{"range": "East", "seam": "U"}`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    /// Or the nodes picked, by key (`3_B1 @ Pit › 3 › B1`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
}

impl Command for SaveRange {
    type Params = SaveRangeParams;
    const NAME: &'static str = "range.save";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Save a range on a table: a named filter by its words or the nodes picked, used by name in its setup, steps and looks",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("range", FieldType::Text, "The range changed, by name or id; none makes a new one"),
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("words", FieldType::Text, "Its words, in the filter's syntax; `range` names other ranges"),
                Field::new("nodes", FieldType::Texts, "Or the nodes picked, by key"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table with the range")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if !p.words.is_empty() && !p.nodes.is_empty() {
            return Err(CommandError::Invalid("a range is its words or the nodes picked, not both".into()));
        }
        let was = p.range.as_deref().map(|r| range_named(object, table, r)).transpose()?;
        let id = was.map_or_else(ObjectId::new, |r| r.id);
        let name = free_name(object, table, &p.name, Some(id))?;
        ranges::check(&table.ranges, &p.words, Some((&id, &name))).map_err(CommandError::Invalid)?;
        let words = ranges::to_ids(&table.ranges, &p.words).map_err(CommandError::Invalid)?;
        let range = Range { id, name: name.clone(), words, nodes: p.nodes.iter().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect() };
        let mut next = table.clone();
        match next.ranges.iter_mut().find(|r| r.id == id) {
            Some(r) => *r = range.clone(),
            None => next.ranges.push(range.clone()),
        }
        let held = ranges::range_rows(&next, &range).len();
        let missing = ranges::missing(&next, &range);
        let mut out = Outcome::new(vec![revise(object, next)]).message(format!(
            "{} {} on {}: {}, {held} lea{} now",
            if was.is_some() { "changed" } else { "saved" },
            name,
            object.name,
            range.words_said(&table.ranges),
            if held == 1 { "f" } else { "ves" },
        ));
        if !missing.is_empty() {
            out.warned(crate::Code::RangeNodesMissing, [format!("{} of the nodes picked aren't in {} now, kept and listed: {}", missing.len(), object.name, missing.join(", "))]);
        }
        Ok(out)
    }
}

/// `range.rename`: a range's name; everything naming it by id follows (decision 4).
pub struct RenameRange;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameRangeParams {
    pub table: ObjectId,
    pub range: String,
    pub name: String,
}

impl Command for RenameRange {
    type Params = RenameRangeParams;
    const NAME: &'static str = "range.rename";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Rename a table's range: its setup, steps and other ranges name it by id, so they follow",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("range", FieldType::Text, "The range, by name or id"), Field::new("name", FieldType::Text, "Its new name")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the range renamed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let range = range_named(object, table, &p.range)?;
        let name = free_name(object, table, &p.name, Some(range.id))?;
        let was = range.name.clone();
        let mut next = table.clone();
        if let Some(r) = next.ranges.iter_mut().find(|r| r.id == range.id) {
            r.name = name.clone();
        }
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{was} on {} renamed {name}", object.name)))
    }
}

/// `range.delete`: a range no longer used; one in use is refused, saying where (decision 4).
pub struct DeleteRange;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRangeParams {
    pub table: ObjectId,
    pub range: String,
}

impl Command for DeleteRange {
    type Params = DeleteRangeParams;
    const NAME: &'static str = "range.delete";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Delete a table's range: refused while its setup, a step or another range uses it",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("range", FieldType::Text, "The range, by name or id")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the range gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let range = range_named(object, table, &p.range)?;
        let used: Vec<String> = range_uses(inputs.project(), object, table).into_iter().filter(|(id, at)| *id == range.id && *at != format!("range {}", range.name)).map(|(_, at)| at).collect();
        if !used.is_empty() {
            return Err(CommandError::Invalid(format!("{} is used by {}: take it out there first", range.name, used.join(", "))));
        }
        let mut next = table.clone();
        next.ranges.retain(|r| r.id != range.id);
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{} taken off {}", range.name, object.name)))
    }
}

/// `table.make_ranges`: a table's filters kept before ranges made its ranges, as a project opens (decision 8): its setup's
/// block filter becomes Input, each row dataflow's range one named after the dataflow, two that read the same kept once.
pub struct MakeRanges;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MakeRangesParams {
    pub table: ObjectId,
}

/// Whether a table keeps a filter that isn't a range yet.
pub fn has_old_filters(table: &Table) -> bool {
    let old = |w: &BTreeMap<String, String>| w.values().any(|v| !v.trim().is_empty()) && !ranges::names_a_range(w);
    table.setup().as_ref().is_some_and(|s| old(&s.blocks.filter) || s.row_dataflows.iter().any(|r| old(&r.range)))
}

impl Command for MakeRanges {
    type Params = MakeRangesParams;
    const NAME: &'static str = "table.make_ranges";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a table's filters its ranges: the setup's block filter Input, each row dataflow's range named after it",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its filters ranges")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let Some(setup) = &table.setup() else { return Ok(Outcome::new(Vec::new()).message(format!("{} has no setup: no filters to make ranges of", object.name))) };
        let mut next = table.clone();
        let mut made: Vec<String> = Vec::new();
        // Words already a range kept once: the range they are.
        let mut range_for = |next: &mut Table, wanted: &str, words: &BTreeMap<String, String>| -> ObjectId {
            if let Some(r) = next.ranges.iter().find(|r| !r.is_picked() && &r.words == words) {
                return r.id;
            }
            let mut name = wanted.to_string();
            let mut k = 2;
            while next.ranges.iter().any(|r| r.name.eq_ignore_ascii_case(&name)) {
                name = format!("{wanted} ({k})");
                k += 1;
            }
            let range = Range { id: ObjectId::new(), name: name.clone(), words: words.clone(), nodes: Vec::new() };
            made.push(format!("{name} ({})", range.words_said(&[])));
            next.ranges.push(range.clone());
            range.id
        };
        let old = |w: &BTreeMap<String, String>| w.values().any(|v| !v.trim().is_empty()) && !ranges::names_a_range(w);
        let mut s = setup.clone();
        if old(&s.blocks.filter) {
            let words: BTreeMap<String, String> = s.blocks.filter.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
            let id = range_for(&mut next, "Input", &words);
            s.blocks.filter = BTreeMap::from([(ranges::RANGE_KEY.to_string(), id.to_string())]);
        }
        for row in &mut s.row_dataflows {
            if old(&row.range) {
                let words: BTreeMap<String, String> = row.range.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
                let name = inputs.project().object(row.dataflow).map_or_else(|| "Row dataflow".to_string(), |o| o.name.clone());
                let id = range_for(&mut next, &name, &words);
                row.range = BTreeMap::from([(ranges::RANGE_KEY.to_string(), id.to_string())]);
            }
        }
        if made.is_empty() && s == *setup {
            return Ok(Outcome::new(Vec::new()).message(format!("{}'s filters are ranges already", object.name)));
        }
        next.set_setup(s);
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{}: its filters made ranges, {}", object.name, if made.is_empty() { "each the same as one it had".to_string() } else { made.join(", ") })))
    }
}

/// What a range holds now (decisions 3 and 6), for the editor and Python: its words with ranges by name, the nodes it
/// holds by name, and the keys picked that are gone.
#[derive(Debug, Clone, Serialize)]
pub struct RangeView {
    pub id: ObjectId,
    pub name: String,
    pub words: BTreeMap<String, String>,
    pub picked: Vec<String>,
    pub said: String,
    pub nodes: Vec<String>,
    pub missing: Vec<String>,
    /// Where it's used: its Input, a row dataflow's range, a step, another range.
    pub used_by: Vec<String>,
}

/// A table's ranges, each as [`RangeView`] says, in the order kept.
pub fn table_ranges(project: &Project, table: ObjectId) -> Result<Vec<RangeView>, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() }) };
    let names = t.node_names();
    let uses = range_uses(project, object, t);
    Ok(t
        .ranges
        .iter()
        .map(|r| RangeView {
            id: r.id,
            name: r.name.clone(),
            words: ranges::to_names(&t.ranges, &r.words),
            picked: r.nodes.clone(),
            said: r.words_said(&t.ranges),
            nodes: ranges::range_rows(t, r).into_iter().map(|i| names[i].clone()).collect(),
            missing: ranges::missing(t, r),
            used_by: uses.iter().filter(|(id, at)| *id == r.id && *at != format!("range {}", r.name)).map(|(_, at)| at.clone()).collect(),
        })
        .collect())
}

/// The ranges a run of `dataflow` on the table used whose words changed after it (decision 9), by name: a `range.save`
/// of one of them logged after the run and not undone. The Input's ranges aside: what they pick is checked block by block.
pub fn ranges_changed_since(project: &Project, log: &[LogEntry], record: &RunRecord, table: &Object, dataflow: Option<ObjectId>, row_range: Option<&BTreeMap<String, String>>) -> Vec<String> {
    let Body::Table(t) = &table.body else { return Vec::new() };
    if t.ranges.is_empty() {
        return Vec::new();
    }
    let mut used: BTreeSet<ObjectId> = BTreeSet::new();
    if let Some(Body::Dataflow(d)) = dataflow.and_then(|id| project.object(id)).map(|o| &o.body) {
        for f in d.steps.iter().filter_map(|s| s.formula.as_ref()) {
            used.extend(ranges::reached(&t.ranges, &f.when));
        }
        // The rows of the parameters it reads (0157): the setup's list where it has one, else the dataflow's own.
        let listed = t.setup().map_or_else(Vec::new, |s| s.tables.clone().unwrap_or_default().into_iter().chain(s.row_dataflows.iter().filter(|r| Some(r.dataflow) == dataflow).flat_map(|r| r.tables.clone().unwrap_or_default())).collect());
        for id in d.parameters.iter().chain(&d.lookups).chain(&listed) {
            if let Some(Body::ParameterTable(p)) = project.object(*id).map(|o| &o.body) {
                p.rows.iter().for_each(|r| used.extend(ranges::reached(&t.ranges, &r.when)));
            }
        }
    }
    if let Some(w) = row_range {
        used.extend(ranges::reached(&t.ranges, w));
    }
    if used.is_empty() {
        return Vec::new();
    }
    let undone = super::case_state::undone(log);
    let after = log.iter().position(|e| matches!(e, LogEntry::Run(r) if r.run == record.run)).map_or(log.len(), |i| i + 1);
    let mut out: Vec<String> = Vec::new();
    for e in &log[after..] {
        let LogEntry::Run(r) = e else { continue };
        if r.command != SaveRange::NAME || r.status != RunStatus::Ok || undone.contains(&r.run) {
            continue;
        }
        let Ok(p) = serde_json::from_value::<SaveRangeParams>(r.params.clone()) else { continue };
        if p.table != table.id {
            continue;
        }
        let Some(range) = p.range.as_deref().and_then(|item| ranges::find(&t.ranges, item)).or_else(|| ranges::find(&t.ranges, &p.name)) else { continue };
        if used.contains(&range.id) && !out.contains(&range.name) {
            out.push(range.name.clone());
        }
    }
    out.into_iter().map(|n| format!("range {n}")).collect()
}
