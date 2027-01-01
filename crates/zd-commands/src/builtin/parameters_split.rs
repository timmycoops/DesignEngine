//! One parameter table split into several, each with its own columns (decision 0157): Losses with roof, floor and edge,
//! Moisture with its three. A value is the first row that fits and holds it, a column at a time, so a part with the
//! column's rows in their order gives every block what the one table gave it. That's checked column by column, rows and
//! values, before anything is written, so it holds for a block not there yet too. Every list that read the one reads the
//! parts in its place, and one undo puts it back.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::recipe::{COPIED_FROM, LIBRARY_ITEM, LIBRARY_REVISION};
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, Object, ObjectId, ObjectKind, ParameterTable, Project, RunStep, StepAction};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The table a part was split out of: how a table that ran before the split is known to read the same after it.
pub const SPLIT_FROM: &str = "split_from";
/// The folder a parameter is listed under.
pub const FOLDER: &str = "folder";

/// A part of a split: its name and the columns it holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitPart {
    pub name: String,
    pub columns: Vec<String>,
}

/// How a table could be split: the parts suggested, and the columns something reads by the table's name, with what.
/// Those stay together in the part that keeps the name.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SplitSuggestion {
    pub parts: Vec<SplitPart>,
    pub by_name: BTreeMap<String, Vec<String>>,
}

/// `parameters.split`: a parameter table made into several, each with its own columns (decision 0157).
pub struct SplitParameters;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitParametersParams {
    pub table: ObjectId,
    /// The parts, in the order listed; every column of the table in one of them. Left out: the parts suggested.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SplitPart>,
}

fn held<'a>(values: &'a BTreeMap<String, zd_core::ParamValue>, column: &str) -> Option<&'a zd_core::ParamValue> {
    values.get(column).or_else(|| values.iter().find(|(k, _)| k.eq_ignore_ascii_case(column)).map(|(_, v)| v))
}

/// A column as it's read: whether it holds words, and each row that gives it, its filters and its value, in order.
pub(super) type AsRead<'a> = (bool, Vec<(&'a BTreeMap<String, String>, &'a zd_core::ParamValue)>);

pub(super) fn as_read<'a>(t: &'a ParameterTable, column: &str) -> Option<AsRead<'a>> {
    let c = t.column(column)?;
    Some((c.text, t.rows.iter().filter_map(|r| held(&r.values, &c.name).map(|v| (&r.when, v))).collect()))
}

/// The columns these parts don't give as the one table does: a row, its filters or its value different, the column
/// missing, or one the table never had. None, and every block there is or could be reads the same from either.
pub fn read_differently(one: &ParameterTable, parts: &[&ParameterTable]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in &one.columns {
        let given = parts.iter().find_map(|p| as_read(p, &c.name));
        if given != as_read(one, &c.name) {
            out.push(c.name.clone());
        }
    }
    for c in parts.iter().flat_map(|p| &p.columns) {
        if one.column(&c.name).is_none() && !out.contains(&c.name) {
            out.push(c.name.clone());
        }
    }
    out
}

/// The table an object was split out of, if it was.
pub(crate) fn split_from(o: &Object) -> Option<ObjectId> {
    match o.attributes.get(SPLIT_FROM) {
        Some(AttrValue::Text(t)) => ObjectId::parse(t),
        _ => None,
    }
}

/// The first table a part came of, through splits of splits.
pub(crate) fn split_root(project: &Project, id: ObjectId) -> ObjectId {
    let mut at = id;
    let mut seen = BTreeSet::from([id]);
    while let Some(from) = project.object(at).and_then(|o| split_from(o)) {
        if !seen.insert(from) {
            break;
        }
        at = from;
    }
    at
}

/// A list of tables with each part put back to what it was split from, once.
pub(crate) fn unsplit(project: &Project, list: &[ObjectId]) -> Vec<ObjectId> {
    let mut out: Vec<ObjectId> = Vec::new();
    for id in list.iter().map(|&id| split_root(project, id)) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The list with `new` put in after `old`, wherever it is; whether it was there.
fn put_after(list: &mut Vec<ObjectId>, old: ObjectId, new: &[ObjectId]) -> bool {
    let Some(at) = list.iter().position(|&id| id == old) else { return false };
    let add: Vec<ObjectId> = new.iter().copied().filter(|id| !list.contains(id)).collect();
    list.splice(at + 1..at + 1, add);
    true
}

/// The same in a workflow step's settings: any list naming the table names the parts after it.
fn put_after_in_settings(v: &mut serde_json::Value, old: &str, new: &[ObjectId]) -> bool {
    match v {
        serde_json::Value::Array(items) => {
            let mut changed = items.iter_mut().fold(false, |c, i| put_after_in_settings(i, old, new) | c);
            if let Some(at) = items.iter().position(|i| i.as_str() == Some(old)) {
                items.splice(at + 1..at + 1, new.iter().map(|id| serde_json::Value::String(id.to_string())));
                changed = true;
            }
            changed
        }
        serde_json::Value::Object(map) => map.values_mut().fold(false, |c, i| put_after_in_settings(i, old, new) | c),
        _ => false,
    }
}

/// The columns something reads by the table's name, each with what reads it: a formula's `lookup("Losses", "roof")`, a
/// curve, a schedule's cell `Losses › roof`. A column named as the formula runs is every column.
pub fn read_by_its_name(project: &Project, table: ObjectId) -> Result<BTreeMap<String, Vec<String>>, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::ParameterTable(t) = &object.body else { return Err(CommandError::WrongKind { id: table, expected: ObjectKind::ParameterTable, found: object.kind() }) };
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |column: &str, reader: String| {
        for c in t.columns.iter().filter(|c| column == "*" || c.name.eq_ignore_ascii_case(column)) {
            let readers = out.entry(c.name.clone()).or_default();
            if !readers.contains(&reader) {
                readers.push(reader.clone());
            }
        }
    };
    // A table a formula is bound to by another name it had is looked up by that one.
    let name_in = |lookups: &[ObjectId], names: &[String]| lookups.iter().position(|&id| id == table).map(|i| names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| object.name.clone()));
    for o in project.objects() {
        match &o.body {
            Body::Dataflow(d) => {
                if let Some(name) = name_in(&d.lookups, &d.lookup_names) {
                    for s in &d.steps {
                        for c in s.script().iter().flat_map(|script| zd_core::columns_looked_up_in(script, &name)) {
                            add(&c, format!("{}'s step {}", o.name, s.step));
                        }
                    }
                }
            }
            Body::Script(s) => {
                for c in zd_core::columns_looked_up_in(&s.source, &object.name) {
                    add(&c, format!("the script {}", o.name));
                }
            }
            Body::Table(rt) => {
                for k in &rt.calculated {
                    if let Some(name) = name_in(&k.lookups, &k.lookup_names) {
                        for c in zd_core::columns_looked_up_in(&k.script, &name) {
                            add(&c, format!("{} › {}", o.name, k.name));
                        }
                    }
                }
                // A schedule's setup, its cells naming a table and a column.
                for c in &rt.columns {
                    let ColumnValues::Text(cells) = &c.values else { continue };
                    for cell in cells.iter().flatten().filter(|w| w.contains(&object.name) || w.to_lowercase().contains(&object.name.to_lowercase())) {
                        let reader = || format!("{} › {}", o.name, c.name);
                        for w in [Some(cell.as_str()), cell.split_once(':').map(|(_, w)| w)].into_iter().flatten() {
                            if let Some(p) = zd_sched::ParamRef::read(w).filter(|p| p.table.eq_ignore_ascii_case(&object.name)) {
                                add(&p.column, reader());
                            }
                        }
                        if cell.trim_start().starts_with('=') {
                            zd_core::columns_looked_up_in(cell, &object.name).iter().for_each(|k| add(k, reader()));
                        }
                    }
                }
                // A case's change names the table in its part's column and the column in the next.
                if let (Some(ColumnValues::Text(parts)), Some(ColumnValues::Text(columns))) = (rt.column("part").map(|c| &c.values), rt.column("column").map(|c| &c.values)) {
                    for (part, column) in parts.iter().zip(columns) {
                        if let (Some(part), Some(column)) = (part, column)
                            && part.trim().eq_ignore_ascii_case(&object.name)
                        {
                            add(column.trim(), o.name.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// The part a column suggests by its name, in the order a dataflow comes to them.
fn part_of(column: &str) -> Option<&'static str> {
    let c = column.to_lowercase();
    let ends = |words: &[&str]| words.iter().any(|w| c.ends_with(w));
    if ends(&["_min", "_max", "_default"]) {
        return Some("Limits and defaults");
    }
    match c.as_str() {
        "min_volume" | "max_thickness" | "max_area" => return Some("Small volumes"),
        "mad" | "mis" | "mrom" => return Some("Moisture"),
        "min_parting" | "ws_strip_ratio" | "min_coal_thickness" | "insitu_ash_cutoff" | "rom_ash_cutoff" | "discard" | "ws_split" | "aggregate_sections" => return Some("Working sections"),
        _ => {}
    }
    if c.contains("dilution") {
        Some("Dilution")
    } else if ends(&["_loss"]) || c.starts_with("loss_") {
        Some("Losses")
    } else if c.contains("moisture") {
        Some("Moisture")
    } else if c.contains("recovery") || c.contains("yield") {
        Some("Recovery")
    } else if c.contains("_per_") || ends(&["_rate"]) {
        Some("Rates")
    } else {
        None
    }
}

/// The name as words: `haul_distance` is Haul distance.
fn in_words(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut letters = words.trim().chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

/// The parts a table could be split into: those read by its name keep it, the rest by what they're for, then by the word
/// they start with, and what's left together. A name another parameter table has is given this one's in front.
pub fn split_suggestion(project: &Project, table: ObjectId) -> Result<SplitSuggestion, CommandError> {
    let by_name = read_by_its_name(project, table)?;
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::ParameterTable(t) = &object.body else { unreachable!("read above") };
    let first_word = |c: &str| c.split(['_', ' ']).next().unwrap_or("").to_lowercase();
    let left: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).filter(|c| !by_name.contains_key(*c) && part_of(c).is_none()).collect();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for c in &t.columns {
        let word = first_word(&c.name);
        let group = if by_name.contains_key(&c.name) {
            object.name.clone()
        } else if let Some(part) = part_of(&c.name) {
            part.to_string()
        } else if left.iter().filter(|o| first_word(o) == word).count() > 1 {
            in_words(&word)
        } else {
            "Other".to_string()
        };
        match groups.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&group)) {
            Some((_, columns)) => columns.push(c.name.clone()),
            None => groups.push((group, vec![c.name.clone()])),
        }
    }
    let taken = |n: &str| project.objects().any(|o| o.id != table && matches!(o.body, Body::ParameterTable(_)) && o.name.eq_ignore_ascii_case(n));
    let mut parts: Vec<SplitPart> = Vec::new();
    for (name, columns) in groups {
        let longer = format!("{} {}", object.name, name.to_lowercase());
        let free = std::iter::once(name.clone()).chain(std::iter::once(longer.clone())).chain((2..).map(|k| format!("{longer} {k}"))).find(|n| !taken(n)).expect("a free name");
        parts.push(SplitPart { name: free, columns });
    }
    Ok(SplitSuggestion { parts, by_name })
}

/// A part of the table: its columns, the rows that hold a value in any of them, in order, and the filters those use. The
/// part that stays the table itself keeps the rows that hold nothing too, as a person may be filling them in.
fn part_table(t: &ParameterTable, columns: &[String], keeps: bool) -> ParameterTable {
    let has = |name: &str| columns.iter().any(|c| c.eq_ignore_ascii_case(name));
    let rows: Vec<zd_core::ParameterRow> = t
        .rows
        .iter()
        .filter_map(|r| {
            let values: BTreeMap<String, zd_core::ParamValue> = r.values.iter().filter(|(k, _)| has(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
            (!values.is_empty() || keeps && r.values.is_empty()).then(|| zd_core::ParameterRow { when: r.when.clone(), values })
        })
        .collect();
    let used = |f: &str| rows.iter().any(|r| r.when.iter().any(|(k, w)| k.eq_ignore_ascii_case(f) && !w.trim().is_empty()));
    ParameterTable {
        filters: t.filters.iter().filter(|f| used(f)).cloned().collect(),
        columns: columns.iter().filter_map(|c| t.column(c)).cloned().collect(),
        rows,
    }
}

/// The parts as asked for, or a refusal: each named, no two alike, every column of the table in one of them.
fn check_parts(project: &Project, object: &Object, t: &ParameterTable, parts: &[SplitPart]) -> Result<(), String> {
    if parts.len() < 2 {
        return Err(format!("{} would stay one table: give two parts or more", object.name));
    }
    let mut named: Vec<String> = Vec::new();
    let mut placed: BTreeMap<String, &str> = BTreeMap::new();
    for p in parts {
        let name = p.name.trim();
        if name.is_empty() {
            return Err("each part needs a name".into());
        }
        if named.contains(&name.to_lowercase()) {
            return Err(format!("two parts are named {name}: a parameter is found by its name"));
        }
        if project.objects().any(|o| o.id != object.id && matches!(o.body, Body::ParameterTable(_)) && o.name.eq_ignore_ascii_case(name)) {
            return Err(format!("there's a parameter named {name} already: give this part another name"));
        }
        named.push(name.to_lowercase());
        if p.columns.is_empty() {
            return Err(format!("{name} has no columns"));
        }
        for c in &p.columns {
            let column = t.column(c).ok_or_else(|| format!("{} has no column {c}", object.name))?;
            if let Some(other) = placed.insert(column.name.clone(), name) {
                return Err(format!("{} is in {other} and {name}: a column goes in one part", column.name));
            }
        }
    }
    let missed: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).filter(|c| !placed.contains_key(*c)).collect();
    if !missed.is_empty() {
        return Err(format!("{} {} in no part", missed.join(", "), if missed.len() == 1 { "is" } else { "are" }));
    }
    Ok(())
}

impl Command for SplitParameters {
    type Params = SplitParametersParams;
    const NAME: &'static str = "parameters.split";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Split a parameter table into several, each with its own columns: every value read from them stays as it was, checked before anything is written",
            inputs: vec![Field::object("table", ObjectKind::ParameterTable, "The parameter table")],
            params: vec![Field::new("parts", FieldType::Text, "Each part's name and its columns; left out, the parts suggested")],
            outputs: vec![Field::object("tables", ObjectKind::ParameterTable, "The parts, the table itself one of them")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let project = inputs.project();
        let object = inputs.object(p.table)?;
        let Body::ParameterTable(t) = &object.body else {
            return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::ParameterTable, found: object.kind() });
        };
        let suggested = split_suggestion(project, p.table)?;
        let parts: &[SplitPart] = if p.parts.is_empty() { &suggested.parts } else { &p.parts };
        check_parts(project, object, t, parts).map_err(CommandError::Invalid)?;

        // What's read by the table's name stays with the name; else the first part is the table itself, under its new name.
        let keeps = parts.iter().position(|s| s.name.trim() == object.name);
        for (column, readers) in &suggested.by_name {
            let stays = keeps.is_some_and(|k| parts[k].columns.iter().any(|c| c.eq_ignore_ascii_case(column)));
            if !stays {
                return Err(CommandError::Invalid(format!("{column} is read by the name {} in {}: keep it in a part named {}", object.name, readers.join(", "), object.name)));
            }
        }
        let keeps = keeps.unwrap_or(0);
        let made: Vec<(ObjectId, ParameterTable)> = parts.iter().enumerate().map(|(i, s)| (if i == keeps { object.id } else { ObjectId::new() }, part_table(t, &s.columns, i == keeps))).collect();

        // The check the split rests on: each column's rows and values, in order, the same from the parts as from the one.
        let differ = read_differently(t, &made.iter().map(|(_, b)| b).collect::<Vec<_>>());
        if !differ.is_empty() {
            return Err(CommandError::Invalid(format!("{} would read differently once split, so nothing was written", differ.join(", "))));
        }
        for (_, body) in &made {
            body.check().map_err(CommandError::Invalid)?;
        }

        let layer = project.layer(object.layer).map_or_else(|| super::PARAMETERS_LAYER.to_string(), |l| l.name.clone());
        let plain: Attributes = object.attributes.iter().filter(|(k, _)| ![LIBRARY_ITEM, LIBRARY_REVISION].contains(k)).map(|(k, v)| (k.to_string(), v.clone())).collect();
        let mut changes: Vec<Change> = Vec::new();
        let mut new_ids: Vec<ObjectId> = Vec::new();
        for (i, ((id, body), s)) in made.iter().zip(parts).enumerate() {
            let body = Body::ParameterTable(Arc::new(body.clone()));
            let name = s.name.trim().to_string();
            if i == keeps {
                changes.push(Change::Revise { id: *id, base: object.revision, name: Some(name), layer: None, attributes: Some(plain.clone()), body: Some(body) });
            } else {
                let mut attributes: Attributes = plain.iter().filter(|(k, _)| *k != COPIED_FROM).map(|(k, v)| (k.to_string(), v.clone())).collect();
                attributes.insert(SPLIT_FROM.into(), AttrValue::Text(object.id.to_string()));
                changes.push(Change::CreateAs { id: *id, name, layer: layer.clone(), attributes, body });
                new_ids.push(*id);
            }
        }

        // Every list that reads the one reads the parts in its place.
        let mut readers: Vec<String> = Vec::new();
        for o in project.objects() {
            let next = match &o.body {
                Body::Dataflow(d) if d.parameters.contains(&object.id) => {
                    let mut d = (**d).clone();
                    put_after(&mut d.parameters, object.id, &new_ids);
                    Body::Dataflow(Arc::new(d))
                }
                Body::Table(rt) => {
                    let mut next = None;
                    let listed = |l: &Option<Vec<ObjectId>>| l.as_ref().is_some_and(|l| l.contains(&object.id));
                    let in_steps = rt.steps.iter().any(|s| match s {
                        RunStep::Reserves(r) => listed(&r.tables),
                        RunStep::Rows(r) => listed(&r.tables),
                        RunStep::Script(r) => r.parameters.contains(&object.id),
                        RunStep::Interrogate(_) => false,
                    });
                    if in_steps || rt.calculated.iter().any(|c| c.parameters.contains(&object.id)) {
                        let mut rt = (**rt).clone();
                        for s in &mut rt.steps {
                            let list = match s {
                                RunStep::Reserves(r) => r.tables.as_mut(),
                                RunStep::Rows(r) => r.tables.as_mut(),
                                RunStep::Script(r) => Some(&mut r.parameters),
                                RunStep::Interrogate(_) => None,
                            };
                            if let Some(l) = list {
                                put_after(l, object.id, &new_ids);
                            }
                        }
                        for c in &mut rt.calculated {
                            put_after(&mut c.parameters, object.id, &new_ids);
                        }
                        next = Some(Body::Table(Arc::new(rt)));
                    }
                    let Some(next) = next else { continue };
                    next
                }
                Body::Workflow(w) => {
                    let mut w = (**w).clone();
                    let old = object.id.to_string();
                    let changed = w.steps.iter_mut().fold(false, |c, s| match &mut s.action {
                        StepAction::Command { settings, .. } => put_after_in_settings(settings, &old, &new_ids) | c,
                        StepAction::Pause => c,
                    });
                    if !changed {
                        continue;
                    }
                    Body::Workflow(Arc::new(w))
                }
                _ => continue,
            };
            readers.push(o.name.clone());
            changes.push(Change::revise_body(o, next));
        }
        let names: Vec<&str> = parts.iter().map(|s| s.name.trim()).collect();
        let read = if readers.is_empty() { String::new() } else { format!("; {} read{} them in its place", readers.join(", "), if readers.len() == 1 { "s" } else { "" }) };
        let from_library = if object.attributes.iter().any(|(k, _)| k == LIBRARY_ITEM) { "; no longer tied to the library's copy, which is one table" } else { "" };
        Ok(Outcome::new(changes).message(format!("split {} into {}: every value the same{read}{from_library}", object.name, names.join(", "))))
    }
}
