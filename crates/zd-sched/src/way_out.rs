//! Whether trucks have a way out of a pit with a rolling ramp from every piece as it's dug (decision 0142): along a strip
//! a step of the ramp at a time, and across to the next strip on the same bench, to ground nothing has been dug from.
//!
//! Benches are matched by the table's own order, never by height: a block dug to between two places of the pit's stack is
//! on the level with another dug to between the same two, so one without a parting its neighbour has still meets it.
//! Where seams subcrop or pinch out, floors at much the same height can be places apart: so where the solids are there a
//! truck also gets between two floors no further apart than the ramp's grade over a block's length.
//! Ground not dug yet is the surface, and the surface is the way out; so is the end of a strip a step below it.

use crate::ramps::{Ramps, Stack};

/// When a leaf's digging starts and finishes, in any unit; none where it isn't dug.
pub type Dug = Option<[f64; 2]>;

/// A block's floor among the pit's places: the last one dug, and the last before the next one it has. -1 is the surface.
#[derive(Clone, Copy)]
struct Floor {
    top: i32,
    under: i32,
    /// Its height, where the solids say (m).
    at: f64,
}

/// A block a truck may go to: how many places apart the floors may be, and how far in height (m).
#[derive(Clone, Copy)]
struct Next {
    block: u32,
    step: i32,
    climb: f64,
}

struct Pit<'a> {
    /// The blocks one after another, strip by strip, and where each strip starts.
    blocks: Vec<&'a Stack>,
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
    fn new(strips: &'a [Vec<Stack>]) -> Pit<'a> {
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
        let floor = blocks.iter().map(|b| Floor { top: -1, under: b.place.first().map_or(i32::MAX, |p| p - 1), at: b.floors[0] }).collect();
        let dug = blocks.iter().map(|b| vec![false; b.leaves.len()]).collect();
        let n = blocks.len();
        Pit { blocks, from, next, floor, dug, seen: vec![0; n], turn: 0 }
    }

    /// A piece of a block dug: its floor is under all that's gone from the top down.
    fn dig(&mut self, b: usize, piece: usize) {
        self.dug[b][piece] = true;
        let (gone, place) = (self.dug[b].iter().take_while(|d| **d).count(), &self.blocks[b].place);
        if gone > 0 {
            self.floor[b] = Floor { top: place[gone - 1], under: place.get(gone).map_or(i32::MAX, |p| p - 1), at: self.blocks[b].floors[gone] };
        }
    }

    /// Whether a truck gets from a block to the next: a step of 0 is on the level.
    fn goes(&self, a: usize, to: Next) -> bool {
        let (a, b) = (self.floor[a], self.floor[to.block as usize]);
        a.top.max(b.top) - a.under.min(b.under) <= to.step || (a.at - b.at).abs() <= to.climb
    }

    /// Whether a block is the way out itself: the surface, or the end of a strip a step below it.
    fn out(&self, b: usize) -> bool {
        self.floor[b].top < 0 || self.floor[b].top == 0 && self.from.iter().any(|&f| f == b || f == b + 1)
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
