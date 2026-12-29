//! The equipment window's edits to a path (decision 0131, S6a), each a revision of the schedule's Paths table, one undo:
//! `schedule.path_line_blocks` puts blocks on a line and takes them off it by hand (a click or a stroke on the pit),
//! `schedule.split_path_line` makes a line a line a strip, `schedule.copy_path` copies a unit's path to another, and
//! `schedule.save_path_range` saves a line's place as a range of the scheduled table (0113), the line naming it.
//! `schedule.set_path` writes a unit's whole path at once, as the path pad does (decision 0133).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::ranges::{self, Range};
use zd_core::{Body, Change, Object, ObjectId, ObjectKind, Schedule, Table};
use zd_sched::PathRow;

use super::schedule::SCHEDULES_LAYER;
use super::schedule_setup::{SETUP_PARTS, owned_by, part_rows_written, setup_table, table_object, words_of};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// A schedule's paths as words to edit: its Paths table's columns and rows (an empty one with every column where it has
/// none yet), and the table it schedules. A column a Paths table made before the equipment window (0130 S5) lacks
/// (`order`, `add`, `leave out`) is put in before `advance` as it's first written; read, it's empty.
pub(crate) struct PathLines<'a> {
    pub schedule: &'a Object,
    pub s: &'a Schedule,
    pub table_o: &'a Object,
    pub table: &'a Table,
    paths_o: Option<&'a Arc<Object>>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl<'a> PathLines<'a> {
    pub fn read(inputs: &'a Inputs<'_>, schedule: ObjectId) -> Result<PathLines<'a>, CommandError> {
        let o = inputs.object(schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let table_id = s.table.ok_or_else(|| CommandError::Invalid(format!("{} has no table picked", o.name)))?;
        let table_o = table_object(inputs, table_id)?;
        let Body::Table(table) = &table_o.body else { unreachable!("a table") };
        let paths_o = s.paths.and_then(|id| inputs.object(id).ok());
        let (columns, rows) = match paths_o.map(|x| &x.body) {
            Some(Body::Table(t)) => words_table(t),
            Some(_) => return Err(CommandError::Invalid(format!("{}'s paths {} isn't a table", o.name, paths_o.map(|x| x.name.as_str()).unwrap_or_default()))),
            None => (path_columns(), Vec::new()),
        };
        Ok(PathLines { schedule: o, s, table_o, table, paths_o, columns, rows })
    }

    fn at(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.eq_ignore_ascii_case(name) || (name == "leave out" && c.eq_ignore_ascii_case("leave_out")))
    }

    /// A row's cell, trimmed; empty where the table has no such column.
    pub fn cell(&self, r: usize, name: &str) -> &str {
        self.at(name).map(|k| self.rows[r][k].trim()).unwrap_or("")
    }

    /// Sets a row's cell, the column put in (before `advance`) where the table hasn't it yet.
    pub fn set(&mut self, r: usize, name: &str, value: String) {
        let k = match self.at(name) {
            Some(k) => k,
            None => {
                let k = self.at("advance").unwrap_or(self.columns.len());
                self.columns.insert(k, name.to_string());
                for row in &mut self.rows {
                    row.insert(k, String::new());
                }
                k
            }
        };
        self.rows[r][k] = value;
    }

    /// A new row, its cells by column name, every column the equipment window writes given.
    pub fn row_of(&mut self, cells: &[(&str, String)]) -> Vec<String> {
        for (name, value) in cells {
            if !value.is_empty() && self.at(name).is_none() {
                let k = self.at("advance").unwrap_or(self.columns.len());
                self.columns.insert(k, name.to_string());
                for row in &mut self.rows {
                    row.insert(k, String::new());
                }
            }
        }
        self.columns.iter().map(|c| cells.iter().find(|(k, _)| c.eq_ignore_ascii_case(k) || (*k == "leave out" && c.eq_ignore_ascii_case("leave_out"))).map(|(_, v)| v.clone()).unwrap_or_default()).collect()
    }

    /// The row of the Paths table numbered `n` (from 1), refused where there's none or it's blank.
    pub fn row_numbered(&self, n: usize) -> Result<usize, CommandError> {
        let r = n.checked_sub(1).filter(|&r| r < self.rows.len() && self.rows[r].iter().any(|c| !c.trim().is_empty()));
        r.ok_or_else(|| CommandError::Invalid(format!("{}'s paths have no row {n}", self.schedule.name)))
    }

    /// A row read as a path line, for what it keeps: its place, order and changes by hand.
    pub fn path_row(&self, r: usize) -> Result<PathRow, CommandError> {
        let place = self.cell(r, "place").to_string();
        let when = zd_core::filter_from_words(&place).map_err(|e| CommandError::Invalid(format!("paths row {}: place {e}", r + 1)))?;
        let list = |w: &str| w.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
        Ok(PathRow {
            row: r + 1,
            who: self.cell(r, "unit").to_string(),
            line: self.cell(r, "line").parse().unwrap_or(1.0),
            place,
            when,
            order: list(self.cell(r, "order")),
            add: list(self.cell(r, "add")),
            leave_out: list(self.cell(r, "leave out")),
            ..PathRow::default()
        })
    }

    /// A line in a planner's words: `EX2's line 3`.
    pub fn said(&self, r: usize) -> String {
        format!("{}'s line {}", self.cell(r, "unit"), self.cell(r, "line"))
    }

    /// The rows written back: the Paths table revised, or made and given to the schedule where it has none. One undo.
    pub fn written(self, inputs: &Inputs<'_>, said: String, more: Vec<Change>) -> Result<Outcome, CommandError> {
        let mut changes = more;
        match self.paths_o {
            Some(x) => {
                let Body::Table(t) = &x.body else { unreachable!("read as a table") };
                let mut next = part_rows_written("paths", t, &self.columns, &self.rows).map_err(|e| CommandError::Invalid(format!("{}: {e}", x.name)))?;
                // Columns in the order written, a column put in before `advance` where it was put.
                let place = |name: &str| self.columns.iter().position(|c| c.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX);
                next.columns.sort_by_key(|c| place(&c.name));
                changes.push(Change::revise_body(x, Body::Table(Arc::new(next))));
                Ok(Outcome::new(changes).message(format!("{}: {said}", x.name)))
            }
            None => {
                let base = format!("{} paths", self.schedule.name);
                let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
                let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name");
                let id = ObjectId::new();
                let layer = if self.s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { self.s.layer.clone() };
                let mut next = (*self.s).clone();
                next.paths = Some(id);
                let spec: Vec<String> = self.columns.iter().map(|c| if c == "line" { "line#".to_string() } else { c.clone() }).collect();
                let table = setup_table(&spec.iter().map(String::as_str).collect::<Vec<_>>(), &self.rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect::<Vec<_>>());
                changes.push(Change::CreateAs { id, name: name.clone(), layer, attributes: owned_by(self.schedule.id, Default::default()), body: Body::Table(Arc::new(table)) });
                changes.push(Change::revise_body(self.schedule, Body::Schedule(Arc::new(next))));
                Ok(Outcome::new(changes).message(format!("{}: made {name}; {said}", self.schedule.name)))
            }
        }
    }
}

/// The columns a Paths table is written with, as words.
pub(crate) fn path_columns() -> Vec<String> {
    SETUP_PARTS.iter().find(|(k, _)| *k == "paths").expect("a paths part").1.iter().map(|c| c.trim_end_matches('#').to_string()).collect()
}

/// A table's written columns and its rows as words, calculated columns and the input column left out.
pub(crate) fn words_table(t: &Table) -> (Vec<String>, Vec<Vec<String>>) {
    let columns: Vec<String> = t.columns.iter().filter(|c| c.name != zd_core::INPUT_COLUMN && !t.calculated.iter().any(|k| k.name == c.name)).map(|c| c.name.clone()).collect();
    let rows = (0..t.rows()).map(|r| columns.iter().map(|c| t.column(c).map(|k| words_of(&k.values, r)).unwrap_or_default()).collect()).collect();
    (columns, rows)
}

/// `schedule.path_line_blocks` (0131, decisions 5 and 6): blocks put on a line and taken off it by hand, a click or a
/// stroke on the pit. A block put on that the line's place doesn't keep goes in its `add`, and comes out of its `leave
/// out`; a block taken off that its place keeps goes in its `leave out`, and comes out of its `add`. The place stays as
/// typed. A block is any node, by its words top down. One undo.
pub struct PathLineBlocks;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathLineBlocksParams {
    pub schedule: ObjectId,
    /// The line's row in the Paths table, from 1.
    pub row: usize,
    /// The blocks put on, each its words from the table's top level down.
    #[serde(default)]
    pub put_on: Vec<Vec<String>>,
    /// The blocks taken off.
    #[serde(default)]
    pub take_off: Vec<Vec<String>>,
}

impl Command for PathLineBlocks {
    type Params = PathLineBlocksParams;
    const NAME: &'static str = "schedule.path_line_blocks";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Put blocks on a path line and take them off it by hand: the place stays as typed, the changes kept on the line",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("row", FieldType::Integer, "The line's row in the Paths table, from 1"),
                Field::new("put_on", FieldType::Text, "The blocks put on, each its words top down"),
                Field::new("take_off", FieldType::Text, "The blocks taken off, each its words top down"),
            ],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, the line changed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        if p.put_on.is_empty() && p.take_off.is_empty() {
            return Err(CommandError::Invalid("pick the blocks to put on the line or take off it".into()));
        }
        let mut lines = PathLines::read(inputs, p.schedule)?;
        let r = lines.row_numbered(p.row)?;
        let table = lines.table;
        let row = lines.path_row(r)?;
        let by_place: BTreeSet<usize> = zd_core::leaves::rows_fitting(table, &row.when).into_iter().collect();
        let (mut add, mut leave) = (row.add.clone(), row.leave_out.clone());
        let nodes = zd_sched::paths::Nodes::of(table);
        let key_of = |words: &Vec<String>| -> Result<String, CommandError> {
            let words: Vec<String> = words.iter().map(|w| w.trim().to_string()).collect();
            let key = nodes.key(&words);
            if nodes.under(&key).is_empty() {
                return Err(CommandError::Invalid(format!("{} has no block {}", lines.table_o.name, words.join(" › "))));
            }
            Ok(key)
        };
        let (mut on, mut off) = (0usize, 0usize);
        for words in &p.put_on {
            let key = key_of(words)?;
            leave.retain(|k| !nodes.within(k, &key));
            let rows = nodes.under(&key);
            let held = rows.iter().all(|i| by_place.contains(i)) || add.iter().any(|k| nodes.within(&key, k));
            if !held {
                add.retain(|k| !nodes.within(k, &key));
                add.push(key);
            }
            on += 1;
        }
        for words in &p.take_off {
            let key = key_of(words)?;
            add.retain(|k| !nodes.within(k, &key));
            let rows = nodes.under(&key);
            let held = rows.iter().any(|i| by_place.contains(i)) || add.iter().any(|k| nodes.within(&key, k));
            if held && !leave.iter().any(|k| nodes.within(&key, k)) {
                leave.retain(|k| !nodes.within(k, &key));
                leave.push(key);
            }
            off += 1;
        }
        let said = format!(
            "{}: {} put on, {} taken off; by hand now +{} −{}",
            lines.said(r),
            so_many(on, "block"),
            so_many(off, "block"),
            add.len(),
            leave.len()
        );
        lines.set(r, "add", add.join(", "));
        lines.set(r, "leave out", leave.join(", "));
        lines.written(inputs, said, Vec::new())
    }
}

/// `n block` or `n blocks`.
fn so_many(n: usize, what: &str) -> String {
    format!("{} {what}{}", zd_sched::amount(n as f64), if n == 1 { "" } else { "s" })
}

/// `schedule.split_path_line` (0131, decision 14): a line made a line a strip, in the order it walks the strips, each
/// the next line of its unit's path (the lines after it moved down). A strip its place keeps keeps the place's words, the
/// strip named; a strip only blocks added by hand put on it is written as those blocks. Changes by hand go with their
/// strip. One undo.
pub struct SplitPathLine;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitPathLineParams {
    pub schedule: ObjectId,
    /// The line's row in the Paths table, from 1.
    pub row: usize,
}

impl Command for SplitPathLine {
    type Params = SplitPathLineParams;
    const NAME: &'static str = "schedule.split_path_line";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Split a path line into a line a strip, in the order it walks them, the lines after it moved down",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("row", FieldType::Integer, "The line's row in the Paths table, from 1")],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, the line split")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut lines = PathLines::read(inputs, p.schedule)?;
        let r = lines.row_numbered(p.row)?;
        let table = lines.table;
        let row = lines.path_row(r)?;
        let levels = table.level_names();
        let (strip, block) = zd_sched::tasks::strip_and_block(&levels).map_err(CommandError::Invalid)?;
        let words = table.level_words();
        let keep = zd_sched::paths::row_keeps(table, &row);
        let by_place: BTreeSet<usize> = zd_core::leaves::rows_fitting(table, &row.when).into_iter().collect();
        let mut strips: Vec<String> = Vec::new();
        for i in (0..table.rows()).filter(|&i| keep[i]) {
            if !strips.iter().any(|w| w.eq_ignore_ascii_case(&words[strip][i])) {
                strips.push(words[strip][i].clone());
            }
        }
        if strips.len() < 2 {
            let said = if strips.is_empty() { "keeps no strip".to_string() } else { format!("keeps one strip already, {}", strips[0]) };
            return Err(CommandError::Invalid(format!("{} {said}", lines.said(r))));
        }
        let mut strips = zd_sched::paths::in_line_order(table, &row, &levels[strip], &strips);
        // A line ordered by values walks its strips in the order its tasks come (0133), read from the setup as it stands.
        let by_values = !lines.cell(r, "groups by").is_empty() || row.order.iter().any(|o| !levels.iter().any(|l| l.eq_ignore_ascii_case(&zd_sched::paths::directed(o).0)));
        if by_values {
            let (_, _, _, ready) = super::schedule_setup::checked_setup(inputs.setups(), inputs.project(), p.schedule).map_err(CommandError::Invalid)?;
            let mut walked: Vec<String> = Vec::new();
            for step in ready.reach.steps.iter().flatten().filter(|s| s.rows.contains(&p.row)) {
                for (&t, _) in step.tasks.iter().zip(&step.from).filter(|(_, from)| **from == Some(p.row)) {
                    let w = &words[strip][ready.plan.tasks[t].row];
                    if !walked.contains(w) {
                        walked.push(w.clone());
                    }
                }
            }
            strips.sort_by_key(|w| walked.iter().position(|x| x == w).unwrap_or(usize::MAX));
        }
        let nodes = zd_sched::paths::Nodes::of(table);
        let in_strip = |key: &str, w: &str| nodes.under(key).iter().all(|&i| words[strip][i].eq_ignore_ascii_case(w));
        let strip_key = row.when.keys().find(|k| k.eq_ignore_ascii_case(&levels[strip])).cloned().unwrap_or_else(|| levels[strip].to_lowercase());
        let mut pieces: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
        for w in &strips {
            let adds: Vec<String> = row.add.iter().filter(|k| in_strip(k, w)).cloned().collect();
            let leaves: Vec<String> = row.leave_out.iter().filter(|k| in_strip(k, w)).cloned().collect();
            let placed = (0..table.rows()).any(|i| by_place.contains(&i) && words[strip][i].eq_ignore_ascii_case(w));
            if placed {
                pieces.push((zd_sched::paths::place_with(&row.place, &strip_key, w), adds, leaves));
            } else {
                // Only blocks added by hand: those blocks, as words that keep exactly them, its finer leave-outs kept.
                if let Some(fine) = adds.iter().find(|k| zd_core::ranges::path_of(k).len() > block + 1) {
                    return Err(CommandError::Invalid(format!("strip {w} is on {} only by {fine}, finer than a block: it can't stand as a line of its own", lines.said(r))));
                }
                let mut blocks: Vec<Vec<String>> = Vec::new();
                for i in (0..table.rows()).filter(|&i| keep[i] && words[strip][i].eq_ignore_ascii_case(w)) {
                    let b: Vec<String> = (0..=block).map(|lv| words[lv][i].clone()).collect();
                    if !blocks.contains(&b) {
                        blocks.push(b);
                    }
                }
                let said = zd_sched::paths::blocks_in_words(table, &levels, strip, block, &blocks).map_err(|e| CommandError::Invalid(format!("{}: strip {w}: {e}", lines.table_o.name)))?;
                let finer: Vec<String> = leaves.into_iter().filter(|k| zd_core::ranges::path_of(k).len() > block + 1).collect();
                pieces.push((said.join("; "), Vec::new(), finer));
            }
        }
        let line: f64 = lines.cell(r, "line").parse().map_err(|_| CommandError::Invalid(format!("paths row {}'s line isn't a number", r + 1)))?;
        let who = lines.cell(r, "unit").to_string();
        let more = (pieces.len() - 1) as f64;
        for k in 0..lines.rows.len() {
            if k != r && lines.cell(k, "unit").eq_ignore_ascii_case(&who) && lines.cell(k, "line").parse::<f64>().is_ok_and(|l| l > line) {
                let next = lines.cell(k, "line").parse::<f64>().expect("read") + more;
                lines.set(k, "line", zd_sched::paths::words_of(next));
            }
        }
        let (process, order, advance) = (lines.cell(r, "process").to_string(), lines.cell(r, "order").to_string(), lines.cell(r, "advance").to_string());
        // What else the line says of itself (its group, stay, pick, label) each of them says too; its note stays with the first.
        let rest: Vec<(&str, String)> = zd_sched::paths::LINE_COLUMNS.iter().map(|&c| (c, lines.cell(r, c).to_string())).collect();
        let n = pieces.len();
        let new_rows: Vec<Vec<String>> = pieces
            .into_iter()
            .enumerate()
            .map(|(k, (place, adds, leaves))| {
                let own = [
                    ("unit", who.clone()),
                    ("line", zd_sched::paths::words_of(line + k as f64)),
                    ("process", process.clone()),
                    ("place", place),
                    ("order", order.clone()),
                    ("add", adds.join(", ")),
                    ("leave out", leaves.join(", ")),
                    ("advance", advance.clone()),
                ];
                let kept = rest.iter().filter(|(c, _)| k == 0 || *c != "note").cloned();
                lines.row_of(&own.into_iter().chain(kept).collect::<Vec<_>>())
            })
            .collect();
        let said = format!("{} split into {} lines, a strip each ({}), lines {} to {}", lines.said(r), n, strips.join(", "), zd_sched::paths::words_of(line), zd_sched::paths::words_of(line + more));
        lines.rows.splice(r..=r, new_rows);
        lines.written(inputs, said, Vec::new())
    }
}

/// `schedule.set_path` (0133, decision 11): a unit's (or a class's) whole path written at once, in place of the lines it
/// had, the other units' as they were: how the path pad saves its text, and how a script writes a path. A line is its
/// cells by the Paths table's column names; one with no `line` is the next after the one before it. One undo.
pub struct SetPath;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPathParams {
    pub schedule: ObjectId,
    /// The unit or class, as its rows name it.
    pub unit: String,
    /// Its lines top to bottom; none leaves it with no path.
    #[serde(deserialize_with = "cells_as_words")]
    pub lines: Vec<BTreeMap<String, String>>,
}

/// Rows given as cells by name, each a word, a number, a yes or no, or nothing, as a script writes them (`stay=True`,
/// `line=2`); kept as the words a setup table holds.
pub(crate) fn cells_as_words<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<BTreeMap<String, String>>, D::Error> {
    use serde_json::Value;
    let word = |(k, v): (String, Value)| {
        let w = match v {
            Value::Null => String::new(),
            Value::String(w) => w,
            Value::Bool(on) => if on { "yes" } else { "no" }.to_string(),
            Value::Number(x) => x.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 1e15).map_or_else(|| x.to_string(), |x| format!("{x:.0}")),
            other => return Err(serde::de::Error::custom(format!("{k} is {other}: a word, a number, or yes or no"))),
        };
        Ok((k, w))
    };
    Vec::<BTreeMap<String, Value>>::deserialize(d)?.into_iter().map(|row| row.into_iter().map(word).collect()).collect()
}

impl Command for SetPath {
    type Params = SetPathParams;
    const NAME: &'static str = "schedule.set_path";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Write a unit's whole path at once, in place of the lines it had; the other units' paths stay as they are",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("unit", FieldType::Text, "The unit or class"),
                Field::new("lines", FieldType::Text, "Its lines top to bottom, each its cells by name: process, place, order, add, leave out, advance, group, groups by, stay, claim, pick, label, note, and line where two share one; or only deadhead, a walk from the lines above to those below and how long it takes, like 36 h"),
            ],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, the unit's lines written")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let unit = p.unit.trim();
        if unit.is_empty() {
            return Err(CommandError::Invalid("name the unit or class the path is for".into()));
        }
        let mut lines = PathLines::read(inputs, p.schedule)?;
        let own: Vec<usize> = (0..lines.rows.len()).filter(|&r| lines.cell(r, "unit").eq_ignore_ascii_case(unit)).collect();
        let known: Vec<String> = path_columns().into_iter().chain(zd_sched::paths::LINE_COLUMNS.map(str::to_string)).chain(lines.columns.iter().cloned()).collect();
        let mut last = 0.0;
        let mut new_rows = Vec::with_capacity(p.lines.len());
        for (i, given) in p.lines.iter().enumerate() {
            let bad = |e: String| CommandError::Invalid(format!("{unit}'s line {}: {e}", i + 1));
            let mut cells: Vec<(&str, String)> = Vec::with_capacity(given.len() + 2);
            for (name, value) in given {
                let column = known.iter().find(|c| c.eq_ignore_ascii_case(name) || (name == "leave_out" && *c == "leave out")).ok_or_else(|| bad(format!("{name} isn't a column of the paths")))?;
                match column.as_str() {
                    "unit" if !value.trim().eq_ignore_ascii_case(unit) => return Err(bad(format!("it's {}'s", value.trim()))),
                    "unit" | "line" => {}
                    c => cells.push((c, value.trim().to_string())),
                }
            }
            last = match given.iter().find(|(k, v)| k.eq_ignore_ascii_case("line") && !v.trim().is_empty()) {
                Some((_, l)) => l.trim().parse::<f64>().ok().filter(|l| l.is_finite()).ok_or_else(|| bad(format!("its number is {l:?}")))?,
                None => f64::floor(last) + 1.0,
            };
            cells.push(("unit", unit.to_string()));
            cells.push(("line", zd_sched::paths::words_of(last)));
            new_rows.push(cells);
        }
        // Every column a line uses is in the table before any row is made, so each row is as wide as the last.
        for cells in &new_rows {
            lines.row_of(cells);
        }
        let made: Vec<Vec<String>> = new_rows.iter().map(|cells| lines.row_of(cells)).collect();
        let first = own.first().copied().unwrap_or(lines.rows.len());
        let said = match (made.len(), own.len()) {
            (0, 0) => return Err(CommandError::Invalid(format!("{unit} has no path to take away"))),
            (0, n) => format!("{unit} has no path now: its {} taken away", so_many(n, "line")),
            (n, 0) => format!("{unit}'s path written, {}", so_many(n, "line")),
            (n, m) => format!("{unit}'s path written, {} in place of {m}", so_many(n, "line")),
        };
        let mut row = 0;
        lines.rows.retain(|_| (!own.contains(&row), row += 1).0);
        lines.rows.splice(first..first, made);
        lines.written(inputs, said, Vec::new())
    }
}

/// `schedule.copy_path` (0131, decision 14): a unit's path copied to another unit or class, after its last line (in
/// place of its own lines with `replace`), the lines keeping their order and their gaps. One undo.
pub struct CopyPath;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyPathParams {
    pub schedule: ObjectId,
    /// The unit or class copied from, as its rows name it.
    pub from: String,
    /// The unit or class copied to.
    pub to: String,
    /// Whether its own lines go first.
    #[serde(default)]
    pub replace: bool,
}

impl Command for CopyPath {
    type Params = CopyPathParams;
    const NAME: &'static str = "schedule.copy_path";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Copy a unit's path to another unit or class, after its last line or in place of its lines",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("from", FieldType::Text, "The unit or class copied from"),
                Field::new("to", FieldType::Text, "The unit or class copied to"),
                Field::new("replace", FieldType::Bool, "Whether its own lines go first"),
            ],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, the path copied")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (from, to) = (p.from.trim(), p.to.trim());
        if to.is_empty() || from.eq_ignore_ascii_case(to) {
            return Err(CommandError::Invalid("name another unit or class to copy the path to".into()));
        }
        let mut lines = PathLines::read(inputs, p.schedule)?;
        let theirs: Vec<usize> = (0..lines.rows.len()).filter(|&r| lines.cell(r, "unit").eq_ignore_ascii_case(from)).collect();
        if theirs.is_empty() {
            return Err(CommandError::Invalid(format!("{} has no path for {from}", lines.schedule.name)));
        }
        let line_of = |lines: &PathLines, r: usize| lines.cell(r, "line").parse::<f64>().unwrap_or(1.0);
        let mut gone = 0;
        if p.replace {
            let before = lines.rows.len();
            let keep: Vec<Vec<String>> = (0..before).filter(|&r| !lines.cell(r, "unit").eq_ignore_ascii_case(to)).map(|r| lines.rows[r].clone()).collect();
            gone = before - keep.len();
            lines.rows = keep;
        }
        let theirs: Vec<usize> = (0..lines.rows.len()).filter(|&r| lines.cell(r, "unit").eq_ignore_ascii_case(from)).collect();
        let first = theirs.iter().map(|&r| line_of(&lines, r)).fold(f64::INFINITY, f64::min);
        let last = (0..lines.rows.len()).filter(|&r| lines.cell(r, "unit").eq_ignore_ascii_case(to)).map(|r| line_of(&lines, r)).fold(0.0f64, f64::max);
        let shift = last.floor() + 1.0 - first;
        let unit_at = lines.at("unit").expect("a unit column");
        let line_at = lines.at("line").expect("a line column");
        for &r in &theirs {
            let mut copy = lines.rows[r].clone();
            copy[unit_at] = to.to_string();
            copy[line_at] = zd_sched::paths::words_of(line_of(&lines, r) + shift);
            lines.rows.push(copy);
        }
        let said = format!(
            "{from}'s path copied to {to}: {} from line {}{}",
            so_many(theirs.len(), "row"),
            zd_sched::paths::words_of(first + shift),
            if p.replace { format!(", in place of its {}", so_many(gone, "row")) } else { String::new() }
        );
        lines.written(inputs, said, Vec::new())
    }
}

/// `schedule.save_path_range` (0131, decision 8): a line's place saved as a range of the scheduled table (0113), and
/// the line naming it, so a change to the range reaches every line that names it. Its changes by hand stay on the line.
/// One undo.
pub struct SavePathRange;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePathRangeParams {
    pub schedule: ObjectId,
    /// The line's row in the Paths table, from 1.
    pub row: usize,
    /// The range's name.
    pub name: String,
}

impl Command for SavePathRange {
    type Params = SavePathRangeParams;
    const NAME: &'static str = "schedule.save_path_range";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Save a path line's place as a named range of the scheduled table, the line naming it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("row", FieldType::Integer, "The line's row in the Paths table, from 1"), Field::new("name", FieldType::Text, "The range's name")],
            outputs: vec![Field::object("paths", ObjectKind::Table, "The Paths table, the line naming the range"), Field::object("table", ObjectKind::Table, "The scheduled table, the range on it")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut lines = PathLines::read(inputs, p.schedule)?;
        let r = lines.row_numbered(p.row)?;
        let row = lines.path_row(r)?;
        if row.when.is_empty() {
            return Err(CommandError::Invalid(format!("{} is everywhere: a range needs words", lines.said(r))));
        }
        let (table_o, table) = (lines.table_o, lines.table);
        let id = ObjectId::new();
        let name = super::ranges::free_name(table_o, table, &p.name, None)?;
        ranges::check(&table.ranges, &row.when, Some((&id, &name))).map_err(CommandError::Invalid)?;
        let words = ranges::to_ids(&table.ranges, &row.when).map_err(CommandError::Invalid)?;
        let range = Range { id, name: name.clone(), words, nodes: Vec::new() };
        let said_words = range.words_said(&table.ranges);
        let mut next = table.clone();
        next.ranges.push(range);
        let held = ranges::range_rows(&next, next.ranges.last().expect("pushed")).len();
        lines.set(r, "place", format!("{}: {id}", ranges::RANGE_KEY));
        let said = format!("{} names {name} now, saved on {}: {said_words}, {held} lea{}", lines.said(r), table_o.name, if held == 1 { "f" } else { "ves" });
        let table_change = Change::revise_body(table_o, Body::Table(Arc::new(next)));
        lines.written(inputs, said, vec![table_change])
    }
}
