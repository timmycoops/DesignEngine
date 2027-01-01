//! `table.schema`: a table's whole schema changed in one go (decision 0118, decisions 6 and 7, the Build Plan's "Levels
//! and fields plan", workstream 1b). The Edit schema sheet, the Text view and Python all send this: the levels top down
//! and the fields in order, each row naming what it was where it's renamed, and the fields to take out. Everything is
//! checked before anything is written; one refusal refuses it all, naming the row. One run, one undo.
//!
//! In order: renames (everything on the table naming a field follows, `Table::rename_column`), the levels (a new one
//! made, a field made a level, a level made a field again), fields taken out, new fields added, each field's settings
//! (numbers or words, unit, what fills it, basis, rule), then the columns put in order: `input`, the levels, the fields
//! as listed, the rest as they were.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Basis, Body, Change, ColumnKind, ColumnValues, FieldRule, ObjectId, ObjectKind, RunStep, Table, TableColumn, TableLevel};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// One level of the schema, top down.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaLevel {
    pub name: String,
    /// What it was called, where renamed; a field's name where a field is made this level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// Its positions in order; as they were unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions: Option<Vec<String>>,
    /// Whether its positions are the record (decision 0119); as it was unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<bool>,
    /// Whether it's the seam level (decision 0159); as it was unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<bool>,
    /// Its default word, where a solid with no word for the level is placed (decision 0129, workstream 3); as it was
    /// unless given, and none where given blank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

/// A level's default word as a change gives it: as it was where none is given, none where given blank. Refused where
/// it would change on a level a reserves dataflow writes each run: that level's default is the dataflow's, which
/// places the blocks, and the next Run brings it to the table.
pub(crate) fn level_default(table: &Table, level: &str, given: Option<&str>) -> Result<Option<String>, String> {
    let was = table.levels.iter().find(|k| k.name == level).and_then(|k| k.default.clone());
    let Some(given) = given else { return Ok(was) };
    let wanted = Some(given.trim()).filter(|d| !d.is_empty()).map(str::to_string);
    if wanted != was && table.reserves_step().is_some() && table.column(level).is_none_or(|c| c.kind.is_plain_written()) {
        return Err(format!("{level}'s default word is its reserves dataflow's, which places the blocks: change it in the dataflow's levels, and the next Run brings it here"));
    }
    Ok(wanted)
}

/// One field of the schema; what's left out stays as it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaField {
    pub name: String,
    /// What it was called, where renamed; a level's name where a level is made a field again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// Words, not numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Source (its inputs), Entered (typed in) or Written (by a step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ColumnKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_basis: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<FieldRule>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_rule: bool,
}

/// `table.schema`'s parameters: the levels (all of them, top down, where given), the fields in order (those left out
/// keep their place after them), and the fields to take out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaParams {
    pub table: ObjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<SchemaLevel>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<SchemaField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub take_out: Vec<String>,
}

pub struct SetTableSchema;

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// What the change did, counted for its sentence.
#[derive(Default)]
struct Done {
    renamed: Vec<String>,
    made: Vec<String>,
    set: usize,
    taken_out: Vec<String>,
    followed: Vec<String>,
    notes: Vec<String>,
}

/// The values a column holds, counted for what taking it out loses.
fn held(c: &TableColumn) -> usize {
    match &c.values {
        ColumnValues::Number(v) => v.iter().flatten().count(),
        ColumnValues::Text(v) => v.iter().flatten().filter(|w| !w.trim().is_empty()).count(),
    }
}

/// The schema change on a copy of the table; the copy and what it did, or the first refusal, naming the row.
pub fn apply_schema(table: &Table, p: &SchemaParams) -> Result<(Table, Vec<String>), String> {
    let mut t = table.clone();
    let mut done = Done::default();
    let reserves = t.steps.iter().any(|s| matches!(s, RunStep::Reserves(_)));
    // Names given twice, among the levels and fields, are refused before anything.
    let mut names: Vec<&str> = Vec::new();
    for n in p.levels.iter().flatten().map(|l| l.name.trim()).chain(p.fields.iter().map(|f| f.name.trim())) {
        if n.is_empty() {
            return Err("a row has no name".into());
        }
        if names.contains(&n) {
            return Err(format!("{n} is named twice"));
        }
        names.push(n);
    }
    // 1. Renames. A reserves dataflow writes its own fields by name each run, so those are renamed there.
    let renames: Vec<(String, String)> = p
        .levels
        .iter()
        .flatten()
        .filter_map(|l| l.was.as_ref().map(|w| (w.clone(), l.name.trim().to_string())))
        .chain(p.fields.iter().filter_map(|f| f.was.as_ref().map(|w| (w.clone(), f.name.trim().to_string()))))
        .filter(|(w, n)| w != n)
        .collect();
    for (was, _) in &renames {
        if renames.iter().filter(|(w, _)| w == was).count() > 1 {
            return Err(format!("{was} is renamed twice"));
        }
    }
    for (was, name) in &renames {
        if renames.iter().any(|(w, _)| w == name) {
            return Err(format!("{was} can't be {name} while {name} is renamed too: rename them in two goes"));
        }
        if was == zd_core::INPUT_COLUMN {
            return Err("input says which input each row came from: it keeps its name".into());
        }
        if reserves && t.column(was).is_some_and(|c| c.kind.is_plain_written()) {
            return Err(format!("{was} is written by the reserves dataflow each run: rename it in the dataflow"));
        }
        if t.calculated.iter().any(|c| c.name == *was) {
            return Err(format!("{was} is a calculated field: rename it in its formula editor"));
        }
        let followed = t.rename_column(was, name)?;
        done.renamed.push(format!("{was} → {name}"));
        done.followed.extend(followed);
    }
    // 2. The levels, top down: each its column (made where new), positions kept unless given.
    if let Some(levels) = &p.levels {
        let marked = levels.iter().any(|l| l.seam == Some(true));
        let wanted: Vec<TableLevel> = levels
            .iter()
            .map(|l| {
                let name = l.name.trim().to_string();
                let was = t.levels.iter().find(|k| k.name == name);
                let positions = l.positions.clone().unwrap_or_else(|| was.map(|k| k.positions.clone()).unwrap_or_default());
                let fixed = l.fixed.unwrap_or_else(|| was.is_some_and(|k| k.fixed));
                let default = level_default(&t, &name, l.default.as_deref())?;
                if default != was.and_then(|k| k.default.clone()) {
                    done.notes.push(match &default {
                        Some(d) => format!("{name}'s default word {d}"),
                        None => format!("{name} has no default word"),
                    });
                }
                let seam = l.seam.or_else(|| was.and_then(|k| k.seam).filter(|_| !marked));
                Ok(TableLevel { name, default, positions, fixed, seam })
            })
            .collect::<Result<_, String>>()?;
        if wanted.is_empty() && !t.levels.is_empty() {
            done.notes.push(format!("{} no longer levels: their words are fields", t.levels.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join(", ")));
            t.levels.clear();
        } else if !wanted.is_empty() {
            // A numbers field moved up to be a level becomes words first (strip 3 the word 3), said.
            for l in &wanted {
                let own = t.columns.iter().find(|c| c.name == l.name).or_else(|| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&l.name)));
                if let Some(c) = own
                    && matches!(c.values, ColumnValues::Number(_))
                {
                    let column = c.name.clone();
                    if reserves && c.kind.is_plain_written() {
                        return Err(format!("{column} is written by the reserves dataflow each run as numbers: it can't be a level"));
                    }
                    t.retype_column(&column, true).map_err(|e| format!("the level {}: {e}", l.name))?;
                    done.notes.push(format!("{column} made words to be a level"));
                }
            }
            let was: Vec<String> = t.levels.iter().map(|l| l.name.clone()).collect();
            let set = t.set_levels(wanted)?;
            done.made.extend(set.made);
            let gone: Vec<String> = was.into_iter().filter(|w| !t.is_level(w)).collect();
            if !gone.is_empty() {
                done.notes.push(format!("{} no longer {}: {} words {} a field", gone.join(", "), if gone.len() == 1 { "a level" } else { "levels" }, if gone.len() == 1 { "its" } else { "their" }, if gone.len() == 1 { "are" } else { "are each" }));
            }
        }
    }
    // 3. Fields taken out, their values with them, said.
    for name in &p.take_out {
        if reserves && t.column(name).is_some_and(|c| c.kind.is_plain_written()) {
            return Err(format!("{name} is written by the reserves dataflow each run: take it out of the dataflow"));
        }
        let lost = t.column(name).map_or(0, held);
        let followed = t.take_out_column(name)?;
        done.taken_out.push(if lost > 0 { format!("{name} ({} lost)", plural(lost, "value")) } else { name.clone() });
        done.followed.extend(followed);
    }
    // 4 and 5. Each field: added where new, then its settings.
    let rows = t.rows();
    for f in &p.fields {
        let name = f.name.trim();
        if t.is_level(name) {
            return Err(format!("{name} is a level: a field row can't be a level too"));
        }
        let calculated = t.calculated.iter().any(|c| c.name == name);
        if t.column(name).is_none() && !calculated {
            if f.kind == Some(ColumnKind::Calculated) {
                return Err(format!("{name}: a calculated field is put on with its formula"));
            }
            let words = f.words.unwrap_or(false);
            let values = if words { ColumnValues::Text(vec![None; rows]) } else { ColumnValues::Number(vec![None; rows]) };
            t.columns.push(TableColumn { name: name.to_string(), unit: String::new(), rule: None, basis: None, kind: f.kind.unwrap_or_default(), values });
            done.made.push(name.to_string());
        } else {
            let mut changed = false;
            if let Some(words) = f.words {
                if t.calculated.iter().any(|c| c.name == name && c.words != words) {
                    return Err(format!("{name} is worked out by its formula: change what it gives there"));
                }
                if !calculated {
                    let was_words = matches!(t.column(name).map(|c| &c.values), Some(ColumnValues::Text(_)));
                    if was_words != words {
                        if reserves && t.column(name).is_some_and(|c| c.kind.is_plain_written()) {
                            return Err(format!("{name} is written by the reserves dataflow each run: it holds what the dataflow writes"));
                        }
                        if let Some(note) = t.retype_column(name, words)? {
                            done.notes.push(note);
                        }
                        changed = true;
                    }
                }
            }
            if let Some(kind) = f.kind
                && !calculated
            {
                if kind == ColumnKind::Calculated {
                    return Err(format!("{name}: a field is made calculated by giving it a formula"));
                }
                let c = t.columns.iter_mut().find(|c| c.name == name).expect("checked above");
                if c.kind != kind {
                    c.kind = kind;
                    changed = true;
                }
            }
            if changed {
                done.set += 1;
            }
        }
        // Unit, basis and rule, as `table.fields` sets them.
        let words = matches!(t.column(name).map(|c| &c.values), Some(ColumnValues::Text(_)));
        if words && (f.rule.is_some() || f.basis.is_some()) {
            return Err(format!("{name} is words: words have no basis and don't add up"));
        }
        if f.basis.is_some() && f.no_basis {
            return Err(format!("{name} can't take a basis and have none"));
        }
        if calculated && (f.basis.is_some() || f.no_basis) {
            return Err(format!("{name} is a calculated field: its basis is its inputs'"));
        }
        if !calculated && f.rule == Some(FieldRule::FromInputs) {
            return Err(format!("{name} has no formula to work out again: only a calculated field does"));
        }
        let before = (t.column(name).map(|c| (c.unit.clone(), c.basis, c.rule.clone())), t.calculated.iter().find(|c| c.name == name).map(|c| (c.unit.clone(), c.rule.clone())));
        if let Some(c) = t.columns.iter_mut().find(|c| c.name == name) {
            if let Some(u) = &f.unit {
                c.unit = u.trim().to_string();
            }
            if let Some(b) = f.basis {
                c.basis = Some(b);
            }
            if f.no_basis {
                c.basis = None;
            }
            if let Some(r) = &f.rule {
                c.rule = Some(r.clone());
            }
            if f.no_rule {
                c.rule = None;
            }
        } else if let Some(c) = t.calculated.iter_mut().find(|c| c.name == name) {
            if let Some(u) = &f.unit {
                c.unit = u.trim().to_string();
            }
            if let Some(r) = &f.rule {
                c.rule = r.clone();
            }
            if f.no_rule {
                return Err(format!("{name} is a calculated field: it keeps a rule"));
            }
        }
        let after = (t.column(name).map(|c| (c.unit.clone(), c.basis, c.rule.clone())), t.calculated.iter().find(|c| c.name == name).map(|c| (c.unit.clone(), c.rule.clone())));
        if before != after && !done.made.iter().any(|m| m == name) {
            done.set += 1;
        }
    }
    // 6. Order: input, the levels, the fields as listed, the rest as they were; calculated fields as listed.
    let listed: Vec<&str> = p.fields.iter().map(|f| f.name.trim()).collect();
    let rank = |c: &TableColumn| -> (usize, usize) {
        if c.name == zd_core::INPUT_COLUMN {
            (0, 0)
        } else if let Some(i) = t.levels.iter().position(|l| l.name == c.name) {
            (1, i)
        } else if let Some(i) = listed.iter().position(|n| *n == c.name) {
            (2, i)
        } else {
            (3, 0)
        }
    };
    let mut ordered: Vec<(usize, (usize, usize), TableColumn)> = t.columns.iter().enumerate().map(|(i, c)| (i, rank(c), c.clone())).collect();
    ordered.sort_by_key(|(i, r, _)| (*r, *i));
    t.columns = ordered.into_iter().map(|(_, _, c)| c).collect();
    t.calculated.sort_by_key(|c| listed.iter().position(|n| *n == c.name).unwrap_or(usize::MAX));
    t.check()?;
    t.check_rules()?;
    t.check_nodes()?;
    let mut said = Vec::new();
    if !done.renamed.is_empty() {
        said.push(format!("renamed {}", done.renamed.join(", ")));
    }
    if !done.made.is_empty() {
        said.push(format!("new {}", done.made.join(", ")));
    }
    if done.set > 0 {
        said.push(format!("{} set", plural(done.set, "field")));
    }
    if !done.taken_out.is_empty() {
        said.push(format!("taken out {}", done.taken_out.join(", ")));
    }
    if !done.followed.is_empty() {
        done.followed.dedup();
        said.push(format!("following the renames: {}", done.followed.join(", ")));
    }
    said.extend(done.notes);
    Ok((t, said))
}

impl Command for SetTableSchema {
    type Params = SchemaParams;
    const NAME: &'static str = "table.schema";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Change a table's whole schema in one go: levels and fields renamed, added, ordered, set or taken out, checked first, one undo",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("levels", FieldType::Text, "The levels top down, each {name, was, positions, fixed, default}; as they are unless given"),
                Field::new("fields", FieldType::Text, "The fields in order, each {name, was, words, unit, kind, basis, no_basis, rule, no_rule}; what's left out stays"),
                Field::new("take_out", FieldType::Text, "The fields to take out, their values with them"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its schema changed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(table) = &object.body else {
            return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::Table, found: object.kind() });
        };
        let (next, said) = apply_schema(table, p).map_err(CommandError::Invalid)?;
        let words = if said.is_empty() { "nothing changed".to_string() } else { said.join("; ") };
        let change = Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(next))) };
        Ok(Outcome::new(vec![change]).message(format!("{}'s schema: {words}", object.name)))
    }
}
