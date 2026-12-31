//! How close a run's hauls are to the best they could be (decision 0139, DH6): the least truck time its own loads could
//! have taken, each by the same unit on the same day, had they been shared among the dumps open to them another way.
//!
//! A run sends each load on its own, by its line's pick. Sharing them all at once is a linear programme: how much of each load goes
//! to each dump block some line lets it use that was open as it was sent, no more in any block than its room. It's
//! asked as the truck hours saved by moving BCM off where the run sent it, so moving nothing is always an answer and the
//! best is never worse than the run.
//!
//! What was open is what the run had open: a lift opened by filling the one below stays open here whether or not the best
//! fills it, so the least may be a little less than any real plan's. A run found close to it is close.
//!
//! A mine has far too many ways to list. Waste in one dump block is much alike in what moving it on would save, so the
//! programme starts with the best load to move from each block to each of those near it, and the solver's worth of room says which
//! more could help, till what's left to gain is nothing.

use std::collections::{BTreeMap, HashSet};

use crate::blend::{Lp, Solver};
use crate::dumps::Dumps;
use crate::tasks::Plan;
use crate::climbs::Up;
use crate::trucks::Haulage;

/// A piece of a run hauled to a dump block: when it was sent, where, and what it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Hauled {
    pub unit: usize,
    pub task: usize,
    /// The clock hour it was started.
    pub start: f64,
    pub to: usize,
    pub bcm: f64,
    /// The cubes it made there.
    pub loose: f64,
    /// Minutes a cycle, and the truck hours all of it took.
    pub minutes: f64,
    pub hours: f64,
    /// The ways up out of its pit as it was sent, from one with a rolling ramp.
    pub up: Option<Up>,
}

/// Part of a load the best sends elsewhere: its BCM, and the truck hours that saves; under 0 where it goes further to
/// make room for another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub load: usize,
    pub to: usize,
    pub bcm: f64,
    pub saved: f64,
}

/// The truck hours some loads took, the least found for them with what goes elsewhere for it, and what no sharing could be
/// under: the same, but where too many ways are too alike to settle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Best {
    pub hours: f64,
    pub least: f64,
    pub floor: f64,
    pub moved: Vec<Moved>,
}

/// How many dump blocks in demand, and how many with room left, a block's loads are offered at once: further than their own or
/// not, as going further may make the room another needs.
const NEAREST: [usize; 2] = [40, 8];
/// What's left to gain is nothing under this part of the truck hours.
const NEAR: f64 = 1e-5;
/// Rounds of adding ways: a guard, as a programme takes a few.
const ROUNDS: usize = 40;
/// Far apart in any list, so blocks one after another don't start beside each other.
const STRIDE: usize = 7_919;
/// Cubes: less room than this is none.
const ROOM: f64 = 1e-6;

/// Where each load could have gone in a run.
pub struct Offers<'a> {
    dumps: &'a Dumps,
    haulage: &'a Haulage,
    plan: &'a Plan,
    /// For each line, its dump blocks in the order they opened, with the clock hour.
    opened: Vec<Vec<(f64, u32)>>,
}

/// A way for a load: BCM of it to a dump block, the truck hours each saves, and the cubes each makes there.
#[derive(Debug, Clone, Copy)]
struct Way {
    load: usize,
    to: usize,
    gain: f64,
    swell: f64,
}

/// How much of each load is in question, and the cubes left in each dump block once all of them are where the run put them.
struct Shared<'a> {
    loads: &'a [Hauled],
    /// Loads by their places, and the part of each.
    parts: &'a [(usize, f64)],
    spare: &'a [f64],
    /// Whether a dump block could take any of it: one full that none of these loads went to never can.
    could: Vec<bool>,
    /// The dump blocks they went to, each with its parts' places.
    from: Vec<(usize, Vec<usize>)>,
}

impl<'a> Shared<'a> {
    fn new(loads: &'a [Hauled], parts: &'a [(usize, f64)], spare: &'a [f64]) -> Shared<'a> {
        let mut could: Vec<bool> = spare.iter().map(|r| *r > ROOM).collect();
        let mut from: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (k, &(i, _)) in parts.iter().enumerate() {
            could[loads[i].to] = true;
            from.entry(loads[i].to).or_default().push(k);
        }
        Shared { loads, parts, spare, could, from: from.into_iter().collect() }
    }
}

impl<'a> Offers<'a> {
    /// `opened` is the clock hour the run opened each dump block at.
    pub fn new(dumps: &'a Dumps, haulage: &'a Haulage, plan: &'a Plan, opened: &[Option<f64>]) -> Offers<'a> {
        let by_line = dumps.line_blocks().iter().map(|blocks| {
            let mut of: Vec<(f64, u32)> = blocks.iter().filter(|&&b| dumps.room[b as usize] > 0.0).filter_map(|&b| Some((opened[b as usize]?, b))).collect();
            of.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            of
        });
        Offers { dumps, haulage, plan, opened: by_line.collect() }
    }

    /// The dump blocks a load could have gone to other than its own: those a line on that day lets it use, open as it was sent, with
    /// a cycle time; each with the truck hours a BCM of it would save, and the first such line's swell.
    fn ways(&self, load: &Hauled, could: &[bool], seen: &mut HashSet<u32>, mut to: impl FnMut(usize, f64, f64)) {
        let minutes = self.haulage.minutes_from(load.unit, &self.plan.tasks[load.task], load.start, load.up.as_ref());
        let an_hour = load.hours / load.bcm / load.minutes;
        let lines = self.dumps.lines_on(load.task, load.start);
        let once = lines.len() < 2;
        seen.clear();
        for (line, swell) in lines {
            let of = &self.opened[line];
            let of = &of[..of.partition_point(|o| o.0 <= load.start + SOON)];
            for &(_, b) in of {
                if b as usize == load.to || !could[b as usize] || !once && !seen.insert(b) {
                    continue;
                }
                if let Some(m) = minutes(b as usize) {
                    to(b as usize, an_hour * (load.minutes - m), swell);
                }
            }
        }
    }

    /// The best a whole run's loads could have done, with the cubes the run left in each dump block.
    pub fn best(&self, loads: &[Hauled], spare: &[f64], solver: &(dyn Solver + Sync)) -> Result<Best, String> {
        let parts: Vec<(usize, f64)> = (0..loads.len()).map(|i| (i, 1.0)).collect();
        self.of(&Shared::new(loads, &parts, spare), solver)
    }

    /// The best some parts of the loads could have done, as a period's: `spare` is the room left once they're all in.
    pub fn best_of(&self, loads: &[Hauled], parts: &[(usize, f64)], spare: &[f64], solver: &(dyn Solver + Sync)) -> Result<Best, String> {
        self.of(&Shared::new(loads, parts, spare), solver)
    }

    /// What more could help, by the truck hours a cube of room is `worth` and those a BCM of each part already `makes`: from each
    /// dump block to those near it, the part that gains the most. With the truck hours every part would gain, each going its best way.
    fn worthwhile(&self, s: &Shared<'_>, first: bool, worth: &[f64], makes: &[f64]) -> (f64, Vec<(usize, Way)>) {
        let found = crate::side_by_side(s.from.len(), |at| {
            let (own, parts) = &s.from[at];
            let mut seen = HashSet::new();
            let mut best: Vec<Option<(f64, usize, Way)>> = vec![None; worth.len()];
            let mut gained = 0.0;
            for &k in parts {
                let (load, part) = s.parts[k];
                let l = &s.loads[load];
                let left = worth[*own] * l.loose / l.bcm;
                let mut most = 0.0_f64;
                self.ways(l, &s.could, &mut seen, |to, gain, swell| {
                    let net = gain + left - worth[to] * swell;
                    most = most.max(net);
                    let more = net - makes[k];
                    if (first || more > 0.0) && best[to].is_none_or(|b| more > b.0) {
                        best[to] = Some((more, k, Way { load, to, gain, swell }));
                    }
                });
                gained += most * l.bcm * part;
            }
            // Many are often as good as each other: each block starts at its own, so between them all are offered at once.
            let n = worth.len();
            let turned = (0..n).map(|b| (b + own * STRIDE) % n).filter_map(|b| best[b]);
            let mut kinds: [Vec<(f64, usize, Way)>; 2] = Default::default();
            turned.for_each(|b| kinds[usize::from(s.spare[b.2.to] > ROOM)].push(b));
            for (kind, most) in kinds.iter_mut().zip(NEAREST) {
                kind.sort_by(|a, b| b.0.total_cmp(&a.0));
                kind.truncate(most);
            }
            (gained, kinds.into_iter().flatten().map(|(_, k, w)| (k, w)).collect::<Vec<_>>())
        });
        found.into_iter().fold((0.0, Vec::new()), |(gained, mut all), (g, ways)| {
            all.extend(ways);
            (gained + g, all)
        })
    }

    fn of(&self, s: &Shared<'_>, solver: &(dyn Solver + Sync)) -> Result<Best, String> {
        let hours: f64 = s.parts.iter().map(|&(i, part)| s.loads[i].hours * part).sum();
        let bcm: Vec<f64> = s.parts.iter().map(|&(i, part)| s.loads[i].bcm * part).collect();
        // The solver's numbers are kept near 1.
        let one = bcm.iter().copied().fold(0.0, f64::max);
        if one <= 0.0 || hours <= 0.0 {
            return Ok(Best { hours, least: hours, floor: hours, moved: Vec::new() });
        }
        let an_hour = hours / bcm.iter().sum::<f64>();
        let (mut worth, mut makes) = (vec![0.0; s.spare.len()], vec![0.0; s.parts.len()]);
        let mut ways: Vec<(usize, Way)> = Vec::new();
        let mut there: HashSet<(usize, usize)> = HashSet::new();
        let mut x: Vec<f64> = Vec::new();
        let (mut saved, mut most_saved) = (0.0, f64::INFINITY);
        for round in 0.. {
            let (gained, found) = self.worthwhile(s, round == 0, &worth, &makes);
            // No sharing saves more than this: every BCM at the most it gains, and the room at what it's worth.
            let room: f64 = worth.iter().zip(s.spare).map(|(w, r)| w * r.max(0.0)).sum();
            let most = room + gained;
            most_saved = most_saved.min(most);
            if most_saved - saved <= NEAR * hours || round == ROUNDS {
                break;
            }
            let had = ways.len();
            ways.extend(found.into_iter().filter(|(k, w)| there.insert((*k, w.to))));
            if ways.len() == had {
                break;
            }

            let mut rows: Vec<(Vec<(usize, f64)>, f64)> = Vec::new();
            let mut of_part: BTreeMap<usize, usize> = BTreeMap::new();
            let mut of_dump: BTreeMap<usize, usize> = BTreeMap::new();
            for (_, w) in &ways {
                of_dump.entry(w.to).or_insert_with(|| {
                    rows.push((Vec::new(), s.spare[w.to].max(0.0) / one));
                    rows.len() - 1
                });
            }
            for (v, (k, w)) in ways.iter().enumerate() {
                let part = *of_part.entry(*k).or_insert_with(|| {
                    rows.push((Vec::new(), bcm[*k] / one));
                    rows.len() - 1
                });
                rows[part].0.push((v, 1.0));
                rows[of_dump[&w.to]].0.push((v, w.swell));
                let l = &s.loads[w.load];
                if let Some(own) = of_dump.get(&l.to) {
                    rows[*own].0.push((v, -l.loose / l.bcm));
                }
            }
            let solved = solver.most(&Lp { gain: ways.iter().map(|(_, w)| w.gain / an_hour).collect(), rows })?;
            worth.fill(0.0);
            for (b, row) in of_dump {
                worth[b] = solved.worth[row].max(0.0) * an_hour;
            }
            for (k, row) in of_part {
                makes[k] = solved.worth[row].max(0.0) * an_hour;
            }
            x = solved.x.iter().map(|x| x.max(0.0) * one).collect();
            saved = x.iter().zip(&ways).map(|(x, (_, w))| x * w.gain).sum();
        }
        let moved = ways.iter().zip(&x).filter(|(_, x)| **x > 1e-9 * one).map(|((_, w), x)| Moved { load: w.load, to: w.to, bcm: *x, saved: x * w.gain }).collect();
        Ok(Best { hours, least: hours - saved, floor: (hours - most_saved).min(hours - saved), moved })
    }
}

/// Hours within which a dump that opens as a load is sent was open to it.
const SOON: f64 = 1e-9;
