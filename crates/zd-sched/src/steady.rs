//! The fewest trucks a fleet can hold from start to finish (decision 0136, Tim 28 December 2026): a mine keeps one number
//! of trucks, not 60 one month and 30 the next, so the question is how few keep it close to the schedule with no limit.
//!
//! The scenario is run with no limit, then with the fleet at one steady number after another, each a whole run: every
//! other fleet, priority and calendar as the scenario has it. The most tried is what the run with no limit has working at
//! once at its busiest, which holds nothing up; the fewest, what could carry it all in the time allowed. The answer to
//! "within so many days" is the fewest that does it, the number below it tried too and found not to.

use std::collections::BTreeMap;

use crate::calendar::UnitClock;
use crate::sequence::{Event, sequence_free, sequence_in_line};
use crate::setup::Prepared;
use crate::side_by_side;
use crate::trucks::{Haulage, TruckShare};

/// The most numbers of trucks tried a first time; those between the one that's enough and the one that isn't come after.
const FIRST_TRIED: usize = 16;

/// A schedule with a fleet at one steady number.
#[derive(Debug, Clone, PartialEq)]
pub struct SteadySize {
    pub trucks: usize,
    /// The clock hour it ends, and the days that is after it would with no limit.
    pub end: f64,
    pub later: f64,
    /// Tasks not done that would be with no limit.
    pub undone: usize,
    /// Operating hours units waited for the fleet.
    pub waited: f64,
    /// The share of the fleet's hours to the end that was used.
    pub used: f64,
}

/// A fleet's steady numbers tried.
#[derive(Debug, Clone, PartialEq)]
pub struct Steady {
    /// The clock hour it ends with no limit, and the most trucks that has working at once.
    pub free_end: f64,
    pub busiest: usize,
    /// Every number tried, fewest first.
    pub tried: Vec<SteadySize>,
    /// For each number of days allowed, the fewest trucks that end within them; none where no number does.
    pub fewest: Vec<(f64, Option<usize>)>,
}

/// The most trucks a run has working at once: at each start and each day, what its units on the fleet want of them for the
/// hours a truck works then.
fn busiest(events: &[&Event], clocks: &[UnitClock], one: &UnitClock, end: f64) -> usize {
    let mut of: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new(); clocks.len()];
    for e in events {
        of[e.unit].push((e.start, e.finish, e.haul.map_or(0.0, |h| h.trucks)));
    }
    let mut at: Vec<f64> = events.iter().map(|e| e.start).chain((0..).map(|d| 24.0 * f64::from(d)).take_while(|t| *t < end)).collect();
    at.sort_by(f64::total_cmp);
    at.dedup();
    let mut from = vec![0; clocks.len()];
    let mut most = 0.0_f64;
    for t in at {
        let hour = one.an_hour_at(t);
        let mut want = 0.0;
        for (u, jobs) in of.iter().enumerate() {
            while jobs.get(from[u]).is_some_and(|j| j.1 <= t) {
                from[u] += 1;
            }
            want += jobs.get(from[u]).filter(|j| j.0 <= t).map_or(0.0, |j| j.2 * clocks[u].an_hour_at(t));
        }
        if hour > 0.0 {
            most = most.max(want / hour);
        }
    }
    (most - 1e-9).ceil().max(1.0) as usize
}

/// How few of a fleet's trucks, the same number from start to finish, end the schedule within each of `days` of when it
/// would with no limit, its trucks shared as `share` says. The numbers in `also` are tried too, whatever they give. Refused
/// where the setup's trucks don't read, or nothing in the schedule loads the fleet.
pub fn steady_fleet(ready: &Prepared, fleet: usize, share: TruckShare, days: &[f64], also: &[usize]) -> Result<Steady, String> {
    if days.is_empty() || days.iter().any(|d| !d.is_finite() || *d < 0.0) {
        return Err("days later than no limit are 0 or more".into());
    }
    let mut haulage: Haulage = ready.haulage.as_deref().ok_or("its trucks and cycle times don't read yet")?.clone();
    haulage.share = share;
    let (plan, reach, clocks, line) = (&*ready.plan, &ready.reach, &ready.clocks[..], &ready.line);
    let free = sequence_free(plan, reach, clocks, line, Some(&haulage));
    let free_end = free.end();
    let name = &haulage.fleets[fleet].name;
    let one = &haulage.fleets[fleet].one;
    let on: Vec<&Event> = free.events.iter().filter(|e| e.haul.is_some_and(|h| h.fleet == fleet)).collect();
    if on.is_empty() {
        return Err(format!("nothing in the schedule loads {name}"));
    }
    let busiest = busiest(&on, clocks, one, free_end);
    let order = (share == TruckShare::Soonest).then(|| haulage.in_line(plan, &free.events, clocks));

    let run = |trucks: usize| -> SteadySize {
        let h = haulage.steady(fleet, trucks);
        let done = sequence_in_line(plan, reach, clocks, line, &h, order.as_ref().map(|o| (o, free_end)));
        let end = done.end();
        let (mut waited, mut used) = (0.0, 0.0);
        for (e, haul) in done.events.iter().filter_map(|e| e.haul.filter(|h| h.fleet == fleet).map(|h| (e, h))) {
            waited += e.waited;
            used += e.worked * haul.trucks;
        }
        let there = h.fleets[fleet].clock.op_at(end);
        SteadySize { trucks, end, later: (end - free_end) / 24.0, undone: done.undone.len().saturating_sub(free.undone.len()), waited, used: if there > 0.0 { used / there } else { 0.0 } }
    };
    let mut tried: BTreeMap<usize, SteadySize> = BTreeMap::new();
    let try_all = |sizes: Vec<usize>, tried: &mut BTreeMap<usize, SteadySize>| {
        tried.extend(side_by_side(sizes.len(), |i| run(sizes[i])).into_iter().map(|s| (s.trucks, s)));
    };
    let within = |s: &SteadySize, d: f64| s.undone == 0 && s.later <= d + 1e-6;

    // Fewer than this can't carry it in the longest time allowed, where a cycle takes the same whenever it's started.
    let most_days = days.iter().copied().fold(0.0, f64::max);
    let hours: f64 = on.iter().map(|e| e.worked * e.haul.map_or(0.0, |h| h.trucks)).sum();
    let least = ((hours / one.op_at(free_end + 24.0 * most_days) - 1e-9).ceil().max(1.0) as usize).min(busiest);
    let step = (busiest - least).div_ceil(FIRST_TRIED).max(1);
    try_all((least..busiest).step_by(step).chain([busiest]).collect(), &mut tried);
    loop {
        // Between the fewest that does and the one tried below it; below them all while the fewest tried still does.
        let mut more: Vec<usize> = Vec::new();
        for &d in days {
            let Some(enough) = tried.values().find(|s| within(s, d)).map(|s| s.trucks) else { continue };
            match tried.range(..enough).next_back() {
                Some((&below, _)) => more.extend(below + 1..enough),
                None if enough > 1 => more.push(enough - 1),
                None => {}
            }
        }
        more.sort_unstable();
        more.dedup();
        if more.is_empty() {
            break;
        }
        try_all(more, &mut tried);
    }
    // Once it's settled, so one far off doesn't have every number between tried.
    let asked: std::collections::BTreeSet<usize> = also.iter().copied().filter(|n| *n > 0 && !tried.contains_key(n)).collect();
    try_all(asked.into_iter().collect(), &mut tried);
    let fewest = days.iter().map(|&d| (d, tried.values().find(|s| within(s, d)).map(|s| s.trucks))).collect();
    Ok(Steady { free_end, busiest, tried: tried.into_values().collect(), fewest })
}
