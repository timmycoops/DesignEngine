//! The rule-based sequencer (decision 0100, decision 3; decision 0120, decisions 3 to 5; D1): event driven,
//! deterministic, explainable.
//!
//! Time runs in clock hours from the schedule's start, each unit on its own clock (its calendar, downtime, availability
//! and utilisation, and the days it's on site). Whenever units are free in their working time, each in the equipment's
//! order goes along its path (0130 S5, [`crate::paths`]): to the earliest line with a released task it may do, the first
//! there in the line's order; on a line with advance off it waits for the line's next task to be released. It works the
//! task whole, its operating hours the quantity over the rate, and takes it only if it can finish before it leaves. A
//! unit free in a time with no hours wakes when its hours start again.
//!
//! A task is released when the last thing it waits for allows: the task it waits for done, a lag of clock hours after
//! that, or a share of it done (by its unit's operating hours), and no sooner than any hold on it. So every placement can
//! say why it started when it did: at the start, right after the task (and the rule) that released it, at the end of a
//! hold, or later because no unit that may do it was free.
//!
//! With a truck limit (0136, [`crate::trucks`]) a unit loading trucks digs at its rate for the share of its hours its fleet
//! can give it and waits the rest. The shares are made again whenever a job on the fleet starts or finishes, or the hours
//! of the fleet or of a unit on it change; each job's finish, and what its share releases, move with them. Where they go to
//! the block needed soonest it's worked out twice: with no limit, for when each block is needed, then with it. With no
//! limit none of that runs.
//!
//! A deadhead on a unit's path (0141) shuts what's below it till everything above is dug; the unit then walks, in its own
//! operating hours, and goes on from there. A walk is kept beside the tasks, never among them.
//!
//! Where waste goes to dumps (0139, [`crate::dumps`]) a unit starts a task only once a dump is open for it, and digs it a
//! piece a dump block: when one is full its next loads go to the next, and with none open it stands, its trucks free, till
//! one is. Which one is chosen as each piece starts. With no dumps none of that runs.

use std::cell::Cell;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, BinaryHeap};

use crate::climbs::{PitsNow, Up};
use crate::assign::Fit;
use crate::calendar::{Timeline, UnitClock};
use crate::deps::Lag;
use crate::dumps::{Dumps, Fill, Filling, Tip};
use crate::paths::{Pick as PathPick, Reach};
use crate::tasks::Plan;
use crate::trucks::{Haul, Haulage, InLine, TruckShare, Want, how_far, share_at};

/// What released a task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Release {
    /// Nothing held it: it was free from the start.
    Start,
    /// This task, by this rule (its place in the plan's rules), the last it waited for.
    After { task: usize, rule: usize },
    /// A hold, by this rule, ended.
    Held { rule: usize },
}

/// Why a task started when it did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Why {
    /// The moment it was released.
    Released(Release),
    /// Released at this hour, it waited for a unit.
    Waited { released: f64, by: Release },
    /// Its unit was already on the task: the dump block it was filling was full.
    NextDump,
}

/// A unit working a task, or the piece of one that goes to one dump block, from and to a clock hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub task: usize,
    pub unit: usize,
    /// What it did: all of the task, but for one tipped at more than one dump block.
    pub quantity: f64,
    pub start: f64,
    pub finish: f64,
    /// Operating hours worked: the quantity over the rate.
    pub worked: f64,
    /// The rate, an operating hour, and the rates row that gave it (from 1).
    pub rate: f64,
    pub rate_row: usize,
    /// The paths row (from 1) whose line it was taken from; none where its process is open to every unit.
    pub line: Option<usize>,
    pub why: Why,
    /// The trucks it wanted, where its unit loaded any and the time of their cycle is known (0136).
    pub haul: Option<Haul>,
    /// Operating hours its unit waited for trucks between its start and its finish, over those it worked.
    pub waited: f64,
    /// The clock hour it was needed by, where its trucks went by that.
    pub needed: Option<f64>,
    /// Where it was tipped, if it goes to a dump.
    pub tip: Option<Tip>,
    /// Operating hours its unit stood before it with nowhere to tip.
    pub stood: f64,
}

impl Event {
    /// Its operating hours.
    pub fn hours(&self) -> f64 {
        self.worked
    }
}

/// The tasks placed, in the order placed, and those left: never released, or no unit able to finish them in its hours;
/// and the waits units made in pieces they stay in.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequenced {
    pub events: Vec<Event>,
    pub undone: Vec<usize>,
    pub waits: Vec<StayWait>,
    /// How far down the line each truck fleet went ([`how_far`]), from each clock hour it changed at; empty with no limit.
    pub far: Vec<Vec<(f64, f64)>>,
    /// Units that passed over work they'd have left unfinished, short of trucks, when they or the trucks left.
    pub short: Vec<usize>,
    /// The clock hour it would have ended with no limit, where that was worked out for when each block is needed.
    pub free_end: Option<f64>,
    /// How each dump block filled; empty with no dumps.
    pub fills: Vec<Fill>,
    /// The tasks left that were free to dig and had nowhere to tip, those part dug first.
    pub nowhere: Vec<usize>,
    /// The deadheads walked, in the order they started, and the units held at one when it ended.
    pub walks: Vec<Walked>,
    pub held: Vec<HeldAt>,
}

/// A deadhead a unit walked (0141), from and to a clock hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Walked {
    pub unit: usize,
    /// Its row in the Paths table, from 1.
    pub row: usize,
    pub start: f64,
    pub finish: f64,
    /// Its operating hours.
    pub hours: f64,
}

/// A unit that never got past a deadhead, with work of its own below it.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldAt {
    pub unit: usize,
    /// The deadhead's row in the Paths table, from 1.
    pub row: usize,
    /// The first task above it on the unit's path never dug; none where all were, and the unit leaves before it could walk.
    pub task: Option<usize>,
}

impl Sequenced {
    /// The clock hour the last task finishes; 0 with none.
    pub fn end(&self) -> f64 {
        self.events.iter().map(|e| e.finish).fold(0.0, f64::max)
    }

    /// The places in line numbered from 0 with none left out, over the tasks that loaded trucks, so they read as a list and
    /// what's kept of them is short. How far down the line each fleet went moves with them, its part of a place as it was.
    fn close_up(&mut self) {
        let mut used: Vec<usize> = self.events.iter().filter_map(|e| e.haul.map(|h| h.place)).collect();
        used.sort_unstable();
        let at = |place: usize| used.partition_point(|p| *p < place);
        for h in self.events.iter_mut().filter_map(|e| e.haul.as_mut()) {
            h.place = at(h.place);
        }
        for far in &mut self.far {
            for x in far.iter_mut() {
                x.1 = at(x.1.floor() as usize) as f64 + x.1.fract();
            }
            // Places no task was dug from are gone, so what differed only by those is the same now.
            far.dedup_by(|b, a| a.1 == b.1);
        }
    }
}

/// A unit waiting in a piece it stays in, with nothing there released for it (decision 0133).
#[derive(Debug, Clone, PartialEq)]
pub struct StayWait {
    pub unit: usize,
    /// The line of its path and the piece, by their places.
    pub step: usize,
    pub piece: usize,
    pub from: f64,
    pub to: f64,
    pub end: StayEnd,
}

/// How a wait in a piece ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StayEnd {
    /// A task there was released, and it went on.
    WentOn,
    /// Another unit took the last task there, so it was free to go.
    MinedOut,
    /// It had waited as long as its line lets it, or its hours ended, and it left.
    Left,
    /// Nothing would ever have released a task there, every other unit waiting too: the stay was broken.
    Broken,
}

/// The piece a unit is staying in, and since when it has waited there.
#[derive(Debug, Clone, Copy)]
struct Stay {
    step: usize,
    piece: usize,
    since: Option<f64>,
}

/// No unit has claimed a task.
const UNCLAIMED: usize = usize::MAX;

/// A clock hour that orders in a heap, ties by unit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Due(f64, usize, Wake);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Wake {
    /// A task is released (a lag or a hold run out).
    Release(usize),
    /// The unit's task is done.
    Done,
    /// The unit's hours start again.
    Hours,
    /// The unit has waited in a piece as long as its line lets it: it looks again.
    Look,
    /// The unit's task is done at the share of trucks it had at this turn; passed over once that's changed.
    Dug(u32),
    /// A share of the unit's task another waits for is dug, the same way.
    Part(u32),
    /// The hours of this fleet, or of a unit loading it, change: its trucks are shared again. The turn, then the fleet.
    Share(u32, usize),
}

impl Eq for Due {}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Due {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1)).then(self.2.cmp(&other.2))
    }
}

/// A unit's pick: the line and its place there, and its finish.
struct Pick {
    step: usize,
    at: usize,
    finish: f64,
}

/// A unit loading trucks, its fleet limited.
struct Job {
    /// Its event and what it wants of its fleet.
    event: usize,
    haul: Haul,
    /// Its operating hours at its rate, those dug to clock hour `at`, and the share of its trucks it has from there.
    work: f64,
    dug: f64,
    at: f64,
    share: f64,
    /// Whether it'll finish at that share: not where its unit or the trucks would be gone first.
    finishes: bool,
    /// Whether it ever had less than the trucks it wants.
    short: bool,
    /// The unit's turn when its finish was last worked out, so what was due before is passed over.
    turn: u32,
    /// What waits for a share of it done: the hours dug that takes, the task and its wait, and when that's due.
    parts: Vec<(f64, usize, usize, f64)>,
}

/// A fleet being shared.
#[derive(Default)]
struct Sharing {
    /// The units loading it.
    units: BTreeSet<usize>,
    /// Whether one started or finished since it was last shared.
    changed: bool,
    turn: u32,
    far: Vec<(f64, f64)>,
}

/// A unit that would leave, or whose trucks would, with a task unfinished for want of them or of a dump: when it started it
/// and the hours it dug.
struct Unfinished {
    unit: usize,
    start: f64,
    dug: f64,
}

/// The trucks of a limited run: the jobs, the fleets and when their hours change.
struct Hauling<'a> {
    haulage: &'a Haulage,
    /// How many places in line there are.
    places: usize,
    clocks: &'a [UnitClock],
    jobs: Vec<Option<Job>>,
    /// Each unit's turns, moved on each time a finish of its is worked out and never back: a job's own count would let
    /// something due from the job before pass for its own.
    turns: Vec<u32>,
    fleets: Vec<Sharing>,
    /// For each unit's clock and each fleet's, when its hours next change, a day each.
    unit_changes: Vec<Vec<Option<f64>>>,
    fleet_changes: Vec<Vec<Option<f64>>>,
}

fn next_change(changes: &[Option<f64>], t: f64) -> Option<f64> {
    changes.get((t.max(0.0) / 24.0).floor() as usize).copied().flatten()
}

impl<'a> Hauling<'a> {
    fn new(haulage: &'a Haulage, clocks: &'a [UnitClock], order: Option<&InLine>) -> Hauling<'a> {
        Hauling {
            haulage,
            places: order.map_or(haulage.places.len(), |o| o.places(haulage.places.len())),
            clocks,
            jobs: clocks.iter().map(|_| None).collect(),
            turns: vec![0; clocks.len()],
            fleets: haulage.fleets.iter().map(|_| Sharing::default()).collect(),
            unit_changes: clocks.iter().map(UnitClock::changes).collect(),
            fleet_changes: haulage.fleets.iter().map(|f| f.clock.changes()).collect(),
        }
    }

    /// Whether something due is from before a share changed.
    fn passed(&self, due: &Due) -> bool {
        match due.2 {
            Wake::Dug(turn) | Wake::Part(turn) => self.jobs[due.1].as_ref().is_none_or(|j| j.turn != turn),
            Wake::Share(turn, f) => self.fleets[f].turn != turn,
            _ => false,
        }
    }

    /// Each fleet that changed shared again at clock hour `now`, and the jobs whose share is another worked out again.
    fn share(&mut self, now: f64, events: &mut [Event], due: &mut BinaryHeap<Reverse<Due>>) -> Result<(), Unfinished> {
        for f in 0..self.fleets.len() {
            if !std::mem::take(&mut self.fleets[f].changed) {
                continue;
            }
            self.fleets[f].turn += 1;
            let trucks = &self.haulage.fleets[f].clock;
            let units: Vec<usize> = self.fleets[f].units.iter().copied().collect();
            if units.is_empty() {
                continue;
            }
            let wants: Vec<Want> = units.iter().map(|&u| (self.jobs[u].as_ref().expect("loading").haul, self.clocks[u].an_hour_at(now))).map(|(h, hour)| Want { place: h.place, hours: h.trucks * hour, least: h.least }).collect();
            let far = how_far(&wants, self.places, trucks.an_hour_at(now));
            if self.fleets[f].far.last().is_none_or(|l| l.1 != far) {
                self.fleets[f].far.push((now, far));
            }
            let mut change = next_change(&self.fleet_changes[f], now);
            for u in units {
                let clock = &self.clocks[u];
                let next = next_change(&self.unit_changes[u], now);
                change = [change, next].into_iter().flatten().min_by(f64::total_cmp);
                let job = self.jobs[u].as_mut().expect("loading");
                let share = share_at(far, job.haul.place);
                if share == job.share && job.finishes {
                    continue;
                }
                job.dug += job.share * (clock.op_at(now) - clock.op_at(job.at));
                (job.at, job.share) = (now, share);
                job.short |= share < 1.0;
                self.turns[u] += 1;
                job.turn = self.turns[u];
                let when = |hours: f64| if share > 0.0 { clock.time_after(now, (hours - job.dug) / share) } else { None };
                let finish = when(job.work);
                job.finishes = finish.is_some();
                let Some(finish) = finish else {
                    // It may have more later; not once it, or the last truck, has gone.
                    if clock.next_working(now).is_none() || trucks.next_working(now).is_none() {
                        return Err(Unfinished { unit: u, start: events[job.event].start, dug: job.dug });
                    }
                    continue;
                };
                events[job.event].finish = finish;
                due.push(Reverse(Due(finish, u, Wake::Dug(job.turn))));
                let parts: Vec<f64> = job.parts.iter().map(|p| when(p.0).unwrap_or(finish).min(finish)).collect();
                for (p, at) in job.parts.iter_mut().zip(parts) {
                    p.3 = at;
                    due.push(Reverse(Due(at, u, Wake::Part(job.turn))));
                }
            }
            if let Some(t) = change {
                due.push(Reverse(Due(t, usize::MAX, Wake::Share(self.fleets[f].turn, f))));
            }
        }
        Ok(())
    }
}

/// A task whose waste goes to dumps, being dug a piece a dump block.
struct Pour {
    task: usize,
    rate: f64,
    rate_row: usize,
    line: Option<usize>,
    why: Why,
    start: f64,
    /// What of it isn't dug or being dug, and the hours of it that are.
    left: f64,
    dug: f64,
    /// Where the piece being dug goes; none while its unit looks for the next, from clock hour `since`.
    tip: Option<Tip>,
    since: f64,
    /// When its unit was last told to look again.
    look: f64,
}

/// A piece of a task started: its event, the hours of the task dug before it, and whether it's the last.
struct Piece {
    event: Event,
    from: f64,
    last: bool,
}

/// The dumps of a run, and the units digging for them.
struct Tipping<'a> {
    dumps: &'a Dumps,
    fill: Filling<'a>,
    pours: Vec<Option<Pour>>,
    /// For each unit with no task, since when it's been turned away for want of a dump, and the hours before that.
    away: Vec<(Option<f64>, f64)>,
    /// The pits with a rolling ramp as they stand, where loads go up it.
    pits: Option<PitsNow<'a>>,
}

impl<'a> Tipping<'a> {
    fn new(dumps: &'a Dumps, units: usize, plan: &'a Plan, haulage: Option<&'a Haulage>) -> Tipping<'a> {
        Tipping { dumps, fill: Filling::new(dumps, &haulage.map(Haulage::changes).unwrap_or_default()), pours: (0..units).map(|_| None).collect(), away: vec![(None, 0.0); units], pits: haulage.and_then(|h| h.pits(plan)) }
    }

    /// The ways up out of its pit for a unit's loads of a task now.
    fn up(&self, plan: &Plan, haulage: Option<&Haulage>, u: usize, t: usize) -> Option<Up> {
        haulage?.up(u, &plan.tasks[t], self.pits.as_ref())
    }

    /// A task done.
    fn dug(&mut self, t: usize, now: f64) {
        self.fill.dug(t, now);
        if let Some(p) = &mut self.pits {
            p.dug(t);
        }
    }

    /// Whether a unit is on a task and between dump blocks.
    fn between(&self, u: usize) -> bool {
        self.pours[u].as_ref().is_some_and(|p| p.tip.is_none())
    }

    /// Whether a task's waste has nowhere a unit can take it now.
    fn nowhere(&self, plan: &Plan, haulage: Option<&Haulage>, u: usize, t: usize, now: f64) -> bool {
        let task = &plan.tasks[t];
        let roads = haulage.filter(|h| h.needs_road(u, task));
        let up = roads.and_then(|_| self.up(plan, haulage, u, t));
        let ways = roads.map(|h| h.minutes_from(u, task, now, up.as_ref()));
        self.dumps.tipped(t) && !self.fill.takes(t, &|b| ways.as_ref().is_none_or(|w| w(b).is_some()))
    }

    /// Where a task's next load would go now.
    fn to(&self, plan: &Plan, haulage: Option<&Haulage>, u: usize, t: usize, now: f64) -> Option<(usize, usize)> {
        let up = self.up(plan, haulage, u, t);
        let minutes = haulage.filter(|h| h.by_dump()).map(|h| h.minutes_from(u, &plan.tasks[t], now, up.as_ref()));
        self.fill.choose(plan, t, minutes.as_ref().map(|m| m as &dyn Fn(usize) -> Option<f64>), haulage.is_some_and(|h| h.needs_road(u, &plan.tasks[t])))
    }

    /// A unit's looked and taken nothing: whether for want of a dump.
    fn turned(&mut self, u: usize, away: bool, now: f64, clock: &UnitClock) {
        let (since, hours) = &mut self.away[u];
        match (*since, away) {
            (None, true) => *since = Some(now),
            (Some(from), false) => (*since, *hours) = (None, *hours + clock.op_at(now) - clock.op_at(from)),
            _ => {}
        }
    }

    /// A unit's taken a task: the hours it was turned away before it.
    fn took(&mut self, u: usize, now: f64, clock: &UnitClock) -> f64 {
        self.turned(u, false, now, clock);
        some_hours(std::mem::take(&mut self.away[u].1))
    }

    /// The next piece of a unit's task, or none while it has nowhere to tip or no hours.
    #[allow(clippy::too_many_arguments)]
    fn next(&mut self, u: usize, now: f64, plan: &Plan, clock: &UnitClock, haulage: Option<&Haulage>, order: Option<&InLine>, due: &mut BinaryHeap<Reverse<Due>>) -> Result<Option<Piece>, Unfinished> {
        let p = self.pours[u].as_mut().expect("on a task");
        let left_it = |p: &Pour| Unfinished { unit: u, start: p.start, dug: p.dug };
        match clock.next_working(now) {
            Some(t) if t <= now => {}
            Some(t) => {
                if p.look != t {
                    p.look = t;
                    due.push(Reverse(Due(t, u, Wake::Look)));
                }
                return Ok(None);
            }
            None => return Err(left_it(p)),
        }
        let t = p.task;
        let Some(to) = self.to(plan, haulage, u, t, now) else { return Ok(None) };
        let up = self.up(plan, haulage, u, t);
        let p = self.pours[u].as_mut().expect("on a task");
        let (quantity, tip) = self.fill.take(to, p.left, plan.tasks[t].quantity, now);
        let last = quantity == p.left;
        let worked = quantity / p.rate;
        let Some(finish) = clock.time_after(now, worked) else { return Err(left_it(p)) };
        let mut haul = haulage.and_then(|h| h.haul(u, &plan.tasks[t], now, p.rate, Some(tip.block), up.as_ref()));
        if let (Some(h), Some(order)) = (&mut haul, order) {
            h.place = order.place(h.place, t);
        }
        let needed = order.filter(|_| haul.is_some()).map(|o| o.needed[t]).filter(|n| n.is_finite());
        let from = p.dug;
        let why = if from > 0.0 { Why::NextDump } else { p.why };
        let stood = some_hours(clock.op_at(now) - clock.op_at(p.since));
        let event = Event { task: t, unit: u, quantity, start: now, finish, worked, rate: p.rate, rate_row: p.rate_row, line: p.line, why, haul, waited: 0.0, needed, tip: Some(tip), stood };
        (p.tip, p.left, p.dug) = (Some(tip), if last { 0.0 } else { p.left - quantity }, from + worked);
        Ok(Some(Piece { event, from, last }))
    }

    /// The piece a unit was digging is all tipped: whether that was the last of its task, or it wasn't tipping.
    fn poured(&mut self, u: usize, now: f64) -> bool {
        let Some(p) = &mut self.pours[u] else { return true };
        self.fill.poured(p.tip.take().expect("a piece being dug"), now);
        p.since = now;
        let over = p.left == 0.0;
        if over {
            self.pours[u] = None;
        }
        over
    }
}

/// Hours, but for the last bits of a sum.
fn some_hours(h: f64) -> f64 {
    if h > 1e-9 { h } else { 0.0 }
}

/// Every task placed that can be, with no trucks. A unit per clock in `clocks`, as the paths' units; `line` puts the holds'
/// days on the clock.
pub fn sequence(plan: &Plan, reach: &Reach, clocks: &[UnitClock], line: &Timeline) -> Sequenced {
    sequence_with(plan, reach, clocks, line, None, false, None)
}

/// Every task placed that can be, each with the trucks it wants where `haulage` says, and limited by them with `limit`, its
/// waste tipped where `dumps` says.
///
/// A unit takes a task only if it can finish it before it leaves. How many trucks it'll have, or how long it'll stand with
/// nowhere to tip, isn't known when it takes one,
/// so where it's found to leave with a task unfinished the schedule is worked out again, the unit passing over from then on
/// a task of more hours than it dug.
///
/// Where they go to the block needed soonest, a run with no limit is made first for when each is ([`Haulage::in_line`]).
pub fn sequence_with(plan: &Plan, reach: &Reach, clocks: &[UnitClock], line: &Timeline, haulage: Option<&Haulage>, limit: bool, dumps: Option<&Dumps>) -> Sequenced {
    let Some(h) = haulage.filter(|_| limit) else { return sequence_free(plan, reach, clocks, line, haulage, dumps) };
    match h.share {
        TruckShare::Soonest => {
            // The trucks only matter to it where they say which dump is nearest.
            let free = sequence_free(plan, reach, clocks, line, dumps.map(|_| h), dumps);
            sequence_in_line(plan, reach, clocks, line, h, Some((&h.in_line(plan, &free.events, clocks), free.end())), dumps)
        }
        TruckShare::Evenly => sequence_in_line(plan, reach, clocks, line, h, None, dumps),
    }
}

/// Every task placed that can be with no limit, each with the trucks it wants where `haulage` says.
pub(crate) fn sequence_free(plan: &Plan, reach: &Reach, clocks: &[UnitClock], line: &Timeline, haulage: Option<&Haulage>, dumps: Option<&Dumps>) -> Sequenced {
    until_finished(reach.steps.len(), |most| place_all(plan, reach, clocks, line, haulage, false, None, dumps, most))
}

/// Every task placed that can be on the trucks there are, in the line given with the end of the run it was worked out from;
/// none, and each priority shares evenly.
pub(crate) fn sequence_in_line(plan: &Plan, reach: &Reach, clocks: &[UnitClock], line: &Timeline, haulage: &Haulage, order: Option<(&InLine, f64)>, dumps: Option<&Dumps>) -> Sequenced {
    let mut done = until_finished(reach.steps.len(), |most| place_all(plan, reach, clocks, line, Some(haulage), true, order.map(|o| o.0), dumps, most));
    if let Some((_, end)) = order {
        done.close_up();
        done.free_end = Some(end);
    }
    done
}

/// Goes at a schedule till no unit leaves a task unfinished.
fn until_finished(units: usize, go: impl Fn(&[Vec<(f64, f64)>]) -> Result<Sequenced, Unfinished>) -> Sequenced {
    let mut most: Vec<Vec<(f64, f64)>> = vec![Vec::new(); units];
    loop {
        match go(&most) {
            Ok(done) => return done,
            Err(Unfinished { unit, start, dug }) => {
                let mine = &mut most[unit];
                // One it keeps leaving unfinished loads nothing more from a day before the last it couldn't finish.
                let earliest = mine.iter().map(|m| m.0).fold(start, f64::min);
                mine.push(if mine.len() < 4 { (start, dug) } else { ((earliest - 24.0).max(0.0), 0.0) });
            }
        }
    }
}

/// One go at [`sequence_with`]. `most` is, for each unit, the most hours of work it may take on trucks, or for a dump, from a
/// clock hour on.
#[allow(clippy::too_many_arguments)]
fn place_all(plan: &Plan, reach: &Reach, clocks: &[UnitClock], line: &Timeline, haulage: Option<&Haulage>, limit: bool, order: Option<&InLine>, dumps: Option<&Dumps>, most: &[Vec<(f64, f64)>]) -> Result<Sequenced, Unfinished> {
    let tasks = &plan.tasks;
    let units = reach.steps.len();

    // Each task's successors, with the wait that links them, and a count of what it still waits for.
    let mut after: Vec<Vec<(usize, usize)>> = vec![Vec::new(); tasks.len()];
    // Only the needed links: the rest are waited for already, through others (0134).
    let mut waiting: Vec<usize> = vec![0; tasks.len()];
    for (t, task) in tasks.iter().enumerate() {
        for (k, w) in task.waits_on.iter().enumerate().zip(plan.release.needed.of(t)).filter(|(_, need)| **need).map(|(w, _)| w) {
            after[w.on].push((t, k));
            waiting[t] += 1;
        }
    }

    // When each task may start and what allows it: the latest of its hold and what it waits for.
    let mut release: Vec<(f64, Release)> = plan.held.iter().map(|h| h.map_or((0.0, Release::Start), |(d, rule)| (line.hours_at(d), Release::Held { rule }))).collect();

    // Released tasks on each unit's lines, by their place in the line; those still to come on the heap.
    let mut released: Vec<Vec<BTreeSet<usize>>> = reach.steps.iter().map(|st| vec![BTreeSet::new(); st.len()]).collect();
    let mut is_released = vec![false; tasks.len()];
    let mut taken = vec![false; tasks.len()];
    let free = |t: usize, released: &mut Vec<Vec<BTreeSet<usize>>>, is_released: &mut Vec<bool>| {
        is_released[t] = true;
        for &(u, s, k) in &reach.holders[t] {
            released[u][s].insert(k);
        }
    };
    let mut due: BinaryHeap<Reverse<Due>> = BinaryHeap::new();
    for t in 0..tasks.len() {
        if waiting[t] == 0 {
            match release[t].0 {
                h if h <= 0.0 => free(t, &mut released, &mut is_released),
                h => due.push(Reverse(Due(h, usize::MAX, Wake::Release(t)))),
            }
        }
    }
    // On a line with advance off, the first of its tasks not yet taken.
    let mut next: Vec<Vec<usize>> = reach.steps.iter().map(|st| vec![0; st.len()]).collect();
    let mut ready = vec![false; units];
    let mut working: Vec<Option<usize>> = vec![None; units];
    for u in 0..units {
        match clocks[u].next_working(0.0) {
            Some(t) if t <= 0.0 => ready[u] = true,
            Some(t) => due.push(Reverse(Due(t, u, Wake::Hours))),
            None => {}
        }
    }
    let mut events: Vec<Event> = Vec::with_capacity(tasks.len());
    let mut done = vec![false; tasks.len()];
    let mut now = 0.0;

    // The piece each unit stays in, who has claimed each task, how many tasks each piece has left, the last task each unit
    // dug, and the waits made.
    let mut stays: Vec<Option<Stay>> = vec![None; units];
    let mut claimed: Vec<usize> = vec![UNCLAIMED; tasks.len()];
    let mut left: Vec<Vec<Vec<usize>>> = reach.steps.iter().map(|st| st.iter().map(|s| s.pieces.iter().map(|p| p.end - p.start).collect()).collect()).collect();
    let mut last: Vec<Option<usize>> = vec![None; units];
    let mut waits: Vec<StayWait> = Vec::new();
    // How many deadheads each unit has walked, those walked, and how many tasks of each of its lines aren't dug yet, and
    // aren't started.
    let mut behind: Vec<usize> = vec![0; units];
    let mut walks: Vec<Walked> = Vec::new();
    let mut undug: Vec<Vec<usize>> = reach.steps.iter().map(|st| st.iter().map(|s| s.tasks.len()).collect()).collect();
    let mut unstarted = undug.clone();
    let mut hauling = haulage.filter(|_| limit).map(|h| Hauling::new(h, clocks, order));
    let mut tipping = dumps.map(|d| Tipping::new(d, units, plan, haulage));
    // Whether a unit was turned away for want of a dump when it last looked.
    let turned: Vec<Cell<bool>> = vec![Cell::new(false); units];
    // When a unit whose fleet has no trucks on site, or that has no rate yet, looks again, and when it was last told to.
    let look: Vec<Cell<f64>> = vec![Cell::new(f64::INFINITY); units];
    let mut looking = vec![f64::INFINITY; units];
    let none_till = |u: usize, t: usize, now: f64| haulage.filter(|_| limit).and_then(|h| h.none_till(u, tasks[t].process, now));
    // Whether a unit may start a task on trucks now: there are some, they could carry it before the last of them goes, and it isn't one of
    // those it was found to leave unfinished; and where it goes to a dump, there's one open.
    // The rates that change on a date, in clock hours. A task is dug at the rate of the day it's started.
    let dated: Vec<Vec<(f64, f64, usize)>> = reach.dated().iter().map(|r| r.iter().map(|r| (r.from.map_or(f64::NEG_INFINITY, |d| line.hours_at(d)), r.rate, r.row)).collect()).collect();
    let fit_at = |fit: Fit, now: f64| match fit.dated.map(|d| dated[d as usize].iter().rev().find(|r| r.0 <= now + 1e-9)) {
        None => Some(fit),
        Some(r) => r.filter(|r| r.1 > 0.0).map(|&(_, rate, row)| Fit { rate, row, ..fit }),
    };
    // When a unit first may dig what it may not yet.
    let rated_from = |fit: Fit, now: f64| -> Option<f64> {
        if fit_at(fit, now).is_some() {
            return None;
        }
        dated[fit.dated? as usize].iter().find(|r| r.0 > now + 1e-9 && r.1 > 0.0).map(|r| r.0)
    };
    let trucked = |u: usize, t: usize, now: f64, rate: f64, tipping: Option<&Tipping<'_>>| -> bool {
        let tipping = tipping.filter(|x| x.dumps.tipped(t));
        if tipping.is_some_and(|x| x.nowhere(plan, haulage, u, t, now)) {
            turned[u].set(true);
            return false;
        }
        let within = || most[u].iter().all(|&(from, hours)| now < from - 1e-9 || tasks[t].quantity / rate <= hours + 1e-9);
        let Some(h) = haulage.filter(|_| limit) else { return tipping.is_none() || within() };
        let to = tipping.and_then(|x| x.to(plan, haulage, u, t, now)).map(|to| to.1);
        let up = tipping.and_then(|x| x.up(plan, haulage, u, t));
        let Some(haul) = h.haul(u, &tasks[t], now, rate, to, up.as_ref()) else { return tipping.is_none() || within() };
        if let Some(when) = none_till(u, t, now) {
            look[u].set(look[u].get().min(when));
            return false;
        }
        within() && h.fleets[haul.fleet].clock.time_after(now, tasks[t].quantity / rate * haul.trucks).is_some()
    };
    // When a unit starting a task now would finish it, where it may: it has a rate there that day, its hours last and it's trucked.
    let can_finish = |u: usize, t: usize, fit: Fit, now: f64, tipping: Option<&Tipping<'_>>| -> Option<f64> {
        let Some(fit) = fit_at(fit, now) else {
            if let Some(when) = rated_from(fit, now) {
                look[u].set(look[u].get().min(when));
            }
            return None;
        };
        clocks[u].time_after(now, tasks[t].quantity / fit.rate).filter(|_| trucked(u, t, now, fit.rate, tipping))
    };
    let give_up = |u: usize, stay: Stay, claimed: &mut Vec<usize>| {
        let step = &reach.steps[u][stay.step];
        let p = &step.pieces[stay.piece];
        for &t in &step.tasks[p.start..p.end] {
            if claimed[t] == u {
                claimed[t] = UNCLAIMED;
            }
        }
    };

    loop {
        if let Some(x) = &mut tipping {
            x.fill.advance(now);
        }
        for u in 0..units {
            let piece = if tipping.as_ref().is_some_and(|x| x.between(u)) {
                // Between dump blocks: the next of its task, once there's one open.
                match tipping.as_mut().expect("tipping").next(u, now, plan, &clocks[u], haulage, order, &mut due)? {
                    Some(piece) => piece,
                    None => continue,
                }
            } else {
                if !ready[u] {
                    continue;
                }
                look[u].set(f64::INFINITY);
                turned[u].set(false);
                // Free in a time with no hours: wait for them.
                match clocks[u].next_working(now) {
                    Some(t) if t <= now => {}
                    Some(t) => {
                        ready[u] = false;
                        due.push(Reverse(Due(t, u, Wake::Hours)));
                        continue;
                    }
                    None => {
                        ready[u] = false;
                        if let Some(stay) = stays[u].take() {
                            if let Some(from) = stay.since.filter(|&from| now > from) {
                                waits.push(StayWait { unit: u, step: stay.step, piece: stay.piece, from, to: now, end: StayEnd::Left });
                            }
                            give_up(u, stay, &mut claimed);
                        }
                        continue;
                    }
                }
                let may = |t: usize, claimed: &[usize]| claimed[t] == UNCLAIMED || claimed[t] == u;
                // The one a line's pick takes of some released tasks, by their places in it, that the unit can finish.
                let choose = |s: usize, among: &mut dyn Iterator<Item = usize>| -> Option<Pick> {
                    let step = &reach.steps[u][s];
                    let finish_of = |k: usize| can_finish(u, step.tasks[k], step.fits[k], now, tipping.as_ref());
                    let place = |t: usize| reach.centres.get(tasks[t].row).copied().flatten();
                    let from = last[u].and_then(place);
                    let weigh = |k: usize| -> f64 {
                        match &step.pick {
                            PathPick::First => 0.0,
                            PathPick::Nearest => match (from, place(step.tasks[k])) {
                                (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]),
                                // Nowhere to measure from (its first task): the first in the line's order.
                                (None, _) => 0.0,
                                (_, None) => f64::INFINITY,
                            },
                            PathPick::Lowest(_) | PathPick::Highest(_) => step.weighs[k],
                        }
                    };
                    if step.pick == PathPick::First {
                        for k in among {
                            if let Some(finish) = finish_of(k) {
                                return Some(Pick { step: s, at: k, finish });
                            }
                        }
                        return None;
                    }
                    let mut some: Vec<(f64, usize)> = among.map(|k| (weigh(k), k)).collect();
                    while let Some(i) = (0..some.len()).min_by(|&a, &b| some[a].0.total_cmp(&some[b].0).then(some[a].1.cmp(&some[b].1))) {
                        let (_, k) = some.swap_remove(i);
                        if let Some(finish) = finish_of(k) {
                            return Some(Pick { step: s, at: k, finish });
                        }
                    }
                    None
                };

                // Staying in a piece: its next task, or a wait there until one is released, it's mined out, or the wait is up.
                let mut pick: Option<Pick> = None;
                if let Some(stay) = stays[u] {
                    let step = &reach.steps[u][stay.step];
                    let p = &step.pieces[stay.piece];
                    let mut over = left[u][stay.step][stay.piece] == 0;
                    if let Some(from) = stay.since.filter(|&from| over && now > from) {
                        waits.push(StayWait { unit: u, step: stay.step, piece: stay.piece, from, to: now, end: StayEnd::MinedOut });
                    }
                    if !over {
                        let here = released[u][stay.step].range(p.start..p.end);
                        if step.advance {
                            pick = choose(stay.step, &mut here.clone().copied().filter(|&k| may(step.tasks[k], &claimed)));
                        } else if let Some(k) = (p.start..p.end).find(|&k| !taken[step.tasks[k]] && may(step.tasks[k], &claimed)).filter(|&k| is_released[step.tasks[k]]) {
                            pick = choose(stay.step, &mut std::iter::once(k));
                        }
                        if pick.is_none() {
                            // Something is released there that it can't finish or another has claimed: no wait would help.
                            let stuck = step.advance && here.clone().any(|&k| none_till(u, step.tasks[k], now).is_none() && rated_from(step.fits[k], now).is_none() && !tipping.as_ref().is_some_and(|x| x.nowhere(plan, haulage, u, step.tasks[k], now)));
                            let since = *stays[u].as_mut().expect("staying").since.get_or_insert(now);
                            let most = step.stay.unwrap_or(f64::INFINITY);
                            if !stuck && now - since < most {
                                if since == now && most.is_finite() {
                                    due.push(Reverse(Due(now + most, u, Wake::Look)));
                                }
                                continue;
                            }
                            if now > since {
                                waits.push(StayWait { unit: u, step: stay.step, piece: stay.piece, from: since, to: now, end: StayEnd::Left });
                            }
                            over = true;
                        }
                    }
                    if over {
                        stays[u] = None;
                        give_up(u, stay, &mut claimed);
                    }
                }
                // Along its path: the earliest line with a released task it can finish, the first there; on a line with
                // advance off, the line's next task, or wait for it.
                // None below its next deadhead.
                let staying = pick.is_some();
                let deadhead = reach.walks_of(u).get(behind[u]);
                'lines: for (s, step) in reach.steps[u].iter().enumerate().take(deadhead.map_or(usize::MAX, |w| w.before)) {
                    if staying {
                        break;
                    }
                    let finish_of = |k: usize| can_finish(u, step.tasks[k], step.fits[k], now, tipping.as_ref());
                    if step.advance {
                        let open = || released[u][s].iter().copied().filter(|&k| may(step.tasks[k], &claimed));
                        pick = if step.pieces.is_empty() || step.pick == PathPick::First {
                            choose(s, &mut open())
                        } else {
                            // Its first piece with a task it can take, then its pick among that piece's.
                            open().find(|&k| finish_of(k).is_some()).and_then(|k| {
                                // A piece is one run of its line, so only its own tasks are looked at.
                                let p = &step.pieces[step.piece_of[k]];
                                choose(s, &mut released[u][s].range(p.start..p.end).copied().filter(|&j| may(step.tasks[j], &claimed)))
                            })
                        };
                        if pick.is_some() {
                            break 'lines;
                        }
                    } else {
                        while next[u][s] < step.tasks.len() && taken[step.tasks[next[u][s]]] {
                            next[u][s] += 1;
                        }
                        for (k, &t) in step.tasks.iter().enumerate().skip(next[u][s]) {
                            if taken[t] || !may(t, &claimed) {
                                continue;
                            }
                            if !is_released[t] {
                                break 'lines;
                            }
                            // One it can't finish before it leaves is passed over.
                            if let Some(finish) = finish_of(k) {
                                pick = Some(Pick { step: s, at: k, finish });
                                break 'lines;
                            }
                            // One only waiting for trucks to come, its rate to start or a dump to open, isn't.
                            if none_till(u, t, now).is_some() || rated_from(step.fits[k], now).is_some() || tipping.as_ref().is_some_and(|x| x.nowhere(plan, haulage, u, t, now)) {
                                break 'lines;
                            }
                        }
                    }
                }
                let Some(Pick { step: s, at: k, finish }) = pick else {
                    // Everything above its deadhead dug, and something below left to dig: it walks.
                    if let Some(w) = deadhead.filter(|w| undug[u][..w.before].iter().all(|n| *n == 0) && unstarted[u][w.before..].iter().any(|n| *n > 0))
                        && let Some(finish) = clocks[u].time_after(now, w.hours)
                    {
                        walks.push(Walked { unit: u, row: w.row, start: now, finish, hours: w.hours });
                        behind[u] += 1;
                        ready[u] = false;
                        // It's somewhere else now, so there's nothing to pick the nearest to.
                        last[u] = None;
                        if let Some(x) = &mut tipping {
                            x.turned(u, false, now, &clocks[u]);
                        }
                        due.push(Reverse(Due(finish, u, Wake::Hours)));
                    }
                    continue;
                };
                let step = &reach.steps[u][s];
                let (t, fit) = (step.tasks[k], fit_at(step.fits[k], now).expect("a rate that day, or it wasn't picked"));
                taken[t] = true;
                last[u] = Some(t);
                for &(v, s2, k2) in &reach.holders[t] {
                    released[v][s2].remove(&k2);
                    unstarted[v][s2] -= 1;
                    if let Some(&p) = reach.steps[v][s2].piece_of.get(k2) {
                        left[v][s2][p] -= 1;
                    }
                }
                // A piece started on a line that stays, and claimed where the line claims; a wait in it over.
                match &mut stays[u] {
                    Some(stay) => {
                        if let Some(from) = stay.since.take().filter(|&from| now > from) {
                            waits.push(StayWait { unit: u, step: stay.step, piece: stay.piece, from, to: now, end: StayEnd::WentOn });
                        }
                    }
                    None if step.stay.is_some() && !step.pieces[step.piece_of[k]].name.is_empty() => {
                        let piece = step.piece_of[k];
                        stays[u] = Some(Stay { step: s, piece, since: None });
                        if step.claim {
                            let p = &step.pieces[piece];
                            for &t in &step.tasks[p.start..p.end] {
                                if !taken[t] && claimed[t] == UNCLAIMED {
                                    claimed[t] = u;
                                }
                            }
                        }
                    }
                    None => {}
                }
                let (at, by) = release[t];
                let why = if now > at { Why::Waited { released: at, by } } else { Why::Released(by) };
                ready[u] = false;
                let stood = tipping.as_mut().map_or(0.0, |x| x.took(u, now, &clocks[u]));
                if let Some(x) = tipping.as_mut().filter(|x| x.dumps.tipped(t)) {
                    x.pours[u] = Some(Pour { task: t, rate: fit.rate, rate_row: fit.row, line: step.from[k], why, start: now, left: tasks[t].quantity, dug: 0.0, tip: None, since: now, look: f64::INFINITY });
                    let mut piece = x.next(u, now, plan, &clocks[u], haulage, order, &mut due)?.expect("a dump open for it");
                    piece.event.stood = stood;
                    piece
                } else {
                    let worked = tasks[t].quantity / fit.rate;
                    let mut haul = haulage.and_then(|h| h.haul(u, &tasks[t], now, fit.rate, None, None));
                    if let (Some(h), Some(order)) = (&mut haul, order) {
                        h.place = order.place(h.place, t);
                    }
                    let needed = order.filter(|_| haul.is_some()).map(|o| o.needed[t]).filter(|n| n.is_finite());
                    let event = Event { task: t, unit: u, quantity: tasks[t].quantity, start: now, finish, worked, rate: fit.rate, rate_row: fit.row, line: step.from[k], why, haul, waited: 0.0, needed, tip: None, stood };
                    Piece { event, from: 0.0, last: true }
                }
            };
            let Piece { event, from, last } = piece;
            let (t, finish, worked, haul) = (event.task, event.finish, event.worked, event.haul);
            let whole = tasks[t].quantity / event.rate;
            // The hours into this piece a share of the task is dug, where that's in it.
            let share_in = |x: f64| Some(x * whole - from).filter(|h| (*h > 0.0 || from == 0.0) && (last || *h <= worked));
            working[u] = Some(events.len());
            events.push(event);
            if let (Some(h), Some(haul)) = (&mut hauling, haul) {
                // Its finish comes with its share of the trucks, and what waits for it is released as it's dug.
                let parts = after[t].iter().filter_map(|&(s, k)| if let Lag::Share(x) = tasks[s].waits_on[k].lag { share_in(x).map(|hours| (hours, s, k, 0.0)) } else { None }).collect();
                h.jobs[u] = Some(Job { event: events.len() - 1, haul, work: worked, dug: 0.0, at: now, share: 0.0, finishes: false, short: false, turn: 0, parts });
                h.fleets[haul.fleet].units.insert(u);
                h.fleets[haul.fleet].changed = true;
                continue;
            }
            due.push(Reverse(Due(finish, u, Wake::Done)));

            // Its successors: each wait met at its finish, a lag after, or a share of it done.
            for &(s, k) in &after[t] {
                let w = tasks[s].waits_on[k];
                let met = match w.lag {
                    Lag::Share(x) => share_in(x).map(|hours| clocks[u].time_after(now, hours).unwrap_or(finish).min(finish)),
                    Lag::None => last.then_some(finish),
                    Lag::Hours(h) => last.then_some(finish + h),
                };
                let Some(met) = met else { continue };
                if met > release[s].0 || matches!(release[s].1, Release::Start) {
                    release[s] = (met.max(release[s].0), Release::After { task: t, rule: w.rule });
                }
                waiting[s] -= 1;
                if waiting[s] == 0 {
                    if release[s].0 <= now {
                        free(s, &mut released, &mut is_released);
                    } else {
                        due.push(Reverse(Due(release[s].0, usize::MAX, Wake::Release(s))));
                    }
                }
            }
        }
        for u in (0..units).filter(|&u| ready[u]) {
            let when = look[u].get();
            if when.is_finite() && when != looking[u] {
                looking[u] = when;
                due.push(Reverse(Due(when, u, Wake::Look)));
            }
        }
        if let Some(x) = &mut tipping {
            for u in (0..units).filter(|&u| ready[u]) {
                x.turned(u, turned[u].get(), now, &clocks[u]);
            }
        }
        if let Some(h) = &mut hauling {
            h.share(now, &mut events, &mut due).map_err(|left| match tipping.as_ref().and_then(|x| x.pours[left.unit].as_ref()) {
                // Of a task in pieces it's all of them that count.
                Some(p) => {
                    let piece = events[working[left.unit].expect("on a piece")].worked;
                    Unfinished { unit: left.unit, start: p.start, dug: p.dug - piece + left.dug }
                }
                None => left,
            })?;
            while due.peek().is_some_and(|d| h.passed(&d.0)) {
                due.pop();
            }
        }
        // A dump that opens on its own matters only to a unit with nowhere to tip.
        let opens = tipping.as_ref().filter(|x| (0..units).any(|u| x.between(u) || ready[u] && x.away[u].0.is_some())).and_then(|x| x.fill.next(now));
        let Some(next) = due.peek().map(|d| d.0.0).into_iter().chain(opens).min_by(f64::total_cmp) else {
            // Nothing more to come, yet a unit waits in a piece: what it waits for is another unit's, waiting too, or no
            // one's. The first such stay is broken, and everyone looks again.
            let Some((u, stay, from)) = (0..units).find_map(|u| stays[u].and_then(|s| s.since.map(|from| (u, s, from)))) else { break };
            waits.push(StayWait { unit: u, step: stay.step, piece: stay.piece, from, to: now, end: StayEnd::Broken });
            stays[u] = None;
            give_up(u, stay, &mut claimed);
            continue;
        };
        now = next;
        while let Some(Reverse(Due(at, u, wake))) = due.peek().copied() {
            if at != now {
                break;
            }
            due.pop();
            if hauling.as_ref().is_some_and(|h| h.passed(&Due(at, u, wake))) {
                continue;
            }
            match wake {
                Wake::Share(_, f) => hauling.as_mut().expect("sharing trucks").fleets[f].changed = true,
                Wake::Dug(_) | Wake::Part(_) => {
                    let h = hauling.as_mut().expect("sharing trucks");
                    // What waits for a share of it dug by now, or for the end of it; then the end of it.
                    let finished = matches!(wake, Wake::Dug(_));
                    let job = h.jobs[u].as_mut().expect("loading");
                    let t = events[job.event].task;
                    let mut met: Vec<(usize, usize, f64)> = Vec::new();
                    job.parts.retain(|&(_, s, k, when)| {
                        let dug = finished || when <= now;
                        if dug {
                            met.push((s, k, when.min(now)));
                        }
                        !dug
                    });
                    if finished {
                        let job = h.jobs[u].take().expect("loading");
                        h.fleets[job.haul.fleet].units.remove(&u);
                        h.fleets[job.haul.fleet].changed = true;
                        let over = tipping.as_mut().is_none_or(|x| x.poured(u, now));
                        let e = &mut events[job.event];
                        e.finish = now;
                        e.waited = if job.short { Some(clocks[u].op_at(now) - clocks[u].op_at(e.start) - e.worked).filter(|w| *w > 1e-9).unwrap_or(0.0) } else { 0.0 };
                        working[u] = None;
                        if over {
                            ready[u] = true;
                            done[t] = true;
                            reach.holders[t].iter().for_each(|&(v, s, _)| undug[v][s] -= 1);
                            if let Some(x) = &mut tipping {
                                x.dug(t, now);
                            }
                        }
                        met.extend(after[t].iter().filter(|_| over).filter_map(|&(s, k)| match tasks[s].waits_on[k].lag {
                            Lag::None => Some((s, k, now)),
                            Lag::Hours(h) => Some((s, k, now + h)),
                            Lag::Share(_) => None,
                        }));
                    }
                    for (s, k, at) in met {
                        if at > release[s].0 || matches!(release[s].1, Release::Start) {
                            release[s] = (at.max(release[s].0), Release::After { task: t, rule: tasks[s].waits_on[k].rule });
                        }
                        waiting[s] -= 1;
                        if waiting[s] == 0 {
                            if release[s].0 <= now {
                                free(s, &mut released, &mut is_released);
                            } else {
                                due.push(Reverse(Due(release[s].0, usize::MAX, Wake::Release(s))));
                            }
                        }
                    }
                }
                Wake::Release(s) => free(s, &mut released, &mut is_released),
                Wake::Hours => ready[u] = true,
                Wake::Look => {}
                Wake::Done => {
                    let e = working[u].take().expect("a unit done was working");
                    if tipping.as_mut().is_none_or(|x| x.poured(u, now)) {
                        ready[u] = true;
                        done[events[e].task] = true;
                        reach.holders[events[e].task].iter().for_each(|&(v, s, _)| undug[v][s] -= 1);
                        if let Some(x) = &mut tipping {
                            x.dug(events[e].task, now);
                        }
                    }
                }
            }
        }
    }

    let undone: Vec<usize> = (0..tasks.len()).filter(|&t| !done[t]).collect();
    let (nowhere, fills) = match tipping {
        Some(x) => {
            let part: Vec<usize> = x.pours.iter().flatten().map(|p| p.task).collect();
            let rest = undone.iter().copied().filter(|&t| is_released[t] && !taken[t] && reach.holders[t].iter().all(|h| x.nowhere(plan, haulage, h.0, t, now)));
            (part.iter().copied().chain(rest).collect(), x.fill.finish(events.iter().map(|e| e.finish).fold(0.0, f64::max), &done, |b| haulage.is_none_or(|h| h.has_way(b))))
        }
        None => Default::default(),
    };
    debug_assert!(hauling.as_ref().is_none_or(|h| h.jobs.iter().all(Option::is_none)), "a job on trucks never finished");
    let far = hauling.map_or_else(Vec::new, |h| h.fleets.into_iter().map(|f| f.far).collect());
    let short = (0..units).filter(|&u| !most[u].is_empty()).collect();
    let held = (0..units)
        .filter_map(|u| {
            let w = reach.walks_of(u).get(behind[u]).filter(|w| unstarted[u][w.before..].iter().any(|n| *n > 0))?;
            Some(HeldAt { unit: u, row: w.row, task: reach.steps[u][..w.before].iter().flat_map(|s| &s.tasks).copied().find(|&t| !done[t]) })
        })
        .collect();
    Ok(Sequenced { events, undone, waits, far, short, free_end: None, fills, nowhere, walks, held })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::calendar::tests::{day, row};
    use crate::calendar::{Calendar, CalendarRow, Downtime};
    use crate::assign::Assign;
    use crate::inputs::{Fleet, RateOf, RateRow, Unit};
    use crate::paths::{PathRow, Reach};
    use crate::tasks::plan_tasks;
    use crate::tasks::tests::{dig_processes, strip_table};

    /// EX1 at 1,000 BCM/h on waste, LD1 at 500 t/h on coal, everywhere, on one calendar.
    pub(crate) fn excavator_and_loader() -> Fleet {
        Fleet::simple("", &[("EX1", 0, 1000.0), ("LD1", 1, 500.0)])
    }

    /// Round the clock from 1 January 2027: a clock hour is an operating hour.
    pub(crate) fn round_the_clock(fleet: &Fleet) -> Vec<UnitClock> {
        let cal = Calendar::new("", vec![row(day(2027, 1, 1), 24.0)]).unwrap();
        fleet.units.iter().map(|_| UnitClock::new(day(2027, 1, 1), &cal, &[], None, None, 1.0)).collect()
    }

    pub(crate) fn run(table: &zd_core::Table, plan: &Plan, fleet: &Fleet, clocks: &[UnitClock]) -> Vec<Event> {
        let assign = Assign::new(table, plan, fleet).unwrap();
        let s = sequence(plan, &crate::paths::Reach::everywhere(table, plan, fleet, &assign), clocks, &Timeline { start: day(2027, 1, 1) });
        assert!(s.undone.is_empty(), "{} tasks undone", s.undone.len());
        s.events
    }

    fn find(plan: &Plan, words: &str) -> usize {
        (0..plan.tasks.len()).find(|&t| plan.task_words(t) == words).unwrap()
    }

    /// The schedule worked out by hand: one strip of five blocks, U over L, each leaf 10,000 BCM (10 h at 1,000 BCM/h)
    /// and 5,000 t (10 h at 500 t/h), round the clock. The excavator leads, the loader follows; the excavator waits at
    /// 90 h for B5 U's coal before it can take B5 L, and the last coal is done at 120 h.
    #[test]
    fn one_strip_is_scheduled_as_worked_out_by_hand() {
        let table = strip_table(1, 5);
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = excavator_and_loader();
        let events = run(&table, &plan, &fleet, &round_the_clock(&fleet));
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
        assert_eq!(why("Waste dig on 1 › B1 › U"), Why::Released(Release::Start));
        // Released at 20 h by B2 U's waste; the excavator was on B1 L and B2 L until 40 h.
        assert_eq!(why("Waste dig on 1 › B3 › U"), Why::Waited { released: 20.0, by: Release::After { task: find(&plan, "Waste dig on 1 › B2 › U"), rule: 2 } });
        assert_eq!(why("Waste dig on 1 › B5 › L"), Why::Released(Release::After { task: find(&plan, "Coal dig on 1 › B5 › U"), rule: 1 }), "down the stack: the excavator waited for B5 U's coal");
        assert!(events.iter().all(|e| e.rate_row > 0 && (e.worked - 10.0).abs() < 1e-12));
    }

    #[test]
    fn two_strips_keep_the_excavator_busy_and_no_unit_works_two_tasks_at_once() {
        let table = strip_table(2, 5);
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = excavator_and_loader();
        let events = run(&table, &plan, &fleet, &round_the_clock(&fleet));
        assert_eq!(events.len(), 40);
        for u in 0..2 {
            let mut mine: Vec<&Event> = events.iter().filter(|e| e.unit == u).collect();
            mine.sort_by(|a, b| a.start.total_cmp(&b.start));
            assert!(mine.windows(2).all(|w| w[0].finish <= w[1].start), "unit {u} overlaps");
        }
        let mut finish = vec![0.0; plan.tasks.len()];
        for e in &events {
            finish[e.task] = e.finish;
        }
        for e in &events {
            for w in &plan.tasks[e.task].waits_on {
                assert!(finish[w.on] <= e.start, "{} started before {} was done", plan.task_words(e.task), plan.task_words(w.on));
            }
        }
        // Strip 2 waits for nothing on strip 1, so the excavator always has waste to dig: 20 leaves × 10 h, no gap.
        let ex_last = events.iter().filter(|e| e.unit == 0).map(|e| e.finish).fold(0.0, f64::max);
        assert_eq!(ex_last, 200.0);
    }

    fn unit(name: &str) -> Unit {
        Unit { name: name.into(), class: "PC5500".into(), calendar: String::new(), arrives: None, leaves: None, count: 1.0 }
    }

    fn rate(n: usize, who: &str, process: usize, wh: &str, x: f64) -> RateRow {
        RateRow { row: n, who: who.into(), process, where_words: wh.into(), when: zd_core::filter_from_words(wh).unwrap(), from: None, rate: RateOf::Hourly(x) }
    }

    pub(crate) fn path(row: usize, who: &str, line: f64, process: usize, place: &str, advance: bool) -> PathRow {
        let when = zd_core::filter_from_words(place).unwrap();
        let backwards = if place.contains("30-1") || place.contains("3-1") { vec!["strip".to_string()] } else { Vec::new() };
        PathRow { row, who: who.into(), line, process, place: place.into(), when, backwards, advance, ..PathRow::default() }
    }

    /// Two strips of three blocks, waste only. EX1's path is strip 1 then everywhere, EX2's strip 2 then everywhere.
    /// Home first, each digs its own strip's six leaves (60 h) and never crosses. With no paths they take the table's
    /// order: at 10 h EX1 takes strip 1's B1 L and EX2 crosses to strip 1's B2 U.
    #[test]
    fn home_first_keeps_each_unit_on_its_strip_while_it_has_work() {
        let table = strip_table(2, 3);
        let plan = plan_tasks(&table, &dig_processes()[..1]).unwrap();
        let fleet = Fleet { units: vec![unit("EX1"), unit("EX2")], rows: vec![rate(1, "PC5500", 0, "", 1000.0)] };
        let paths = vec![path(1, "EX1", 1.0, 0, "strip: 1", true), path(2, "EX2", 1.0, 0, "strip: 2", true), path(3, "PC5500", 2.0, 0, "", true)];
        let reach = Reach::new(&table, &plan, &fleet, &Assign::new(&table, &plan, &fleet).unwrap(), paths).unwrap();
        let s = sequence(&plan, &reach, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
        assert!(s.undone.is_empty());
        let events = s.events;
        assert!(events.iter().all(|e| e.line == Some(e.unit + 1)), "each from its own line 1");
        let strip = |e: &Event| plan.words[plan.tasks[e.task].row][0].clone();
        assert!(events.iter().all(|e| strip(e) == ["1", "2"][e.unit]), "each unit stays home");
        assert_eq!(events.iter().map(|e| e.finish).fold(0.0, f64::max), 60.0);
        let events = run(&table, &plan, &fleet, &round_the_clock(&fleet));
        let at_ten: Vec<(usize, String)> = events.iter().filter(|e| e.start == 10.0).map(|e| (e.unit, plan.task_words(e.task))).collect();
        assert_eq!(at_ten, [(0, "Waste dig on 1 › B1 › L".to_string()), (1, "Waste dig on 1 › B2 › U".to_string())]);
    }

    /// A unit's own calendar and downtime: the loader works 12 hours a day, the excavator round the clock but loses the
    /// whole of 2 January. One strip of one block: U waste 10 h, then U coal 10 operating hours at 12 a day.
    #[test]
    fn each_unit_works_its_own_hours() {
        let table = strip_table(1, 1);
        let plan = plan_tasks(&table, &dig_processes()).unwrap();
        let fleet = Fleet {
            units: vec![Unit { name: "EX1".into(), class: String::new(), calendar: "Day".into(), arrives: None, leaves: None, count: 1.0 }, Unit { name: "LD1".into(), class: String::new(), calendar: "Half".into(), arrives: None, leaves: None, count: 1.0 }],
            rows: vec![rate(1, "EX1", 0, "", 1000.0), rate(2, "LD1", 1, "", 500.0)],
        };
        let full = Calendar::new("Day", vec![row(day(2027, 1, 1), 24.0)]).unwrap();
        let half = Calendar::new("Half", vec![CalendarRow { from: day(2027, 1, 1), hours: 12.0, availability: 1.0, utilisation: 1.0, count: 1.0 }]).unwrap();
        let lost = Downtime { who: "EX1".into(), from: day(2027, 1, 1), to: day(2027, 1, 1), hours: Some(14.0), reason: "Service".into() };
        let clocks = vec![UnitClock::new(day(2027, 1, 1), &full, &[&lost], None, None, 1.0), UnitClock::new(day(2027, 1, 1), &half, &[], None, None, 1.0)];
        let events = run(&table, &plan, &fleet, &clocks);
        // EX1 has 10 hours on 1 January, spread over the day: U waste is done at midnight (24 h). LD1's U coal is 10 of
        // its 12 hours a day: 20 clock hours into 2 January (44 h). L waste waits for it (down the stack), 10 h round the
        // clock (54 h). L coal: LD1 has 27 operating hours by 54 h and needs 37, which it reaches 2 h into 4 January (74 h).
        let at: Vec<(&str, f64, f64)> = events.iter().map(|e| (["EX1", "LD1"][e.unit], e.start, e.finish)).collect();
        assert_eq!(at, [("EX1", 0.0, 24.0), ("LD1", 24.0, 44.0), ("EX1", 44.0, 54.0), ("LD1", 54.0, 74.0)]);
    }

    /// A unit that leaves takes only the work it can finish; what's left is said, not dropped silently.
    #[test]
    fn a_unit_takes_only_what_it_can_finish_before_it_leaves() {
        let plan = plan_tasks(&strip_table(1, 2), &dig_processes()[..1]).unwrap();
        let fleet = Fleet { units: vec![Unit { name: "EX1".into(), class: String::new(), calendar: String::new(), arrives: None, leaves: Some(day(2027, 1, 1)), count: 1.0 }], rows: vec![rate(1, "EX1", 0, "", 1000.0)] };
        let cal = Calendar::new("", vec![row(day(2027, 1, 1), 24.0)]).unwrap();
        let clocks = vec![UnitClock::new(day(2027, 1, 1), &cal, &[], None, Some(day(2027, 1, 1)), 1.0)];
        let table = strip_table(1, 2);
        let s = sequence(&plan, &crate::paths::Reach::everywhere(&table, &plan, &fleet, &Assign::new(&table, &plan, &fleet).unwrap()), &clocks, &Timeline { start: day(2027, 1, 1) });
        // 24 hours on site: B1 U, then B1 L (first in the table's order), 20 h; B2 U would end at 30 h, past its leaving,
        // and B2 L waits on it.
        assert_eq!(s.events.len(), 2);
        assert_eq!(s.undone.iter().map(|&t| plan.task_words(t)).collect::<Vec<_>>(), ["Waste dig on 1 › B2 › U", "Waste dig on 1 › B2 › L"]);
    }
}
