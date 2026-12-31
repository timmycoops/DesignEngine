//! What the Dumps page says of a scenario's dumps (decision 0139, DH2): what each line sends and each release opens, the
//! waste no line sends, and, for a load of a finished run, every dump its lines let it use as it was sent: the one used,
//! those open, and why each of the rest wasn't.

use std::collections::BTreeSet;

use super::{Dumps, FULL, is_volume};
use crate::calendar::when;
use crate::tasks::Plan;
use crate::trucks::Haulage;

/// Hours within which a dump that opens is open: as near as a run's output reads back.
const SOON: f64 = 1e-6;

/// What a line of where waste goes fits: its tasks, and those no line above it fits, with the cubes they make by its swell.
#[derive(Debug, Clone, PartialEq)]
pub struct LineFits {
    /// Its row in the table, from 1.
    pub row: usize,
    pub tasks: usize,
    pub first: usize,
    /// The BCM and cubes of those it's the first line for.
    pub bcm: f64,
    pub loose: f64,
    /// The dump blocks it may use and their room.
    pub blocks: usize,
    pub room: f64,
}

/// Waste a volume process digs that no line sends anywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Unsent {
    pub process: usize,
    pub tasks: Vec<usize>,
    pub bcm: f64,
}

/// What a releases row does: the dump blocks it holds, and the tasks and dump blocks they wait for.
#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseOpens {
    pub row: usize,
    pub blocks: usize,
    pub tasks: usize,
    pub dumps: usize,
    /// The first few places it opens and what each waits for, in words.
    pub said: Vec<(String, String)>,
    /// How many places it opens apart.
    pub places: usize,
}

/// A finished run as a choice is read against it, in clock hours.
#[derive(Debug, Clone, Default)]
pub struct RanDumps {
    /// When each task was finished, none for one that wasn't.
    pub finished: Vec<Option<f64>>,
    /// When each dump block was full.
    pub full: Vec<Option<f64>>,
}

/// Why a dump block wasn't open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shut {
    /// Full, or its last room spoken for by loads on their way.
    Full,
    /// This task wasn't dug, or this dump block wasn't full; when it was, none where it never was. `row` is the releases
    /// row, none for the lift below.
    Task { row: Option<usize>, task: usize, until: Option<f64> },
    Dump { row: Option<usize>, block: usize, until: Option<f64> },
    /// All it waited for was done, and its lag wasn't up.
    Settling { row: Option<usize>, until: f64 },
    /// A releases row opens it from a day.
    NotBefore { row: usize, until: f64 },
    NoRoom,
    /// It's over a ramp that stays.
    OverRamp,
    /// No road took this unit's load there that day (DH3).
    NoRoad,
}

/// A dump block a load could go to by its lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub block: usize,
    /// The first line that lets it, from 1, and whether that line's dates have it on then.
    pub row: usize,
    pub on: bool,
    /// The cubes of room left as it was sent.
    pub left: f64,
    /// Minutes a cycle there, where it's known.
    pub minutes: Option<f64>,
    /// None where it was open.
    pub shut: Option<Shut>,
}

/// The words every one of some rows shares, level by level; none where they share none.
fn shared<'a>(rows: impl Iterator<Item = &'a [String]> + Clone) -> Option<String> {
    let first = rows.clone().next()?;
    let same: Vec<&str> = (0..first.len()).filter(|&k| rows.clone().all(|w| w[k] == first[k])).map(|k| first[k].as_str()).filter(|w| !w.is_empty()).collect();
    (!same.is_empty()).then(|| same.join(" › "))
}

fn some(n: usize, one: &str) -> String {
    format!("{} {one}{}", crate::setup::amount(n as f64), if n == 1 { "" } else { "s" })
}

/// A load of a task as its unit sent it, at a clock hour.
#[derive(Clone, Copy)]
pub struct Sent {
    pub unit: usize,
    pub task: usize,
    pub at: f64,
}

impl Dumps {
    pub fn line_fits(&self, plan: &Plan) -> Vec<LineFits> {
        let mut out: Vec<LineFits> = self
            .rows
            .iter()
            .zip(&self.blocks_of)
            .map(|(r, b)| LineFits { row: r.row, tasks: 0, first: 0, bcm: 0.0, loose: 0.0, blocks: b.len(), room: b.iter().map(|&b| self.holds_ever(b as usize)).sum() })
            .collect();
        for (task, lines) in plan.tasks.iter().zip(&self.tips) {
            for (k, &l) in lines.iter().enumerate() {
                let f = &mut out[l as usize];
                f.tasks += 1;
                if k == 0 {
                    f.first += 1;
                    f.bcm += task.quantity;
                    f.loose += task.quantity * self.rows[l as usize].swell;
                }
            }
        }
        out
    }

    /// The waste of each process that digs a volume no line sends anywhere.
    pub fn unsent(&self, plan: &Plan) -> Vec<Unsent> {
        let mut out: Vec<Unsent> = Vec::new();
        for (t, task) in plan.tasks.iter().enumerate().filter(|(t, x)| self.tips[*t].is_empty() && plan.processes[x.process].digs && is_volume(&plan.units[x.process])) {
            let k = out.iter().position(|u| u.process == task.process).unwrap_or_else(|| {
                out.push(Unsent { process: task.process, tasks: Vec::new(), bcm: 0.0 });
                out.len() - 1
            });
            out[k].tasks.push(t);
            out[k].bcm += task.quantity;
        }
        out
    }

    /// What each releases row opens, `show` of its places in words.
    pub fn release_opens(&self, plan: &Plan, show: usize) -> Vec<ReleaseOpens> {
        let rows: BTreeSet<usize> = self.gates.iter().filter_map(|g| g.row).chain(self.not_before.iter().flatten().map(|n| n.1)).chain(self.ramps().lines.iter().map(|l| l.rule)).collect();
        rows.into_iter()
            .map(|row| {
                let mine: Vec<usize> = (0..self.gates.len()).filter(|&g| self.gates[g].row == Some(row)).collect();
                let mut blocks: BTreeSet<u32> = mine.iter().flat_map(|&g| self.opens[g].iter().copied()).collect();
                blocks.extend((0..self.words.len()).filter(|&b| self.not_before[b].is_some_and(|n| n.1 == row)).map(|b| b as u32));
                let tasks: BTreeSet<u32> = mine.iter().flat_map(|&g| self.gates[g].tasks.iter().copied()).collect();
                let dumps: BTreeSet<u32> = mine.iter().flat_map(|&g| self.gates[g].blocks.iter().copied()).collect();
                let said = mine.iter().take(show).map(|&g| {
                    let place = |of: &[u32]| shared(of.iter().map(|&b| self.words[b as usize].as_slice())).unwrap_or_else(|| some(of.len(), "dump block"));
                    let gate = &self.gates[g];
                    let mut waits: Vec<String> = Vec::new();
                    if !gate.tasks.is_empty() {
                        let at = |t: u32| &plan.tasks[t as usize];
                        let words = shared(gate.tasks.iter().map(|&t| plan.words[at(t).row].as_slice())).unwrap_or_else(|| some(gate.tasks.len(), "task"));
                        let one = gate.tasks.iter().all(|&t| at(t).process == at(gate.tasks[0]).process);
                        waits.push(if one { format!("{} on {words}", plan.processes[at(gate.tasks[0]).process].name) } else { format!("everything on {words}") });
                    }
                    if !gate.blocks.is_empty() {
                        waits.push(format!("{} full", place(&gate.blocks)));
                    }
                    (place(&self.opens[g]), waits.join(" and "))
                });
                ReleaseOpens { row, blocks: blocks.len(), tasks: tasks.len(), dumps: dumps.len(), said: said.collect(), places: mine.len() }
            })
            .collect()
    }

    /// How many dump blocks nothing in the releases holds.
    pub fn unheld(&self) -> usize {
        (0..self.words.len()).filter(|&b| self.not_before[b].is_none() && self.gates_of[b].iter().all(|&g| self.gates[g as usize].row.is_none())).count()
    }

    /// Why a dump block wasn't open at clock hour `at`: of all it waited for, what kept it shut the longest.
    fn shut(&self, ran: &RanDumps, b: usize, at: f64) -> Option<Shut> {
        if self.room[b] <= 0.0 {
            return Some(Shut::NoRoom);
        }
        if self.ramps().keeps(b) {
            return Some(Shut::OverRamp);
        }
        if ran.full[b].is_some_and(|f| f <= at) {
            return Some(Shut::Full);
        }
        let never = f64::INFINITY;
        let mut last: Option<(f64, Shut)> = self.not_before[b].filter(|n| n.0 > at + SOON).map(|(h, row)| (h, Shut::NotBefore { row, until: h }));
        for &g in &self.gates_of[b] {
            let gate = &self.gates[g as usize];
            let tasks = gate.tasks.iter().map(|&t| (ran.finished[t as usize].unwrap_or(never), false, t as usize));
            let blocks = gate.blocks.iter().map(|&x| (ran.full[x as usize].unwrap_or(never), true, x as usize));
            // The first of those that are done last.
            let Some((done, dump, what)) = tasks.chain(blocks).reduce(|a, b| if b.0 > a.0 { b } else { a }) else { continue };
            let opens = done + gate.lag;
            if opens <= at + SOON || last.is_some_and(|l| l.0 >= opens) {
                continue;
            }
            let until = done.is_finite().then_some(done);
            let why = match dump {
                _ if done <= at => Shut::Settling { row: gate.row, until: opens },
                false => Shut::Task { row: gate.row, task: what, until },
                true => Shut::Dump { row: gate.row, block: what, until },
            };
            last = Some((opens, why));
        }
        last.map(|l| l.1)
    }

    /// Every dump block a task's lines let it use as a load of it was sent, with `taken` the cubes of
    /// each block spoken for by then: open or why not, in the order they'd be tried, a line's blocks as the dumps table has
    /// them.
    pub fn choices(&self, plan: &Plan, haulage: Option<&Haulage>, ran: &RanDumps, taken: &[f64], load: Sent) -> Vec<Choice> {
        let Sent { unit, task, at } = load;
        let day = self.line.at(at).date();
        let up = haulage.and_then(|h| {
            let mut pits = h.pits_of_run(plan, &ran.finished)?;
            pits.on_to(at);
            h.up(unit, &plan.tasks[task], Some(&pits))
        });
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        let mut out = Vec::new();
        // A block an earlier line has off that day may be had by a later one: the lines on come first.
        for on in [true, false] {
            for &l in self.tips[task].iter().filter(|&&l| self.rows[l as usize].on(day) == on) {
                for &b in self.blocks_of[l as usize].iter().filter(|&&b| seen.insert(b)) {
                    let b = b as usize;
                    let left = (self.room[b] - taken[b]).max(0.0);
                    let full = (self.room[b] > 0.0 && left <= FULL * self.room[b]).then_some(Shut::Full);
                    let minutes = haulage.and_then(|h| h.minutes_to(unit, &plan.tasks[task], at, b, up.as_ref()));
                    out.push(Choice { block: b, row: self.rows[l as usize].row, on, left, minutes, shut: self.shut(ran, b, at).or(full).or_else(|| haulage.filter(|h| h.no_road(unit, &plan.tasks[task], at, b, up.as_ref())).map(|_| Shut::NoRoad)) });
                }
            }
        }
        out
    }

    /// Why a dump block wasn't open, in a planner's words.
    pub fn shut_words(&self, plan: &Plan, why: &Shut) -> String {
        let day = |h: f64| when(self.line.at(h));
        let by = |row: Option<usize>| row.map_or(String::new(), |r| format!(" (releases row {r})"));
        match *why {
            Shut::Full => "Full".into(),
            Shut::NoRoom => "It holds nothing".into(),
            Shut::OverRamp => "Left open over the last ramp".into(),
            Shut::NoRoad => "No road to it that day".into(),
            Shut::Task { row, task, until } => format!("{} {}{}", plan.task_words(task), until.map_or("was never done".into(), |h| format!("wasn't done until {}", day(h))), by(row)),
            Shut::Dump { row, block, until } => format!("{} {}{}", self.block_words(block), until.map_or("was never full".into(), |h| format!("wasn't full until {}", day(h))), if row.is_none() { ", the one below it".into() } else { by(row) }),
            Shut::Settling { row, until } => format!("Settling until {}{}", day(until), by(row)),
            Shut::NotBefore { row, until } => format!("Not open before {}{}", day(until), by(Some(row))),
        }
    }
}
