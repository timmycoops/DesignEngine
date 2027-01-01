//! A table's inputs (decision 0117, decision 6, the Build Plan's "Build a table plan", workstream 1b): solids, a CSV or
//! rows by hand added to a table already made, a CSV read again on Refresh, an input taken off, and, for a table with no
//! reserves dataflow, its rows read from its own solids, a row a solid.
//!
//! Where a table's rows come from its inputs, the `input` column says which input each row came from, so Refresh and
//! taking an input off touch only its rows. A field an input brings that the table hasn't got is added at the end and said;
//! nothing is ever dropped. Values typed into an entered field stay with their row by its name when the rows are read
//! again.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Body, Change, ColumnAs, ColumnKind, ColumnValues, CsvIn, CsvMapping, FieldRule, INPUT_COLUMN, ObjectId, ObjectKind, RunStep, Table, TableColumn, TableIn};

use super::table_take_in::{TakeHow, take_solids};
use super::template_structure::{checked_picks, filled};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The column a row's name is in, a solid's own name: what an entered value is kept by when its rows are read again.
pub const NAME_COLUMN: &str = "name";

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a zd_core::Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

fn revised(object: &zd_core::Object, table: Table, attributes: Option<zd_core::Attributes>) -> Change {
    Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes, body: Some(Body::Table(Arc::new(table))) }
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// The time now as the run log writes it.
fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A row a solid (decision 0117, decision 4): its input, its name, its volume (m³, of record) and each attribute, a
/// column of numbers where every value given is one, else words. Every column is Source.
pub fn solid_rows(solids: &[&zd_core::Object], label: &str) -> Table {
    let n = solids.len();
    let mut columns = vec![
        TableColumn::text(INPUT_COLUMN, vec![Some(label.to_string()); n]),
        TableColumn::text(NAME_COLUMN, solids.iter().map(|o| Some(o.name.clone())).collect()),
        TableColumn::adding("volume", "m3", FieldRule::AddsUp, solids.iter().map(|o| match &o.body {
            Body::Solid(s) => Some(s.volume()),
            _ => None,
        }).collect()),
    ];
    let mut names: Vec<String> = Vec::new();
    for o in solids {
        for (k, _) in o.attributes.iter() {
            if !names.iter().any(|n| n == k) && k != INPUT_COLUMN && k != NAME_COLUMN && k != "volume" {
                names.push(k.to_string());
            }
        }
    }
    for name in names {
        let values: Vec<Option<&AttrValue>> = solids.iter().map(|o| o.attributes.get(&name)).collect();
        let numbers = values.iter().flatten().all(|v| matches!(v, AttrValue::Number(_)));
        columns.push(if numbers {
            // A block's own measure says how it totals over blocks (decision 0129); any other number has no rule yet.
            TableColumn { rule: FieldRule::of_measure(&name), ..TableColumn::number(&name, "", values.iter().map(|v| match v {
                Some(AttrValue::Number(x)) => Some(*x),
                _ => None,
            }).collect()) }
        } else {
            TableColumn::text(&name, values.iter().map(|v| v.map(zd_core::attribute_word)).collect())
        });
    }
    for c in &mut columns {
        c.kind = ColumnKind::Source;
    }
    Table { columns, ..Table::default() }
}

/// A column's values as words, numbers written out.
fn as_words(values: &ColumnValues) -> Vec<Option<String>> {
    match values {
        ColumnValues::Text(v) => v.clone(),
        ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string())).collect(),
    }
}

/// The value at row `i` of a column, as a one-row column of the same kind.
fn take(values: &ColumnValues, i: usize, into: &mut ColumnValues) {
    match (values, into) {
        (ColumnValues::Number(v), ColumnValues::Number(out)) => out.push(v[i]),
        (ColumnValues::Text(v), ColumnValues::Text(out)) => out.push(v[i].clone()),
        (ColumnValues::Number(v), ColumnValues::Text(out)) => out.push(v[i].map(|x| x.to_string())),
        (ColumnValues::Text(_), ColumnValues::Number(out)) => out.push(None),
    }
}

fn empty_like(values: &ColumnValues) -> ColumnValues {
    match values {
        ColumnValues::Number(_) => ColumnValues::Number(Vec::new()),
        ColumnValues::Text(_) => ColumnValues::Text(Vec::new()),
    }
}

/// How an input fills one of the table's levels (decision 0118): the column of its that does (the level's own name, a
/// column of that name with case ignored, or the one picked), and its rows with and without a word there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LevelFill {
    pub level: String,
    pub from: Option<String>,
    pub filled: usize,
    pub without: usize,
}

/// The column of an input's rows that fills a level: the one picked for it, else the column of the level's name, else one
/// of that name with case ignored; never the `input` or `name` column.
fn filling_column<'a>(level: &str, picks: Option<&BTreeMap<String, String>>, new: &'a Table) -> Option<&'a TableColumn> {
    let usable = |c: &&TableColumn| c.name != INPUT_COLUMN && c.name != NAME_COLUMN;
    if let Some(pick) = picks.and_then(|p| p.get(level)) {
        return new.columns.iter().filter(usable).find(|c| c.name == *pick);
    }
    new.columns.iter().filter(usable).find(|c| c.name == level).or_else(|| new.columns.iter().filter(usable).find(|c| c.name.eq_ignore_ascii_case(level)))
}

/// Whether row `i` of a column has a word (or a number) in it.
fn has_word(values: &ColumnValues, i: usize) -> bool {
    match values {
        ColumnValues::Text(v) => v[i].as_deref().is_some_and(|w| !w.trim().is_empty()),
        ColumnValues::Number(v) => v[i].is_some(),
    }
}

/// An input's rows with the columns that fill the table's levels named as the levels (decision 0118): a level is filled
/// by the column picked for it, copied so that field stays filled too, else its namesake with case ignored, renamed, as
/// it's the same thing (an attribute `STRIP` fills Strip). Says how each level was filled.
pub fn fill_levels(levels: &[zd_core::TableLevel], picks: Option<&BTreeMap<String, String>>, new: &Table) -> (Table, Vec<LevelFill>) {
    let mut out = new.clone();
    let mut fills = Vec::new();
    for level in levels {
        let column = filling_column(&level.name, picks, new);
        let filled = column.map_or(0, |c| (0..new.rows()).filter(|&i| has_word(&c.values, i)).count());
        let picked = picks.is_some_and(|p| p.contains_key(&level.name));
        if let Some(c) = column
            && c.name != level.name
            && (picked || !out.columns.iter().any(|d| d.name == level.name))
        {
            if picked {
                // In place of one of the level's own name: blocks taken in with it put there have both.
                out.columns.retain(|d| d.name != level.name);
                out.columns.push(TableColumn { kind: ColumnKind::Source, ..TableColumn::text(&level.name, as_words(&c.values)) });
            } else if let Some(o) = out.columns.iter_mut().find(|d| d.name == c.name) {
                o.name = level.name.clone();
            }
        }
        fills.push(LevelFill { level: level.name.clone(), from: column.map(|c| c.name.clone()), filled, without: new.rows() - filled });
    }
    (out, fills)
}

/// How an input filled the levels, in words: "Strip ← STRIP, Block; Seam isn't in it (622 rows without one)".
fn fills_words(fills: &[LevelFill]) -> String {
    let mut parts = Vec::new();
    for f in fills {
        parts.push(match &f.from {
            Some(from) if *from == f.level && f.without == 0 => f.level.clone(),
            Some(from) if *from == f.level => format!("{} ({} without one)", f.level, plural(f.without, "row")),
            Some(from) if f.without == 0 => format!("{} ← {from}", f.level),
            Some(from) => format!("{} ← {from} ({} without one)", f.level, plural(f.without, "row")),
            None => format!("{} isn't in it ({} without one)", f.level, plural(f.without, "row")),
        });
    }
    format!("levels {}", parts.join(", "))
}

/// What reading an input's rows into a table did: the fields it added, in order.
pub struct Merged {
    pub table: Table,
    pub added: Vec<String>,
    /// How it filled each of the table's levels (decision 0118).
    pub levels: Vec<LevelFill>,
    /// The input's rows before, and given now.
    pub before: usize,
    pub given: usize,
}

/// `new`'s rows put into `old` as the rows of the input `label` (decision 0117, decision 6): that input's rows before are
/// replaced, or with `append` kept and `new`'s added after them; every other input's rows are kept. A field `new` brings
/// that `old` hasn't got is added at the end; a field of numbers given words is refused, one of words given numbers takes
/// them as words. Where `old`'s rows have no `input` column yet they're `unlabelled`'s. An entered value is kept by the
/// row's name.
pub fn merge_input_rows(old: &Table, label: &str, unlabelled: &str, new: &Table, append: bool) -> Result<Merged, String> {
    let picks = old.inputs.iter().find(|i| i.label() == label).and_then(TableIn::level_picks);
    let (filled, levels) = fill_levels(&old.levels, picks, new);
    let new = &filled;
    let rows = old.rows();
    let labels: Vec<Option<String>> = match old.column(INPUT_COLUMN) {
        Some(c) => as_words(&c.values),
        None => vec![Some(unlabelled.to_string()); rows],
    };
    let label_values = ColumnValues::Text(labels.clone());
    let this = ColumnValues::Text(vec![Some(label.to_string())]);
    let none = ColumnValues::Text(vec![None]);
    let mine: Vec<bool> = labels.iter().map(|l| l.as_deref() == Some(label)).collect();
    let before = mine.iter().filter(|m| **m).count();
    // Each kept old row, then each new row; the new go where this input's rows were, else at the end.
    let at = if append { rows } else { mine.iter().position(|m| *m).unwrap_or(rows) };
    let kept: Vec<usize> = (0..rows).filter(|&i| append || !mine[i]).collect();
    let (head, tail): (Vec<usize>, Vec<usize>) = kept.iter().partition(|&&i| i < at);
    // Entered values by the row's name, from this input's rows before.
    let names_old = old.column(NAME_COLUMN).map(|c| as_words(&c.values));
    let names_new = new.column(NAME_COLUMN).map(|c| as_words(&c.values));
    let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
    if let Some(names) = &names_old {
        for i in (0..rows).filter(|&i| mine[i] && !append) {
            if let Some(n) = &names[i] {
                by_name.insert(n.clone(), i);
            }
        }
    }
    let mut order: Vec<&str> = old.columns.iter().map(|c| c.name.as_str()).collect();
    if old.column(INPUT_COLUMN).is_none() {
        order.insert(0, INPUT_COLUMN);
    }
    let mut added = Vec::new();
    for c in &new.columns {
        if !order.contains(&c.name.as_str()) {
            if old.calculated.iter().any(|k| k.name == c.name) {
                return Err(format!("{} is a calculated field of the table: rename the input's {}", c.name, c.name));
            }
            order.push(&c.name);
            added.push(c.name.clone());
        }
    }
    let mut columns = Vec::with_capacity(order.len());
    for name in order {
        let was = old.column(name);
        let given = new.column(name);
        let mut column = match (was, given) {
            (Some(w), Some(g)) => {
                let words = matches!(&g.values, ColumnValues::Text(v) if v.iter().any(Option::is_some));
                if matches!(w.values, ColumnValues::Number(_)) && words && name != INPUT_COLUMN {
                    return Err(format!("the field {name} holds numbers, and the input's {name} is words"));
                }
                TableColumn { values: empty_like(&w.values), ..w.clone() }
            }
            (Some(w), None) => TableColumn { values: empty_like(&w.values), ..w.clone() },
            (None, Some(g)) => TableColumn { values: empty_like(&g.values), ..g.clone() },
            (None, None) => TableColumn { kind: ColumnKind::Source, ..TableColumn::text(INPUT_COLUMN, Vec::new()) },
        };
        let entered = column.kind == ColumnKind::Entered;
        for &i in &head {
            match was {
                Some(w) => take(&w.values, i, &mut column.values),
                None => take(&label_values, i, &mut column.values),
            }
        }
        for j in 0..new.rows() {
            match given {
                Some(g) if name != INPUT_COLUMN => take(&g.values, j, &mut column.values),
                _ if name == INPUT_COLUMN => take(&this, 0, &mut column.values),
                _ => match (entered, was, names_new.as_ref().and_then(|n| n[j].as_ref()).and_then(|n| by_name.get(n))) {
                    (true, Some(w), Some(&i)) => take(&w.values, i, &mut column.values),
                    _ => take(&none, 0, &mut column.values),
                },
            }
        }
        for &i in &tail {
            match was {
                Some(w) => take(&w.values, i, &mut column.values),
                None => take(&label_values, i, &mut column.values),
            }
        }
        columns.push(column);
    }
    let table = Table { columns, ..old.clone() };
    table.check()?;
    Ok(Merged { table, added, levels, before, given: new.rows() })
}

/// What a table's rows were labelled before any said their input: its first input's.
fn first_label(table: &Table) -> String {
    table.inputs.first().map_or_else(|| "by hand".to_string(), TableIn::label)
}

/// The sentence of what reading the rows did.
fn merged_words(name: &str, label: &str, m: &Merged) -> String {
    let mut said = format!("{name}: {} from {label}, {} in all", plural(m.given, "row"), plural(m.table.rows(), "row"));
    if m.before > 0 {
        said.push_str(&format!(" ({} from it before)", m.before));
    }
    if !m.added.is_empty() {
        said.push_str(&format!("; {} it brought added at the end: {}", if m.added.len() == 1 { "a field" } else { "fields" }, m.added.join(", ")));
    }
    if !m.levels.is_empty() {
        said.push_str(&format!("; {}", fills_words(&m.levels)));
    }
    if let Some(off) = m.table.off_lists_said() {
        said.push_str(&format!("; off a fixed level's list (0119), kept as they are: {off}"));
    }
    said
}

/// What a new input is.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NewInput {
    /// Solids taken onto the table's own layer, as Take in does: exactly `solids`, or every solid on `layers` that fits
    /// `filter`.
    Solids {
        #[serde(default)]
        solids: Vec<ObjectId>,
        #[serde(default)]
        layers: Vec<String>,
        #[serde(default)]
        filter: BTreeMap<String, String>,
        #[serde(default)]
        how: TakeHow,
        /// The table's own layer; `{table} solids` unless given. It mustn't exist yet.
        #[serde(default)]
        solids_layer: Option<String>,
        /// Which of their attributes fills each level whose name they don't share: put on the table's own solids under the
        /// level's name, so its dataflow reads it (decision 0160). `material` and `horizon`, which a run reads, go so too.
        #[serde(default)]
        levels: BTreeMap<String, String>,
    },
    /// A CSV: the file at `path`, or its text in `csv`, named `name` in the `input` column (the file's name unless given),
    /// read through `mapping`, else through the guess (decision 0124), which is kept with it either way.
    Csv {
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        csv: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        mapping: Option<CsvMapping>,
    },
}

/// A CSV's rows read into a table through a mapping (decision 0124): what stops it refused in one message, the levels set
/// as the mapping makes them (new ones added), the rows merged as the input `label`'s, the levels' positions brought up
/// to date. With `refresh`, columns gone from the file are said rather than refused. The table and the words said.
fn read_mapped(table_name: &str, table: &Table, label: &str, unlabelled: &str, file: &super::update_records::File, mapping: &CsvMapping, refresh: bool) -> Result<(Table, String), CommandError> {
    let mapped = super::table_csv_mapping::map_csv(file, mapping, table);
    let mut stops = mapped.problems.clone();
    if !refresh {
        stops.extend(mapped.gone.iter().map(|g| format!("the mapping reads {g}, which the file hasn't got")));
    }
    if !stops.is_empty() {
        return Err(CommandError::Invalid(format!("{label} isn't read: {}", stops.join("; "))));
    }
    let mut next = table.clone();
    next.levels = mapped.levels.clone();
    let merged = merge_input_rows(&next, label, unlabelled, &mapped.rows, false).map_err(CommandError::Invalid)?;
    let mut said = merged_words(table_name, label, &merged);
    let extra = super::table_csv_mapping::mapped_words(&mapped);
    if !extra.is_empty() {
        said.push_str(&format!("; {extra}"));
    }
    next = merged.table;
    next.sync_levels();
    Ok((next, said))
}

/// A CSV read through `mapping` into a new, empty table named `table_name` (decision 0124, ws3: `table.import` with a
/// mapping): the table with its levels, fields and the CSV kept as its one input, and what reading it did.
pub(crate) fn new_table_of_csv(table_name: &str, file: &str, text: &str, mapping: &CsvMapping) -> Result<(Table, String), CommandError> {
    let read = super::update_records::read_file(text).map_err(CommandError::Invalid)?;
    if read.rows.is_empty() {
        return Err(CommandError::Invalid("the file has a header and no rows".into()));
    }
    let label = stem(file);
    let mut with = Table::default();
    with.inputs.push(TableIn::Csv(CsvIn { file: file.to_string(), name: label.clone(), read_unix_ms: now_ms(), columns: read.names.clone(), levels: Default::default(), mapping: Some(mapping.clone()) }));
    read_mapped(table_name, &with, &label, "by hand", &read, mapping, false)
}

/// `table.add_input`: solids or a CSV added to a table already made (decision 0117, decision 6).
pub struct AddInput;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddInputParams {
    pub table: ObjectId,
    pub input: NewInput,
}

impl Command for AddInput {
    type Params = AddInputParams;
    const NAME: &'static str = "table.add_input";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Add solids or a CSV to a table already made: solids copied or moved onto its own layer, a CSV's rows read in, each row saying which input it came from",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("input", FieldType::Text, "{kind: solids, solids | layers and filter, how, solids_layer, levels} or {kind: csv, path | csv, name}")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the input added"), Field::new("solids", FieldType::Objects, "Its solids, where solids were taken in")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let reserves = table.steps.iter().any(|s| matches!(s, RunStep::Reserves(_)));
        match &p.input {
            NewInput::Solids { solids, layers, filter, how, solids_layer, levels } => {
                if table.inputs.iter().any(|i| matches!(i, TableIn::Solids(_) | TableIn::Table(_))) {
                    return Err(CommandError::Invalid(format!("{} has its solids already: Take in again adds to them, shows what changed first", object.name)));
                }
                let own = solids_layer.as_deref().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("{} solids", object.name), str::to_string);
                if inputs.layer(&own).is_ok() {
                    return Err(CommandError::Invalid(format!("the layer {own} is taken: a table's own layer is new, so name another")));
                }
                let taken = take_solids(inputs, solids, layers, filter, *how, &own, Some((object, table, levels)))?;
                let fills = taken.input.levels.clone();
                let mut next = table.clone();
                let mut attributes = object.attributes.clone();
                if let Some(case) = &taken.case
                    && !attributes.contains_key("case")
                {
                    attributes.insert("case".into(), AttrValue::Text(case.clone()));
                }
                if let Some(mut range) = taken.range {
                    let mut k = 1;
                    while next.ranges.iter().any(|r| r.name == range.name) {
                        k += 1;
                        range.name = format!("Taken in {k}");
                    }
                    next.ranges.push(range);
                }
                next.inputs.insert(0, TableIn::Solids(taken.input));
                let n = taken.picked.len();
                let mut said = format!("{}: {} {} onto {own}", object.name, plural(n, "solid"), if *how == TakeHow::Move { "moved" } else { "copied" });
                if !reserves {
                    let as_taken: Vec<zd_core::Object> = taken.picked.iter().map(|o| zd_core::Object { attributes: filled(&o.attributes, &fills), ..(***o).clone() }).collect();
                    let picked: Vec<&zd_core::Object> = as_taken.iter().collect();
                    let merged = merge_input_rows(&next, "solids", &first_label(table), &solid_rows(&picked, "solids"), false).map_err(CommandError::Invalid)?;
                    said = format!("{said}; {}", merged_words(&object.name, "solids", &merged).trim_start_matches(&format!("{}: ", object.name)));
                    next = merged.table;
                } else {
                    said.push_str(", read by its reserves dataflow when it runs");
                    if !fills.is_empty() {
                        said.push_str(&format!("; {}", fills.iter().map(|(level, from)| format!("{level} ← {from}")).collect::<Vec<_>>().join(", ")));
                    }
                }
                let mut changes = taken.changes;
                changes.push(revised(object, next, Some(attributes)));
                Ok(Outcome::new(changes).message(said))
            }
            NewInput::Csv { path, csv, name, mapping } => {
                if reserves {
                    return Err(CommandError::Invalid(format!("{}'s rows are made by its reserves dataflow from its solids: read the CSV into a table of its own, and that table through a mapping", object.name)));
                }
                let (text, file) = read_csv(path.as_deref(), csv)?;
                let label = unique_label(table, name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| stem(&file)));
                let read = super::update_records::read_file(&text).map_err(CommandError::Invalid)?;
                if read.rows.is_empty() {
                    return Err(CommandError::Invalid("the file has a header and no rows".into()));
                }
                let mapping = mapping.clone().unwrap_or_else(|| super::table_csv_mapping::guess_mapping(&read, Some(table), None).0);
                let mut with = table.clone();
                with.inputs.push(TableIn::Csv(CsvIn { file, name: label.clone(), read_unix_ms: now_ms(), columns: read.names.clone(), levels: Default::default(), mapping: Some(mapping.clone()) }));
                let (next, said) = read_mapped(&object.name, &with, &label, &first_label(table), &read, &mapping, false)?;
                Ok(Outcome::new(vec![revised(object, next, None)]).message(said))
            }
        }
    }
}

/// The CSV's text and file: read from `path`, or the text given.
fn read_csv(path: Option<&str>, csv: &str) -> Result<(String, String), CommandError> {
    match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => Ok((std::fs::read_to_string(path).map_err(|e| CommandError::Invalid(format!("{path} can't be read: {e}")))?, path.to_string())),
        None if csv.trim().is_empty() => Err(CommandError::Invalid("give the CSV's file, or its text".into())),
        None => Ok((csv.to_string(), String::new())),
    }
}

fn stem(file: &str) -> String {
    std::path::Path::new(file).file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "pasted".into())
}

/// `want`, or `want 2`, `want 3`… where another input of the table says it already.
fn unique_label(table: &Table, want: String) -> String {
    let taken: Vec<String> = table.inputs.iter().map(TableIn::label).collect();
    let mut label = want.clone();
    let mut k = 1;
    while taken.contains(&label) {
        k += 1;
        label = format!("{want} {k}");
    }
    label
}

/// `table.add_rows`: rows typed in (decision 0117, decision 6), added after the table's rows, each field by name. A field
/// the table hasn't got is added at the end, entered.
pub struct AddRows;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddRowsParams {
    pub table: ObjectId,
    /// A row each: field name to a number or words.
    pub rows: Vec<BTreeMap<String, serde_json::Value>>,
}

impl Command for AddRows {
    type Params = AddRowsParams;
    const NAME: &'static str = "table.add_rows";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Type rows into a table: each a value by field name, added after its rows and said to be by hand",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("rows", FieldType::Text, "A row each: {field: number or words}")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the rows added")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if table.steps.iter().any(|s| matches!(s, RunStep::Reserves(_))) {
            return Err(CommandError::Invalid(format!("{}'s rows are made by its reserves dataflow: type values into its fields instead", object.name)));
        }
        if p.rows.is_empty() {
            return Err(CommandError::Invalid("give a row at least".into()));
        }
        let mut names: Vec<String> = Vec::new();
        for row in &p.rows {
            for k in row.keys() {
                if k.trim().is_empty() || k == INPUT_COLUMN {
                    return Err(CommandError::Invalid(format!("a row's field can't be named '{k}'")));
                }
                if !names.contains(k) {
                    names.push(k.clone());
                }
            }
        }
        let mut columns = Vec::new();
        for name in &names {
            let words_field = table.column(name).is_some_and(|c| matches!(c.values, ColumnValues::Text(_)));
            let given: Vec<Option<&serde_json::Value>> = p.rows.iter().map(|r| r.get(name).filter(|v| !v.is_null())).collect();
            let numbers = !words_field && given.iter().flatten().all(|v| v.is_number());
            let column = if numbers {
                TableColumn { rule: FieldRule::of_measure(name), ..TableColumn::number(name, "", given.iter().map(|v| v.and_then(serde_json::Value::as_f64)).collect()) }
            } else {
                if table.column(name).is_some_and(|c| matches!(c.values, ColumnValues::Number(_))) {
                    return Err(CommandError::Invalid(format!("the field {name} holds numbers: type a number")));
                }
                TableColumn::text(name, given.iter().map(|v| v.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect())
            };
            columns.push(column.entered());
        }
        let new = Table { columns, ..Table::default() };
        let mut next = table.clone();
        if !next.inputs.iter().any(|i| matches!(i, TableIn::ByHand)) {
            next.inputs.push(TableIn::ByHand);
        }
        let merged = merge_input_rows(&next, "by hand", &first_label(table), &new, true).map_err(CommandError::Invalid)?;
        let mut said = format!("{}: {} typed in, {} in all", object.name, plural(p.rows.len(), "row"), plural(merged.table.rows(), "row"));
        if !merged.added.is_empty() {
            said.push_str(&format!("; added at the end: {}", merged.added.join(", ")));
        }
        if !merged.levels.is_empty() {
            said.push_str(&format!("; {}", fills_words(&merged.levels)));
        }
        if let Some(off) = merged.table.off_lists_said() {
            said.push_str(&format!("; off a fixed level's list (0119), kept as they are: {off}"));
        }
        Ok(Outcome::new(vec![revised(object, merged.table, None)]).message(said))
    }
}

/// `table.refresh_input`: a CSV input read again from its file (decision 0117, question 1: only on Refresh, never on
/// Run). Its rows are replaced; every other input's are kept.
pub struct RefreshInput;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputAtParams {
    pub table: ObjectId,
    /// Which input, counting from 0.
    pub at: usize,
}

impl Command for RefreshInput {
    type Params = InputAtParams;
    const NAME: &'static str = "table.refresh_input";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Read a table's CSV input again from its file: its rows replaced, the other inputs' kept",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "Which input, from 0")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the input read again")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let input = table.inputs.get(p.at).ok_or_else(|| CommandError::Invalid(format!("{} has no input {}", object.name, p.at + 1)))?;
        let csv = match input {
            TableIn::Csv(c) => c,
            TableIn::Solids(_) => return Err(CommandError::Invalid("solids are read again by Take in again, which shows what was added, gone or changed before taking it".into())),
            TableIn::Table(_) => return Err(CommandError::Invalid("another table is read each time the table runs: there's nothing to read again".into())),
            TableIn::ByHand => return Err(CommandError::Invalid("rows typed in have no file to read again".into())),
        };
        if csv.file.is_empty() {
            return Err(CommandError::Invalid(format!("{} was given as text, not a file: add it again to change it", csv.name)));
        }
        let (text, _) = read_csv(Some(&csv.file), "")?;
        let label = input.label();
        if let Some(mapping) = &csv.mapping {
            let read = super::update_records::read_file(&text).map_err(CommandError::Invalid)?;
            let (mut next, said) = read_mapped(&object.name, table, &label, &first_label(table), &read, mapping, true)?;
            if let Some(TableIn::Csv(c)) = next.inputs.get_mut(p.at) {
                c.read_unix_ms = now_ms();
                c.columns = read.names.clone();
            }
            next.check().map_err(CommandError::Invalid)?;
            return Ok(Outcome::new(vec![revised(object, next, None)]).message(format!("{} read again: {said}", csv.file)));
        }
        let rows = super::table_of_csv(&text).map_err(CommandError::Invalid)?;
        let merged = merge_input_rows(table, &label, &first_label(table), &rows, false).map_err(CommandError::Invalid)?;
        let mut next = merged.table.clone();
        // A table that is the CSV alone, as `table.import` makes it, needs no column saying so.
        if table.column(INPUT_COLUMN).is_none() && table.inputs.len() == 1 {
            next.columns.retain(|c| c.name != INPUT_COLUMN);
        }
        if let Some(TableIn::Csv(c)) = next.inputs.get_mut(p.at) {
            c.read_unix_ms = now_ms();
            c.columns = rows.columns.iter().map(|c| c.name.clone()).collect();
        }
        next.check().map_err(CommandError::Invalid)?;
        let said = format!("{} read again: {}", csv.file, merged_words(&object.name, &label, &merged));
        Ok(Outcome::new(vec![revised(object, next, None)]).message(said))
    }
}

/// `table.remove_input`: an input taken off a table, and its rows with it. Solids taken in stay on the table's layer.
pub struct RemoveInput;

impl Command for RemoveInput {
    type Params = InputAtParams;
    const NAME: &'static str = "table.remove_input";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take an input off a table, and its rows with it; solids taken in stay on the table's own layer",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "Which input, from 0")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the input taken off")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let input = table.inputs.get(p.at).ok_or_else(|| CommandError::Invalid(format!("{} has no input {}", object.name, p.at + 1)))?;
        let reserves = table.steps.iter().any(|s| matches!(s, RunStep::Reserves(_)));
        if reserves && matches!(input, TableIn::Solids(_) | TableIn::Table(_)) {
            return Err(CommandError::Invalid(format!("{}'s reserves dataflow reads {}: take the reserves dataflow out first", object.name, input.kind_words())));
        }
        let label = input.label();
        let mut next = table.clone();
        next.inputs.remove(p.at);
        let gone;
        if reserves {
            gone = 0;
        } else {
            let labels: Vec<Option<String>> = match table.column(INPUT_COLUMN) {
                Some(c) => as_words(&c.values),
                None => vec![Some(first_label(table)); table.rows()],
            };
            let keep: Vec<usize> = (0..table.rows()).filter(|&i| labels[i].as_deref() != Some(label.as_str())).collect();
            gone = table.rows() - keep.len();
            for c in &mut next.columns {
                let mut values = empty_like(&c.values);
                for &i in &keep {
                    take(&c.values, i, &mut values);
                }
                c.values = values;
            }
        }
        let mut said = format!("{}: {} taken off", object.name, input.kind_words());
        if gone > 0 {
            said.push_str(&format!(", and its {}", plural(gone, "row")));
        }
        if let TableIn::Solids(s) = input
            && let Some(layer) = s.own_layer.and_then(|l| inputs.project().layer(l))
        {
            said.push_str(&format!("; its solids stay on {}", layer.name));
        }
        Ok(Outcome::new(vec![revised(object, next, None)]).message(said))
    }
}

/// `table.input_levels`: which of an input's columns fills each level whose name it doesn't share (decision 0118): the
/// pick kept with the input, so a Refresh or Take in again fills it the same way, and the level's words on the input's
/// rows copied from that column now. A pick taken off (an empty column) leaves the words as they are.
pub struct InputLevels;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputLevelsParams {
    pub table: ObjectId,
    /// Which input, counting from 0.
    pub at: usize,
    /// Level, the input's column that fills it; an empty column takes the pick off.
    pub levels: BTreeMap<String, String>,
}

impl Command for InputLevels {
    type Params = InputLevelsParams;
    const NAME: &'static str = "table.input_levels";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Pick which of an input's columns fills each level whose name it doesn't share; the level's words on its rows copied from it now and on every Refresh",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "Which input, from 0"), Field::new("levels", FieldType::Text, "{level: column}; an empty column takes the pick off")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its levels filled")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if table.reserves_step().is_some() {
            return fill_own_solids(inputs, object, table, p);
        }
        let input = table.inputs.get(p.at).ok_or_else(|| CommandError::Invalid(format!("{} has no input {}", object.name, p.at + 1)))?;
        if input.level_picks().is_none() {
            return Err(CommandError::Invalid(format!("{} fills levels by the names typed: there's no column to pick", input.kind_words())));
        }
        if matches!(input, TableIn::Csv(c) if c.mapping.is_some()) {
            return Err(CommandError::Invalid(format!("{}'s mapping says which column fills each level: change it in Its mapping… (table.csv_mapping)", input.label())));
        }
        if p.levels.is_empty() {
            return Err(CommandError::Invalid("pick a column for a level at least".into()));
        }
        let label = input.label();
        let labels: Vec<Option<String>> = match table.column(INPUT_COLUMN) {
            Some(c) => as_words(&c.values),
            None => vec![Some(first_label(table)); table.rows()],
        };
        let mine: Vec<usize> = (0..table.rows()).filter(|&i| labels[i].as_deref() == Some(label.as_str())).collect();
        let mut next = table.clone();
        let mut said = Vec::new();
        for (level, column) in &p.levels {
            if !table.is_level(level) {
                return Err(CommandError::Invalid(format!("{} has no level {level}: set it in Levels first", object.name)));
            }
            let column = column.trim();
            let picks = next.inputs[p.at].level_picks_mut().expect("checked above");
            if column.is_empty() {
                picks.remove(level);
                said.push(format!("{level} filled by its own name again"));
                continue;
            }
            if column == level {
                return Err(CommandError::Invalid(format!("{level} is the level itself: pick the column that fills it")));
            }
            if table.is_level(column) {
                return Err(CommandError::Invalid(format!("{column} is a level too: a level is filled from a field")));
            }
            let from = table.column(column).ok_or_else(|| CommandError::Invalid(format!("{} has no field {column}", object.name)))?;
            picks.insert(level.clone(), column.to_string());
            let words = as_words(&from.values);
            let filled = mine.iter().filter(|&&i| words[i].as_deref().is_some_and(|w| !w.trim().is_empty())).count();
            if let Some(ColumnValues::Text(v)) = next.columns.iter_mut().find(|c| c.name == *level).map(|c| &mut c.values) {
                for &i in &mine {
                    v[i] = words[i].clone();
                }
            }
            let mut words = format!("{level} ← {column}: {} of {} filled", filled, plural(mine.len(), "row"));
            if filled < mine.len() {
                words.push_str(&format!(", {} without one", plural(mine.len() - filled, "row")));
            }
            said.push(words);
        }
        next.check().map_err(CommandError::Invalid)?;
        next.check_nodes().map_err(CommandError::Invalid)?;
        Ok(Outcome::new(vec![revised(object, next, None)]).message(format!("{}, {}: {}", object.name, input.kind_words(), said.join("; "))))
    }
}

/// What fills each level of a table whose reserves dataflow reads its own solids (decision 0160): put on those solids under the
/// level's name, for its next run.
fn fill_own_solids(inputs: &Inputs<'_>, object: &zd_core::Object, table: &Table, p: &InputLevelsParams) -> Result<Outcome, CommandError> {
    let Some(TableIn::Solids(s)) = table.inputs.get(p.at) else {
        return Err(CommandError::Invalid(format!("{}'s input {} isn't solids: a table read in place of blocks is matched by its mapping", object.name, p.at + 1)));
    };
    let own = s.own_layer.ok_or_else(|| CommandError::Invalid(format!("{} follows a design layer: take its blocks in first", object.name)))?;
    let solids: Vec<&zd_core::Object> = inputs.objects().filter(|o| o.layer == own && matches!(o.body, Body::Solid(_))).map(|o| o.as_ref()).collect();
    let picks = checked_picks(&object.name, table, solids.iter().copied(), &p.levels).map_err(CommandError::Invalid)?;
    let mut next = table.clone();
    let held = &mut next.solids_in_mut().expect("its solids").levels;
    let mut said = Vec::new();
    for level in p.levels.iter().filter(|(_, from)| from.trim().is_empty()).map(|(l, _)| l) {
        held.retain(|k, _| !k.eq_ignore_ascii_case(level));
        said.push(format!("{level} filled by its own name again when its solids are next taken in"));
    }
    let mut changes = Vec::new();
    for o in &solids {
        let attributes = filled(&o.attributes, &picks);
        if attributes != o.attributes {
            changes.push(Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(attributes), body: None });
        }
    }
    for (level, from) in &picks {
        let has = solids.iter().filter(|o| zd_core::attribute_ci(&o.attributes, from).is_some()).count();
        said.push(format!("{level} ← {from}: on {has} of {}", plural(solids.len(), "solid")));
    }
    held.extend(picks);
    changes.push(revised(object, next, None));
    Ok(Outcome::new(changes).message(format!("{}: {}; out of date until it runs", object.name, said.join("; "))))
}

/// `table.read_solids`: a table with no reserves dataflow reads its rows again from its own solids, as they are now (after
/// Interrogate, say): a row a solid, entered values kept by the solid's name, every other input's rows kept. Run does
/// this after its Interrogate steps; it never reads the design.
pub struct ReadSolids;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadSolidsParams {
    pub table: ObjectId,
}

impl Command for ReadSolids {
    type Params = ReadSolidsParams;
    const NAME: &'static str = "table.read_solids";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Read a table's rows again from its own solids as they are now: a row a solid, values typed in kept",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: Vec::new(),
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its solids' rows read again")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if table.steps.iter().any(|s| matches!(s, RunStep::Reserves(_))) {
            return Err(CommandError::Invalid(format!("{}'s rows are made by its reserves dataflow", object.name)));
        }
        let input = table.solids_in().ok_or_else(|| CommandError::Invalid(format!("{} has no solids", object.name)))?;
        let ranges = zd_core::Ranges::of(table);
        let ids = input.blocks.resolve_in(inputs.objects(), &ranges);
        let solids = ids.iter().map(|id| inputs.object(*id).map(|o| o.as_ref())).collect::<Result<Vec<_>, _>>()?;
        let merged = merge_input_rows(table, "solids", &first_label(table), &solid_rows(&solids, "solids"), false).map_err(CommandError::Invalid)?;
        let said = merged_words(&object.name, "solids", &merged);
        Ok(Outcome::new(vec![revised(object, merged.table, None)]).message(said))
    }
}

/// `table.csv_mapping`: a CSV input's mapping changed, and its file read again through it (decision 0124, decision 8).
/// A field only the old mapping brought, now empty in every row, is taken off and said; the levels stay as they are.
pub struct SetCsvMapping;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetCsvMappingParams {
    pub table: ObjectId,
    /// Which input, counting from 0.
    pub at: usize,
    pub mapping: CsvMapping,
}

/// The fields (and `name`) a mapping reads into.
fn mapped_fields(mapping: &CsvMapping) -> Vec<String> {
    mapping
        .columns
        .iter()
        .filter_map(|c| match &c.becomes {
            ColumnAs::Field { name, .. } => Some(name.trim().to_string()),
            ColumnAs::RowName => Some(NAME_COLUMN.to_string()),
            _ => None,
        })
        .collect()
}

impl Command for SetCsvMapping {
    type Params = SetCsvMappingParams;
    const NAME: &'static str = "table.csv_mapping";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Change how a table's CSV input is read (each column a level, a field, the row's name or left out) and read its file again through it",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("at", FieldType::Integer, "Which input, from 0"), Field::new("mapping", FieldType::Text, "{columns: [{column, as: level | field | row_name | leave_out, …}], levels, words}")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the input read again through its new mapping")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if table.steps.iter().any(|s| matches!(s, RunStep::Reserves(_))) {
            return Err(CommandError::Invalid(format!("{}'s rows are made by its reserves dataflow", object.name)));
        }
        let input = table.inputs.get(p.at).ok_or_else(|| CommandError::Invalid(format!("{} has no input {}", object.name, p.at + 1)))?;
        let TableIn::Csv(csv) = input else {
            return Err(CommandError::Invalid(format!("{} has no mapping: only a CSV is read through one", input.kind_words())));
        };
        if csv.file.is_empty() {
            return Err(CommandError::Invalid(format!("{} was given as text, not a file: add it again with its mapping", csv.name)));
        }
        let (text, _) = read_csv(Some(&csv.file), "")?;
        let read = super::update_records::read_file(&text).map_err(CommandError::Invalid)?;
        let label = input.label();
        let before: Vec<String> = match &csv.mapping {
            Some(m) => mapped_fields(m),
            None => csv.columns.clone(),
        };
        let now = mapped_fields(&p.mapping);
        let mut with = table.clone();
        if let Some(TableIn::Csv(c)) = with.inputs.get_mut(p.at) {
            c.mapping = Some(p.mapping.clone());
            c.levels.clear();
        }
        let (mut next, said) = read_mapped(&object.name, &with, &label, &first_label(table), &read, &p.mapping, false)?;
        let empty = |c: &TableColumn| match &c.values {
            ColumnValues::Text(v) => v.iter().all(Option::is_none),
            ColumnValues::Number(v) => v.iter().all(Option::is_none),
        };
        let off: Vec<String> = before
            .iter()
            .filter(|n| !now.contains(n) && !next.is_level(n) && next.column(n).is_some_and(|c| c.kind == ColumnKind::Source && empty(c)))
            .cloned()
            .collect();
        next.columns.retain(|c| !off.contains(&c.name));
        if let Some(TableIn::Csv(c)) = next.inputs.get_mut(p.at) {
            c.read_unix_ms = now_ms();
            c.columns = read.names.clone();
        }
        next.check().map_err(CommandError::Invalid)?;
        let mut said = format!("{label}'s mapping changed and read again: {said}");
        if !off.is_empty() {
            said.push_str(&format!("; taken off, as no input fills {} now: {}", if off.len() == 1 { "it" } else { "them" }, off.join(", ")));
        }
        Ok(Outcome::new(vec![revised(object, next, None)]).message(said))
    }
}
