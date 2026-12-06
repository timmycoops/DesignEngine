//! The rule-based sequencer (decision 0100, decision 3): event driven, deterministic, explainable.
//!
//! Time runs in operating hours from the start. Whenever units are free, each in the fleet's order takes the first task
//! it can do that is released (everything it waits for is done), first in the table's order; it works the task whole at
//! its rate. Then time moves to the next unit coming free. A task is released the moment the last thing it waits for is
//! done, so every placement can say why it started when it did: at the start, right after the task that released it, or
//! later because no unit that does it was free.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use crate::inputs::Fleet;
use crate::tasks::Plan;

/// Why a task started when it did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Why {
    /// It waited for nothing and a unit was free at the start.
    Start,
    /// It started as this task, the last it waited for, was done.
    After(usize),
    /// It was released at this hour (by the task, if any) and waited for a unit.
    Unit { released: f64, by: Option<usize> },
}

/// A unit working a task, from and to an hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub task: usize,
    pub unit: usize,
    pub start: f64,
    pub finish: f64,
    pub why: Why,
}

impl Event {
    pub fn hours(&self) -> f64 {
        self.finish - self.start
    }
}

/// An hour that orders in a heap, ties by a number.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Due(f64, usize);

impl Eq for Due {}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Due {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

/// Every task placed, in the order placed; refused before a run when a process with work has no unit, and after one if
/// a task could never be released.
pub fn sequence(plan: &Plan, fleet: &Fleet) -> Result<Vec<Event>, String> {
    let tasks = &plan.tasks;
    let processes = plan.processes.len();
    for (p, process) in plan.processes.iter().enumerate() {
        if tasks.iter().any(|t| t.process == p) && !fleet.rates.iter().any(|r| r.process == p) {
            return Err(format!("no unit in the fleet does {}", process.name));
        }
    }

    // Each task's successors and a count of what it still waits for.
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); tasks.len()];
    let mut waiting: Vec<usize> = tasks.iter().map(|t| t.waits_on.len()).collect();
    for (t, task) in tasks.iter().enumerate() {
        for &u in &task.waits_on {
            after[u].push(t);
        }
    }

    // Released tasks by process, first in the table's order.
    let mut released: Vec<BinaryHeap<Reverse<(usize, usize)>>> = vec![BinaryHeap::new(); processes];
    let mut released_at: Vec<(f64, Option<usize>)> = vec![(0.0, None); tasks.len()];
    for (t, task) in tasks.iter().enumerate() {
        if waiting[t] == 0 {
            released[task.process].push(Reverse((task.rank, t)));
        }
    }

    let units = fleet.units.len();
    let does: Vec<Vec<(usize, f64)>> = (0..units).map(|u| fleet.rates.iter().filter(|r| r.unit == u).map(|r| (r.process, r.rate)).collect()).collect();
    let mut working: Vec<Option<usize>> = vec![None; units];
    let mut due: BinaryHeap<Reverse<Due>> = BinaryHeap::new();
    let mut events: Vec<Event> = Vec::with_capacity(tasks.len());
    let mut now = 0.0;
    let mut done = 0usize;

    loop {
        for u in 0..units {
            if working[u].is_some() {
                continue;
            }
            // The first released task this unit does.
            let pick = does[u].iter().filter_map(|&(p, rate)| released[p].peek().map(|Reverse((rank, _))| (*rank, p, rate))).min_by_key(|(rank, ..)| *rank);
            let Some((_, p, rate)) = pick else { continue };
            let Reverse((_, t)) = released[p].pop().expect("peeked");
            let finish = now + tasks[t].quantity / rate;
            let (at, by) = released_at[t];
            let why = if now > at {
                Why::Unit { released: at, by }
            } else {
                by.map_or(Why::Start, Why::After)
            };
            working[u] = Some(events.len());
            events.push(Event { task: t, unit: u, start: now, finish, why });
            due.push(Reverse(Due(finish, u)));
        }
        let Some(Reverse(Due(next, _))) = due.peek().copied() else { break };
        now = next;
        while let Some(Reverse(Due(at, u))) = due.peek().copied() {
            if at != now {
                break;
            }
            due.pop();
            let e = working[u].take().expect("a unit due is working");
            let t = events[e].task;
            done += 1;
            for &s in &after[t] {
                waiting[s] -= 1;
                if waiting[s] == 0 {
                    released_at[s] = (now, Some(t));
                    released[tasks[s].process].push(Reverse((tasks[s].rank, s)));
                }
            }
        }
    }

    if done < tasks.len() {
        let stuck: Vec<String> = (0..tasks.len()).filter(|&t| waiting[t] > 0).take(5).map(|t| plan.task_words(t)).collect();
        return Err(format!("{} tasks could never start, such as {}", tasks.len() - done, stuck.join("; ")));
    }
    Ok(events)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::inputs::Rate;
    use crate::tasks::plan_tasks;
    use crate::tasks::tests::{dig_processes, strip_table};

    pub(crate) fn excavator_and_loader() -> Fleet {
        Fleet { units: vec!["EX1".into(), "LD1".into()], rates: vec![Rate { unit: 0, process: 0, rate: 1000.0 }, Rate { unit: 1, process: 1, rate: 500.0 }] }
    }

    /// The schedule worked out by hand: one strip of five blocks, U over L, each leaf 10,000 BCM (10 h at 1,000 BCM/h)
    /// and 5,000 t (10 h at 500 t/h). The excavator leads, the loader follows; the excavator waits at 90 h for B5 U's
    /// coal before it can take B5 L, and the last coal is done at 120 h.
    #[test]
    fn one_strip_is_scheduled_as_worked_out_by_hand() {
        let plan = plan_tasks(&strip_table(1, 5), &dig_processes()).unwrap();
        let events = sequence(&plan, &excavator_and_loader()).unwrap();
        let mut got: Vec<(String, &str, f64, f64)> = events.iter().map(|e| (plan.task_words(e.task), ["EX1", "LD1"][e.unit], e.start, e.finish)).collect();
        got.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(b.1)));
        let hand = [
            ("Waste dig on 1 › B1 › U", "EX1", 0.0, 10.0),
            ("Waste dig on 1 › B2 › U", "EX1", 10.0, 20.0),
            ("Coal dig on 1 › B1 › U", "LD1", 10.0, 20.0),
            ("Waste dig on 1 › B1 › L", "EX1", 20.0, 30.0),
            ("Coal dig on 1 › B2 › U", "LD1", 20.0, 30.0),
            ("Waste dig on 1 › B2 › L", "EX1", 30.0, 40.0),
            ("Coal dig on 1 › B1 › L", "LD1", 30.0, 40.0),
            ("Waste dig on 1 › B3 › U", "EX1", 40.0, 50.0),
            ("Coal dig on 1 › B2 › L", "LD1", 40.0, 50.0),
            ("Waste dig on 1 › B4 › U", "EX1", 50.0, 60.0),
            ("Coal dig on 1 › B3 › U", "LD1", 50.0, 60.0),
            ("Waste dig on 1 › B3 › L", "EX1", 60.0, 70.0),
            ("Coal dig on 1 › B4 › U", "LD1", 60.0, 70.0),
            ("Waste dig on 1 › B4 › L", "EX1", 70.0, 80.0),
            ("Coal dig on 1 › B3 › L", "LD1", 70.0, 80.0),
            ("Waste dig on 1 › B5 › U", "EX1", 80.0, 90.0),
            ("Coal dig on 1 › B4 › L", "LD1", 80.0, 90.0),
            ("Coal dig on 1 › B5 › U", "LD1", 90.0, 100.0),
            ("Waste dig on 1 › B5 › L", "EX1", 100.0, 110.0),
            ("Coal dig on 1 › B5 › L", "LD1", 110.0, 120.0),
        ];
        let hand: Vec<(String, &str, f64, f64)> = hand.iter().map(|(t, u, s, f)| (t.to_string(), *u, *s, *f)).collect();
        assert_eq!(got, hand);

        let why = |words: &str| events.iter().find(|e| plan.task_words(e.task) == words).unwrap().why;
        assert_eq!(why("Waste dig on 1 › B1 › U"), Why::Start);
        // Released at 20 h by B2 U's waste; the excavator was on B1 L and B2 L until 40 h.
        let w2u = (0..plan.tasks.len()).find(|&t| plan.task_words(t) == "Waste dig on 1 › B2 › U").unwrap();
        assert_eq!(why("Waste dig on 1 › B3 › U"), Why::Unit { released: 20.0, by: Some(w2u) });
        let c5u = (0..plan.tasks.len()).find(|&t| plan.task_words(t) == "Coal dig on 1 › B5 › U").unwrap();
        assert_eq!(why("Waste dig on 1 › B5 › L"), Why::After(c5u), "the excavator waited for B5 U's coal");
    }

    #[test]
    fn two_strips_keep_the_excavator_busy_and_no_unit_works_two_tasks_at_once() {
        let plan = plan_tasks(&strip_table(2, 5), &dig_processes()).unwrap();
        let events = sequence(&plan, &excavator_and_loader()).unwrap();
        assert_eq!(events.len(), 40);
        for u in 0..2 {
            let mut mine: Vec<&Event> = events.iter().filter(|e| e.unit == u).collect();
            mine.sort_by(|a, b| a.start.total_cmp(&b.start));
            assert!(mine.windows(2).all(|w| w[0].finish <= w[1].start), "unit {u} overlaps");
        }
        let finish: Vec<f64> = {
            let mut f = vec![0.0; plan.tasks.len()];
            for e in &events {
                f[e.task] = e.finish;
            }
            f
        };
        for e in &events {
            for &w in &plan.tasks[e.task].waits_on {
                assert!(finish[w] <= e.start, "{} started before {} was done", plan.task_words(e.task), plan.task_words(w));
            }
        }
        // Strip 2 waits for nothing on strip 1, so the excavator always has waste to dig: 20 leaves × 10 h, no gap.
        let ex_last = events.iter().filter(|e| e.unit == 0).map(|e| e.finish).fold(0.0, f64::max);
        assert_eq!(ex_last, 200.0);
    }

    #[test]
    fn a_process_with_work_and_no_unit_is_refused_before_the_run() {
        let plan = plan_tasks(&strip_table(1, 2), &dig_processes()).unwrap();
        let fleet = Fleet { units: vec!["EX1".into()], rates: vec![Rate { unit: 0, process: 0, rate: 1000.0 }] };
        assert_eq!(sequence(&plan, &fleet).unwrap_err(), "no unit in the fleet does Coal dig");
    }
}
