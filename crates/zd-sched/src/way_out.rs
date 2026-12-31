//! Whether trucks have a way out of a pit with a rolling ramp from every piece as it's dug (decision 0142): along a strip
//! a step of the ramp at a time, and across to the next strip on the same bench, to ground nothing has been dug from.
//!
//! Benches are matched by the table's own order, never by height: a block dug to between two places of the pit's stack is
//! on the level with another dug to between the same two, so one without a parting its neighbour has still meets it.
//! Where seams subcrop or pinch out, floors at much the same height can be places apart: so where the solids are there a
//! truck also gets between two floors no further apart than the ramp's grade over a block's length.
//! Ground not dug yet is the surface, and the surface is the way out; so is the end of a strip a step below it: no further
//! below its block's own surface than a truck climbs over the block, as a surface that isn't flat starts blocks benches
//! apart. The sides of the pit, along its first and last strips, are edges the same way. Where no solids say, it's the
//! block's own first piece.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::ramps::{Ramps, Stack};

/// Heights this close are the same (m).
const ON_THE_LEVEL: f64 = 0.01;

/// When a leaf's digging starts and finishes, in any unit; none where it isn't dug.
pub type Dug = Option<[f64; 2]>;

/// A block's floor among the pit's places: the last one dug, and the last before the next one it has. -1 is the surface.
#[derive(Clone, Copy)]
pub(crate) struct Floor {
    top: i32,
    under: i32,
    /// Its height, where the solids say (m).
    at: f64,
}

impl Floor {
    /// Whether nothing is dug there.
    pub fn is_ground(&self) -> bool {
        self.top < 0
    }
}

/// A block a truck may go to: how many places apart the floors may be, and how far in height (m).
#[derive(Clone, Copy)]
pub(crate) struct Next {
    pub block: u32,
    step: i32,
    climb: f64,
}

/// A block as it stands at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// The piece its floor is on top of, or its last one where all of it is dug.
    pub leaf: u32,
    /// How high its floor is (m); not a number where the solids don't say.
    pub floor: f64,
}

/// The ways out for trucks at a moment, in the pits with a ramp.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaysOut {
    /// Each piece being dug, the floor it's dug from and whether trucks have a way out of there.
    pub digging: Vec<(u32, Stop, bool)>,
    /// The way out from each of them, block to block toward the surface, a leg two of them share given once.
    pub legs: Vec<[Stop; 2]>,
    /// Where they leave off a strip's end or over the side of the pit: the block before the last where there's one, the last,
    /// and its top (m).
    pub ends: Vec<(Option<Stop>, Stop, f64)>,
}

pub(crate) struct Pit<'a> {
    /// The blocks one after another, strip by strip, and where each strip starts.
    pub blocks: Vec<&'a Stack>,
    from: Vec<usize>,
    /// The blocks a truck may go to from each: along its strip with the step there, and across (a step of 0).
    next: Vec<Vec<Next>>,
    floor: Vec<Floor>,
    dug: Vec<Vec<bool>>,
    /// Which search last came to a block.
    seen: Vec<u32>,
    turn: u32,
}

impl<'a> Pit<'a> {
    pub fn new(strips: &'a [Vec<Stack>]) -> Pit<'a> {
        let mut from = vec![0];
        strips.iter().for_each(|s| from.push(from.last().expect("begun") + s.len()));
        let blocks: Vec<&Stack> = strips.iter().flatten().collect();
        let mut next: Vec<Vec<Next>> = vec![Vec::new(); blocks.len()];
        let mut join = |a: usize, b: usize, step: i32| {
            let climb = blocks[a].climb.min(blocks[b].climb);
            next[a].push(Next { block: b as u32, step, climb });
            next[b].push(Next { block: a as u32, step, climb });
        };
        for (s, strip) in strips.iter().enumerate() {
            for (i, b) in strip.iter().enumerate() {
                let me = from[s] + i;
                if i + 1 < strip.len() {
                    join(me, me + 1, b.step);
                }
                // The same block of the next strip, or the nearest it has.
                if let Some(after) = strips.get(s + 1)
                    && let Some(j) = (0..after.len()).min_by_key(|&j| after[j].block.abs_diff(b.block))
                {
                    join(me, from[s + 1] + j, 0);
                }
            }
        }
        let floor = blocks.iter().map(|b| Self::undug(b)).collect();
        let dug = blocks.iter().map(|b| vec![false; b.leaves.len()]).collect();
        let n = blocks.len();
        Pit { blocks, from, next, floor, dug, seen: vec![0; n], turn: 0 }
    }

    /// A piece of a block dug: its floor is under all that's gone from the top down.
    pub fn dig(&mut self, b: usize, piece: usize) {
        self.dug[b][piece] = true;
        let gone = self.gone(b);
        if gone > 0 {
            self.floor[b] = self.floor_under(b, gone - 1);
        }
    }

    fn undug(b: &Stack) -> Floor {
        Floor { top: -1, under: b.place.first().map_or(i32::MAX, |p| p - 1), at: b.floors[0] }
    }

    /// How many of a block's pieces are gone from the top down.
    pub fn gone(&self, b: usize) -> usize {
        self.dug[b].iter().take_while(|d| **d).count()
    }

    /// The floor a block is dug to; under one of its pieces, with that dug and all above it; and with nothing dug.
    pub fn floor(&self, b: usize) -> Floor {
        self.floor[b]
    }

    pub fn floor_under(&self, b: usize, piece: usize) -> Floor {
        let s = self.blocks[b];
        Floor { top: s.place[piece], under: s.place.get(piece + 1).map_or(i32::MAX, |p| p - 1), at: s.floors[piece + 1] }
    }

    pub fn ground(&self, b: usize) -> Floor {
        Self::undug(self.blocks[b])
    }

    /// The blocks beside a block a truck may go to.
    pub fn next(&self, b: usize) -> &[Next] {
        &self.next[b]
    }

    /// Whether a truck gets from a block to the next: a step of 0 is on the level.
    fn goes(&self, a: usize, to: Next) -> bool {
        Self::goes_from(self.floor[a], self.floor[to.block as usize], to)
    }

    /// As [`Pit::goes`], from one floor to another.
    pub fn goes_from(a: Floor, b: Floor, to: Next) -> bool {
        a.top.max(b.top) - a.under.min(b.under) <= to.step || (a.at - b.at).abs() <= to.climb
    }

    /// Whether a block is the way out itself: the surface, or the edge of the pit a step below it.
    fn out(&self, b: usize) -> bool {
        self.out_at(b, self.floor[b])
    }

    /// As [`Pit::out`], with the block dug to a floor.
    pub fn out_at(&self, b: usize, floor: Floor) -> bool {
        let block = self.blocks[b];
        let below = block.floors[0] - floor.at;
        let a_step = floor.top == 0 || if below.is_nan() { Some(&floor.top) == block.place.first() } else { below <= block.climb + ON_THE_LEVEL };
        floor.top < 0 || a_step && self.edge(b)
    }

    /// Whether a block is at an end of its strip, or in the pit's first or last strip, whose outer sides have ground that's
    /// never dug along them.
    pub fn edge(&self, b: usize) -> bool {
        b < self.from[1] || b >= self.from[self.from.len() - 2] || self.from.iter().any(|&f| f == b || f == b + 1)
    }

    /// The block a truck that leaves the pit at an edge comes to it from: the one before the end of the strip, or over the
    /// side of the pit the one in the strip beside it. None in a strip of one block.
    pub fn before(&self, b: usize) -> Option<usize> {
        match (self.from.contains(&b), self.from.contains(&(b + 1))) {
            (false, false) => self.next[b].iter().find(|n| n.step == 0).map(|n| n.block as usize),
            (true, true) => None,
            (_, true) => Some(b - 1),
            _ => Some(b + 1),
        }
    }

    fn way(&mut self, from: usize) -> bool {
        self.turn += 1;
        self.seen[from] = self.turn;
        let mut at = vec![from as u32];
        let mut i = 0;
        while i < at.len() {
            let b = at[i] as usize;
            i += 1;
            if self.out(b) {
                return true;
            }
            for &to in &self.next[b] {
                if self.seen[to.block as usize] != self.turn && self.goes(b, to) {
                    self.seen[to.block as usize] = self.turn;
                    at.push(to.block);
                }
            }
        }
        false
    }

    fn stop(&self, b: usize) -> Stop {
        let gone = self.gone(b);
        let leaves = &self.blocks[b].leaves;
        Stop { leaf: leaves[gone.min(leaves.len() - 1)], floor: self.floor[b].at }
    }

    /// The next block on each block's way out: itself where it's out, none where there's no way. The fewest blocks, and
    /// along a strip or across on one bench before a way that's only near enough in height.
    fn toward(&self) -> Vec<Option<u32>> {
        const BY_HEIGHT: u32 = 1_000;
        let mut on: Vec<Option<u32>> = (0..self.blocks.len()).map(|b| self.out(b).then_some(b as u32)).collect();
        let mut far: Vec<u32> = on.iter().map(|o| if o.is_some() { 0 } else { u32::MAX }).collect();
        let mut at: BinaryHeap<Reverse<(u32, u32)>> = (0..self.blocks.len() as u32).filter(|&b| on[b as usize].is_some()).map(|b| Reverse((0, b))).collect();
        while let Some(Reverse((d, b))) = at.pop() {
            if d > far[b as usize] {
                continue;
            }
            for &to in &self.next[b as usize] {
                let k = to.block as usize;
                let d = d.saturating_add(if self.goes(b as usize, Next { climb: -1.0, ..to }) { 1 } else { BY_HEIGHT });
                if d < far[k] && self.goes(b as usize, to) {
                    (far[k], on[k]) = (d, Some(b));
                    at.push(Reverse((d, to.block)));
                }
            }
        }
        on
    }

    /// Every block with a way out, at once.
    fn ways(&self) -> Vec<bool> {
        let mut open: Vec<bool> = (0..self.blocks.len()).map(|b| self.out(b)).collect();
        let mut at: Vec<u32> = (0..self.blocks.len() as u32).filter(|&b| open[b as usize]).collect();
        while let Some(b) = at.pop() {
            for &to in &self.next[b as usize] {
                if !open[to.block as usize] && self.goes(b as usize, to) {
                    open[to.block as usize] = true;
                    at.push(to.block);
                }
            }
        }
        open
    }
}

/// The leaves with no way out as their digging starts or ends, the first dug first. Only pits with a ramp are looked at.
pub fn no_way_out(ramps: &Ramps, dug: &[Dug]) -> Vec<usize> {
    let mut all: Vec<(f64, usize)> = ramps.pits.iter().flat_map(|strips| pit_no_way_out(strips, dug)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    all.into_iter().map(|x| x.1).collect()
}

/// The ways out at a moment, `at` in the unit of `dug`, from every piece being dug then. Only pits with a ramp are looked at.
pub fn ways_out(ramps: &Ramps, dug: &[Dug], at: f64) -> WaysOut {
    let mut out = WaysOut::default();
    for strips in &ramps.pits {
        let mut pit = Pit::new(strips);
        let mut digging: Vec<(usize, u32)> = Vec::new();
        for b in 0..pit.blocks.len() {
            for i in 0..pit.blocks[b].leaves.len() {
                let leaf = pit.blocks[b].leaves[i];
                match dug[leaf as usize] {
                    Some([_, end]) if end <= at => pit.dig(b, i),
                    Some([start, _]) if start <= at => digging.push((b, leaf)),
                    _ => {}
                }
            }
        }
        if digging.is_empty() {
            continue;
        }
        let toward = pit.toward();
        let mut been = vec![false; pit.blocks.len()];
        for (from, leaf) in digging {
            out.digging.push((leaf, pit.stop(from), toward[from].is_some()));
            let mut b = from;
            while let Some(next) = toward[b].map(|n| n as usize).filter(|_| !been[b]) {
                been[b] = true;
                if next != b {
                    out.legs.push([pit.stop(b), pit.stop(next)]);
                    b = next;
                } else if pit.floor[b].top >= 0 {
                    out.ends.push((pit.before(b).map(|x| pit.stop(x)), pit.stop(b), pit.blocks[b].floors[0]));
                }
            }
        }
    }
    out
}

fn pit_no_way_out(strips: &[Vec<Stack>], dug: &[Dug]) -> Vec<(f64, usize)> {
    /// At one moment: what finishes is looked at while its neighbours still stand, then taken away, then what starts.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum Now {
        Ends,
        Gone,
        Starts,
    }
    let mut pit = Pit::new(strips);
    let mut events: Vec<(f64, Now, u32, u32)> = Vec::new();
    for (b, stack) in pit.blocks.iter().enumerate() {
        for (i, &r) in stack.leaves.iter().enumerate() {
            let Some([start, end]) = dug[r as usize] else { continue };
            events.push((start, Now::Starts, b as u32, i as u32));
            if end.is_finite() {
                events.extend([(end, Now::Ends, b as u32, i as u32), (end, Now::Gone, b as u32, i as u32)]);
            }
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2, a.3).cmp(&(b.1, b.2, b.3))));
    let mut trapped: Vec<(f64, usize)> = Vec::new();
    let mut found: Vec<Vec<bool>> = pit.blocks.iter().map(|b| vec![false; b.leaves.len()]).collect();
    for same in events.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
        if same[0].1 == Now::Gone {
            same.iter().for_each(|&(_, _, b, i)| pit.dig(b as usize, i as usize));
            continue;
        }
        // Many at once are seen to together, a few each by itself.
        let ways = (same.len() > 8).then(|| pit.ways());
        for &(at, _, b, i) in same {
            let (b, i) = (b as usize, i as usize);
            if !found[b][i] && !ways.as_ref().map_or_else(|| pit.way(b), |w| w[b]) {
                found[b][i] = true;
                trapped.push((at, pit.blocks[b].leaves[i] as usize));
            }
        }
    }
    trapped
}
