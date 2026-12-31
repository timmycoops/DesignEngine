//! What the Hauls page reads (decision 0139, DH4): each road as it's drawn, the last run's cycle times, climb and truck hours
//! by period, and the way one digger's load went at an hour, leg by leg, with its line on the pit. Nothing is written.

use std::collections::HashMap;

use serde::Serialize;
use zd_core::{Body, ObjectId, Project};
use zd_sched::Timeline;
use zd_sched::calendar::when;
use zd_sched::dumps::DUMP_ROW;
use zd_sched::hauls::{Leg, On, cycle};
use zd_sched::periods::PeriodKind;
use zd_sched::roads::Hauls;
use zd_sched::trucks::{FLEET, HOURS, WANTED};

use super::schedule_held::SetupCache;
use super::schedule_path_tasks::{Dug, changed_since};
use super::schedule_results::{RunRead, numbers, output_of, run_read, words};
use super::schedule_setup::{checked_as_is, checked_setup};

/// Minutes within which a cycle worked out now is the one the run had.
const SAME: f64 = 1e-6;

/// The Hauls page of a scenario, beyond its tables.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HaulsPageView {
    /// Whether its roads and truck speeds read; the check says why not.
    pub read: bool,
    /// Each row of the roads table.
    pub roads: Vec<RoadView>,
    pub run: Option<HaulsRunView>,
    /// What has changed since the run, none where it's as it ran or hasn't been run.
    pub stale: Option<String>,
}

/// A road as it's drawn: its length in plan, its steepest grade in per cent, and the roads it meets.
#[derive(Debug, Clone, Serialize)]
pub struct RoadView {
    pub metres: f64,
    pub steepest: f64,
    pub meets: Vec<String>,
}

/// What the last run hauled to its dumps.
#[derive(Debug, Clone, Serialize)]
pub struct HaulsRunView {
    /// The units whose loads went to a dump with a cycle time, in the fleet's order.
    pub units: Vec<String>,
    /// Its first day, its end and its last clock hour.
    pub start: String,
    pub end: String,
    pub end_hour: f64,
    /// Loads whose cycle was worked out from the roads, and those whose was typed.
    pub worked: f64,
    pub typed: f64,
    /// By month, quarter and year.
    pub periods: Vec<HaulPeriodsView>,
}

/// A run's hauls cut into periods, `[unit][period]`.
#[derive(Debug, Clone, Serialize)]
pub struct HaulPeriodsView {
    pub what: &'static str,
    pub labels: Vec<String>,
    /// Truck loads, and the truck hours they took: sixty times the hours over the loads is the average cycle.
    pub loads: Vec<Vec<f64>>,
    pub hours: Vec<Vec<f64>>,
    /// Loads by the metres each was lifted from its block's floor to its dump's top, and the loads that's known of.
    pub climb: Vec<Vec<f64>>,
    pub climbed: Vec<Vec<f64>>,
}

/// The block each row of a run's output dug, by its row in the scheduled table; none for one not among the tasks now.
fn blocks_of(log: &zd_core::Table, plan: &zd_sched::Plan) -> Option<Vec<Option<usize>>> {
    let dug = Dug::read(log, plan)?;
    let of: HashMap<[usize; 2], usize> = plan.tasks.iter().enumerate().filter_map(|(t, tk)| Some((dug.rows(plan, t)?, tk.row))).collect();
    Some((0..log.rows()).map(|r| of.get(&dug.of_row(r)).copied()).collect())
}

fn ran(run: &RunRead<'_>, hauls: Option<(&Hauls, &zd_sched::Plan)>) -> Option<HaulsRunView> {
    let Body::Table(log) = &run.output.body else { return None };
    let (cycle, hours, to) = (numbers(log, "Cycle time"), numbers(log, HOURS), numbers(log, DUMP_ROW));
    let mine: Vec<usize> = (0..log.rows()).filter(|&r| to[r] > 0.0 && cycle[r] > 0.0).collect();
    let mut hauls_any = vec![false; run.units.len()];
    mine.iter().for_each(|&r| hauls_any[run.tasks.unit[r] as usize] = true);
    let units: Vec<usize> = (0..run.units.len()).filter(|&u| hauls_any[u]).collect();
    let n = units.len();
    let blocks = hauls.and_then(|(_, plan)| blocks_of(log, plan));
    let typed_by = numbers(log, "Cycles row");

    // For each unit its loads, their hours, their climb and the loads that's known of.
    let mut amounts = vec![vec![0.0; log.rows()]; 4 * n];
    let (mut worked, mut typed) = (0.0, 0.0);
    for r in mine {
        let u = units.binary_search(&(run.tasks.unit[r] as usize)).expect("one of them");
        let loads = 60.0 * hours[r] / cycle[r];
        *if typed_by[r] > 0.0 { &mut typed } else { &mut worked } += loads;
        (amounts[u][r], amounts[n + u][r]) = (loads, hours[r]);
        let climb = hauls.zip(blocks.as_ref()).and_then(|((h, _), b)| h.climb(b[r]?, to[r] as usize - 1));
        if let Some(m) = climb {
            (amounts[2 * n + u][r], amounts[3 * n + u][r]) = (loads * m, loads);
        }
    }
    let start = run.first?;
    let line = Timeline { start };
    let periods = [("month", PeriodKind::Month), ("quarter", PeriodKind::Quarter), ("year", PeriodKind::Year)].map(|(what, kind)| {
        let p = zd_sched::kind_edges(kind, &line, run.end_hour);
        let mut cut = zd_sched::cut_amounts(run.spans(), &amounts, &p.edges, &run.clocks).into_iter();
        let mut next = || cut.by_ref().take(n).collect::<Vec<_>>();
        HaulPeriodsView { what, labels: p.labels, loads: next(), hours: next(), climb: next(), climbed: next() }
    });
    Some(HaulsRunView { units: units.into_iter().map(|u| run.units[u].clone()).collect(), start: start.to_string(), end: run.end.clone(), end_hour: run.end_hour, worked, typed, periods: periods.into() })
}

/// What a scenario's Hauls page shows, whether or not its check passes. Refused where a part it needs isn't picked.
pub fn schedule_hauls_page(held: &SetupCache, project: &Project, id: ObjectId) -> Result<HaulsPageView, String> {
    let (o, table_object, _, checked) = checked_as_is(held, project, id, None)?;
    let ready = checked.check.prepared.as_ref();
    let stale = ready.and_then(|ready| {
        let units: Vec<String> = ready.fleet.units.iter().map(|u| u.name.clone()).collect();
        let (x, _) = output_of(project, &o.name).filter(|_| !units.is_empty())?;
        changed_since(project, o, x, table_object, &ready.reach, &units, 0)
    });
    let hauls = ready.and_then(|r| Some((r.trucks_read.as_ref()?.hauls.as_ref()?, &*r.plan)));
    // Where the blocks and dumps were is only known of a run they're all still as.
    let run = run_read(Some(held), project, id)?.and_then(|r| ran(&r, hauls.filter(|_| stale.is_none())));
    let roads = hauls.map(|(h, _)| h.roads()).unwrap_or_default();
    Ok(HaulsPageView { read: hauls.is_some(), roads: roads.into_iter().map(|r| RoadView { metres: r.metres, steepest: r.steepest, meets: r.meets }).collect(), run, stale })
}

/// The way the load a unit was on at an hour of the last run went.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HaulRouteView {
    pub unit: String,
    /// When it started on it, `2027-03-14 06:00`, what it dug and where that went; empty where it hauls nothing more.
    pub at: String,
    pub task: String,
    pub dump: String,
    pub fleet: String,
    /// The cycle the run used in minutes, the cycles row it was typed in (from 1), and the trucks that kept the unit busy.
    pub cycle: f64,
    pub typed: Option<usize>,
    pub trucks: f64,
    /// From the block to the tip, each with its empty minutes too where it comes back the way it went; else the way back.
    pub legs: Vec<HaulLegView>,
    pub back: Vec<HaulLegView>,
    /// The fleet's fixed minutes, its site factor, and the cycle the legs come to with them.
    pub fixed: f64,
    pub factor: f64,
    pub worked: Option<f64>,
    /// Why there are no legs.
    pub why: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HaulLegView {
    /// `bench`, `road` or `dump`, and the road's name; or `ramp`, up a rolling ramp, `ground`, from its top to the road, and
    /// `lifted`, straight up from a block with no way out.
    pub on: &'static str,
    pub road: Option<String>,
    pub metres: f64,
    pub rise: f64,
    /// Minutes over it, before the site factor.
    pub loaded: Option<f64>,
    pub empty: Option<f64>,
    /// Where it goes, in the order it's gone.
    pub points: Vec<[f64; 3]>,
}

/// The way a unit's load went at clock hour `hour` of the last run, or its next to a dump where it was on none. Refused while the check doesn't
/// pass, before a run, and once the run is old: the roads and dumps would be another setup's.
pub fn schedule_haul_route(held: &SetupCache, project: &Project, id: ObjectId, unit: &str, hour: f64) -> Result<HaulRouteView, String> {
    let (o, table_object, _, ready) = checked_setup(held, project, id)?;
    let (plan, fleet) = (&*ready.plan, &*ready.fleet);
    let (haulage, dumps) = ready.haulage.as_deref().zip(ready.dumps.as_deref()).ok_or_else(|| format!("{} has no trucks hauling to dumps", o.name))?;
    let u = fleet.units.iter().position(|x| x.name.eq_ignore_ascii_case(unit.trim())).ok_or_else(|| format!("{} has no unit {unit}", o.name))?;
    let (output, log) = output_of(project, &o.name).ok_or_else(|| format!("{} hasn't been run", o.name))?;
    let units: Vec<String> = fleet.units.iter().map(|u| u.name.clone()).collect();
    if let Some(changed) = changed_since(project, o, output, table_object, &ready.reach, &units, u) {
        return Err(format!("{changed}: run it again to see the way its loads go"));
    }
    let name = fleet.units[u].name.clone();
    let (start, finish, to, cycles) = (numbers(log, "Start hour"), numbers(log, "Finish hour"), numbers(log, DUMP_ROW), numbers(log, "Cycle time"));
    let by = words(log, "Unit");
    let mine = (0..log.rows()).filter(|&r| to[r] > 0.0 && cycles[r] > 0.0 && by[r] == name && finish[r] > hour);
    let Some(r) = mine.min_by(|a, b| start[*a].total_cmp(&start[*b])) else {
        return Ok(HaulRouteView { unit: name, ..HaulRouteView::default() });
    };
    let gone = || format!("what {name} was digging isn't among the schedule's tasks now: run it again");
    let dug = Dug::read(log, plan).ok_or_else(|| format!("{}'s output isn't one the app can read back", o.name))?;
    let task = (0..plan.tasks.len()).find(|&t| dug.rows(plan, t) == Some(dug.of_row(r))).ok_or_else(gone)?;
    let (block, dump) = (plan.tasks[task].row, to[r] as usize - 1);
    let on = words(log, FLEET).swap_remove(r);
    let at = ready.line.at(start[r]);
    let mut out = HaulRouteView {
        unit: name.clone(),
        at: when(at),
        task: plan.task_words(task),
        dump: dumps.block_words(dump),
        cycle: cycles[r],
        typed: Some(numbers(log, "Cycles row")[r]).filter(|x| *x > 0.0).map(|x| x as usize),
        trucks: numbers(log, WANTED)[r],
        fleet: on.clone(),
        ..HaulRouteView::default()
    };
    let Some(hauls) = &haulage.hauls else {
        out.why = Some("The scenario has no roads, so its cycle times are the ones typed.".into());
        return Ok(out);
    };
    let of = haulage.fleets.iter().position(|f| f.name == on).ok_or_else(gone)?;
    let Some((fixed, factor)) = hauls.set_to(of) else {
        out.why = Some(format!("{on} has no truck speeds, so its cycle times are the ones typed."));
        return Ok(out);
    };
    let mut pits = haulage.pits_of_run(plan, &dug.finished(log, plan));
    if let Some(p) = &mut pits {
        p.on_to(start[r]);
    }
    let up = haulage.up(u, &plan.tasks[task], pits.as_ref());
    let Some(way) = hauls.route(of, at.date(), block, dump, up.as_ref()) else {
        out.why = Some("No road open that day takes this load to its dump. Its cycle time was typed.".into());
        return Ok(out);
    };
    let worked = cycle(way.minutes(), fixed, factor);
    // A solid moved since the run isn't a change to the setup, though it's another haul.
    if out.typed.is_none() && (worked - out.cycle).abs() > SAME {
        return Err("a block or a dump has moved since the run: run it again to see the way its loads go".into());
    }
    let legs = |legs: Vec<Leg>| {
        legs.into_iter()
            .map(|l| {
                let (on, road) = match l.on {
                    On::Bench => ("bench", None),
                    On::Road(k) => ("road", Some(hauls.road_name(k).to_string())),
                    On::Lift => ("dump", None),
                    On::Ramp => ("ramp", None),
                    On::Ground => ("ground", None),
                    On::Lifted => ("lifted", None),
                };
                HaulLegView { on, road, metres: l.metres, rise: l.rise(), loaded: l.loaded, empty: l.empty, points: l.points }
            })
            .collect()
    };
    Ok(HaulRouteView { legs: legs(way.there), back: legs(way.back), fixed, factor, worked: Some(worked), ..out })
}
