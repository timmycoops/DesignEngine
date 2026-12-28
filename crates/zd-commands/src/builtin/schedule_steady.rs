//! The fewest trucks a scenario's fleet can hold from start to finish and end within so many days of no limit (decision
//! 0136). Nothing is written: the project is only read, and each number of trucks tried is a whole run of the schedule.

use serde::Serialize;
use zd_core::{ObjectId, Project};
use zd_sched::calendar::when;
use zd_sched::Prepared;

use super::schedule::{days_said, share_from};
use super::schedule_held::SetupCache;
use super::schedule_setup::checked_setup;

/// A schedule with a fleet at one steady number.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteadyTry {
    pub trucks: usize,
    pub finish: String,
    /// Days after it would end with no limit.
    pub later: f64,
    /// Tasks not done that would be with no limit.
    pub undone: usize,
    /// Operating hours units waited for the fleet.
    pub waited: f64,
    /// The share of the fleet's hours used.
    pub used: f64,
}

/// The fewest trucks that end within so many days.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteadyWithin {
    pub days: f64,
    pub trucks: Option<usize>,
}

/// A fleet's steady numbers tried.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteadyTrucks {
    pub fleet: String,
    /// How trucks were shared: `soonest` or `evenly`.
    pub share: &'static str,
    /// When it ends with no limit, and the most of the fleet's trucks that has working at once.
    pub no_limit: String,
    pub busiest: usize,
    pub fewest: Vec<SteadyWithin>,
    /// Every number tried, fewest first.
    pub tried: Vec<SteadyTry>,
    pub ms: f64,
}

/// The place of a fleet by name; the only one where none is given.
fn fleet_at(ready: &Prepared, fleet: &str) -> Result<usize, String> {
    let fleets = &ready.haulage.as_ref().ok_or("its trucks and cycle times don't read yet: the check says why")?.fleets;
    let names: Vec<&str> = fleets.iter().map(|f| f.name.as_str()).collect();
    match fleet.trim() {
        "" if fleets.len() == 1 => Ok(0),
        "" => Err(format!("it has several fleets, so say which: {}", names.join(", "))),
        w => names.iter().position(|n| n.eq_ignore_ascii_case(w)).ok_or_else(|| format!("it has no fleet {w}: {}", names.join(", "))),
    }
}

/// The fewest of a scenario's `fleet` (its only one when empty) that can be held from start to finish and end within each
/// of `days` of when it would with no limit, whatever its own numbers and whether or not its limit is on. Its other fleets
/// limit it as they are. Trucks go as `share` says (`soonest` or `evenly`), the scenario's own way when empty; the numbers in
/// `also` are run too, whatever they give.
pub fn schedule_steady_trucks(held: &SetupCache, project: &Project, id: ObjectId, fleet: &str, share: &str, days: &[f64], also: &[usize]) -> Result<SteadyTrucks, String> {
    let started = std::time::Instant::now();
    let (o, _, _, ready) = checked_setup(held, project, id)?;
    let named = |e: String| format!("{}: {e}", o.name);
    let at = fleet_at(&ready, fleet).map_err(named)?;
    let haulage = ready.haulage.as_ref().expect("read above");
    let share = if share.trim().is_empty() { haulage.share } else { share_from(share).map_err(|e| named(e.to_string()))? };
    let s = zd_sched::steady_fleet(&ready, at, share, days, also).map_err(named)?;
    let day = |t: f64| when(ready.line.at(t));
    Ok(SteadyTrucks {
        fleet: haulage.fleets[at].name.clone(),
        share: share.word(),
        no_limit: day(s.free_end),
        busiest: s.busiest,
        fewest: s.fewest.into_iter().map(|(days, trucks)| SteadyWithin { days, trucks }).collect(),
        tried: s.tried.into_iter().map(|t| SteadyTry { trucks: t.trucks, finish: day(t.end), later: t.later, undone: t.undone, waited: t.waited, used: t.used }).collect(),
        ms: started.elapsed().as_secs_f64() * 1e3,
    })
}

impl SteadyTrucks {
    /// The answers in a sentence each.
    pub fn said(&self) -> Vec<String> {
        let mut out = vec![format!("{}: no limit ends {} with {} trucks at its busiest", self.fleet, self.no_limit, self.busiest)];
        out.extend(self.fewest.iter().map(|w| match w.trucks {
            Some(n) => format!("Within {}: {n} trucks all the way", days_said(w.days)),
            None => format!("Within {}: no number of trucks does it", days_said(w.days)),
        }));
        out
    }
}
