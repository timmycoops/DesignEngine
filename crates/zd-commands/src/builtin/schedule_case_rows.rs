//! A scenario's levers and cases as their tables hold them, and the changes a row makes (decision 0137).
//!
//! A case is only its changes, a row each: a part of the setup, the rows of it (`where`), the column, and how: `to` a value,
//! `by` an amount, `by %`, or `add like`, another unit like one there is. A lever is a number worth trying low and high, a
//! row a column it moves. A row changes the setup's own table just as typing it in would, and what comes out is checked and
//! run as any setup is, so a case digs what the full scenario with its changes typed in would.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Body, ColumnValues, Object, ObjectId, ParamValue, ParameterTable, Project, Schedule, Table, TableColumn, filter_from_words, leaves::rows_fitting, list_fits};
use zd_sched::moved::settled;
use zd_sched::{ParamRef, Params};

use super::schedule::share_from;
use super::schedule_case_picks::cannot_be;
use super::schedule_case_ramps::{moved_ramp, ramps_said};
use super::schedule_held::{SetupCache, SetupParts};
use super::schedule_named::{part_key, part_words};
use super::schedule_setup::{SETUP_PARTS, part_of, words_of};
use super::schedule_tree::names_parameter_table;
use crate::table_calc::ReadById;

/// The columns of a scenario's levers and of its cases.
pub(crate) const LEVER_COLUMNS: [&str; 7] = ["lever", "part", "where", "column", "how", "low", "high"];
pub(crate) const CASE_COLUMNS: [&str; 7] = ["case", "change", "part", "where", "column", "how", "to"];

/// The setup tables a change may be made to; the last six are what it costs and the blender's, which no change to makes a schedule run again.
pub(crate) const CHANGED_PARTS: [&str; 23] = ["processes", "rates", "paths", "sorts", "equipment", "calendars", "downtime", "dependencies", "sets", "names", "groups", "trucks", "cycles", "tips", "releases", "roads", "speeds", "costs", "products", "prices", "feed", "plant", "stockpiles"];
/// The part named for what's the scenario's own and in no table: whether its trucks limit it and how they're shared.
pub(crate) const SETTINGS: &str = "settings";

/// One change to a scenario's setup.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseChange {
    /// What it's called; rows of one name are one change.
    #[serde(default)]
    pub change: String,
    /// The setup's part (`rates`, `Cycle times`), a parameter table's name, or `settings`.
    pub part: String,
    /// The rows of it, by its own columns and by number: `unit: EX1, EX2; process: Prestrip`, `row: 3`. Empty is every row.
    #[serde(default, rename = "where")]
    pub place: String,
    #[serde(default)]
    pub column: String,
    /// `to` (or empty), `by`, `by %`, `add like`, or `use`: another table, or another scenario's path ([`super::schedule_case_swaps`]).
    #[serde(default)]
    pub how: String,
    #[serde(default)]
    pub to: String,
    /// Its row in the Cases or Levers table, from 1.
    #[serde(default)]
    pub row: Option<usize>,
}

impl CaseChange {
    /// All it says but its name and row, to know the same change by.
    pub(crate) fn mark(&self) -> String {
        [&self.part, &self.place, &self.column, &self.how, &self.to].map(|w| w.trim()).join("\t")
    }
}

/// A case: its name and its changes, in the order they're made.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseRows {
    pub name: String,
    pub changes: Vec<CaseChange>,
}

/// A lever: its name and what it moves, each with its low and high as `to`; none where that end has nothing to try.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeverRows {
    pub name: String,
    pub low: Vec<CaseChange>,
    pub high: Vec<CaseChange>,
}

/// A table's rows by its column names, trimmed: empty where it hasn't the column.
pub(crate) fn cells(t: &Table, columns: &[&str]) -> Vec<Vec<String>> {
    let at: Vec<Option<&TableColumn>> = columns.iter().map(|c| t.columns.iter().find(|x| x.name.eq_ignore_ascii_case(c))).collect();
    (0..t.rows()).map(|r| at.iter().map(|c| c.map(|c| words_of(&c.values, r).trim().to_string()).unwrap_or_default()).collect()).collect()
}

/// The cases of a Cases table, in the order they first come. A row with only its case's name is a case with no changes yet.
pub(crate) fn cases_from_table(t: &Table) -> Result<Vec<CaseRows>, String> {
    let mut out: Vec<CaseRows> = Vec::new();
    for (r, row) in cells(t, &CASE_COLUMNS).into_iter().enumerate().filter(|(_, row)| row.iter().any(|w| !w.is_empty())) {
        let [case, change, part, place, column, how, to] = row.try_into().expect("a cell a column");
        if case.is_empty() {
            return Err(format!("cases row {} doesn't say its case", r + 1));
        }
        let at = out.iter().position(|c| c.name.eq_ignore_ascii_case(&case)).unwrap_or_else(|| {
            out.push(CaseRows { name: case, changes: Vec::new() });
            out.len() - 1
        });
        if [&change, &part, &place, &column, &how, &to].iter().any(|w| !w.is_empty()) {
            out[at].changes.push(CaseChange { change, part, place, column, how, to, row: Some(r + 1) });
        }
    }
    Ok(out)
}

/// The levers of a Levers table, in the order they first come.
pub(crate) fn levers_from_table(t: &Table) -> Result<Vec<LeverRows>, String> {
    let mut out: Vec<LeverRows> = Vec::new();
    for (r, row) in cells(t, &LEVER_COLUMNS).into_iter().enumerate().filter(|(_, row)| row.iter().any(|w| !w.is_empty())) {
        let [lever, part, place, column, how, low, high] = row.try_into().expect("a cell a column");
        if lever.is_empty() {
            return Err(format!("levers row {} doesn't say its lever", r + 1));
        }
        let at = out.iter().position(|c| c.name.eq_ignore_ascii_case(&lever)).unwrap_or_else(|| {
            out.push(LeverRows { name: lever.clone(), low: Vec::new(), high: Vec::new() });
            out.len() - 1
        });
        let to = |to: String| CaseChange { change: lever.clone(), part: part.clone(), place: place.clone(), column: column.clone(), how: how.clone(), to, row: Some(r + 1) };
        if !low.is_empty() {
            out[at].low.push(to(low));
        }
        if !high.is_empty() {
            out[at].high.push(to(high));
        }
    }
    Ok(out)
}

/// A setup being changed: its tables, the project's parameter tables with any changed in place, and those as objects for
/// the formulas that read them by id.
#[derive(Clone)]
pub(crate) struct Trial {
    pub parts: SetupParts,
    pub params: Params,
    pub swapped: HashMap<ObjectId, Arc<Object>>,
    /// The tables used in place of the scenario's own, by part (CL5), as the project has them.
    pub used: HashMap<&'static str, Arc<Object>>,
    /// The scenario's paths before any change.
    pub first_paths: Option<Arc<Table>>,
}

impl Trial {
    /// A setup with nothing changed yet.
    pub(crate) fn new(parts: SetupParts, params: Params) -> Trial {
        Trial { first_paths: parts.paths.clone(), parts, params, swapped: HashMap::new(), used: HashMap::new() }
    }
}

/// The project as a trial's formulas read it.
pub(crate) struct TrialLookup<'a> {
    pub project: &'a Project,
    pub swapped: &'a HashMap<ObjectId, Arc<Object>>,
}

impl ReadById for TrialLookup<'_> {
    fn held(&self, id: ObjectId) -> Option<Arc<Object>> {
        self.swapped.get(&id).cloned().or_else(|| self.project.object(id).cloned())
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        ReadById::last_name(self.project, id)
    }

    fn run_of(&self, scenario: ObjectId) -> Option<Arc<Object>> {
        ReadById::run_of(self.project, scenario)
    }

    fn project(&self) -> Option<&Project> {
        Some(self.project)
    }
}

/// How a change moves a cell.
pub(super) enum How {
    To,
    By(f64),
    Percent(f64),
    AddLike,
}

fn how_of(c: &CaseChange) -> Result<How, String> {
    let number = || c.to.trim().trim_end_matches('%').trim().parse::<f64>().ok().filter(|x| x.is_finite());
    match c.how.trim().to_lowercase().as_str() {
        "" | "to" | "=" => Ok(How::To),
        "by" => number().map(How::By).ok_or_else(|| format!("by {:?} isn't a number", c.to)),
        "by %" | "by%" | "%" => match number() {
            Some(x) if x >= -100.0 => Ok(How::Percent(x)),
            Some(x) => Err(format!("by {x} % would take it below zero")),
            None => Err(format!("by {:?} % isn't a number", c.to)),
        },
        "add like" => Ok(How::AddLike),
        w => Err(format!("how is {w:?}: to, by, by %, add like or use")),
    }
}

/// The rows of a table a change's `where` keeps, by its columns and by `row`, every one where it's empty. None kept is
/// refused, as a row that has gone or moved must not leave the change made to nothing, or to another.
pub(crate) fn rows_kept(t: &Table, place: &str, what: &str) -> Result<Vec<usize>, String> {
    let mut when = filter_from_words(place).map_err(|e| format!("where {e}"))?;
    let has = |k: &str| t.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
    let numbered = when.keys().find(|k| k.eq_ignore_ascii_case("row") && !has(k)).cloned().and_then(|k| when.remove(&k));
    if let Some(k) = when.keys().find(|k| !has(k)) {
        return Err(format!("{what} has no column {k} (it has {})", t.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let kept: Vec<usize> = rows_fitting(t, &when).into_iter().filter(|r| numbered.as_ref().is_none_or(|n| list_fits(n, Some(&AttrValue::Number((r + 1) as f64))))).collect();
    match (kept.is_empty(), place.trim()) {
        (false, _) => Ok(kept),
        (true, "") => Err(format!("{what} has no rows")),
        (true, w) => Err(format!("no row of {what} is {w} now")),
    }
}

/// What an empty cell of a column stands for, where the schedule reads it as a number.
fn empty_is(part: &str, column: &str) -> Option<f64> {
    match (part, column.to_lowercase().as_str()) {
        ("equipment" | "calendars", "count") => Some(1.0),
        ("calendars", "availability" | "utilisation") => Some(100.0),
        _ => None,
    }
}

/// A cell moved by an amount or a per cent: a number, a number with its unit (`2 days`), a day by days, or a column or a
/// parameter it names, which it then says it moves (`Dig rate × 1.1`).
fn moved_cell(part: &str, column: &str, cell: &str, how: &How) -> Result<String, String> {
    let cell = cell.trim();
    let is_rate = part == "rates" && column.eq_ignore_ascii_case("rate");
    let step = |x: f64| match how {
        // A rate of zero says the unit may not dig it, and still does.
        _ if is_rate && x == 0.0 => 0.0,
        How::By(by) => settled(x + by),
        How::Percent(p) => settled(x * settled(1.0 + p / 100.0)),
        How::To | How::AddLike => x,
    };
    if cell.is_empty() {
        return empty_is(part, column).map(|x| step(x).to_string()).ok_or_else(|| format!("{column} is empty there, so there's no number to move"));
    }
    if let Ok(x) = cell.parse::<f64>() {
        return Ok(step(x).to_string());
    }
    if let Some(formula) = crate::setup_numbers::formula_in(cell) {
        return Ok(match how {
            How::By(by) => format!("=({formula}) + ({by})"),
            How::Percent(p) => format!("=({formula}) * {}", settled(1.0 + p / 100.0)),
            How::To | How::AddLike => cell.to_string(),
        });
    }
    if let Ok(day) = NaiveDate::parse_from_str(cell, "%Y-%m-%d") {
        return match how {
            How::By(by) if by.fract() == 0.0 && by.abs() < 1e6 => Ok((day + Duration::days(*by as i64)).to_string()),
            _ => Err(format!("{column} is a day, {cell}, which moves by whole days")),
        };
    }
    let (number, unit) = cell.split_at(cell.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(cell.len()));
    if let Ok(x) = number.parse::<f64>()
        && ["d", "day", "days", "h", "hr", "hrs", "hour", "hours", "%"].contains(&unit.trim().to_lowercase().as_str())
    {
        return Ok(format!("{}{unit}", step(x)));
    }
    if is_rate || part == "cycles" && column.eq_ignore_ascii_case("minutes") || ParamRef::read(cell).is_some() {
        return Ok(match how {
            How::By(by) if *by < 0.0 => format!("{cell} - {}", -by),
            How::By(by) => format!("{cell} + {by}"),
            How::Percent(p) => format!("{cell} × {}", settled(1.0 + p / 100.0)),
            How::To | How::AddLike => cell.to_string(),
        });
    }
    Err(format!("{column} is {cell:?}, words, so it can't be moved: give what it's to be"))
}

/// A table with some of a column's cells changed, and what they were and are.
fn with_cells(t: &Table, column: &str, rows: &[usize], change: impl Fn(usize, &str) -> Result<String, String>) -> Result<(Table, Vec<(String, String)>), String> {
    let mut out = t.clone();
    let c = out.columns.iter_mut().find(|c| c.name == column).expect("found or added");
    let mut words: Vec<String> = (0..t.rows()).map(|r| words_of(&c.values, r)).collect();
    let mut said = Vec::with_capacity(rows.len());
    for &r in rows {
        let new = change(r, &words[r])?;
        said.push((std::mem::replace(&mut words[r], new.clone()), new));
    }
    let numbers: Option<Vec<Option<f64>>> = match c.values {
        ColumnValues::Number(_) => words.iter().map(|w| if w.trim().is_empty() { Some(None) } else { w.trim().parse::<f64>().ok().map(Some) }).collect(),
        ColumnValues::Text(_) => None,
    };
    c.values = match numbers {
        Some(v) => ColumnValues::Number(v),
        None => ColumnValues::Text(words.into_iter().map(|w| Some(w).filter(|w| !w.is_empty())).collect()),
    };
    Ok((out, said))
}

/// The cells changed, in words: `rate 1000 to 1100`, or how many rows.
fn cells_said(what: &str, column: &str, cells: &[(String, String)]) -> String {
    let named = |w: &str| if w.is_empty() { "nothing".to_string() } else { w.to_string() };
    match cells {
        [] => format!("{what}: nothing changed"),
        [(a, b), rest @ ..] if rest.iter().all(|(x, y)| x == a && y == b) => {
            let on = if rest.is_empty() { String::new() } else { format!(" on {} rows", cells.len()) };
            format!("{what}: {column} {} to {}{on}", named(a), named(b))
        }
        [(a, b), ..] => format!("{what}: {column} on {} rows, the first {} to {}", cells.len(), named(a), named(b)),
    }
}

/// One change made to a setup, and what it did in words; `rest` is every object of the project but its solids. Refused
/// where it can't be made, saying why.
pub(crate) fn change(held: &SetupCache, trial: &mut Trial, project: &Project, rest: &[Arc<Object>], c: &CaseChange) -> Result<String, String> {
    if c.how.trim().eq_ignore_ascii_case(super::schedule_case_swaps::USE) {
        return super::schedule_case_swaps::use_another(trial, project, rest, c);
    }
    let how = how_of(c)?;
    if c.part.trim().eq_ignore_ascii_case(SETTINGS) {
        return change_settings(trial, c, &how);
    }
    let Some(part) = part_key(&c.part) else { return change_parameter(trial, rest, c, &how) };
    let words = part_words(part);
    if ["table", "surface", "dumps"].contains(&part) {
        return Err(format!("{words} can't be changed in a case: what comes from a design comes in as another table, with use"));
    }
    if !CHANGED_PARTS.contains(&part) {
        return Err(format!("a case can't change {words} yet"));
    }
    let table = trial.parts.part(part).cloned().ok_or_else(|| format!("the scenario has no {words} to change"))?;
    // A calculated column it changes or goes by is worked out first and then written: the rest keep their formulas.
    let named: Vec<String> = filter_from_words(&c.place).unwrap_or_default().into_keys().chain([c.column.trim().to_string()]).collect();
    let lookup = TrialLookup { project, swapped: &trial.swapped };
    let (worked, stops) = crate::table_calc::with_worked_out(&table, &|n| named.iter().any(|k| k.eq_ignore_ascii_case(n)), &lookup)?;
    if !stops.is_empty() {
        return Err(format!("{words}: {}", stops.join("; ")));
    }
    let mut table = worked.unwrap_or_else(|| (*table).clone());
    let rows = rows_kept(&table, &c.place, words)?;
    if let How::AddLike = how {
        return add_like(trial, table, part, &rows, c.to.trim());
    }
    let column = column_for(&mut table, part, c.column.trim(), words)?;
    let rows = rows_that_say(&table, part, &column, rows);
    if part == "dependencies" && column.eq_ignore_ascii_case("down") {
        let names = cells(&table, &["ramp"]);
        // Read as the scenario has it, any column of its own worked out: a ramp goes along the blocks its row's pits have.
        let (next, cells) = with_cells(&table, &column, &rows, |r, cell| {
            let blocks = || held.ramp_blocks(project, &trial.parts, &trial.params, &lookup, r + 1);
            moved_ramp(blocks, cell, &how, c.to.trim())
        })?;
        trial.parts.put(part, next);
        return Ok(ramps_said(words, rows.iter().map(|&r| names[r][0].as_str()), &cells));
    }
    let (next, cells) = with_cells(&table, &column, &rows, |_, cell| match how {
        How::To => Ok(c.to.trim().to_string()),
        _ => moved_cell(part, &column, cell, &how),
    })?;
    if let Some(((was, is), wrong)) = cells.iter().find_map(|c| Some((c, cannot_be(part, &column, &c.1)?))) {
        return Err(format!("{words}: {column} {} to {is} is {wrong}", if was.is_empty() { "nothing" } else { was }));
    }
    trial.parts.put(part, next);
    Ok(cells_said(words, &column, &cells))
}

/// Of the rows a change is made to, those that say its number. The blender's tables say a product's rank or a plant's rate
/// once, on any one of its rows, and leave the rest empty; where none says it, it's said on every one.
fn rows_that_say(t: &Table, part: &str, column: &str, rows: Vec<usize>) -> Vec<usize> {
    if !zd_core::BLEND_PARTS.contains(&part) {
        return rows;
    }
    let cells = cells(t, &[column]);
    let say: Vec<usize> = rows.iter().copied().filter(|&r| !cells[r][0].is_empty()).collect();
    if say.is_empty() { rows } else { say }
}

/// The column of a part a change names, as the table has it: added, empty, where the part may have it and this one hasn't.
fn column_for(table: &mut Table, part: &str, column: &str, words: &str) -> Result<String, String> {
    if column.is_empty() {
        return Err("it doesn't say which column it changes".into());
    }
    if let Some(c) = table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(column)) {
        return Ok(c.name.clone());
    }
    let own = SETUP_PARTS.iter().find(|(k, _)| *k == part).map(|(_, c)| *c).unwrap_or_default();
    match own.iter().chain((part == "rates").then_some(&"from")).find(|c| c.trim_end_matches('#').eq_ignore_ascii_case(column)) {
        Some(c) => {
            let (name, none) = (c.trim_end_matches('#'), table.rows());
            table.columns.push(if c.ends_with('#') { TableColumn::number(name, "", vec![None; none]) } else { TableColumn::text(name, vec![None; none]) });
            Ok(name.to_string())
        }
        None => Err(format!("{words} has no column {column} (it has {})", table.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// The parts whose rows name a unit: what goes with one added like another.
const UNIT_PARTS: [&str; 3] = ["rates", "paths", "cycles"];

/// More units like one there is: its equipment row again under each name, and every rate, path line and cycle time that
/// names it. They go after the rows there are, so a row's number is what it was.
fn add_like(trial: &mut Trial, equipment: Table, part: &str, rows: &[usize], names: &str) -> Result<String, String> {
    if part != "equipment" {
        return Err("add like is for equipment: another unit like one there is".into());
    }
    let &[row] = rows else { return Err(format!("add like needs one unit to go by, and where keeps {}", rows.len())) };
    let units = |t: &Table| cells(t, &["unit"]).into_iter().map(|mut r| r.remove(0)).collect::<Vec<_>>();
    let like = units(&equipment)[row].clone();
    let classes: Vec<String> = cells(&equipment, &["class"]).into_iter().map(|mut r| r.remove(0)).collect();
    let mut next = equipment.clone();
    let mut added: Vec<String> = Vec::new();
    for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if units(&next).iter().chain(&classes).any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(format!("the equipment has {name} already"));
        }
        next = with_rows_again(&next, &[row], name);
        added.push(name.to_string());
    }
    if added.is_empty() {
        return Err("add like needs the new unit's name in to".into());
    }
    trial.parts.put("equipment", next);
    for p in UNIT_PARTS {
        let Some(t) = trial.parts.part(p).cloned() else { continue };
        let naming: Vec<usize> = units(&t).iter().enumerate().filter(|(_, u)| u.eq_ignore_ascii_case(&like)).map(|(r, _)| r).collect();
        if !naming.is_empty() {
            trial.parts.put(p, added.iter().fold((*t).clone(), |t, name| with_rows_again(&t, &naming, name)));
        }
    }
    Ok(format!("Equipment: {} added like {like}", added.join(", ")))
}

/// Some of a table's rows again at its foot, their unit another.
fn with_rows_again(t: &Table, rows: &[usize], unit: &str) -> Table {
    let mut out = t.clone();
    for c in &mut out.columns {
        let is_unit = c.name.eq_ignore_ascii_case("unit");
        match &mut c.values {
            ColumnValues::Number(v) => v.extend(rows.iter().map(|&r| v[r]).collect::<Vec<_>>()),
            ColumnValues::Text(v) => v.extend(rows.iter().map(|&r| if is_unit { Some(unit.to_string()) } else { v[r].clone() }).collect::<Vec<_>>()),
        }
    }
    out
}

/// A change to what's the scenario's own and in no table.
fn change_settings(trial: &mut Trial, c: &CaseChange, how: &How) -> Result<String, String> {
    if !matches!(how, How::To) {
        return Err("a setting is changed to something, not by an amount".into());
    }
    let to = c.to.trim().to_lowercase();
    match c.column.trim().to_lowercase().as_str() {
        "truck limit" => {
            trial.parts.truck_limit = match to.as_str() {
                "on" | "yes" | "true" => true,
                "off" | "no" | "false" => false,
                _ => return Err(format!("the truck limit is {:?}: on or off", c.to)),
            };
            Ok(format!("Truck limit {}", if trial.parts.truck_limit { "on" } else { "off" }))
        }
        "truck share" => {
            trial.parts.truck_share = share_from(&to).map_err(|e| e.to_string())?;
            Ok(format!("Trucks shared {}", trial.parts.truck_share.word()))
        }
        w => Err(format!("there's no setting {w:?}: truck limit or truck share")),
    }
}

/// A change to a parameter table's column, on the rows whose filters say so.
fn change_parameter(trial: &mut Trial, rest: &[Arc<Object>], c: &CaseChange, how: &How) -> Result<String, String> {
    let named = c.part.trim();
    let is_table = |o: &&Arc<Object>| matches!(o.body, Body::ParameterTable(_));
    let found = rest.iter().filter(is_table).find(|o| o.name == named).or_else(|| rest.iter().filter(is_table).find(|o| o.name.eq_ignore_ascii_case(named)));
    let Some(o) = found else {
        return Err(if named.is_empty() { "it doesn't say which part it changes".into() } else { format!("there's no part or parameter table {named}") });
    };
    let object = trial.swapped.get(&o.id).unwrap_or(o).clone();
    let Body::ParameterTable(t) = &object.body else { unreachable!("filtered above") };
    let by_formula = |t: &Table| t.calculated.iter().any(|k| k.reads_parameters(o.id));
    let read = CHANGED_PARTS.iter().filter_map(|p| trial.parts.part(p)).any(|t| names_parameter_table(&Body::Table(t.clone()), o.id, &o.name)) || by_formula(&trial.parts.table);
    if !read {
        return Err(format!("nothing in the schedule reads {}: if it's read as reserves are worked out, run them again as another reserves table", o.name));
    }
    let column = t.column(c.column.trim()).ok_or_else(|| format!("{} has no column {} (it has {})", o.name, c.column.trim(), t.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")))?;
    // Its rows as a table of words, so `where` reads them as it reads any part's.
    let as_table = Table { columns: t.filters.iter().map(|f| TableColumn::text(f, t.rows.iter().map(|r| filter_of(&r.when, f).cloned()).collect())).collect(), ..Table::default() };
    let rows = if t.filters.is_empty() { rows_by_number(t.rows.len(), &c.place, &o.name)? } else { rows_kept(&as_table, &c.place, &o.name)? };
    let mut next: ParameterTable = (**t).clone();
    let mut said = Vec::new();
    for r in rows {
        let values = &mut next.rows[r].values;
        let key = values.keys().find(|k| k.eq_ignore_ascii_case(&column.name)).cloned().unwrap_or_else(|| column.name.clone());
        let was = values.get(&key).map(|v| match v {
            ParamValue::Number(x) => x.to_string(),
            ParamValue::Text(w) => w.clone(),
        });
        let to = match how {
            How::AddLike => return Err("add like is for equipment: another unit like one there is".into()),
            How::To => c.to.trim().to_string(),
            _ => moved_cell("", &column.name, was.as_deref().unwrap_or(""), how)?,
        };
        let value = match (column.text, to.parse::<f64>()) {
            (true, _) => ParamValue::Text(to.clone()),
            (false, Ok(x)) if x.is_finite() => ParamValue::Number(x),
            _ => return Err(format!("{} holds numbers, not {to:?}", column.name)),
        };
        values.insert(key, value);
        said.push((was.unwrap_or_default(), to));
    }
    next.check().map_err(|e| format!("{}: {e}", o.name))?;
    let said = cells_said(&o.name, &column.name, &said);
    let next = Arc::new(next);
    for (_, table) in trial.params.tables.iter_mut().filter(|(n, _)| *n == o.name) {
        *table = next.clone();
    }
    trial.swapped.insert(o.id, Arc::new(Object { body: Body::ParameterTable(next), ..(*object).clone() }));
    Ok(said)
}

fn filter_of<'a>(when: &'a BTreeMap<String, String>, key: &str) -> Option<&'a String> {
    when.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v).filter(|v| !v.trim().is_empty())
}

/// The rows of a parameter table with no filters, by number.
fn rows_by_number(rows: usize, place: &str, what: &str) -> Result<Vec<usize>, String> {
    let numbers = Table { columns: vec![TableColumn::number("row", "", (1..=rows).map(|r| Some(r as f64)).collect())], ..Table::default() };
    rows_kept(&numbers, place, what)
}

/// What a new Levers table starts with (Tim, 28 December 2026): each process's dig rates 10 % either way, each calendar's
/// utilisation and availability 5 points, and where trucks limit it each fleet 15 % and the cycle times 10 %.
pub(crate) fn first_levers(project: &Project, s: &Schedule) -> Vec<Vec<String>> {
    let table = |part: &str| part_of(s, part).and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(t.clone()) } else { None });
    let worked = |part: &str| table(part).map(|t| crate::setup_numbers::worked(&t, part, project).ok().flatten().unwrap_or_else(|| (*t).clone()));
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut lever = |name: String, part: &str, place: String, column: &str, how: &str, low: String, high: String| out.push(vec![name, part.into(), place, column.into(), how.into(), low, high]);
    let named = |t: &Table, column: &str| cells(t, &[column]).into_iter().map(|mut r| r.remove(0)).collect::<Vec<_>>();
    let each = |names: &[String]| {
        let mut out: Vec<String> = Vec::new();
        for n in names {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                out.push(n.clone());
            }
        }
        out
    };
    if let Some(rates) = worked("rates") {
        for process in each(&named(&rates, "process")) {
            lever(format!("{process} rate"), "rates", place_for(&rates, "process", &process), "rate", "by %", "-10".into(), "10".into());
        }
    }
    if let Some(calendars) = worked("calendars") {
        let used = worked("equipment").map(|t| named(&t, "calendar")).unwrap_or_default();
        let names = named(&calendars, "calendar");
        let all = each(&names);
        for calendar in all.iter().filter(|c| all.len() == 1 || used.is_empty() || used.iter().any(|u| u.eq_ignore_ascii_case(c))) {
            for column in ["utilisation", "availability"] {
                let most = cells(&calendars, &[column]).iter().zip(&names).filter(|(_, n)| n.eq_ignore_ascii_case(calendar)).map(|(c, _)| c[0].trim_end_matches('%').trim().parse::<f64>().unwrap_or(100.0)).fold(0.0, f64::max);
                let up = settled((100.0 - most).clamp(0.0, 5.0));
                let name = if calendar.is_empty() { column[..1].to_uppercase() + &column[1..] } else { format!("{calendar} {column}") };
                lever(name, "calendars", place_for(&calendars, "calendar", calendar), column, "by", "-5".into(), if up > 0.0 { up.to_string() } else { String::new() });
            }
        }
    }
    if s.truck_limit {
        if let Some(trucks) = worked("trucks") {
            let fleets = named(&trucks, "fleet");
            for fleet in each(&fleets) {
                let numbers: Vec<f64> = named(&trucks, "trucks").iter().zip(&fleets).filter(|(_, f)| f.eq_ignore_ascii_case(&fleet)).filter_map(|(n, _)| n.parse().ok()).filter(|n| *n > 0.0).collect();
                let most = numbers.iter().copied().fold(0.0, f64::max);
                let by = (most * 0.15).round().max(1.0);
                let low = if numbers.iter().all(|n| *n > by) { format!("-{by}") } else { String::new() };
                lever(format!("{fleet} trucks"), "trucks", place_for(&trucks, "fleet", &fleet), "trucks", "by", low, by.to_string());
            }
        }
        if table("cycles").is_some_and(|t| t.rows() > 0) {
            lever("Cycle times".into(), "cycles", String::new(), "minutes", "by %", "-10".into(), "10".into());
        }
    }
    if s.blend == "off" {
        return out;
    }
    if worked("plant").is_some_and(|t| cells(&t, &["feed rate"]).iter().any(|c| !c[0].is_empty())) {
        lever("Plant feed rate".into(), "plant", String::new(), "feed rate", "by %", "-10".into(), "10".into());
    }
    if let Some(products) = worked("products") {
        for (r, row) in cells(&products, &["product", "quality", "at least", "at most"]).iter().enumerate() {
            for (column, _) in ["at least", "at most"].iter().zip(&row[2..]).filter(|(_, limit)| !limit.is_empty()) {
                let name = [&row[0], &row[1], *column].join(" ");
                let alone = format!("product: {}; quality: {}", row[0], row[1]);
                let place = if rows_kept(&products, &alone, "").is_ok_and(|kept| kept == [r]) { alone } else { format!("row: {}", r + 1) };
                lever(name, "products", place, column, "by %", "-5".into(), "5".into());
            }
        }
    }
    // Made by rank, a price changes nothing that's made.
    if let Some(prices) = worked("prices").filter(|_| s.made_by == super::schedule_blend_price::BY_PRICE) {
        for product in each(&named(&prices, "product")).iter().filter(|p| !p.is_empty()) {
            lever(format!("{product} price"), "prices", place_for(&prices, "product", product), "price", "by %", "-10".into(), "10".into());
        }
    }
    out
}

/// The words that keep just the rows a name is on: none where that's all of them, the name, or their numbers where the
/// name reads as something else in a filter (`B1-B5`, one with a comma).
fn place_for(t: &Table, column: &str, name: &str) -> String {
    let on: Vec<usize> = cells(t, &[column]).iter().enumerate().filter(|(_, c)| c[0].eq_ignore_ascii_case(name)).map(|(r, _)| r).collect();
    if on.len() == t.rows() {
        return String::new();
    }
    let words = format!("{column}: {name}");
    if rows_kept(t, &words, "").is_ok_and(|kept| kept == on) {
        return words;
    }
    format!("row: {}", on.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(part: &str, column: &str, cell: &str, how: How) -> String {
        moved_cell(part, column, cell, &how).unwrap_or_else(|e| format!("! {e}"))
    }

    #[test]
    fn a_cell_moves_as_what_it_holds() {
        assert_eq!(moved("rates", "rate", "1000", How::Percent(10.0)), "1100", "as a planner would type it");
        assert_eq!(moved("rates", "rate", "0", How::By(50.0)), "0", "it still may not dig there");
        assert_eq!(moved("rates", "rate", "Dig rate", How::Percent(-10.0)), "Dig rate × 0.9");
        assert_eq!(moved("cycles", "minutes", "Cycle", How::By(-2.5)), "Cycle - 2.5");
        assert_eq!(moved("dependencies", "lag", "2 days", How::By(1.0)), "3 days");
        assert_eq!(moved("dependencies", "lag", "Area settings › lag_days", How::Percent(50.0)), "Area settings › lag_days × 1.5");
        assert_eq!(moved("equipment", "arrives", "2027-01-30", How::By(3.0)), "2027-02-02");
        assert_eq!(moved("equipment", "count", "", How::By(1.0)), "2", "empty is one");
        assert_eq!(moved("calendars", "utilisation", "", How::By(-5.0)), "95", "empty is all of it");
        assert!(moved("calendars", "hours", "", How::By(1.0)).starts_with("! hours is empty"));
        assert!(moved("equipment", "class", "PC5500", How::By(1.0)).starts_with("! class is \"PC5500\", words"));
        assert!(moved("equipment", "arrives", "2027-01-30", How::Percent(3.0)).starts_with("! arrives is a day"));
    }

    #[test]
    fn a_name_that_reads_as_something_else_is_kept_by_its_rows() {
        let of = |names: &[&str]| Table { columns: vec![TableColumn::text("calendar", names.iter().map(|n| Some(n.to_string())).collect())], ..Table::default() };
        assert_eq!(place_for(&of(&["Site", "Plant", "Site"]), "calendar", "site"), "calendar: site");
        assert_eq!(place_for(&of(&["Site", "site"]), "calendar", "Site"), "");
        assert_eq!(place_for(&of(&["B1-B5", "B2", "B1-B5"]), "calendar", "B1-B5"), "row: 1, 3");
        assert_eq!(place_for(&of(&["Day, night", "Day"]), "calendar", "Day, night"), "row: 1");
    }
}
