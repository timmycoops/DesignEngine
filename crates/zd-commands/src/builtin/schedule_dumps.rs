//! What the Dumps page reads (decision 0139, DH2): what each line of where waste goes sends, what each release opens, the
//! waste no line sends; what the last run put where by period, the room open at the end of each and why a dump block wasn't
//! used; every dump one digger could have used at an hour, with why each of the rest was shut; and the dumps rising, for
//! Play. Nothing is written.

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use zd_core::{AttrValue, Body, Object, ObjectId, Project, Table};
use zd_sched::calendar::when;
use zd_sched::dumps::{DUMP_ROW, LOOSE, RanDumps, STOOD, Sent, Shut};
use zd_sched::periods::PeriodKind;
use zd_sched::{Timeline, where_tasks};

use super::schedule::{DUMPS_TABLE, NOWHERE_ATTRIBUTE};
use super::schedule_held::SetupCache;
use super::schedule_path_tasks::{Dug, changed_since};
use super::schedule_results::{RunRead, numbers, output_of, result_tables, run_read, words};
use super::schedule_setup::{RampLineView, checked_as_is, checked_setup, table_solids};

/// Dumps drawn apart, the rest together: as many as can be told apart by colour.
const GROUPS: usize = 5;
/// How many of a release's places are said in words.
const PLACES: usize = 3;
/// Hours within which one thing is at the same time as another.
const SAME: f64 = 1e-6;

/// The Dumps page of a scenario, beyond its tables.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DumpsPageView {
    /// Whether its dumps, lines and releases read; the check says why not.
    pub read: bool,
    pub levels: Vec<String>,
    pub blocks: usize,
    /// The cubes they hold and the field that says so, and the cubes the waste sent to them makes.
    pub room: f64,
    pub room_field: String,
    pub needs: f64,
    pub lines: Vec<TipLineView>,
    pub unsent: Vec<UnsentView>,
    pub releases: Vec<DumpReleaseView>,
    /// Dump blocks no release holds.
    pub unheld: usize,
    /// The cubes of room over the last ramps, never filled; and a way up for a new ramp that fits these dumps, none where they have
    /// no strips of blocks of lifts or too few blocks for a lift each.
    pub over_ramps: f64,
    pub ramp_up: Option<String>,
    /// The dumps with a place of their own name in the pit, for a release to pair; none where there are none.
    pub pairs: Option<DumpPairs>,
    pub run: Option<DumpsRunView>,
    /// What has changed since the run, none where it's as it ran or hasn't been run.
    pub stale: Option<String>,
}

/// The dumps a release may pair with the pit by name: the level, and which in filter words, empty where it's every one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DumpPairs {
    pub level: String,
    pub dumps: String,
}

/// The dumps named as a place in the pit is, by their strip where both tables have one, else by the first level they share.
fn pairs(pit: &Table, dumps: &Table) -> Option<DumpPairs> {
    let (own, theirs) = (dumps.level_names(), pit.level_names());
    let shared = |k: &usize| theirs.iter().position(|l| l.eq_ignore_ascii_case(&own[*k]));
    let mut levels: Vec<usize> = (0..own.len()).filter(|k| shared(k).is_some()).collect();
    levels.sort_by_key(|&k| !own[k].to_lowercase().contains("strip"));
    let k = *levels.first()?;
    let there: HashSet<String> = pit.level_words()[shared(&k)?].iter().map(|w| w.trim().to_lowercase()).collect();
    let mut seen = HashSet::new();
    let words: Vec<String> = dumps.level_words()[k].iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty() && seen.insert(w.clone())).collect();
    let has: Vec<bool> = words.iter().map(|w| there.contains(&w.to_lowercase())).collect();
    if !has.contains(&true) {
        return None;
    }
    let level = own[k].to_lowercase();
    if !has.contains(&false) {
        return Some(DumpPairs { level, dumps: String::new() });
    }
    // Those side by side in the dumps table as a span, unless a name has a dash of its own.
    let spans = !words.iter().any(|w| w.contains('-'));
    let mut said: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let mut to = at;
        while spans && has[at] && to + 1 < words.len() && has[to + 1] {
            to += 1;
        }
        if has[at] {
            said.push(if to > at { format!("{}-{}", words[at], words[to]) } else { words[at].clone() });
        }
        at = to + 1;
    }
    Some(DumpPairs { dumps: format!("{level}: {}", said.join(", ")), level })
}

/// What a line of where waste goes sends, and to how much room.
#[derive(Debug, Clone, Serialize)]
pub struct TipLineView {
    /// Its row in the table, from 1.
    pub row: usize,
    /// The tasks it fits, and those no line above it does with their BCM and the cubes they make.
    pub tasks: usize,
    pub first: usize,
    pub bcm: f64,
    pub loose: f64,
    pub blocks: usize,
    pub room: f64,
}

/// Waste of a process no line sends anywhere.
#[derive(Debug, Clone, Serialize)]
pub struct UnsentView {
    pub process: String,
    pub tasks: usize,
    pub bcm: f64,
    /// Where it is in filter words, for a line's `where`; none where words can't say it.
    pub place: Option<String>,
}

/// What a releases row opens and waits for.
#[derive(Debug, Clone, Serialize)]
pub struct DumpReleaseView {
    pub row: usize,
    pub blocks: usize,
    pub tasks: usize,
    pub dumps: usize,
    pub places: usize,
    /// The first few places it opens, and what each waits for.
    pub said: Vec<(String, String)>,
    /// What it leaves open where it's a ramp up the dumps (0142).
    pub ramp: Option<RampLineView>,
}

/// What the last run did with its dumps.
#[derive(Debug, Clone, Serialize)]
pub struct DumpsRunView {
    pub end: String,
    /// The dumps told apart, by the first level that tells them apart.
    pub groups: Vec<String>,
    /// That level, whose legend has their colours (decision 0140).
    pub level: String,
    pub units: Vec<String>,
    /// Which of them sent any to a dump, and the operating hours each waited for trucks.
    pub tippers: Vec<u32>,
    pub waited: Vec<f64>,
    /// Its first day and its last clock hour from it.
    pub start: String,
    pub end_hour: f64,
    /// By month, quarter and year.
    pub periods: Vec<DumpPeriodsView>,
    pub blocks: DumpBlocksView,
    /// Waste left because there was nowhere to tip it: tasks and BCM; none for a run from before it was kept.
    pub nowhere: Option<(usize, f64)>,
}

/// A run's tipping cut into periods.
#[derive(Debug, Clone, Serialize)]
pub struct DumpPeriodsView {
    pub what: &'static str,
    pub labels: Vec<String>,
    /// The BCM dug to each dump and the cubes it made: `[group][period]`.
    pub bcm: Vec<Vec<f64>>,
    pub loose: Vec<Vec<f64>>,
    /// The cubes of room in the dump blocks open at each period's end, after what's in them.
    pub open: Vec<f64>,
    /// Operating hours each unit stood with nowhere to tip, in the period it could tip again: `[unit][period]`.
    pub stood: Vec<Vec<f64>>,
}

/// Every dump block as the run left it, a column each in the dumps table's order; a time not reached is empty.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DumpBlocksView {
    pub name: Vec<String>,
    pub group: Vec<u32>,
    pub room: Vec<f64>,
    pub loose: Vec<f64>,
    pub opened: Vec<String>,
    pub first: Vec<String>,
    pub last: Vec<String>,
    pub full: Vec<String>,
    /// Why nothing went in it.
    pub why: Vec<String>,
}

/// The table of dumps a scenario's waste goes to.
fn dumps_table<'a>(project: &'a Project, schedule: &Object) -> Option<&'a Table> {
    let Body::Schedule(s) = &schedule.body else { return None };
    match &project.object(s.dumps?)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

/// The table a scenario's run left of how its dumps filled; none where it had none.
pub(super) fn filled_of<'a>(project: &'a Project, schedule: &str) -> Option<(&'a Object, &'a Table)> {
    let id = result_tables(project.objects(), schedule).into_iter().find(|r| r.what == DUMPS_TABLE)?.id;
    let o = project.object(id)?;
    if let Body::Table(t) = &o.body { Some((&**o, &**t)) } else { None }
}

/// A column of the filled table that says how a block filled, whatever the dumps' levels are called.
fn fill_column(filled: &Table, name: &str) -> String {
    zd_sched::dumps::fill_column(&filled.level_names(), name)
}

pub(super) fn fill_numbers(filled: &Table, name: &str) -> Vec<f64> {
    numbers(filled, &fill_column(filled, name))
}

pub(super) fn fill_words(filled: &Table, name: &str) -> Vec<String> {
    words(filled, &fill_column(filled, name))
}

/// Each dump block's words, a row of the filled table each.
pub(super) fn block_rows(filled: &Table) -> Vec<Vec<String>> {
    let by_level = filled.level_words();
    (0..filled.rows()).map(|r| by_level.iter().map(|l| l[r].trim().to_string()).collect()).collect()
}

fn joined(words: &[String]) -> String {
    words.iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ")
}

/// The first level that tells some places apart, else the top one.
pub(super) fn tells_apart(rows: &[Vec<String>]) -> usize {
    (0..rows.first().map_or(0, Vec::len)).find(|&k| rows.iter().any(|w| w[k] != rows[0][k])).unwrap_or(0)
}

/// The dumps told apart by the first level that does: those that took the most by name, in the
/// table's order, and the rest as one; with each block's.
pub(super) fn grouped(rows: &[Vec<String>], loose: &[f64]) -> (Vec<String>, Vec<u32>) {
    let level = tells_apart(rows);
    let mut names: Vec<(&str, f64)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (w, x) in rows.iter().zip(loose) {
        let k = *at.entry(&w[level]).or_insert_with(|| {
            names.push((&w[level], 0.0));
            names.len() - 1
        });
        names[k].1 += x;
    }
    let mut by_most: Vec<usize> = (0..names.len()).collect();
    by_most.sort_by(|a, b| names[*b].1.total_cmp(&names[*a].1).then(a.cmp(b)));
    let few = names.len() <= GROUPS;
    let mut kept: Vec<usize> = by_most.into_iter().take(if few { names.len() } else { GROUPS }).collect();
    kept.sort_unstable();
    let mut said: Vec<String> = kept.iter().map(|&k| names[k].0.to_string()).collect();
    if !few {
        said.push(match names.len() - GROUPS { 1 => "1 other".into(), n => format!("{n} others") });
    }
    let group = rows.iter().map(|w| kept.iter().position(|&k| k == at[w[level].as_str()]).unwrap_or(kept.len()) as u32).collect();
    (said, group)
}

/// A time the filled table has to the minute, in clock hours.
pub(super) fn hour_of(said: &str, start: NaiveDate) -> Option<f64> {
    let at = NaiveDateTime::parse_from_str(said, "%Y-%m-%d %H:%M").ok()?;
    Some((at - start.and_hms_opt(0, 0, 0)?).num_minutes() as f64 / 60.0)
}

fn ran(project: &Project, run: &RunRead<'_>, name: &str) -> Option<DumpsRunView> {
    let (o, filled) = filled_of(project, name)?;
    let Body::Table(log) = &run.output.body else { return None };
    let rows = block_rows(filled);
    let blocks = DumpBlocksView {
        name: rows.iter().map(|w| joined(w)).collect(),
        room: fill_numbers(filled, "Room"),
        loose: fill_numbers(filled, "Tipped"),
        opened: fill_words(filled, "Opened"),
        first: fill_words(filled, "First load"),
        last: fill_words(filled, "Last load"),
        full: fill_words(filled, "Full"),
        why: fill_words(filled, "Why"),
        ..DumpBlocksView::default()
    };
    let (groups, group) = grouped(&rows, &blocks.loose);
    let to: Vec<Option<usize>> = numbers(log, DUMP_ROW).iter().map(|r| (*r as usize).checked_sub(1).filter(|b| *b < rows.len())).collect();
    let loose = numbers(log, LOOSE);
    // A set for each dump's BCM, then one for each dump's cubes.
    let n = groups.len();
    let mut amounts = vec![vec![0.0; to.len()]; 2 * n];
    for (r, b) in to.iter().enumerate().filter_map(|(r, b)| b.map(|b| (r, b))) {
        amounts[group[b] as usize][r] = run.tasks.done[r];
        amounts[n + group[b] as usize][r] = loose[r];
    }
    let start = run.first?;
    let mut waited = vec![0.0; run.units.len()];
    let mut tips = vec![false; run.units.len()];
    for (r, h) in numbers(log, zd_sched::trucks::WAITED).into_iter().enumerate() {
        waited[run.tasks.unit[r] as usize] += h;
        tips[run.tasks.unit[r] as usize] |= to[r].is_some();
    }
    let opened: Vec<Option<f64>> = blocks.opened.iter().map(|w| hour_of(w, start)).collect();
    let stood = numbers(log, STOOD);
    let line = Timeline { start };
    let periods = [("month", PeriodKind::Month), ("quarter", PeriodKind::Quarter), ("year", PeriodKind::Year)].map(|(what, kind)| {
        let p = zd_sched::kind_edges(kind, &line, run.end_hour);
        let mut bcm = zd_sched::cut_amounts(run.spans(), &amounts, &p.edges, &run.clocks);
        let loose = bcm.split_off(n);
        let mut open = vec![0.0; p.edges.len()];
        let mut tipped = 0.0;
        for (k, open) in open.iter_mut().enumerate() {
            tipped += loose.iter().map(|g| g[k]).sum::<f64>();
            let end = p.ends[k].min(run.end_hour);
            let room: f64 = opened.iter().zip(&blocks.room).filter(|(o, _)| o.is_some_and(|o| o <= end + SAME)).map(|(_, r)| r).sum();
            *open = (room - tipped).max(0.0);
        }
        let mut hours = vec![vec![0.0; p.edges.len()]; run.units.len()];
        for (r, h) in stood.iter().enumerate().filter(|(_, h)| **h > 0.0) {
            hours[run.tasks.unit[r] as usize][p.edges.partition_point(|e| *e <= run.tasks.start[r]).max(1) - 1] += h;
        }
        DumpPeriodsView { what, labels: p.labels, bcm, loose, open, stood: hours }
    });
    let nowhere = match o.attributes.get(NOWHERE_ATTRIBUTE) {
        Some(AttrValue::Text(w)) => w.split_once('\t').and_then(|(n, x)| Some((n.parse().ok()?, x.parse().ok()?))),
        _ => None,
    };
    let level = filled.level_names().into_iter().nth(tells_apart(&rows)).unwrap_or_default();
    Some(DumpsRunView { end: run.end.clone(), groups, level, units: run.units.clone(), tippers: (0..tips.len()).filter(|&u| tips[u]).map(|u| u as u32).collect(), waited, start: start.to_string(), end_hour: run.end_hour, periods: periods.into(), blocks: DumpBlocksView { group, ..blocks }, nowhere })
}

/// What a scenario's Dumps page shows, whether or not its check passes. Refused where a part it needs isn't picked.
pub fn schedule_dumps_page(held: &SetupCache, project: &Project, id: ObjectId) -> Result<DumpsPageView, String> {
    let (o, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let run = match filled_of(project, &o.name) {
        Some(_) => run_read(Some(held), project, id)?.and_then(|r| ran(project, &r, &o.name)),
        None => None,
    };
    let Some(ready) = &checked.check.prepared else { return Ok(DumpsPageView { run, ..DumpsPageView::default() }) };
    let plan = &*ready.plan;
    let units: Vec<String> = ready.fleet.units.iter().map(|u| u.name.clone()).collect();
    let stale = output_of(project, &o.name).filter(|_| !units.is_empty()).and_then(|(x, _)| changed_since(project, o, x, table_object, &ready.reach, &units, 0));
    let Some(d) = ready.dumps.as_deref() else { return Ok(DumpsPageView { run, stale, ..DumpsPageView::default() }) };
    let (needs, room) = d.needs(plan);
    let unsent = d.unsent(plan).into_iter().map(|u| UnsentView { process: plan.processes[u.process].name.clone(), tasks: u.tasks.len(), bcm: u.bcm, place: where_tasks(&t, plan, &u.tasks) });
    Ok(DumpsPageView {
        read: true,
        levels: d.levels.clone(),
        blocks: d.words.len(),
        room,
        room_field: d.room_field.clone(),
        needs,
        lines: d.line_fits(plan).into_iter().map(|l| TipLineView { row: l.row, tasks: l.tasks, first: l.first, bcm: l.bcm, loose: l.loose, blocks: l.blocks, room: l.room }).collect(),
        unsent: unsent.collect(),
        releases: d.release_opens(plan, PLACES).into_iter().map(|r| DumpReleaseView { row: r.row, blocks: r.blocks, tasks: r.tasks, dumps: r.dumps, places: r.places, ramp: d.ramps().lines.iter().find(|l| l.rule == r.row).map(RampLineView::from), said: r.said }).collect(),
        unheld: d.unheld(),
        over_ramps: d.over_ramps(),
        ramp_up: dumps_table(project, o).and_then(zd_sched::dumps::ramp_that_fits),
        pairs: dumps_table(project, o).and_then(|dumps| pairs(&t, dumps)),
        run,
        stale,
    })
}

/// Where a unit could tip at an hour of the last run: as the load it was on then was sent, or as it stood.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DumpChoicesView {
    pub unit: String,
    /// The hour it's read at, `2027-03-14 06:00`, and what it was digging; empty where it digs nothing more.
    pub at: String,
    pub task: String,
    /// Whether it was standing with nowhere to tip.
    pub standing: bool,
    /// How many of the dump blocks its lines let it use were open, and how many weren't.
    pub open: usize,
    pub shut: usize,
    /// The one used, then the nearest of the open ones, then the nearest of the rest.
    pub choices: Vec<DumpChoiceView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DumpChoiceView {
    pub dump: String,
    /// The first line of where waste goes that lets it, from 1.
    pub line: usize,
    /// Minutes a truck cycle there, where it's known, and the cubes of room left.
    pub minutes: Option<f64>,
    pub left: f64,
    /// `used`, `open`, `shut`, or `off` where it's open and its line isn't on that day.
    pub state: &'static str,
    /// Why it's shut or off.
    pub why: Option<String>,
}

/// Every dump a unit's lines let it use at clock hour `hour` of the last run, `most` of the open ones and of the rest.
/// Refused while the check doesn't pass, before a run, and once the run is old: its dumps would be another setup's.
pub fn schedule_dump_choices(held: &SetupCache, project: &Project, id: ObjectId, unit: &str, hour: f64, most: usize) -> Result<DumpChoicesView, String> {
    let (o, table_object, _, ready) = checked_setup(held, project, id)?;
    let (plan, fleet) = (&*ready.plan, &*ready.fleet);
    let d = ready.dumps.as_deref().ok_or_else(|| format!("{} has no dumps", o.name))?;
    let u = fleet.units.iter().position(|x| x.name.eq_ignore_ascii_case(unit.trim())).ok_or_else(|| format!("{} has no unit {unit}", o.name))?;
    let (output, log) = output_of(project, &o.name).ok_or_else(|| format!("{} hasn't been run", o.name))?;
    let units: Vec<String> = fleet.units.iter().map(|u| u.name.clone()).collect();
    if let Some(changed) = changed_since(project, o, output, table_object, &ready.reach, &units, u) {
        return Err(format!("{changed}: run it again to see where it could tip"));
    }
    let dug = Dug::read(log, plan).ok_or_else(|| format!("{}'s output isn't one the app can read back", o.name))?;
    let (start, finish) = (numbers(log, "Start hour"), numbers(log, "Finish hour"));
    let (log_units, to, loose) = (words(log, "Unit"), numbers(log, DUMP_ROW), numbers(log, LOOSE));
    let mine = (0..log.rows()).filter(|&r| to[r] > 0.0 && log_units[r] == fleet.units[u].name && finish[r] > hour);
    let Some(r) = mine.min_by(|a, b| start[*a].total_cmp(&start[*b])) else {
        return Ok(DumpChoicesView { unit: fleet.units[u].name.clone(), at: when(ready.line.at(hour)), ..DumpChoicesView::default() });
    };
    // Between its loads it's standing for a dump, or it was on something else: as its next was sent.
    let standing = start[r] > hour && numbers(log, STOOD)[r] > 0.0 && !(0..log.rows()).any(|x| log_units[x] == log_units[r] && start[x] <= hour && finish[x] > hour);
    let at = if standing { hour } else { start[r] };

    // One dug in part never opened anything.
    let mut ran = RanDumps { finished: dug.finished(log, plan), full: vec![None; d.room.len()] };
    let task = (0..plan.tasks.len()).find(|&t| dug.rows(plan, t) == Some(dug.of_row(r))).ok_or("what it was digging isn't among the schedule's tasks now: run it again")?;
    let (mut taken, mut tipped, mut last) = (vec![0.0; d.room.len()], vec![0.0; d.room.len()], vec![0.0f64; d.room.len()]);
    for x in (0..log.rows()).filter(|&x| to[x] > 0.0) {
        let b = to[x] as usize - 1;
        tipped[b] += loose[x];
        last[b] = last[b].max(finish[x]);
        if start[x] < at || start[x] == at && x < r {
            taken[b] += loose[x];
        }
    }
    for (b, full) in ran.full.iter_mut().enumerate() {
        *full = (tipped[b] > 0.0 && tipped[b] >= d.room[b] * (1.0 - 1e-9)).then(|| last[b]);
    }

    let used = (!standing).then(|| to[r] as usize - 1);
    let all = d.choices(plan, ready.haulage.as_deref(), &ran, &taken, Sent { unit: u, task, at });
    let state = |c: &zd_sched::dumps::Choice| match c.shut {
        _ if Some(c.block) == used => "used",
        None if c.on => "open",
        None => "off",
        Some(_) => "shut",
    };
    let mut choices: Vec<DumpChoiceView> = Vec::new();
    let (mut open, mut shut) = (0, 0);
    for states in [["used", "open"], ["shut", "off"]] {
        let mut of: Vec<_> = all.iter().filter(|c| states.contains(&state(c))).collect();
        *if states[0] == "used" { &mut open } else { &mut shut } = of.len();
        // The one used, then the nearest; those alike as they'd be tried.
        of.sort_by(|a, b| (state(a) != "used").cmp(&(state(b) != "used")).then(a.minutes.unwrap_or(f64::INFINITY).total_cmp(&b.minutes.unwrap_or(f64::INFINITY))));
        choices.extend(of.into_iter().take(most).map(|c| DumpChoiceView {
            dump: d.block_words(c.block),
            line: c.row,
            minutes: c.minutes,
            left: c.left,
            state: state(c),
            why: match (&c.shut, state(c)) {
                (_, "used") => None,
                (Some(Shut::Full), _) if c.left > 0.0 && ran.full[c.block].is_none_or(|f| f > at) => Some("Full once the loads on their way are in".into()),
                (Some(s), _) => Some(d.shut_words(plan, s)),
                (None, "off") => Some(format!("Row {} isn't on that day", c.row)),
                (None, _) => None,
            },
        }));
    }
    Ok(DumpChoicesView { unit: fleet.units[u].name.clone(), at: when(ready.line.at(at)), task: plan.task_words(task), standing, open, shut, choices })
}

/// What each row of a run's output did, in its process's unit.
pub(super) fn done_of(log: &Table) -> Vec<f64> {
    let mut out = vec![0.0; log.rows()];
    for c in log.columns.iter().filter(|c| c.name.starts_with("Done\\")) {
        out.iter_mut().zip(numbers(log, &c.name)).for_each(|(o, x)| *o += x);
    }
    out
}

/// The dumps rising over the last run, for Play: the dumps table's solids, and what went in each block.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DumpRiseView {
    /// Each solid's id and its dump block, by its place in the dumps table; and the layers they're on.
    pub ids: Vec<ObjectId>,
    pub block: Vec<u32>,
    pub layers: Vec<String>,
    /// The run's units, and a row a load: its dump block, the unit that sent it, its first and last clock hour, and the part
    /// of the block's room it filled.
    pub units: Vec<String>,
    pub to: Vec<u32>,
    pub unit: Vec<u32>,
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    pub share: Vec<f64>,
}

/// A scenario's dumps rising over its last run; empty where it tipped nothing or its dumps have no solids.
pub fn schedule_dump_rise(project: &Project, id: ObjectId) -> Result<DumpRiseView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let table = s.dumps.and_then(|t| project.object(t)).and_then(|o| if let Body::Table(t) = &o.body { Some((o, t)) } else { None });
    let (Some((object, t)), Some((_, filled)), Some((_, log))) = (table, filled_of(project, &o.name), output_of(project, &o.name)) else { return Ok(DumpRiseView::default()) };
    Ok(rise(project, object, t, filled, log))
}

/// As [`schedule_dump_rise`], from a run's two tables.
fn rise(project: &Project, object: &Object, t: &Table, filled: &Table, log: &Table) -> DumpRiseView {
    let mut out = DumpRiseView::default();
    for (solid, block) in table_solids(project, object, t, &filled.level_names(), &block_rows(filled)) {
        out.ids.push(solid);
        out.block.push(block as u32);
        let layer = project.object(solid).map(|o| o.layer.to_string()).unwrap_or_default();
        if !out.layers.contains(&layer) {
            out.layers.push(layer);
        }
    }
    let room = fill_numbers(filled, "Room");
    let (to, loose) = (numbers(log, DUMP_ROW), numbers(log, LOOSE));
    let (start, finish) = (numbers(log, "Start hour"), numbers(log, "Finish hour"));
    let by = words(log, "Unit");
    let mut unit_of: HashMap<&str, u32> = HashMap::new();
    for r in 0..log.rows() {
        let Some(b) = (to[r] as usize).checked_sub(1).filter(|b| room.get(*b).is_some_and(|x| *x > 0.0)) else { continue };
        let unit = *unit_of.entry(by[r].as_str()).or_insert_with(|| {
            out.units.push(by[r].clone());
            out.units.len() as u32 - 1
        });
        out.to.push(b as u32);
        out.unit.push(unit);
        out.start.push(start[r]);
        out.finish.push(finish[r]);
        out.share.push(loose[r] / room[b]);
    }
    out
}
