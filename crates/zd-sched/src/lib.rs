//! The scheduler (decision 0100, amended 6 December: our own schedule first; its setup, decision 0120):
//!
//! - [`inputs`]: the setup tables a schedule reads besides the scheduled table: processes made in the schedule and
//!   linked to any number field, equipment, rates (who may do what, where, and how fast), calendars
//!   and downtime.
//! - [`tasks`]: a task is a process on a leaf, wherever the leaf has that process's quantity (or on a blast unit's
//!   leaves at once); the dependencies' rules link them, each link naming its rule.
//! - [`deps`]: the dependencies table, a row a rule: process order, down the stack, along the strip, across strips,
//!   blast unit, hold, link and before, each with its lag.
//! - [`before`]: one place before another (0134): the two places a row names, strips counted and gaps filled.
//! - [`names`]: one shared name for what different pits call by different words, and the deposit's order they give.
//! - [`sets`]: named pages of rules, each pit using one.
//! - [`stacks`]: what each pit stacks and what it's called, the places with no shared name, and names suggested for them.
//! - [`groups`]: the schedule's own groupings of the leaves (0122), made by the Groups table without touching the table.
//! - [`params`]: setup cells naming a parameter's column (`Area settings › lag_days`), read for each record (0122, D2b).
//! - [`moved`]: a cell that moves the column it names (`Dig rate × 1.1`), as a case writes one (0137).
//! - [`assign`]: the rates rows worked out against the table: for a unit and a task, the first row that fits, its rate.
//! - [`paths`]: each unit's equipment path (0130 S5): what it may dig and in what order it goes after it.
//! - [`calendar`]: each unit's clock, its operating hours against clock hours.
//! - [`sequence`]: the rule-based sequencer, event driven, deterministic: a free unit goes along its path to the
//!   earliest line with a released task, and every placement says why it started when it did.
//! - [`trucks`]: truck fleets, their cycle times, and how a fleet is shared when there aren't enough (0136).
//! - [`hauls`]: the quickest way through the roads and how long it takes (0139); [`roads`], the tables it's worked from; [`haul_best`],
//!   the least truck time a run's own loads could have taken.
//! - [`costs`]: what a run costs by the rates typed for it (0139), which change nothing it digs.
//! - [`setup`]: the check before a run, and what a run reads.
//! - [`periods`]: the event log, and period tables cut from it.
//! - [`report_periods`]: the periods a report is by (0138): months, quarters, years from January or July, or months then quarters.
//! - [`blend`]: the most product a period's coal allows at the specs, from its washability (0135); [`blend_inputs`], the
//!   tables it's worked from; [`campaign`], what a plant can run of it.
//! - [`fields`]: a scenario's reporting fields, carried by each task in proportion to what it dug (0130, S4).
//!
//! Quantities come from the table and are never worked out again, so what a schedule digs adds back to the table's
//! totals by construction. No UI here, f64 throughout, the same inputs give the same schedule.

pub mod assign;
pub mod before;
pub mod blend;
pub mod blend_highs;
pub mod blend_inputs;
pub mod price_inputs;
#[cfg(test)]
mod blend_cases;
pub mod calendar;
pub mod climbs;
#[cfg(test)]
mod climbs_cases;
pub mod campaign;
#[cfg(test)]
mod campaign_cases;
#[cfg(test)]
mod plant_yield_cases;
#[cfg(test)]
mod price_cases;
pub mod costs;
pub mod deps;
pub mod dumps;
#[cfg(test)]
mod dumps_cases;
#[cfg(test)]
mod dump_ramps_cases;
pub mod fields;
pub mod groups;
pub mod haul_best;
#[cfg(test)]
mod haul_best_cases;
pub mod hauls;
pub mod moved;
pub mod names;
pub mod sets;
pub mod stacks;
pub mod params;
pub mod paths;
pub mod sorts;
#[cfg(test)]
mod paths_cases;
#[cfg(test)]
mod stay_cases;
#[cfg(test)]
mod deadhead_cases;
#[cfg(test)]
mod groups_cases;
#[cfg(test)]
mod params_cases;
#[cfg(test)]
mod deps_cases;
#[cfg(test)]
mod before_cases;
#[cfg(test)]
mod stacks_cases;
pub mod inputs;
mod level;
#[cfg(test)]
mod level_cases;
pub mod periods;
pub mod report_periods;
pub mod roads;
#[cfg(test)]
mod roads_cases;
pub mod plant_run;
#[cfg(test)]
mod plant_run_cases;
pub mod ramp_starts;
pub mod ramps;
#[cfg(test)]
mod ramps_cases;
pub mod release;
pub mod sequence;
pub mod setup;
pub mod steady;
pub mod tasks;
pub mod trucks;
pub mod way_out;
#[cfg(test)]
mod trucks_cases;

/// Jobs worked out side by side, a thread each up to the machine's and eight at the most, their answers in order.
pub fn side_by_side<T: Send>(jobs: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let at_once = std::thread::available_parallelism().map_or(1, usize::from).min(8).min(jobs.max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= jobs {
                    return mine;
                }
                mine.push((n, job(n)));
            }
        };
        let threads: Vec<_> = (0..at_once).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

pub use assign::{Assign, Fit, RateFrom};
pub use before::{Gaps, tasks_without};
pub use ramp_starts::{RampBlocks, RampStart, ramp_blocks, ramp_starts};
pub use ramps::{DoublesBack, Down, LeafGround, RampLine, Ramps, Standing, StripGround, StripRamp, no_way_out_said};
pub use way_out::{Dug, Stop, WaysOut, no_way_out, ways_out};
pub use dumps::{DumpTables, Dumps, Fill, Tip};
pub use deps::{Lag, Order, Rule, RuleKind, default_rules, rules_from_table};
pub use groups::{GroupRow, Grouping, Groups, How, PlanString, Places, group_rows_from_table};
pub use calendar::{Calendar, CalendarRow, DayHours, Downtime, Timeline, UnitClock, clocks_from_words, clocks_words};
pub use inputs::{Calendars, Fleet, Process, RateOf, RateRow, Unit};
pub use fields::{Carried, Carry, ReportField};
pub use periods::{Cut, Grain, PeriodEdges, PeriodKind, ReportingRow, TaskSpans, cut, cut_amounts, cut_run, event_log, kind_edges, period_edges};
pub use report_periods::{ReportBy, YearStart, report_edges};
pub use release::{Needed, ReleaseLogic, RuleNeed, release_logic};
pub use sequence::{Event, HeldAt, Release, Sequenced, StayEnd, StayWait, Walked, Why, sequence, sequence_with};
pub use setup::{Capacity, Check, CheckBase, CheckLine, Part, PathTables, Prepared, RuleLinks, SetupTables, amount, check, where_tasks};
pub use paths::{Deadhead, PathRow, Reach, Step, deadheads_from_table, paths_from_table};
pub use names::{NameRow, Names, name_rows_from_table};
pub use sets::{SetRow, set_rows_from_table};
pub use stacks::{NameColumn, StackLevel, StackWord, Stacks, Stretch, Suggested, stacks};
pub use sorts::{Sort, sorts_from_table};
pub use params::{Num, ParamRead, ParamRef, Params};
pub use steady::{FIRST_MONTHS, FleetTries, FleetTry, Steady, SteadySize, steady_fleet, try_fleet};
pub use trucks::{Haul, Haulage, Loading, NoTime, RowFits, TaskTrucks, TruckCut, TruckRun, TruckShare, cut_trucks};
pub use tasks::{Looped, Naming, Plan, Task, Wait, plan_tasks, plan_tasks_grouped, plan_tasks_named, plan_tasks_setup, plan_tasks_with};
