//! Whole swaps in a case (decision 0137, CL5): another table for one its scenario reads, and another scenario's path for a
//! unit. Each is a change like any other, `use` in its `how` and the table's or the scenario's name in its `to`, and what it
//! makes is the setup a scenario set up that way would have.
//!
//! Another table (the reserves scheduled, the dumps, calendars, downtime, washability) goes in before a case's other changes, whatever
//! row it's on, so utilisation up 3 points is up on the calendar the case uses. A path goes in on its own row, in place of
//! the unit's lines, with the sorts and groupings its lines name where the scenario hasn't them. Where the scenario has
//! another of that name the case is refused, as the lines would go another way than they do where they came from.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use zd_core::{AttrValue, Body, ColumnValues, Object, ObjectId, Project, Schedule, Table, TableColumn, filter_from_words, leaves::levels, list_fits, recipe::owner_of};

use super::schedule::SCHEDULE_ATTRIBUTE;
use super::schedule_case_rows::{CaseChange, Trial, TrialLookup, cells};
use super::schedule_held::SetupCache;
use super::schedule_named::{part_key, part_words};
use super::schedule_names::names_in_path;
use super::schedule_setup::{SETUP_PARTS, part_of, setup_parts};

/// How a change that swaps a whole part says so.
pub(crate) const USE: &str = "use";
/// The parts another table may be used for: the inputs scenarios share, but the surface, which nothing scheduled reads.
pub(crate) const USED_PARTS: [&str; 5] = ["table", "dumps", "calendars", "downtime", "washability"];

/// The part a change uses another table for; none for any other change.
pub(crate) fn whole_part(c: &CaseChange) -> Option<&'static str> {
    if !c.how.trim().eq_ignore_ascii_case(USE) {
        return None;
    }
    part_key(&c.part).and_then(|p| USED_PARTS.into_iter().find(|u| *u == p))
}

/// The order a case's changes are made in: other tables first, then the rest as the case has them.
pub(crate) fn made_in_order(changes: &[CaseChange]) -> Vec<usize> {
    let (first, rest): (Vec<usize>, Vec<usize>) = (0..changes.len()).partition(|&k| whole_part(&changes[k]).is_some());
    first.into_iter().chain(rest).collect()
}

/// An object by its name, as written first, else in any case.
fn named<'a>(rest: &'a [Arc<Object>], name: &str, is: impl Fn(&Object) -> bool) -> Option<&'a Arc<Object>> {
    let of = |o: &&Arc<Object>| is(o);
    rest.iter().filter(of).find(|o| o.name == name).or_else(|| rest.iter().filter(of).find(|o| o.name.eq_ignore_ascii_case(name)))
}

/// The table a change uses in a part's place, or the scenario whose path it takes; none where it isn't there.
pub(crate) fn used_object<'a>(rest: &'a [Arc<Object>], c: &CaseChange) -> Option<&'a Arc<Object>> {
    if !c.how.trim().eq_ignore_ascii_case(USE) {
        return None;
    }
    if part_key(&c.part) == Some("paths") {
        return named(rest, c.to.trim(), |o| matches!(o.body, Body::Schedule(_)));
    }
    whole_part(c)?;
    named(rest, c.to.trim(), |o| matches!(o.body, Body::Table(_)))
}

/// A swap made to a setup, and what it did in words.
pub(crate) fn use_another(trial: &mut Trial, project: &Project, rest: &[Arc<Object>], c: &CaseChange) -> Result<String, String> {
    if !c.column.trim().is_empty() {
        return Err(format!("a swap is of the whole of it, not its {}", c.column.trim()));
    }
    let to = c.to.trim();
    let Some(part) = part_key(&c.part) else { return Err(format!("there's no part {} to use another of", c.part.trim())) };
    let words = part_words(part);
    if part == "paths" {
        if to.is_empty() {
            return Err("it doesn't say whose path to use: a scenario's name".into());
        }
        let from = used_object(rest, c).ok_or_else(|| format!("there's no scenario {to}"))?.clone();
        return use_path(trial, project, &from, c.place.trim());
    }
    if whole_part(c).is_none() {
        return Err(format!("a case can use another table for its {}, or another scenario's path, not another {words}", USED_PARTS.map(part_words).join(", ").to_lowercase()));
    }
    if !c.place.trim().is_empty() {
        return Err(format!("a swap is of the whole of it, not only where {}", c.place.trim()));
    }
    if to.is_empty() {
        return Err(format!("it doesn't say which table to use for {words}"));
    }
    if let Some(o) = trial.used.get(part) {
        return Err(format!("it uses {} for {words} already", o.name));
    }
    let o = used_object(rest, c).ok_or_else(|| format!("there's no table {to}"))?.clone();
    let Body::Table(t) = &o.body else { unreachable!("only tables are found") };
    fits(part, &o, t)?;
    let now = trial.parts.part(part).cloned();
    let was = now.as_ref().and_then(|now| rest.iter().find(|x| matches!(&x.body, Body::Table(t) if Arc::ptr_eq(t, now))));
    let said = match was {
        Some(w) if w.id == o.id => format!("{words}: {}, as it is", o.name),
        Some(w) => format!("{words}: {} in place of {}", o.name, w.name),
        None => format!("{words}: {}", o.name),
    };
    trial.parts.put_held(part, t.clone());
    trial.used.insert(part, o);
    Ok(said)
}

/// The columns a table must have to be used for a part.
fn needs(part: &str) -> &'static [&'static str] {
    match part {
        "calendars" => &["calendar", "hours"],
        "downtime" => &["who", "from", "to"],
        "washability" => &["density", "mass"],
        _ => &[],
    }
}

fn has(t: &Table, column: &str) -> bool {
    t.columns.iter().map(|c| &c.name).chain(t.calculated.iter().map(|c| &c.name)).any(|n| n.eq_ignore_ascii_case(column))
}

/// Refuses a table that can't be what a part is; whether what's in it holds up is the check's to say.
fn fits(part: &str, o: &Object, t: &Table) -> Result<(), String> {
    if o.attributes.contains_key(SCHEDULE_ATTRIBUTE) {
        return Err(format!("{} is what a run wrote, not {}", o.name, part_words(part)));
    }
    match needs(part).iter().find(|c| !has(t, c)) {
        Some(c) => Err(format!("{} has no column {c}, so it isn't {}", o.name, part_words(part))),
        None => Ok(()),
    }
}

/// A table as words, its calculated columns worked out.
struct Words {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Words {
    fn read(t: Option<&Arc<Table>>, what: &str, lookup: &TrialLookup<'_>) -> Result<Words, String> {
        let Some(t) = t else { return Ok(Words { columns: Vec::new(), rows: Vec::new() }) };
        let (worked, stops) = crate::table_calc::with_worked_out(t, &|_| true, lookup)?;
        if !stops.is_empty() {
            return Err(format!("{what}: {}", stops.join("; ")));
        }
        let t = worked.as_ref().unwrap_or(t);
        let columns: Vec<String> = t.columns.iter().map(|c| c.name.clone()).collect();
        let names: Vec<&str> = columns.iter().map(String::as_str).collect();
        Ok(Words { rows: cells(t, &names), columns })
    }

    fn cell(&self, r: usize, column: &str) -> &str {
        self.columns.iter().position(|c| c.eq_ignore_ascii_case(column)).map_or("", |k| &self.rows[r][k])
    }

    /// A row of another table in this one's columns, a column added for each this one hasn't and the row says something in.
    fn taken(&mut self, from: &Words, r: usize) -> Vec<String> {
        for (k, c) in from.columns.iter().enumerate() {
            if !from.rows[r][k].is_empty() && !self.columns.iter().any(|x| x.eq_ignore_ascii_case(c)) {
                self.columns.push(c.clone());
                self.rows.iter_mut().for_each(|row| row.push(String::new()));
            }
        }
        self.columns.iter().map(|c| from.cell(r, c).to_string()).collect()
    }

    fn into_table(self, like: Option<&Arc<Table>>) -> Table {
        let mut out = like.map(|t| (**t).clone()).unwrap_or_default();
        out.calculated.clear();
        let number = |name: &str| like.and_then(|t| t.columns.iter().find(|c| c.name == name)).is_some_and(|c| matches!(c.values, ColumnValues::Number(_)));
        out.columns = self
            .columns
            .iter()
            .enumerate()
            .map(|(k, name)| {
                let words: Vec<&str> = self.rows.iter().map(|r| r.get(k).map_or("", String::as_str)).collect();
                let numbers: Option<Vec<Option<f64>>> = words.iter().map(|w| if w.is_empty() { Some(None) } else { w.parse::<f64>().ok().map(Some) }).collect();
                match numbers.filter(|_| number(name)) {
                    Some(v) => TableColumn::number(name, "", v),
                    None => TableColumn::text(name, words.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect()),
                }
            })
            .collect();
        out
    }
}

/// Another scenario's lines for the units `place` names, in place of theirs here: every unit's where it names none.
fn use_path(trial: &mut Trial, project: &Project, from: &Arc<Object>, place: &str) -> Result<String, String> {
    let mut when = filter_from_words(place).map_err(|e| format!("where {e}"))?;
    let key = when.keys().find(|k| k.eq_ignore_ascii_case("unit")).cloned();
    let units = key.and_then(|k| when.remove(&k)).unwrap_or_default();
    if let Some(k) = when.keys().next() {
        return Err(format!("a path is swapped for a unit, not only where {k} is so"));
    }
    let Body::Schedule(s) = &from.body else { unreachable!("only scenarios are found") };
    let table = |part: &str| part_of(s, part).and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(t.clone()) } else { None });
    let lookup = TrialLookup { project, swapped: &trial.swapped };
    let read = |t: Option<&Arc<Table>>, what: &str| Words::read(t, what, &lookup);
    let theirs = read(table("paths").as_ref(), &format!("{}'s paths", from.name))?;
    let mut ours = read(trial.parts.paths.as_ref(), "Paths")?;
    let first = read(trial.first_paths.as_ref(), "Paths")?;

    let named = |unit: &str| units.is_empty() || list_fits(&units, Some(&AttrValue::Text(unit.to_string())));
    let of = |w: &Words, is: &dyn Fn(&str) -> bool| (0..w.rows.len()).filter(|&r| !w.cell(r, "unit").is_empty() && is(w.cell(r, "unit"))).collect::<Vec<usize>>();
    let taken = of(&theirs, &named);
    for one in units.split(',').map(str::trim).filter(|u| !u.is_empty()) {
        if of(&theirs, &|u| list_fits(one, Some(&AttrValue::Text(u.to_string())))).is_empty() {
            return Err(format!("{} has no path for {one}", from.name));
        }
    }
    if taken.is_empty() {
        return Err(format!("{} has no paths", from.name));
    }
    let gone = of(&ours, &named);
    // One changed by an earlier row would be put aside, and that row look like it's worth nothing.
    let lines = |w: &Words, unit: &str| of(w, &|u| u.eq_ignore_ascii_case(unit)).into_iter().map(|r| w.columns.iter().map(|c| c.to_lowercase()).zip(w.rows[r].clone()).filter(|(_, x)| !x.is_empty()).collect::<Vec<_>>()).collect::<Vec<_>>();
    if let Some(&r) = gone.iter().find(|&&r| {
        let (now, was) = (lines(&ours, ours.cell(r, "unit")), lines(&first, ours.cell(r, "unit")));
        !was.is_empty() && now != was
    }) {
        return Err(format!("an earlier change is to {}'s path: put this one before it", ours.cell(r, "unit")));
    }
    // A unit that works its class's lines here would work both.
    if let Some(equipment) = trial.parts.equipment.as_ref() {
        for row in cells(equipment, &["unit", "class"]) {
            let (unit, class) = (&row[0], &row[1]);
            let has = |w: &Words, rows: &[usize], who: &str| rows.iter().any(|&r| w.cell(r, "unit").eq_ignore_ascii_case(who));
            let stays = |who: &str| !of(&ours, &|u| u.eq_ignore_ascii_case(who) && !named(u)).is_empty();
            if !class.is_empty() && has(&theirs, &taken, unit) && !has(&ours, &gone, unit) && stays(class) {
                return Err(format!("{unit} works {class}'s lines here, and would work both: use the path of {class}"));
            }
        }
    }

    let at = gone.first().copied().unwrap_or(ours.rows.len());
    let new: Vec<Vec<String>> = taken.iter().map(|&r| ours.taken(&theirs, r)).collect();
    // A row taken before a column was added for a later one is as long as the rest.
    let wide = ours.columns.len();
    let new = new.into_iter().map(|mut row| (row.resize(wide, String::new()), row).1).collect::<Vec<_>>();
    let mut row = 0;
    ours.rows.retain(|_| (!gone.contains(&row), row += 1).0);
    ours.rows.splice(at..at, new);

    // What its lines name comes with them: the sorts, then the groupings either names, then those those name.
    let mut came: Vec<String> = Vec::new();
    let mut naming: Vec<(&str, String, String)> = taken.iter().flat_map(|&r| theirs.columns.iter().zip(&theirs.rows[r]).map(|(c, w)| ("paths", c.to_lowercase(), w.clone()))).collect();
    for (part, name, said) in [("sorts", "sort", "sort"), ("groups", "grouping", "grouping")] {
        let (all, mut here) = (read(table(part).as_ref(), part_words(part))?, read(trial.parts.part(part), part_words(part))?);
        let mut brought: Vec<String> = Vec::new();
        let mut added = false;
        while let Some(r) = (0..all.rows.len()).find(|&r| {
            let n = all.cell(r, name);
            !n.is_empty() && !brought.iter().any(|b| b.eq_ignore_ascii_case(n)) && naming.iter().any(|(p, c, w)| names_in_path(p, c, w, n, name == "grouping"))
        }) {
            let what = all.cell(r, name).to_string();
            let theirs = of_name(&all, name, &what);
            let mine = of_name(&here, name, &what);
            brought.push(what.clone());
            naming.extend(theirs.iter().flat_map(|&r| all.columns.iter().zip(&all.rows[r]).map(|(c, w)| (part, c.to_lowercase(), w.clone())).collect::<Vec<_>>()));
            if mine.is_empty() {
                for &r in &theirs {
                    let row = here.taken(&all, r);
                    here.rows.push(row);
                }
                let wide = here.columns.len();
                here.rows.iter_mut().for_each(|r| r.resize(wide, String::new()));
                came.push(format!("{said} {what}"));
                added = true;
            } else if says(&all, &theirs) != says(&here, &mine) {
                return Err(format!("{}'s path goes by its {said} {what}, which is another here: give one of them another name", from.name));
            }
        }
        if added {
            let like = trial.parts.part(part).cloned();
            trial.parts.put(part, here.into_table(like.as_ref()));
        }
    }
    let like = trial.parts.paths.clone();
    trial.parts.put("paths", ours.into_table(like.as_ref()));

    let so_many = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
    let whose = if units.is_empty() { "every unit's".to_string() } else { format!("{units}'s") };
    let with = if came.is_empty() { String::new() } else { format!(", with its {}", came.join(" and ")) };
    Ok(format!("Paths: {whose} from {}, {} in place of {}{with}", from.name, so_many(taken.len()), gone.len()))
}

fn of_name(w: &Words, column: &str, name: &str) -> Vec<usize> {
    (0..w.rows.len()).filter(|&r| w.cell(r, column).eq_ignore_ascii_case(name)).collect()
}

/// What rows say, whatever order their columns are in and whichever are empty.
fn says(w: &Words, rows: &[usize]) -> Vec<Vec<(String, String)>> {
    let of = |r: &usize| {
        let mut said: Vec<(String, String)> = w.columns.iter().map(|c| c.to_lowercase()).zip(w.rows[*r].iter().map(|x| x.to_lowercase())).filter(|(_, x)| !x.is_empty()).collect();
        said.sort();
        said
    };
    rows.iter().map(of).collect()
}

/// A swap there is to pick: what of, for which unit, what's used now, and what else could be.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseSwap {
    /// The part, as a change is to say it, and in words.
    pub part: String,
    pub words: String,
    /// The unit it's for, as a change's `where` says it; empty for the whole of it.
    #[serde(rename = "where")]
    pub place: String,
    pub unit: String,
    /// What the scenario uses: a table, or for a path how many lines it has; empty where it has none.
    pub now: String,
    pub choices: Vec<String>,
}

/// Every swap a scenario's case could make: the tables that could be used for each input, and the scenarios with a path for
/// each of its units.
pub fn schedule_case_swaps(held: &SetupCache, project: &Project, id: ObjectId) -> Result<Vec<CaseSwap>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let parts = setup_parts(project, &o.name, s)?;
    let rest = held.rest(project);
    let mut out = Vec::new();
    // Another reserves table must have the levels and the quantities this one is scheduled by.
    let by = levels(&parts.table);
    let quantities: Vec<String> = cells(&parts.processes, &["field"]).into_iter().map(|mut r| r.remove(0)).filter(|f| has(&parts.table, f)).collect();
    let dumps_by = s.dumps.and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(levels(t)) } else { None });
    for part in USED_PARTS {
        let now = part_of(s, part);
        let could = |x: &&Arc<Object>| {
            let Body::Table(t) = &x.body else { return false };
            if Some(x.id) == now || owner_of(&x.attributes).is_some() || fits(part, x, t).is_err() {
                return false;
            }
            // Dumps are a table with a room column, or one like the dumps read now; never what the scenario digs.
            if part == "dumps" {
                return Some(x.id) != s.table && (has(t, "room") || dumps_by.as_ref().is_some_and(|by| *by == levels(t)));
            }
            part != "table" || (levels(t).len() == by.len() && by.iter().all(|l| levels(t).iter().any(|x| x.eq_ignore_ascii_case(l))) && quantities.iter().all(|q| has(t, q)) && held.not_ready(t).is_empty())
        };
        let choices: Vec<String> = rest.iter().filter(could).map(|x| x.name.clone()).collect();
        if !choices.is_empty() {
            let now = now.and_then(|id| project.object(id)).map(|x| x.name.clone()).unwrap_or_default();
            out.push(CaseSwap { part: part.into(), words: part_words(part).into(), place: String::new(), unit: String::new(), now, choices });
        }
    }

    let units = |t: &Table| cells(t, &["unit"]).into_iter().map(|mut r| r.remove(0)).filter(|u| !u.is_empty()).collect::<Vec<_>>();
    let mut lines: Vec<(String, usize)> = Vec::new();
    let mut place: HashMap<String, usize> = HashMap::new();
    for u in parts.paths.iter().flat_map(|t| units(t)) {
        let at = *place.entry(u.to_lowercase()).or_insert_with(|| (lines.push((u.clone(), 0)), lines.len() - 1).1);
        lines[at].1 += 1;
    }
    let others: Vec<(String, Vec<String>)> = rest.iter().filter(|x| x.id != id).filter_map(|x| if let Body::Schedule(s) = &x.body { Some((x, s)) } else { None }).filter_map(|(x, s)| other_paths(project, s).map(|t| (x.name.clone(), units(&t)))).filter(|(_, u)| !u.is_empty()).collect();
    // A unit with no path here may still take one: those of its equipment another scenario has lines for.
    let fleet: Vec<String> = parts.equipment.iter().flat_map(|t| cells(t, &["unit", "class"])).flatten().filter(|u| !u.is_empty()).collect();
    for u in fleet {
        let there = others.iter().any(|(_, units)| units.iter().any(|x| x.eq_ignore_ascii_case(&u)));
        if there && !lines.iter().any(|(x, _)| x.eq_ignore_ascii_case(&u)) {
            lines.push((u, 0));
        }
    }
    let many = |n: usize| match n {
        0 => String::new(),
        1 => "1 line".into(),
        n => format!("{n} lines"),
    };
    let mut path = |unit: &str, n: usize, choices: Vec<String>| {
        if !choices.is_empty() {
            let place = if unit.is_empty() { String::new() } else { format!("unit: {unit}") };
            out.push(CaseSwap { part: "paths".into(), words: part_words("paths").into(), place, unit: unit.into(), now: many(n), choices });
        }
    };
    path("", lines.iter().map(|l| l.1).sum(), others.iter().map(|o| o.0.clone()).collect());
    for (unit, n) in &lines {
        path(unit, *n, others.iter().filter(|(_, u)| u.iter().any(|x| x.eq_ignore_ascii_case(unit))).map(|o| o.0.clone()).collect());
    }
    Ok(out)
}

fn other_paths(project: &Project, s: &Schedule) -> Option<Arc<Table>> {
    match &project.object(s.paths?)?.body {
        Body::Table(t) => Some(t.clone()),
        _ => None,
    }
}

/// The parts a case may write that a schedule keeps, the one it digs from first.
pub(super) fn kept_parts() -> impl Iterator<Item = &'static str> {
    std::iter::once("table").chain(SETUP_PARTS.into_iter().map(|(part, _)| part))
}
