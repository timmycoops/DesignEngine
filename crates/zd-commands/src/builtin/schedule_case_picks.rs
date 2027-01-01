//! What the Cases page picks a change from (decision 0137, CL2): the numbers of a scenario's setup a lever or a case may move,
//! the rows one may be made to, and what changes would do, in words, before anything is run. All three go through the same
//! code a run does, so the page has no reading of its own of what a change means.

use std::sync::Arc;

use serde::Serialize;
use zd_core::{Body, Object, ObjectId, ParamValue, ParameterTable, Project, Schedule, Table, TableColumn};

use super::schedule_case_swaps::{made_in_order, whole_part};
use super::schedule_case_rows::{CHANGED_PARTS, CaseChange, SETTINGS, Trial, cells, change, rows_kept};
use super::schedule_held::{SetupCache, SetupParts};
use super::schedule_named::part_words;
use super::schedule_setup::{setup_parts, words_of};
use super::schedule_tree::names_parameter_table;

/// The numbers, days and switches a change is picked on, and the columns that say which row is which, a part each.
const PICKED: [(&str, &[&str], &[&str]); 17] = [
    ("rates", &["rate"], &["unit", "process", "where", "from"]),
    ("equipment", &["count", "arrives", "leaves", "calendar", "fewest trucks"], &["unit", "class"]),
    ("calendars", &["hours", "availability", "utilisation", "count"], &["calendar", "from"]),
    ("downtime", &["hours", "from", "to"], &["who", "from"]),
    ("trucks", &["trucks", "waste", "coal", "fixed minutes", "site factor"], &["fleet", "from"]),
    ("cycles", &["minutes"], &["process", "unit", "where", "from", "to"]),
    ("tips", &["from", "to", "pick", "swell"], &["process", "where", "dumps"]),
    ("releases", &["lag", "from", "up"], &["ramp", "dump", "after", "process", "after dump"]),
    ("roads", &["limit", "resistance", "from", "to"], &["road", "from"]),
    ("speeds", &["loaded", "empty"], &["fleet", "grade"]),
    ("costs", &["rate"], &["cost", "who", "process", "where"]),
    ("dependencies", &["lag", "on", "down"], &["ramp", "set", "rule", "where", "from", "to", "group", "within"]),
    ("processes", &["on"], &["process"]),
    ("products", &["at least", "at most", "highest cut", "least tonnes", "most tonnes", "efficiency", "rank"], &["product", "quality"]),
    ("prices", &["price", "base", "off per 1"], &["product", "from", "quality"]),
    ("plant", &["density", "feed rate", "shortest campaign", "most changes", "wash cost"], &["density"]),
    ("stockpiles", &["start", "room", "trains"], &["pile", "kind"]),
];

/// Whether what a change makes of a cell is a number that can't be: every one picked is 0 or more, but what comes off a
/// price, as one may go up with its quality; and an availability, a utilisation or an efficiency is 100 % at most. The check refuses a run on each; this says so as the change is made.
pub(crate) fn cannot_be(part: &str, column: &str, cell: &str) -> Option<&'static str> {
    let is = |c: &&str| c.eq_ignore_ascii_case(column);
    PICKED.iter().find(|(p, numbers, _)| *p == part && numbers.iter().any(is))?;
    let cell = cell.trim();
    let end = cell.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(cell.len());
    let x: f64 = cell[..end].parse().ok()?;
    match x {
        x if x < 0.0 && !is(&"off per 1") => Some("below zero"),
        x if x > 100.0 && ["availability", "utilisation", "efficiency"].iter().any(is) => Some("above 100 %"),
        _ => None,
    }
}

/// A table of the setup, or a parameter table the schedule reads, with the columns a change may be picked on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseNumbers {
    /// What a change's `part` is to say: the part's key, a parameter table's name, or `settings`.
    pub part: String,
    pub words: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The columns, by their place in `columns`, that a change may be picked on, and those that say which row it is.
    pub numbers: Vec<usize>,
    pub keys: Vec<usize>,
}

/// Rows a change may be made to: `where` as it's to be written, and the values it stands for (`EX1`, `Prestrip`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CasePlace {
    #[serde(rename = "where")]
    pub place: String,
    pub on: Vec<String>,
    pub rows: Vec<usize>,
}

/// What a change does, or why it can't be made.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ChangeSaid {
    pub said: Option<String>,
    pub refused: Option<String>,
}

fn scenario(project: &Project, id: ObjectId) -> Result<(&Object, &Schedule), String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    match &o.body {
        Body::Schedule(s) => Ok((o, s)),
        _ => Err(format!("{} isn't a schedule", o.name)),
    }
}

/// A parameter table's rows as a table of words, its filters first.
fn parameters_as_words(p: &ParameterTable) -> Table {
    let filter = |f: &String| TableColumn::text(f, p.rows.iter().map(|r| r.when.iter().find(|(k, _)| k.eq_ignore_ascii_case(f)).map(|(_, v)| v.clone()).filter(|v| !v.trim().is_empty())).collect());
    let value = |c: &zd_core::ValueColumn| {
        let of = |r: &zd_core::ParameterRow| {
            r.values.iter().find(|(k, _)| k.eq_ignore_ascii_case(&c.name)).map(|(_, v)| match v {
                ParamValue::Number(x) => x.to_string(),
                ParamValue::Text(w) => w.clone(),
            })
        };
        TableColumn::text(&c.name, p.rows.iter().map(of).collect())
    };
    Table { columns: p.filters.iter().map(filter).chain(p.columns.iter().map(value)).collect(), ..Table::default() }
}

/// The parameter tables something in the schedule reads, in the project's order.
fn parameters_read(rest: &[Arc<Object>], parts: &SetupParts) -> Vec<Arc<Object>> {
    let tables: Vec<Body> = CHANGED_PARTS.iter().filter_map(|p| parts.part(p)).map(|t| Body::Table(t.clone())).collect();
    let read = |o: &&Arc<Object>| matches!(o.body, Body::ParameterTable(_)) && (tables.iter().any(|t| names_parameter_table(t, o.id, &o.name)) || parts.table.calculated.iter().any(|c| c.reads_parameters(o.id)));
    rest.iter().filter(read).cloned().collect()
}

fn places_of(t: &Table, names: &[&str]) -> Vec<usize> {
    names.iter().filter_map(|n| t.columns.iter().position(|c| c.name.eq_ignore_ascii_case(n))).collect()
}

fn all_words(t: &Table) -> (Vec<String>, Vec<Vec<String>>) {
    (t.columns.iter().map(|c| c.name.clone()).collect(), (0..t.rows()).map(|r| t.columns.iter().map(|c| words_of(&c.values, r).trim().to_string()).collect()).collect())
}

/// Every number of a scenario's setup a lever or a case may be picked on: its tables', then the parameter tables' it reads,
/// then its settings.
pub fn schedule_case_numbers(held: &SetupCache, project: &Project, id: ObjectId) -> Result<Vec<CaseNumbers>, String> {
    let (o, s) = scenario(project, id)?;
    let parts = setup_parts(project, &o.name, s)?;
    let mut out = Vec::new();
    for (part, numbers, keys) in PICKED {
        let Some(t) = parts.part(part).filter(|t| t.rows() > 0) else { continue };
        let worked = crate::table_calc::with_worked_out(t, &|_| true, project).ok().and_then(|(w, _)| w);
        let mut t = worked.unwrap_or_else(|| (**t).clone());
        // One the table may have and hasn't, as an older one's utilisation, is empty in every row.
        let own = super::schedule_setup::SETUP_PARTS.iter().find(|(k, _)| *k == part).map(|(_, c)| *c).unwrap_or_default();
        for n in numbers.iter().filter(|n| own.iter().any(|c| c.trim_end_matches('#') == **n)) {
            if places_of(&t, &[n]).is_empty() {
                t.columns.push(TableColumn::text(n, vec![None; t.rows()]));
            }
        }
        let (columns, rows) = all_words(&t);
        out.push(CaseNumbers { part: part.into(), words: part_words(part).into(), numbers: places_of(&t, numbers), keys: places_of(&t, keys), columns, rows });
    }
    for o in parameters_read(&held.rest(project), &parts) {
        let Body::ParameterTable(p) = &o.body else { continue };
        let (columns, rows) = all_words(&parameters_as_words(p));
        let numbers: Vec<usize> = p.columns.iter().enumerate().filter(|(_, c)| !c.text).map(|(k, _)| p.filters.len() + k).collect();
        if !rows.is_empty() && !numbers.is_empty() {
            out.push(CaseNumbers { part: o.name.clone(), words: o.name.clone(), numbers, keys: (0..p.filters.len()).collect(), columns, rows });
        }
    }
    if parts.trucks.is_some() && parts.cycles.is_some() {
        let on = |yes: bool| if yes { "on" } else { "off" }.to_string();
        out.push(CaseNumbers { part: SETTINGS.into(), words: "Settings".into(), columns: vec!["truck limit".into(), "truck share".into()], rows: vec![vec![on(parts.truck_limit), parts.truck_share.word().into()]], numbers: vec![0, 1], keys: Vec::new() });
    }
    Ok(out)
}

/// The rows a change picked on a row of a part may be made to: that row alone, then every row alike in each column that says
/// which row it is, then all of them. Each is held to the rows it means, a row's number standing where its words can't say it.
pub fn schedule_case_places(held: &SetupCache, project: &Project, id: ObjectId, part: &str, row: usize) -> Result<Vec<CasePlace>, String> {
    if part.eq_ignore_ascii_case(SETTINGS) {
        return Ok(vec![CasePlace { place: String::new(), on: Vec::new(), rows: vec![0] }]);
    }
    let (o, s) = scenario(project, id)?;
    let parts = setup_parts(project, &o.name, s)?;
    let (t, keys): (Table, Vec<String>) = match PICKED.iter().find(|(p, ..)| p.eq_ignore_ascii_case(part)) {
        Some((p, _, keys)) => {
            let t = parts.part(p).ok_or_else(|| format!("{} has no {}", o.name, part_words(p)))?;
            let worked = crate::table_calc::with_worked_out(t, &|n| keys.iter().any(|k| k.eq_ignore_ascii_case(n)), project)?.0;
            (worked.unwrap_or_else(|| (**t).clone()), keys.iter().map(|k| k.to_string()).collect())
        }
        None => {
            let read = parameters_read(&held.rest(project), &parts);
            let found = read.iter().find(|x| x.name.eq_ignore_ascii_case(part)).ok_or_else(|| format!("nothing in {} is {part}", o.name))?;
            let Body::ParameterTable(p) = &found.body else { unreachable!("only parameter tables are read") };
            (parameters_as_words(p), p.filters.clone())
        }
    };
    if row >= t.rows() {
        return Err(format!("{part} has no row {}", row + 1));
    }
    Ok(places(&t, &keys, row))
}

fn places(t: &Table, keys: &[String], row: usize) -> Vec<CasePlace> {
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    let words = cells(t, &names);
    let alike = |on: &[usize]| -> Vec<usize> { (0..t.rows()).filter(|&r| on.iter().all(|&k| words[r][k].eq_ignore_ascii_case(&words[row][k]))).collect() };
    let of = |on: &[usize]| -> CasePlace {
        let rows = alike(on);
        let said = on.iter().map(|&k| format!("{}: {}", names[k], words[row][k])).collect::<Vec<_>>().join("; ");
        // A name a filter reads as something else (`B1-B5`), or one that holds its marks, goes by its rows' numbers.
        let place = if rows_kept(t, &said, "").is_ok_and(|kept| kept == rows) { said } else { format!("row: {}", rows.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(", ")) };
        CasePlace { place, on: on.iter().map(|&k| words[row][k].clone()).collect(), rows }
    };
    let filled: Vec<usize> = (0..names.len()).filter(|&k| !words[row][k].is_empty()).collect();
    // This row alone, by as few of its words as say so, the first always among them: by its place alone, a row added for
    // another unit there would come under the change too.
    let least = (1..=filled.len()).map(|n| &filled[..n]).find(|on| alike(on) == [row]);
    let mut out = vec![match least {
        Some(on) => of(on),
        None => CasePlace { place: if t.rows() == 1 { String::new() } else { format!("row: {}", row + 1) }, on: filled.iter().map(|&k| words[row][k].clone()).collect(), rows: vec![row] },
    }];
    let wider = filled.iter().map(|&k| of(&[k])).chain([CasePlace { place: String::new(), on: Vec::new(), rows: (0..t.rows()).collect() }]);
    for p in wider {
        if !out.iter().any(|o| o.rows == p.rows) {
            out.push(p);
        }
    }
    out
}

/// What each of these changes would do to a scenario's setup, one after another, in words; nothing is run or written. One
/// that can't be made says why, and the ones after it are made without it.
pub fn schedule_changes_said(held: &SetupCache, project: &Project, id: ObjectId, changes: &[CaseChange]) -> Result<Vec<ChangeSaid>, String> {
    let (o, s) = scenario(project, id)?;
    Ok(Saying::new(held, project, &o.name, s)?.of(changes))
}

/// Refuses another reserves table that can't be scheduled, saying what it still needs, as a scenario given it would be.
pub(crate) fn ready_to_use(held: &SetupCache, trial: &Trial, c: &CaseChange) -> Result<(), String> {
    let Some(o) = trial.used.get("table").filter(|_| whole_part(c) == Some("table")) else { return Ok(()) };
    match held.not_ready(&trial.parts.table) {
        said if said.is_empty() => Ok(()),
        said => Err(format!("{} isn't ready for a schedule. {}", o.name, said.join(". "))),
    }
}

/// A scenario's setup to say changes on.
pub(crate) struct Saying<'a> {
    held: &'a SetupCache,
    project: &'a Project,
    rest: Arc<Vec<Arc<Object>>>,
    asis: Trial,
}

impl<'a> Saying<'a> {
    pub(crate) fn new(held: &'a SetupCache, project: &'a Project, name: &str, s: &Schedule) -> Result<Saying<'a>, String> {
        let asis = Trial::new(setup_parts(project, name, s)?, (*held.params(project)).clone());
        Ok(Saying { held, project, rest: held.rest(project), asis })
    }

    pub(crate) fn of(&self, changes: &[CaseChange]) -> Vec<ChangeSaid> {
        let mut trial = self.asis.clone();
        let mut out = vec![ChangeSaid::default(); changes.len()];
        for k in made_in_order(changes) {
            out[k] = match change(self.held, &mut trial, self.project, &self.rest, &changes[k]).and_then(|said| ready_to_use(self.held, &trial, &changes[k]).map(|()| said)) {
                Ok(said) => ChangeSaid { said: Some(said), refused: None },
                Err(e) => ChangeSaid { said: None, refused: Some(e) },
            };
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rows with the same words are told apart by their numbers, and a row that says nothing by its own.
    #[test]
    fn rows_words_can_t_tell_apart_go_by_number() {
        let col = |name: &str, cells: &[&str]| TableColumn::text(name, cells.iter().map(|c| (!c.is_empty()).then(|| c.to_string())).collect());
        let t = Table { columns: vec![col("unit", &["EX1", "EX1", "", "B1-B5; B7"]), col("rate", &["1", "2", "3", "4"])], ..Table::default() };
        let of = |row: usize| places(&t, &["unit".into()], row).into_iter().map(|p| (p.place, p.rows)).collect::<Vec<_>>();
        let all = (String::new(), vec![0, 1, 2, 3]);
        assert_eq!(of(1), [("row: 2".to_string(), vec![1]), ("unit: EX1".to_string(), vec![0, 1]), all.clone()]);
        assert_eq!(of(2), [("row: 3".to_string(), vec![2]), all.clone()]);
        assert_eq!(of(3), [("row: 4".to_string(), vec![3]), all], "a name that holds a filter's own marks");
        for (place, rows) in (0..4).flat_map(of) {
            assert_eq!(rows_kept(&t, &place, "it").unwrap(), rows, "{place}");
        }
    }
}
