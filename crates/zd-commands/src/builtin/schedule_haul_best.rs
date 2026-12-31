//! How close the last run's hauls were to the best they could be (decision 0139, DH6): for each month, the least truck time its
//! own loads could have taken with the dumps open then, and where the best sends them instead. A run short enough is
//! shared over all of it at once too, where a load may give up room for one months later. Nothing is written.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use zd_core::{Body, ObjectId, Project};
use zd_sched::Timeline;
use zd_sched::blend_highs::Highs;
use zd_sched::dumps::{DUMP_ROW, LOOSE};
use zd_sched::haul_best::{Best, Hauled, Offers};
use zd_sched::periods::PeriodKind;
use zd_sched::trucks::HOURS;

use super::schedule_dumps::{block_rows, fill_words, filled_of, hour_of, tells_apart};
use super::schedule_held::SetupCache;
use super::schedule_path_tasks::{Dug, changed_since};
use super::schedule_results::{numbers, run_read};
use super::schedule_setup::checked_setup;

/// Loads a whole run is shared at once up to: seconds, and past it minutes.
pub const AT_ONCE: usize = 5_000;
/// Moves listed.
const LISTED: usize = 30;
/// BCM, and truck hours, that are as good as none in a move.
const BCM: f64 = 1.0;
const SAVED: f64 = 1e-3;
/// Minutes within which a cycle worked out now is the one the run had.
const SAME: f64 = 1e-6;

/// The last run's hauls against the best its loads could have done.
#[derive(Debug, Clone, Serialize)]
pub struct HaulsBestView {
    /// Pieces of waste hauled to a dump block, and how many a whole run is shared at once up to.
    pub loads: usize,
    pub at_once: usize,
    pub labels: Vec<String>,
    /// Truck hours each month, and the least they could have been.
    pub hours: Vec<f64>,
    pub least: Vec<f64>,
    /// Every month on its own, together; and the whole run shared at once, none where it has too many loads.
    pub months: HaulsSharedView,
    pub whole: Option<HaulsSharedView>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct HaulsSharedView {
    /// Truck hours, the least found for them, and what they could be no less than: the same but for a hundred-thousandth, unless
    /// too many ways were too alike to settle.
    pub hours: f64,
    pub least: f64,
    pub floor: f64,
    /// What goes elsewhere, by what it saves or costs the most, and how many more there are.
    pub moves: Vec<HaulMoveView>,
    pub more: usize,
}

/// Waste of one place the best sends to another dump, each said by the first level that tells them apart.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HaulMoveView {
    pub place: String,
    pub from: String,
    pub to: String,
    pub bcm: f64,
    /// Truck hours it saves; under 0 where it goes further to make room for another.
    pub saved: f64,
}

/// The first `LISTED` of what several answers move, those from and to the same places together.
fn shared(all: &[Best], place: impl Fn(usize) -> String, from: impl Fn(usize) -> usize, dump: &[String]) -> HaulsSharedView {
    let mut sums: BTreeMap<(String, &str, &str), (f64, f64)> = BTreeMap::new();
    for m in all.iter().flat_map(|b| &b.moved) {
        let s = sums.entry((place(m.load), &dump[from(m.load)], &dump[m.to])).or_default();
        *s = (s.0 + m.bcm, s.1 + m.saved);
    }
    // As much of a place sent one way as comes back the other, for nothing, is no move.
    let swapped = |k: &(String, &str, &str), v: &(f64, f64)| k.1 != k.2 && sums.get(&(k.0.clone(), k.2, k.1)).is_some_and(|b| (b.0 - v.0).abs() < BCM && (b.1 + v.1).abs() < SAVED);
    let moves = sums.iter().filter(|(k, v)| !swapped(k, v));
    let mut moves: Vec<HaulMoveView> = moves.map(|((place, from, to), (bcm, saved))| HaulMoveView { place: place.clone(), from: (*from).into(), to: (*to).into(), bcm: *bcm, saved: *saved }).collect();
    moves.sort_by(|a, b| b.saved.abs().total_cmp(&a.saved.abs()));
    let more = moves.len().saturating_sub(LISTED);
    moves.truncate(LISTED);
    let sum = |f: fn(&Best) -> f64| all.iter().map(f).sum();
    HaulsSharedView { hours: sum(|b| b.hours), least: sum(|b| b.least), floor: sum(|b| b.floor), moves, more }
}

/// The last run's hauls against the best its own loads could have done, each by its unit on its day. Refused while the check doesn't
/// pass, before a run, and once the run is old: the roads and dumps would be another setup's.
pub fn schedule_hauls_best(held: &SetupCache, project: &Project, id: ObjectId) -> Result<HaulsBestView, String> {
    let (o, table_object, _, ready) = checked_setup(held, project, id)?;
    let (plan, fleet) = (&*ready.plan, &*ready.fleet);
    let (haulage, dumps) = ready.haulage.as_deref().zip(ready.dumps.as_deref()).ok_or_else(|| format!("{} has no trucks hauling to dumps", o.name))?;
    let run = run_read(Some(held), project, id)?.ok_or_else(|| format!("{} hasn't been run", o.name))?;
    let units: Vec<String> = fleet.units.iter().map(|u| u.name.clone()).collect();
    let again = "run it again to set its hauls against the best";
    for u in 0..units.len() {
        if let Some(changed) = changed_since(project, o, run.output, table_object, &ready.reach, &units, u) {
            return Err(format!("{changed}: {again}"));
        }
    }
    let unread = || format!("{}'s output isn't one the app can read back", o.name);
    let Body::Table(log) = &run.output.body else { return Err(unread()) };
    let (_, filled) = filled_of(project, &o.name).ok_or_else(unread)?;
    let start = run.first.ok_or_else(unread)?;

    // The task each row of the output dug, and the fleet's place of each unit.
    let dug = Dug::read(log, plan).ok_or_else(unread)?;
    let task_of: HashMap<[usize; 2], usize> = (0..plan.tasks.len()).filter_map(|t| Some((dug.rows(plan, t)?, t))).collect();
    let unit_of: Vec<Option<usize>> = run.units.iter().map(|n| units.iter().position(|u| u == n)).collect();
    let (to, loose, cycle, hours) = (numbers(log, DUMP_ROW), numbers(log, LOOSE), numbers(log, "Cycle time"), numbers(log, HOURS));
    let t = &run.tasks;
    let (mut loads, mut load_of) = (Vec::new(), vec![None; log.rows()]);
    // In the order they were sent, so the pits with a rolling ramp are dug as they were.
    let mut pits = haulage.pits_of_run(plan, &dug.finished(log, plan));
    let mut sent: Vec<usize> = (0..log.rows()).filter(|&r| to[r] > 0.0 && cycle[r] > 0.0 && t.done[r] > 0.0 && hours[r] > 0.0).collect();
    sent.sort_by(|&a, &b| t.start[a].total_cmp(&t.start[b]).then(a.cmp(&b)));
    for r in sent {
        let task = task_of.get(&dug.of_row(r)).copied();
        let (task, unit) = task.zip(unit_of[t.unit[r] as usize]).ok_or_else(|| format!("what {} dug isn't among the schedule's tasks now: {again}", run.units[t.unit[r] as usize]))?;
        if let Some(p) = &mut pits {
            p.on_to(t.start[r]);
        }
        let up = haulage.up(unit, &plan.tasks[task], pits.as_ref());
        let load = Hauled { unit, task, up, start: t.start[r], to: to[r] as usize - 1, bcm: t.done[r], loose: loose[r], minutes: cycle[r], hours: hours[r] };
        // A solid moved since the run isn't a change to the setup, though it's another haul.
        if haulage.minutes_to(unit, &plan.tasks[task], load.start, load.to, load.up.as_ref()).is_none_or(|m| (m - load.minutes).abs() > SAME) {
            return Err(format!("a block or a dump has moved since the run: {again}"));
        }
        load_of[r] = Some(loads.len());
        loads.push(load);
    }
    if loads.is_empty() {
        return Err(format!("nothing {} dug was hauled to a dump with a cycle time", o.name));
    }

    // It's kept to the minute: a load is in no block before it opened.
    let mut opened: Vec<Option<f64>> = fill_words(filled, "Opened").iter().map(|w| hour_of(w, start)).collect();
    loads.iter().for_each(|l| opened[l.to] = Some(opened[l.to].map_or(l.start, |o| o.min(l.start))));
    let offers = Offers::new(dumps, haulage, plan, &opened);

    let p = zd_sched::kind_edges(PeriodKind::Month, &Timeline { start }, run.end_hour);
    let mut parts = vec![Vec::new(); p.edges.len()];
    let mut tipped = vec![vec![0.0; dumps.room.len()]; p.edges.len()];
    zd_sched::periods::each_share(run.spans(), &p.edges, &run.clocks, |r| to[r] > 0.0, |r, k, share| {
        tipped[k][to[r] as usize - 1] += loose[r] * share;
        if let Some(l) = load_of[r] {
            parts[k].push((l, share));
        }
    });
    // The room left in each dump block at the end of each month.
    let mut spare = Vec::with_capacity(tipped.len());
    let mut left = dumps.room.clone();
    for month in &tipped {
        left.iter_mut().zip(month).for_each(|(l, x)| *l -= x);
        spare.push(left.clone());
    }
    let months = zd_sched::side_by_side(parts.len(), |k| offers.best_of(&loads, &parts[k], &spare[k], &Highs)).into_iter().collect::<Result<Vec<_>, _>>()?;
    let whole = if loads.len() <= AT_ONCE { Some(offers.best(&loads, &left, &Highs)?) } else { None };

    let mut leaf_of = vec![0; loads.len()];
    load_of.iter().enumerate().filter_map(|(r, l)| Some((r, (*l)?))).for_each(|(r, l)| leaf_of[l] = t.leaf[r] as usize);
    let (rows, by) = (block_rows(filled), tells_apart(&run.leaves));
    let level = tells_apart(&rows);
    let dump: Vec<String> = rows.iter().map(|w| w[level].clone()).collect();
    let said = |all: &[Best]| shared(all, |l| run.leaves[leaf_of[l]][by].clone(), |l| loads[l].to, &dump);
    Ok(HaulsBestView { loads: loads.len(), at_once: AT_ONCE, labels: p.labels, hours: months.iter().map(|b| b.hours).collect(), least: months.iter().map(|b| b.least).collect(), months: said(&months), whole: whole.map(|b| said(&[b])) })
}
