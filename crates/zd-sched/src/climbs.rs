//! Hauls up a rolling ramp (decision 0142, RR4): the way a load goes up out of a pit with a ramp on what's standing as its
//! digging starts, by the rules of the way out ([`crate::way_out`]), then over the ground to the nearest road.
//!
//! A truck goes from the middle of one block to the middle of the next, on the floor each is dug to, at the grade between
//! them, no steeper than the ramp's: a steeper step takes as much road as that grade needs. It's out on ground nothing has been dug from, or a block's length past the end of a strip or over the side of the
//! pit. The first of those a road comes to is a way up; another is one too where getting to it over the ground from the
//! first would take longer. Which is best hangs on where the load is going, so that's settled with the roads.
//!
//! It starts under the piece being dug. Where that's dug past everything beside it, it climbs out of its own cut first, at the
//! ramp's grade, to the floor the digger is on, which is where the way out is asked from.
//!
//! A block with no way out still has to be hauled, or the schedule would stop for it: it's lifted straight up at the
//! ramp's grade, and its way says so.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use crate::hauls::{Access, Leg, Network, On, Route, Speeds};
use crate::ramps::{Ramps, Stack};
use crate::tasks::Plan;
use crate::way_out::{Floor, Pit};

/// A block of a pit with a ramp, as a truck gets about it.
#[derive(Debug)]
struct Site {
    /// Its middle at its top, then at the floor of each of its pieces; none where the solids don't say.
    at: Vec<Option<[f64; 3]>>,
    /// Where its top meets the roads.
    top: Vec<Access>,
    /// A block's length past the end of the strip or over the side of the pit, for one there, and where that meets them.
    over: Option<([f64; 3], Vec<Access>)>,
}

/// The pits with a ramp whose top a road comes to, for the way up out of them. Worked out once a setup.
#[derive(Debug)]
pub(crate) struct Climbs {
    pits: Vec<Vec<Site>>,
    /// The roads that come to each pit's top, by their rows.
    pub roads: Vec<Vec<u32>>,
    grades: Vec<f64>,
    /// Each piece's pit, block and place down the block.
    of: HashMap<u32, [u32; 3]>,
}

impl Climbs {
    /// `middles` are the middles of the scheduled table's solids, a row a leaf. None with no ramps.
    pub fn new(ramps: &Ramps, middles: &[Option<[f64; 3]>], network: &Network) -> Option<Climbs> {
        if ramps.pits.is_empty() {
            return None;
        }
        let mut out = Climbs { pits: Vec::new(), roads: Vec::new(), grades: ramps.grades.clone(), of: HashMap::new() };
        for (p, strips) in ramps.pits.iter().enumerate() {
            let pit = Pit::new(strips);
            for (b, s) in pit.blocks.iter().enumerate() {
                s.leaves.iter().enumerate().for_each(|(i, &leaf)| {
                    out.of.insert(leaf, [p as u32, b as u32, i as u32]);
                });
            }
            let on = |s: &Stack, i: usize| middles[s.leaves[i.max(1) - 1] as usize].filter(|_| s.floors[i].is_finite()).map(|m| [m[0], m[1], s.floors[i]]);
            let meets = |at: Option<[f64; 3]>| at.map(|at| network.access(at)).unwrap_or_default();
            let sites: Vec<Site> = (0..pit.blocks.len())
                .map(|b| {
                    let s = pit.blocks[b];
                    let at: Vec<_> = (0..s.floors.len()).map(|i| on(s, i)).collect();
                    // On as it was going, up to the ground there.
                    let past = pit.before(b).and_then(|a| on(pit.blocks[a], 0)).zip(at[0]).map(|(a, z)| [2.0 * z[0] - a[0], 2.0 * z[1] - a[1], z[2]]);
                    Site { top: meets(at[0]), over: past.filter(|_| pit.edge(b)).map(|x| (x, network.access(x))), at }
                })
                .collect();
            let mut roads: Vec<u32> = sites.iter().flat_map(|s| s.top.iter().chain(s.over.iter().flat_map(|o| &o.1))).map(|a| a.road).collect();
            roads.sort_unstable();
            roads.dedup();
            out.roads.push(roads);
            out.pits.push(sites);
        }
        Some(out)
    }

    /// The pit a piece is in, by its place, where it's one with a ramp.
    pub fn pit_of(&self, leaf: usize) -> Option<usize> {
        self.of.get(&(leaf as u32)).map(|p| p[0] as usize)
    }

    /// Where a way up meets the roads.
    pub fn access(&self, x: &Exit) -> &[Access] {
        let s = &self.pits[x.pit as usize][x.block as usize];
        if x.over { &s.over.as_ref().expect("it left over the edge").1 } else { &s.top }
    }
}

/// A stretch of a way up: where it goes to, and how far a truck goes to get there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stretch {
    to: [f64; 3],
    metres: f64,
}

/// A way up out of a pit from a block, to ground a road comes to.
#[derive(Debug, Clone, PartialEq)]
pub struct Exit {
    pit: u32,
    block: u32,
    /// Off the edge of the pit there, not on the block's own top.
    over: bool,
    /// Travelling minutes up it loaded and back down empty.
    pub minutes: f64,
    /// Whether it's lifted straight up, there being no way out.
    pub lifted: bool,
    from: [f64; 3],
    way: Vec<Stretch>,
}

/// The ways up from a block at a moment.
pub type Up = Arc<Vec<Exit>>;

impl Exit {
    /// Where it leaves the pit.
    pub fn top(&self) -> [f64; 3] {
        self.way.last().map_or(self.from, |s| s.to)
    }

    /// The way through the roads from its top with the way up before it, and down it after where the truck comes back
    /// another way.
    pub(crate) fn before(&self, roads: Route, speeds: &Speeds) -> Route {
        let same = roads.back.is_empty();
        let mut up: Vec<Leg> = Vec::new();
        let mut at = self.from;
        for (k, s) in self.way.iter().enumerate() {
            let on = if self.lifted && k == 0 { On::Lifted } else { On::Ramp };
            let [loaded, empty] = each_way(speeds, s.metres, s.to[2] - at[2]);
            let slope = |rise: f64, metres: f64| if (100.0 * rise).abs() < metres { 0 } else { rise.signum() as i8 };
            let climbs = slope(s.to[2] - at[2], s.metres);
            match up.last_mut().filter(|l| l.on == on && slope(l.rise(), l.metres) == climbs) {
                Some(l) => {
                    l.points.push(s.to);
                    l.metres += s.metres;
                    l.loaded = l.loaded.map(|m| m + loaded);
                    l.empty = l.empty.map(|m| m + empty);
                }
                None => up.push(Leg { on, points: vec![at, s.to], metres: s.metres, loaded: Some(loaded), empty: same.then_some(empty) }),
            }
            at = s.to;
        }
        let ground = |l: Leg| if l.on == On::Bench { Leg { on: On::Ground, ..l } } else { l };
        let mut back: Vec<Leg> = roads.back.into_iter().map(ground).collect();
        if !same {
            // Down it again, each stretch the other way round.
            let mut down: Vec<Leg> = Vec::new();
            for l in up.iter().rev() {
                let mut points = l.points.clone();
                points.reverse();
                down.push(Leg { points, loaded: None, empty: None, ..l.clone() });
            }
            let mut empties = vec![0.0; up.len()];
            let (mut k, mut gone, mut at) = (0, 0, self.from);
            for s in &self.way {
                empties[k] += each_way(speeds, s.metres, s.to[2] - at[2])[1];
                (gone, at) = (gone + 1, s.to);
                if gone + 1 == up[k].points.len() {
                    (k, gone) = (k + 1, 0);
                }
            }
            down.iter_mut().zip(empties.into_iter().rev()).for_each(|(l, m)| l.empty = Some(m));
            back.extend(down);
        }
        up.extend(roads.there.into_iter().map(ground));
        Route { there: up, back }
    }
}

/// Minutes over a stretch that rises so much: up it loaded, and back down it empty.
fn each_way(speeds: &Speeds, metres: f64, rise: f64) -> [f64; 2] {
    if metres <= 0.0 {
        return [0.0; 2];
    }
    let grade = 100.0 * rise / metres;
    [speeds.minutes(metres, grade, None, true), speeds.minutes(metres, -grade, None, false)]
}

fn there_and_back(speeds: &Speeds, metres: f64, rise: f64) -> f64 {
    each_way(speeds, metres, rise).iter().sum()
}

fn plan(a: [f64; 3], b: [f64; 3]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The pits with a ramp as they stand at a moment, dug as a run goes or from when it finished each task.
pub struct PitsNow<'a> {
    climbs: &'a Climbs,
    speeds: &'a [Speeds],
    plan: &'a Plan,
    pits: Vec<Pit<'a>>,
    /// How many pieces have been dug in each pit.
    changed: Vec<u32>,
    /// The digging tasks each piece still has.
    left: Vec<u32>,
    /// What's still to be dug and when, the last first, where that's known.
    to_come: Vec<(f64, u32)>,
    /// The last ways up asked for, by the piece and the speeds, with how much its pit had been dug.
    kept: RefCell<HashMap<(u32, usize), (u32, Up)>>,
    /// The steps between the blocks of each pit as it stands, for each speeds asked of, and with nothing dug.
    steps: RefCell<HashMap<(usize, usize), Steps>>,
    whole: RefCell<HashMap<(usize, usize), Steps>>,
    /// The ways over the ground from each block's top as if nothing were dug.
    tops: RefCell<HashMap<(u32, u32, usize), Up>>,
}

impl<'a> PitsNow<'a> {
    /// Before anything is dug.
    pub(crate) fn new(climbs: &'a Climbs, speeds: &'a [Speeds], plan: &'a Plan) -> PitsNow<'a> {
        let mut left = vec![0; plan.words.len()];
        for t in plan.tasks.iter().filter(|t| plan.processes[t.process].digs) {
            t.parts.iter().for_each(|p| left[p.0] += 1);
        }
        let pits: Vec<Pit<'a>> = plan.ramps.pits.iter().map(|s| Pit::new(s)).collect();
        PitsNow { climbs, speeds, plan, changed: vec![0; pits.len()], pits, left, to_come: Vec::new(), kept: RefCell::default(), steps: RefCell::default(), whole: RefCell::default(), tops: RefCell::default() }
    }

    /// Before anything is dug, with when a run finished each task, for [`PitsNow::on_to`].
    pub(crate) fn of_run(climbs: &'a Climbs, speeds: &'a [Speeds], plan: &'a Plan, finished: &[Option<f64>]) -> PitsNow<'a> {
        let mut out = PitsNow::new(climbs, speeds, plan);
        let dug = plan.dug(|t| finished[t].map(|f| [0.0, f]));
        out.to_come = climbs.of.keys().filter_map(|&l| dug[l as usize].map(|d| (d[1], l))).filter(|d| d.0.is_finite()).collect();
        out.to_come.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        out
    }

    /// On to a later moment of that run.
    pub fn on_to(&mut self, at: f64) {
        while let Some((_, leaf)) = self.to_come.pop_if(|d| d.0 <= at) {
            self.gone(leaf as usize);
        }
    }

    /// A task done, as a run goes.
    pub(crate) fn dug(&mut self, task: usize) {
        let plan = self.plan;
        let task = &plan.tasks[task];
        if plan.processes[task.process].digs {
            for &(leaf, _) in &task.parts {
                self.left[leaf] -= 1;
                if self.left[leaf] == 0 {
                    self.gone(leaf);
                }
            }
        }
    }

    fn gone(&mut self, leaf: usize) {
        if let Some(&[p, b, i]) = self.climbs.of.get(&(leaf as u32)) {
            let (pit, b) = (p as usize, b as usize);
            self.pits[pit].dig(b, i as usize);
            self.changed[pit] += 1;
            let mut all = std::mem::take(self.steps.get_mut());
            for ((_, speeds), steps) in all.iter_mut().filter(|(k, _)| k.0 == pit) {
                let speeds = &self.speeds[*speeds];
                (steps.floor[b], steps.at[b]) = (self.pits[pit].floor(b), self.climbs.pits[pit][b].at[self.pits[pit].gone(b)]);
                self.step_from(pit, b, speeds, steps);
                self.pits[pit].next(b).iter().for_each(|n| self.step_from(pit, n.block as usize, speeds, steps));
            }
            *self.steps.get_mut() = all;
        }
    }

    /// The ways up from a piece being dug now for a truck of these speeds, from its own floor. None out of a pit with no
    /// ramp, where no road comes to the top of it, or where the solids don't say.
    pub(crate) fn up(&self, leaf: usize, speeds: usize) -> Option<Up> {
        let &[p, b, i] = self.climbs.of.get(&(leaf as u32))?;
        let pit = p as usize;
        if self.climbs.roads[pit].is_empty() {
            return None;
        }
        let key = (leaf as u32, speeds);
        if let Some((_, up)) = self.kept.borrow().get(&key).filter(|k| k.0 == self.changed[pit]) {
            return Some(up.clone()).filter(|u| !u.is_empty());
        }
        let (now, sites) = (&self.pits[pit], &self.climbs.pits[pit]);
        let (block, piece) = (b as usize, i as usize);
        let v = &self.speeds[speeds];
        let mut kept = self.steps.borrow_mut();
        let steps = kept.entry((pit, speeds)).or_insert_with(|| {
            let blocks = 0..sites.len();
            self.steps(pit, v, blocks.clone().map(|x| now.floor(x)).collect(), blocks.map(|x| sites[x].at[now.gone(x)]).collect())
        });
        let mut found = sites[block].at[piece + 1].map_or(Vec::new(), |at| self.search(pit, block, now.floor_under(block, piece), at, steps, v));
        if found.is_empty() {
            // Dug past what's beside it: up out of its own cut to the floor it's dug from, and on from there.
            let on_it = steps.at[block].map_or(Vec::new(), |at| self.search(pit, block, steps.floor[block], at, steps, v));
            found = self.first_up(pit, block, piece, now.gone(block), speeds, &on_it, false);
        }
        drop(kept);
        if found.is_empty() {
            found = self.lift(pit, block, piece, speeds);
        }
        let up = Arc::new(found);
        self.kept.borrow_mut().insert(key, (self.changed[pit], up.clone()));
        Some(up).filter(|u| !u.is_empty())
    }

    /// The ways from a piece lifted straight up at the ramp's grade, whatever's standing: how a load is taken before
    /// there's a run to say what is.
    pub(crate) fn lifted(&self, leaf: usize, speeds: usize) -> Vec<Exit> {
        let Some(&[p, b, i]) = self.climbs.of.get(&(leaf as u32)).filter(|x| !self.climbs.roads[x[0] as usize].is_empty()) else { return Vec::new() };
        self.lift(p as usize, b as usize, i as usize, speeds)
    }

    fn lift(&self, pit: usize, block: usize, piece: usize, speeds: usize) -> Vec<Exit> {
        let sites = &self.climbs.pits[pit];
        let key = (pit as u32, block as u32, speeds);
        let kept = self.tops.borrow().get(&key).cloned();
        let tops = kept.unwrap_or_else(|| {
            let v = &self.speeds[speeds];
            let mut whole = self.whole.borrow_mut();
            let blocks = 0..sites.len();
            let steps = whole.entry((pit, speeds)).or_insert_with(|| self.steps(pit, v, blocks.clone().map(|x| self.pits[pit].ground(x)).collect(), blocks.map(|x| sites[x].at[0]).collect()));
            let found = Arc::new(sites[block].at[0].map_or(Vec::new(), |at| self.search(pit, block, steps.floor[block], at, steps, v)));
            self.tops.borrow_mut().insert(key, found.clone());
            found
        });
        self.first_up(pit, block, piece, 0, speeds, &tops, true)
    }

    /// The ways from one of a block's floors with the climb to there from under a piece first, at the ramp's grade.
    #[allow(clippy::too_many_arguments)]
    fn first_up(&self, pit: usize, block: usize, piece: usize, to: usize, speeds: usize, ways: &[Exit], lifted: bool) -> Vec<Exit> {
        let at = &self.climbs.pits[pit][block].at;
        let (Some(from), Some(to)) = (at[piece + 1], at[to]) else { return Vec::new() };
        let rise = to[2] - from[2];
        let metres = rise.max(0.0) / self.climbs.grades[pit];
        let minutes = there_and_back(&self.speeds[speeds], metres, rise);
        let first = Stretch { to, metres };
        ways.iter().map(|x| Exit { minutes: x.minutes + minutes, lifted, from, way: std::iter::once(first).chain(x.way.iter().copied()).collect(), ..x.clone() }).collect()
    }

    /// The ways out from a block on a floor and a place, the quickest first, by the steps between the blocks as `steps` has them.
    fn search(&self, pit: usize, from: usize, floor: Floor, start: [f64; 3], steps: &Steps, speeds: &Speeds) -> Vec<Exit> {
        const NONE: u32 = u32::MAX;
        let (now, sites) = (&self.pits[pit], &self.climbs.pits[pit]);
        let level = there_and_back(speeds, 1.0, 0.0);
        // A way out serves for what's past it where every road that comes to the pit's top comes to it.
        let all = &self.climbs.roads[pit];
        let every = |of: &[Access]| all.iter().all(|r| of.iter().any(|a| a.road == *r));
        let mut serves: Vec<([f64; 3], f64)> = Vec::new();
        let mut out: Vec<Exit> = Vec::new();
        let (mut far, mut came) = (vec![f64::INFINITY; sites.len()], vec![NONE; sites.len()]);
        far[from] = 0.0;
        let mut heap = BinaryHeap::from([Reverse((Far(0.0), from as u32))]);
        let own = self.leave(pit, from, floor, start, speeds);
        while let Some(Reverse((Far(minutes), b))) = heap.pop() {
            let b = b as usize;
            let here = if b == from { start } else { steps.at[b].expect("only blocks with a place are come to") };
            if minutes > far[b] || serves.iter().any(|(x, m)| m + plan(*x, here) * level <= minutes) {
                continue;
            }
            if let Some(leave) = if b == from { own } else { steps.leave[b] } {
                let site = &sites[b];
                let access = if leave.over { &site.over.as_ref().expect("it leaves over the edge").1 } else { &site.top };
                if !access.is_empty() {
                    let mut way: Vec<Stretch> = Vec::new();
                    let mut k = b;
                    while came[k] != NONE {
                        let a = came[k] as usize;
                        let to = steps.at[k].expect("come to");
                        way.push(Stretch { to, metres: self.length(pit, if a == from { start } else { steps.at[a].expect("come from") }, to) });
                        k = a;
                    }
                    way.reverse();
                    way.extend(leave.last);
                    let minutes = minutes + leave.minutes;
                    let top = leave.last.map_or(here, |l| l.to);
                    if every(access) {
                        serves.push((top, minutes));
                    }
                    // On the ground, one out before it that comes to all its roads and is as near over the ground does for it. One off
                    // the edge is always kept: there are few, and it may come to the road nearer the dump.
                    let meets = |x: &Exit| access.iter().all(|a| self.climbs.access(x).iter().any(|o| o.road == a.road));
                    let done = leave.last.is_none() && out.iter().any(|x| x.minutes + plan(x.top(), top) * level <= minutes && meets(x));
                    out.extend((!done).then_some(Exit { pit: pit as u32, block: b as u32, over: leave.over, minutes, lifted: false, from: start, way }));
                    if leave.last.is_none() && every(access) {
                        continue;
                    }
                }
            }
            let mut on = |k: usize, step: f64| {
                let m = minutes + step;
                if m < far[k] {
                    (far[k], came[k]) = (m, b as u32);
                    heap.push(Reverse((Far(m), k as u32)));
                }
            };
            if b == from {
                for &to in now.next(b) {
                    let k = to.block as usize;
                    if let Some(there) = steps.at[k].filter(|_| Pit::goes_from(floor, steps.floor[k], to)) {
                        on(k, there_and_back(speeds, self.length(pit, start, there), there[2] - start[2]));
                    }
                }
            } else {
                for (to, step) in now.next(b).iter().zip(&steps.minutes[b]) {
                    on(to.block as usize, *step);
                }
            }
        }
        out.sort_by(|a, b| a.minutes.total_cmp(&b.minutes).then(a.block.cmp(&b.block)));
        out
    }

    /// How far a truck goes from one middle to the next: as far as it is, or where that's steeper than the ramp's grade, as from strip
    /// to strip where they're narrow, as much road as that grade takes.
    fn length(&self, pit: usize, a: [f64; 3], b: [f64; 3]) -> f64 {
        plan(a, b).max((b[2] - a[2]).abs() / self.climbs.grades[pit])
    }

    /// How a truck leaves the pit at a block on a floor and a place, where it's out there: on the ground nothing more; else off the
    /// edge as it was going, or in a strip of one block up to its own top at the ramp's grade.
    fn leave(&self, pit: usize, b: usize, floor: Floor, at: [f64; 3], speeds: &Speeds) -> Option<Leave> {
        if !self.pits[pit].out_at(b, floor) {
            return None;
        }
        if floor.is_ground() {
            return Some(Leave { minutes: 0.0, over: false, last: None });
        }
        let site = &self.climbs.pits[pit][b];
        let (to, metres, over) = match (&site.over, site.at[0]) {
            (Some((to, _)), _) => (*to, self.length(pit, at, *to), true),
            (None, top) => (top?, (top?[2] - at[2]).max(0.0) / self.climbs.grades[pit], false),
        };
        Some(Leave { minutes: there_and_back(speeds, metres, to[2] - at[2]), over, last: Some(Stretch { to, metres }) })
    }

    /// The steps between all a pit's blocks on the floors they have.
    fn steps(&self, pit: usize, speeds: &Speeds, floors: Vec<Floor>, at: Vec<Option<[f64; 3]>>) -> Steps {
        let now = &self.pits[pit];
        let mut out = Steps { floor: floors, at, minutes: (0..now.blocks.len()).map(|b| vec![f64::INFINITY; now.next(b).len()]).collect(), leave: vec![None; now.blocks.len()] };
        (0..now.blocks.len()).for_each(|b| self.step_from(pit, b, speeds, &mut out));
        out
    }

    /// Those from one block, worked out again.
    fn step_from(&self, pit: usize, b: usize, speeds: &Speeds, steps: &mut Steps) {
        for (i, &to) in self.pits[pit].next(b).iter().enumerate() {
            let k = to.block as usize;
            let ends = steps.at[b].zip(steps.at[k]).filter(|_| Pit::goes_from(steps.floor[b], steps.floor[k], to));
            steps.minutes[b][i] = ends.map_or(f64::INFINITY, |(a, z)| there_and_back(speeds, self.length(pit, a, z), z[2] - a[2]));
        }
        steps.leave[b] = steps.at[b].and_then(|at| self.leave(pit, b, steps.floor[b], at, speeds));
    }
}

/// The least minutes first.
#[derive(PartialEq)]
struct Far(f64);

impl Eq for Far {}

impl PartialOrd for Far {
    fn partial_cmp(&self, o: &Far) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Far {
    fn cmp(&self, o: &Far) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}

/// How a truck leaves the pit at a block: the minutes there and back, whether over the edge, and the last stretch.
#[derive(Debug, Clone, Copy)]
struct Leave {
    minutes: f64,
    over: bool,
    last: Option<Stretch>,
}

/// The minutes there and back between a pit's blocks for trucks of some speeds, kept so a way up only adds them: as one piece is
/// dug, only the steps to and from its block change.
struct Steps {
    floor: Vec<Floor>,
    /// The middle of each block on that floor.
    at: Vec<Option<[f64; 3]>>,
    /// To each of the blocks beside it, in their order; no end of them where a truck can't go.
    minutes: Vec<Vec<f64>>,
    leave: Vec<Option<Leave>>,
}
