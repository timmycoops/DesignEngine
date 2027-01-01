//! A scenario's last run as a table's formulas read it (the Build Plan's "Table calculations plan", TC3,
//! `docs/decisions/0152-the-schedule-on-any-row.md`): found by the scenario's id where it stands, never copied, and its
//! tasks put to the table's rows by the scheduled table's levels both have, each word as it's written, case aside. The
//! scheduled table itself matches leaf for leaf, one a level up takes all of its leaves' tasks, and a finer one shares its
//! leaf's. A blast is one task over several leaves and is on each of them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use zd_core::{AttrValue, Body, CalculatedColumn, ColumnValues, Object, ObjectId, Project, Table, runs_in, scenarios_in};
use zd_script::{NO_PLACE, RunParts, RunTask, RunTasks, ScheduleRun, TaskShares};
use zd_sched::periods::{level_column_in, level_said};

use crate::builtin::{BLAST_LEAVES_ATTRIBUTE, ran_on};
use crate::table_calc::ParameterLookup;
use crate::table_periods::Parts;

/// The scenario a formula reads by name.
pub(crate) fn scenario_called(project: &Project, name: &str) -> Result<ObjectId, String> {
    let scenarios = || project.objects().filter(|o| matches!(o.body, Body::Schedule(_)));
    let all: Vec<ObjectId> = scenarios().filter(|o| o.name == name).map(|o| o.id).collect();
    match all.as_slice() {
        [id] => Ok(*id),
        [] => {
            let names: Vec<&str> = scenarios().map(|o| o.name.as_str()).collect();
            let near = zd_script::did_you_mean(name, names.iter().copied());
            let has = if names.is_empty() { " (it has none yet)".into() } else if near.is_empty() { format!(" (it has {})", names.join(", ")) } else { near };
            Err(format!("can't read {name}'s last run: the project has no scenario of that name{has}"))
        }
        many => Err(format!("can't read {name}'s last run: the project has {} scenarios of that name, so rename one", many.len())),
    }
}

/// The last runs a table's formulas read, each put to its rows once however many of them read it.
#[derive(Default)]
pub(crate) struct Runs<'p> {
    /// Where the rows are the parts of a table's rows, those, and the table.
    parts: Option<(&'p Parts, &'p Table)>,
    read: RefCell<Vec<(ObjectId, Arc<ScheduleRun>)>>,
    /// What's to be said of them, once each: one not run yet, or run on the table as it was before.
    said: RefCell<Vec<String>>,
}

impl<'p> Runs<'p> {
    /// For formulas worked out on the parts of `whole`'s rows.
    pub fn on_parts(parts: &'p Parts, whole: &'p Table) -> Runs<'p> {
        Runs { parts: Some((parts, whole)), ..Default::default() }
    }

    pub fn of(&self, table: &Table, id: ObjectId, scenario: &Object, lookup: ParameterLookup<'_>) -> Result<Arc<ScheduleRun>, String> {
        if let Some((_, r)) = self.read.borrow().iter().find(|(i, _)| *i == id) {
            return Ok(r.clone());
        }
        let (run, said) = last_run(self.parts.map_or(table, |(_, whole)| whole), id, scenario, lookup)?;
        let run = Arc::new(match self.parts {
            None => run,
            Some((p, _)) => {
                let shares = if p.scenario == id { TaskShares::Split(p.split.clone()) } else { TaskShares::OfRow(p.share.clone()) };
                run.on_parts(RunParts { of: p.of.clone(), period: p.period.clone(), shares })
            }
        });
        self.read.borrow_mut().push((id, run.clone()));
        self.said.borrow_mut().extend(said);
        Ok(run)
    }

    pub fn into_said(self) -> Vec<String> {
        self.said.into_inner()
    }
}

/// The table a run scheduled and its levels, or the one its scenario schedules now where the run doesn't say.
fn scheduled(output: &Object, scenario: &Object, lookup: ParameterLookup<'_>) -> Option<Arc<Object>> {
    let ran = ran_on(&output.attributes).and_then(|(id, _)| ObjectId::parse(&id));
    let now = match &scenario.body {
        Body::Schedule(s) => s.table,
        _ => None,
    };
    ran.and_then(|id| lookup.held(id)).or_else(|| now.and_then(|id| lookup.held(id)))
}

/// A scenario's last run on this table's rows, and what's to be said of it.
fn last_run(table: &Table, id: ObjectId, scenario: &Object, lookup: ParameterLookup<'_>) -> Result<(ScheduleRun, Option<String>), String> {
    let name = &scenario.name;
    Ok(match run_on_rows(table, id, scenario, lookup)? {
        None => (ScheduleRun::not_run(name), Some(format!("{name} hasn't been run yet, so it has no dates"))),
        Some(r) => (ScheduleRun::new(name, r.revision, r.did, r.place_of, r.places, &r.placed, &r.elsewhere), r.said),
    })
}

/// A run's tasks put to a table's rows.
pub(crate) struct RunOnRows {
    /// Which run it is.
    revision: u32,
    pub did: RunTasks,
    /// Each row's place, or [`NO_PLACE`], and how many places there are.
    pub place_of: Vec<u32>,
    pub places: usize,
    /// Each place a task is on, by task; and whether a part of each is on no row of the table.
    pub placed: Vec<(u32, u32)>,
    pub elsewhere: Vec<bool>,
    /// That the table has changed since.
    pub said: Option<String>,
}

/// A scenario's last run put to this table's rows; none where it hasn't been run.
pub(crate) fn run_on_rows(table: &Table, id: ObjectId, scenario: &Object, lookup: ParameterLookup<'_>) -> Result<Option<RunOnRows>, String> {
    let name = &scenario.name;
    let Some(output) = lookup.run_of(id) else { return Ok(None) };
    let Body::Table(log) = &output.body else { return Err(format!("{}, the last run of {name}, isn't a table", output.name)) };
    let on = scheduled(&output, scenario, lookup);
    let of = on.as_ref().and_then(|o| if let Body::Table(t) = &o.body { Some(t.clone()) } else { None });
    let (did, levels) = (tasks_of(log), run_levels(log, of.as_deref()));
    let blasts = blast_leaves(&output);
    let (place_of, places, placed, elsewhere) = place(table, log, &levels, of.as_deref(), &blasts).ok_or_else(|| {
        format!("this table has none of the levels {name} is scheduled by ({}), so what was dug can't be put to its rows", levels.join(", "))
    })?;
    let stale = on.as_ref().zip(ran_on(&output.attributes)).is_some_and(|(o, (ran, revision))| {
        let now = if let Body::Schedule(s) = &scenario.body { s.table } else { None };
        now.is_some_and(|t| t.to_string() != ran) || !o.reads_as_at(revision)
    });
    let said = stale.then(|| format!("{} has changed since {name} last ran: run {name} again to match them", on.as_ref().map_or("the table it scheduled", |o| o.name.as_str())));
    Ok(Some(RunOnRows { revision: output.revision, did, place_of, places, placed, elsewhere, said }))
}

fn words<'a>(t: &'a Table, name: &str) -> &'a [Option<String>] {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => v,
        _ => &[],
    }
}

fn numbers<'a>(t: &'a Table, name: &str) -> &'a [Option<f64>] {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v,
        _ => &[],
    }
}

/// Words numbered in the order they come.
#[derive(Default)]
struct Numbered<'a> {
    at: HashMap<&'a str, u32>,
    names: Vec<String>,
}

impl<'a> Numbered<'a> {
    fn at(&mut self, w: &'a str) -> u32 {
        *self.at.entry(w).or_insert_with(|| {
            self.names.push(w.to_string());
            (self.names.len() - 1) as u32
        })
    }
}

/// A run's processes as its output has them, each a column of what it did.
pub(crate) fn run_processes(log: &Table) -> Vec<String> {
    log.columns.iter().filter_map(|c| c.name.strip_prefix("Done\\")).map(String::from).collect()
}

/// A run's tasks, a row of its output each.
pub(crate) fn tasks_of(log: &Table) -> RunTasks {
    let at = |v: &[Option<f64>], r: usize| v.get(r).copied().flatten().unwrap_or(0.0);
    let said = |v: &[Option<String>], r: usize| v.get(r).cloned().flatten().unwrap_or_default();
    let mut processes = Numbered::default();
    let names = run_processes(log);
    names.iter().for_each(|p| {
        processes.at(p);
    });
    let done: Vec<&[Option<f64>]> = names.iter().map(|p| numbers(log, &format!("Done\\{p}"))).collect();
    let mut units = Numbered::default();
    let (unit, process) = (words(log, "Unit"), words(log, "Process"));
    let (start, finish, hours) = (numbers(log, "Start hour"), numbers(log, "Finish hour"), numbers(log, "Hours"));
    let (start_words, finish_words) = (words(log, "Start"), words(log, "Finish"));
    let tasks = (0..log.rows())
        .map(|r| {
            let p = processes.at(process.get(r).and_then(|w| w.as_deref()).unwrap_or(""));
            RunTask {
                process: p,
                unit: units.at(unit.get(r).and_then(|w| w.as_deref()).unwrap_or("")),
                start: at(start, r),
                finish: at(finish, r),
                start_words: said(start_words, r),
                finish_words: said(finish_words, r),
                done: done.get(p as usize).map_or(0.0, |v| at(v, r)),
                hours: at(hours, r),
            }
        })
        .collect();
    RunTasks { measures: processes.names.iter().map(|p| log.column(&format!("Done\\{p}")).map_or(String::new(), |c| c.unit.clone())).collect(), processes: processes.names, units: units.names, tasks }
}

/// The levels a run's tasks are named by: the scheduled table's, where its output has them; every column of words between
/// the process and what was done, its groupings among them, where that table is gone.
fn run_levels(log: &Table, of: Option<&Table>) -> Vec<String> {
    let at = |name: &str| log.columns.iter().position(|c| c.name == name);
    let from = at("Process").map_or(0, |k| k + 1);
    let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from).max(from);
    let named: Vec<String> = log.columns[from..to].iter().map(|c| level_said(&c.name).to_string()).collect();
    let levels = of.map(zd_core::leaves::levels).unwrap_or_default();
    let kept: Vec<String> = named.iter().filter(|w| levels.iter().any(|l| l.eq_ignore_ascii_case(w))).cloned().collect();
    if kept.is_empty() { named } else { kept }
}

/// The leaves of each blast its joined words would say wrongly, by its row of the output: `B1+B2` on `U+M` where B2 has no
/// M. The words are by the run's levels, in their order.
fn blast_leaves(output: &Object) -> HashMap<u32, Vec<Vec<String>>> {
    match output.attributes.get(BLAST_LEAVES_ATTRIBUTE) {
        Some(AttrValue::Text(t)) => serde_json::from_str::<Vec<(u32, Vec<Vec<String>>)>>(t).unwrap_or_default().into_iter().collect(),
        _ => HashMap::new(),
    }
}

/// A word as it's matched: trimmed, its case aside.
fn as_matched(w: &str) -> String {
    let w = w.trim();
    if w.is_ascii() { w.to_ascii_lowercase() } else { w.to_lowercase() }
}

/// The places of a table on the levels shared with a run: a tuple of words each, its words numbered a level at a time.
#[derive(Default)]
struct Places {
    words: Vec<HashMap<String, u32>>,
    /// The place so far and the next level's word, to the place they make: one map a level.
    steps: Vec<HashMap<(u32, u32), u32>>,
}

impl Places {
    fn new(levels: usize) -> Places {
        Places { words: (0..levels).map(|_| HashMap::new()).collect(), steps: (0..levels).map(|_| HashMap::new()).collect() }
    }

    fn count(&self) -> usize {
        self.steps.last().map_or(0, HashMap::len)
    }
}

/// A table's rows by place; how many places there are; each place a task is on, by task; and whether a part of each is on
/// no row of the table.
type Placed = (Vec<u32>, usize, Vec<(u32, u32)>, Vec<bool>);

/// Puts a run's tasks to a table's rows by the levels both have; none where they share none.
fn place(table: &Table, log: &Table, levels: &[String], of: Option<&Table>, blasts: &HashMap<u32, Vec<Vec<String>>>) -> Option<Placed> {
    let shared: Vec<(usize, &ColumnValues, &[Option<String>])> = levels
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let theirs = words(log, &level_column_in(log, l));
            let ours = table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(l))?;
            (theirs.len() == log.rows()).then_some((k, &ours.values, theirs))
        })
        .collect();
    if shared.is_empty() {
        return None;
    }
    let mut places = Places::new(shared.len());
    // The table's own rows, a level at a time: rows beside each other mostly have the same word, so it's found once.
    let mut at = vec![0u32; table.rows()];
    let mut blank = vec![true; table.rows()];
    for (k, (_, ours, _)) in shared.iter().enumerate() {
        let (known, steps) = (&mut places.words[k], &mut places.steps[k]);
        let mut last: Option<(Option<&str>, f64, u32)> = None;
        for r in 0..table.rows() {
            let (w, x) = match ours {
                ColumnValues::Text(v) => (v[r].as_deref(), f64::NAN),
                ColumnValues::Number(v) => (None, v[r].unwrap_or(f64::NAN)),
            };
            let same = last.as_ref().filter(|(lw, lx, _)| *lw == w && (lx.to_bits() == x.to_bits())).map(|l| l.2);
            let word = same.unwrap_or_else(|| {
                let said = match w {
                    Some(w) => as_matched(w),
                    None if x.is_nan() => String::new(),
                    None => x.to_string(),
                };
                let next = known.len() as u32 + 1;
                // A blank is word 0, so it's told from any other.
                if said.is_empty() { 0 } else { *known.entry(said).or_insert(next) }
            });
            last = Some((w, x, word));
            blank[r] &= word == 0;
            let next = steps.len() as u32;
            at[r] = *steps.entry((at[r], word)).or_insert(next);
        }
    }
    (0..table.rows()).filter(|&r| blank[r]).for_each(|r| at[r] = NO_PLACE);

    // The run's tasks. A blast's words are joined: `B1+B2` is both, unless a block is called that.
    let scheduled: RefCell<HashMap<usize, std::collections::HashSet<String>>> = RefCell::default();
    let a_name = |k: usize, w: &str| {
        places.words[k].contains_key(w)
            || scheduled.borrow_mut().entry(k).or_insert_with(|| of.map(|t| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&levels[shared[k].0])).map_or(&[][..], |c| words(t, &c.name)).iter().flatten().map(|w| as_matched(w)).collect()).unwrap_or_default()).contains(w)
    };
    let number = |k: usize, w: &str| if w.is_empty() { Some(0) } else { places.words[k].get(w).copied() };
    let (mut on, mut elsewhere) = (Vec::with_capacity(log.rows()), vec![false; log.rows()]);
    type Last<'w> = Option<(&'w Option<String>, Vec<Option<u32>>)>;
    let mut lasts: Vec<Last<'_>> = vec![None; shared.len()];
    for t in 0..log.rows() {
        let mut found: Vec<u32> = Vec::new();
        let mut put = |leaf: &mut dyn Iterator<Item = Option<u32>>| {
            let mut so_far = Some(0u32);
            for (k, w) in leaf.enumerate() {
                so_far = so_far.zip(w).and_then(|key| places.steps[k].get(&key).copied());
            }
            match so_far {
                Some(p) if !found.contains(&p) => found.push(p),
                Some(_) => {}
                None => elsewhere[t] = true,
            }
        };
        if let Some(leaves) = blasts.get(&(t as u32)).filter(|l| l.iter().all(|w| w.len() == levels.len())) {
            for leaf in leaves {
                put(&mut shared.iter().enumerate().map(|(k, (level, ..))| number(k, &as_matched(&leaf[*level]))));
            }
        } else {
            for (k, (.., theirs)) in shared.iter().enumerate() {
                let w = &theirs[t];
                if lasts[k].as_ref().is_none_or(|(l, _)| *l != w) {
                    let parts = parts_of(&as_matched(w.as_deref().unwrap_or("")), &|w| a_name(k, w));
                    lasts[k] = Some((w, parts.iter().map(|w| number(k, w)).collect()));
                }
            }
            let each: Vec<&[Option<u32>]> = lasts.iter().map(|l| l.as_ref().map_or(&[][..], |(_, p)| p.as_slice())).collect();
            // Every pairing of them, turned as a clock is, the last level fastest.
            let mut turn = vec![0usize; each.len()];
            'every: loop {
                put(&mut turn.iter().zip(&each).map(|(&i, p)| p[i]));
                for k in (0..turn.len()).rev() {
                    turn[k] += 1;
                    if turn[k] < each[k].len() {
                        continue 'every;
                    }
                    turn[k] = 0;
                }
                break;
            }
        }
        on.extend(found.into_iter().map(|p| (p, t as u32)));
    }
    Some((at, places.count(), on, elsewhere))
}

/// A task's word at a level as the words it joins: itself where it's a name, else its parts between each `+`, the longest
/// that are names taken whole.
fn parts_of(w: &str, a_name: &dyn Fn(&str) -> bool) -> Vec<String> {
    if !w.contains('+') || a_name(w) {
        return vec![w.to_string()];
    }
    let parts: Vec<&str> = w.split('+').collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < parts.len() {
        let end = (i + 1..=parts.len()).rev().find(|&j| j == i + 1 || a_name(&parts[i..j].join("+"))).expect("one at least");
        out.push(parts[i..end].join("+").trim().to_string());
        i = end;
    }
    out
}

/// A scenario a formula may read, as the forms and the editor's completions offer it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ScenarioToRead {
    pub id: ObjectId,
    pub name: String,
    /// Which run is its last, as its output has it; none where it hasn't been run.
    pub run: Option<u32>,
    /// Its processes and what each is measured in: its last run's, then any put in its processes table since, by the
    /// field each digs.
    pub processes: Vec<(String, String)>,
    /// The table it schedules, and its last run's output: what a table is split by first, by month (decision 0153).
    pub table: Option<ObjectId>,
    pub output: Option<ObjectId>,
}

/// Every scenario of the project, for a formula to read the last run of, in the project's order.
pub fn scenarios_to_read(project: &Project) -> Vec<ScenarioToRead> {
    let of = |o: &Object| {
        let run = crate::table_calc::ReadById::run_of(project, o.id);
        let mut processes: Vec<(String, String)> = match run.as_ref().map(|o| &o.body) {
            Some(Body::Table(log)) => log.columns.iter().filter_map(|c| Some((c.name.strip_prefix("Done\\")?.to_string(), c.unit.clone()))).collect(),
            _ => Vec::new(),
        };
        for p in processes_set_up(o, project) {
            if !processes.iter().any(|(q, _)| q.trim().eq_ignore_ascii_case(p.trim())) {
                let unit = measured_in(o, &p, project);
                processes.push((p, unit));
            }
        }
        let table = if let Body::Schedule(s) = &o.body { s.table } else { None };
        ScenarioToRead { id: o.id, name: o.name.clone(), run: run.as_ref().map(|o| o.revision), processes, table, output: run.map(|o| o.id) }
    };
    project.objects().filter(|o| matches!(o.body, Body::Schedule(_))).map(|o| of(o)).collect()
}

/// What a process that hasn't been run is measured in: the unit of the field its row names, on the table scheduled; ""
/// where that isn't there or has none.
fn measured_in(scenario: &Object, process: &str, project: &Project) -> String {
    let Body::Schedule(s) = &scenario.body else { return String::new() };
    let table = |id: Option<ObjectId>| match id.and_then(|id| project.object(id)).map(|o| &o.body) {
        Some(Body::Table(t)) => Some(t),
        _ => None,
    };
    let column = |t: &Table, name: &str| t.columns.iter().find(|c| c.name.trim().eq_ignore_ascii_case(name)).map(|c| words(t, &c.name).to_vec());
    let field = table(s.processes).and_then(|t| {
        let row = column(t, "process")?.iter().position(|p| p.as_deref().is_some_and(|p| p.trim().eq_ignore_ascii_case(process.trim())))?;
        column(t, "field")?.get(row).cloned().flatten()
    });
    let of = field.and_then(|f| table(s.table)?.columns.iter().find(|c| c.name.trim().eq_ignore_ascii_case(f.trim())).map(|c| c.unit.clone()));
    of.unwrap_or_default()
}

/// The processes in a scenario's own table of them.
fn processes_set_up(scenario: &Object, lookup: ParameterLookup<'_>) -> Vec<String> {
    let Body::Schedule(s) = &scenario.body else { return Vec::new() };
    match s.processes.and_then(|t| lookup.held(t)).as_ref().map(|o| &o.body) {
        Some(Body::Table(t)) => t.columns.iter().find(|c| c.name.trim().eq_ignore_ascii_case("process")).map(|c| words(t, &c.name).iter().flatten().cloned().collect()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The processes a formula names that its scenario has none of, each with why and its line: neither in its last run nor in
/// its processes table, where it may have been put since.
pub(crate) fn processes_not_there(c: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for asked in runs_in(&c.script).iter().filter(|r| !r.processes.is_empty()) {
        let Some(name) = &asked.scenario else { continue };
        let scenario = scenarios_of(c).find(|(n, _)| *n == name).and_then(|(_, id)| lookup.held(id).map(|o| (id, o)));
        let Some((id, o)) = scenario else { continue };
        let mut there = match lookup.run_of(id).as_ref().map(|o| &o.body) {
            Some(Body::Table(log)) => run_processes(log),
            _ => Vec::new(),
        };
        there.extend(processes_set_up(&o, lookup));
        for p in asked.processes.iter().filter(|p| !there.iter().any(|t| t.trim().eq_ignore_ascii_case(p.trim()))) {
            let near = zd_script::did_you_mean(p, there.iter().map(String::as_str));
            out.push((format!("{name} has no process {p}{near}"), asked.line));
        }
    }
    out
}

/// The scenarios a column's formula reads, as it names them, bound when it was put on.
fn scenarios_of(c: &CalculatedColumn) -> impl Iterator<Item = (&str, ObjectId)> {
    let names = scenarios_in(&c.script);
    // One of a table's name too: the tables are bound first.
    names.into_iter().filter_map(|n| c.lookup_names.iter().rposition(|l| *l == n)).map(|k| (c.lookup_names[k].as_str(), c.lookups[k]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `B1+B2` is two blocks; where one is called `North+South`, it's one, among others too.
    #[test]
    fn joined_words_are_the_names_they_join() {
        let none = |_: &str| false;
        assert_eq!(parts_of("b1", &none), ["b1"]);
        assert_eq!(parts_of("b1+b2", &none), ["b1", "b2"]);
        let named = |w: &str| w == "north+south" || w == "east";
        assert_eq!(parts_of("north+south", &named), ["north+south"]);
        assert_eq!(parts_of("east+north+south+west", &named), ["east", "north+south", "west"]);
    }
}
