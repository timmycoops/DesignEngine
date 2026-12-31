//! A strip's blocks kept level as they're dug (decision 0142): the `blocks level` rule, a bench of a block waiting until
//! the blocks beside it along the strip are down to within so many benches of it.
//!
//! It goes by the table's own benches, counted in their level's order, never by height. A block's pieces go top down in the
//! stack, so where seams dip a lower seam's bench up the dip comes after the upper seam's bench down it: how deep a block is
//! by a piece is the lowest bench of any piece down to there. A piece waits for the last of its neighbour's that is no
//! lower than so many benches above that, so it never waits for a bench the neighbour hasn't.
//!
//! The other rules come first. On a dip along the strip, one may want a block's bench before its neighbour's where this
//! wants it after: that link would make a loop, so it's left out and counted.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::tasks::Wait;

/// A piece of a block in its stack, top down, and the lowest bench the block is down to once it's gone.
pub(crate) type Piece = (usize, usize);

/// What each piece of a block waits for in the block beside it: the last piece of the neighbour, top down, before one
/// lower than `benches` above the block's own.
pub(crate) fn waits_beside(own: &[Piece], beside: &[Piece], benches: usize) -> Vec<(Piece, usize)> {
    let mut gone = 0;
    own.iter()
        .filter_map(|&(r, down)| {
            // Both only go down, so the place in the neighbour does too.
            gone += beside[gone..].iter().take_while(|x| x.1 + benches <= down).count();
            gone.checked_sub(1).map(|last| ((r, down), beside[last].0))
        })
        .collect()
}

/// Which links of `wants` (a task and the one it would wait for, in the order they're wanted) make no loop with the waits
/// there are or with those kept before them. `down` is how deep each task is, so that most come in order. None where the
/// waits already go round.
///
/// The tasks are kept in an order each comes after all it waits for (Pearce and Kelly's): a link that agrees with the
/// order costs nothing, and one that doesn't looks only between the two.
pub(crate) fn without_loops(waits: &[Vec<Wait>], down: &[usize], wants: &[(usize, usize)]) -> Option<Vec<bool>> {
    let n = waits.len();
    let mut after: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut before: Vec<Vec<u32>> = waits.iter().map(|w| w.iter().map(|x| x.on as u32).collect()).collect();
    for (t, on) in before.iter().enumerate() {
        on.iter().for_each(|&u| after[u as usize].push(t as u32));
    }
    let mut left: Vec<usize> = before.iter().map(Vec::len).collect();
    let mut ready: BinaryHeap<Reverse<(usize, usize)>> = (0..n).filter(|&t| left[t] == 0).map(|t| Reverse((down[t], t))).collect();
    let mut place = vec![0usize; n];
    let mut placed = 0;
    while let Some(Reverse((_, t))) = ready.pop() {
        place[t] = placed;
        placed += 1;
        for &x in &after[t] {
            let x = x as usize;
            left[x] -= 1;
            if left[x] == 0 {
                ready.push(Reverse((down[x], x)));
            }
        }
    }
    if placed < n {
        return None;
    }
    let mut kept = Vec::with_capacity(wants.len());
    let mut seen = vec![0u32; n];
    let mut turn = 0u32;
    // Everything reached from one task that the order has between two places.
    let mut reached = |from: usize, next: &[Vec<u32>], place: &[usize], within: std::ops::RangeInclusive<usize>| {
        turn += 1;
        seen[from] = turn;
        let mut out = vec![from];
        let mut i = 0;
        while i < out.len() {
            for &x in &next[out[i]] {
                let x = x as usize;
                if seen[x] != turn && within.contains(&place[x]) {
                    seen[x] = turn;
                    out.push(x);
                }
            }
            i += 1;
        }
        out
    };
    for &(t, u) in wants {
        if place[u] > place[t] {
            let between = place[t]..=place[u];
            let mut later = reached(t, &after, &place, between.clone());
            if later.contains(&u) {
                kept.push(false);
                continue;
            }
            // What the awaited one waits for goes first, then what waits for the other, in the same places.
            let mut sooner = reached(u, &before, &place, between);
            sooner.sort_unstable_by_key(|&x| place[x]);
            later.sort_unstable_by_key(|&x| place[x]);
            let mut places: Vec<usize> = sooner.iter().chain(&later).map(|&x| place[x]).collect();
            places.sort_unstable();
            sooner.iter().chain(&later).zip(places).for_each(|(&x, p)| place[x] = p);
        }
        after[u].push(t as u32);
        before[t].push(u as u32);
        kept.push(true);
    }
    Some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deps::Lag;

    #[test]
    fn a_bench_waits_for_its_neighbour_to_be_so_many_benches_above_it() {
        let own = [(10, 0), (11, 1), (12, 2), (13, 3)];
        let beside = [(20, 0), (21, 1), (22, 2), (23, 3)];
        // Within one: the second bench waits for the neighbour's first.
        let on = |n: usize| waits_beside(&own, &beside, n).iter().map(|x| (x.0.0, x.1)).collect::<Vec<_>>();
        assert_eq!(on(1), [(11, 20), (12, 21), (13, 22)]);
        assert_eq!(on(2), [(12, 20), (13, 21)]);
        assert_eq!(on(4), []);
        // A neighbour that starts two benches lower is waited for once there's something of it to wait for.
        assert_eq!(waits_beside(&own, &beside[2..], 1), [((13, 3), 22)]);
        // On a dip: the neighbour's lower seam up the dip comes after its upper seam's bench 3, so it isn't asked for yet.
        assert_eq!(waits_beside(&own, &[(20, 0), (21, 3), (22, 3)], 1), [((11, 1), 20), ((12, 2), 20), ((13, 3), 20)]);
    }

    #[test]
    fn a_link_that_would_loop_is_left_out_and_the_rest_kept() {
        let wait = |on: usize| Wait { on, rule: 0, lag: Lag::None, given: None };
        // 1 after 0, 3 after 2, 4 after 3.
        let waits = vec![vec![], vec![wait(0)], vec![], vec![wait(2)], vec![wait(3)]];
        let kept = without_loops(&waits, &[0, 1, 0, 1, 2], &[(2, 1), (0, 4), (4, 1), (0, 2)]).unwrap();
        // 2 after 1 is kept, so 0 can't wait for 4 or 2, which are now after it.
        assert_eq!(kept, [true, false, true, false]);
        let round = vec![vec![wait(1)], vec![wait(0)]];
        assert!(without_loops(&round, &[0, 0], &[(0, 1)]).is_none(), "the other rules go round by themselves");
    }

    #[test]
    fn many_links_kept_never_loop_and_every_one_left_out_would_have() {
        // Tasks linked at random by a fixed sequence: each kept link checked against a plain search.
        let mut x = 7u64;
        let mut next = |n: usize| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) as usize % n
        };
        let n = 60;
        let wants: Vec<(usize, usize)> = (0..400).map(|_| (next(n), next(n))).filter(|(a, b)| a != b).collect();
        let down: Vec<usize> = (0..n).map(|_| next(9)).collect();
        let kept = without_loops(&vec![Vec::new(); n], &down, &wants).unwrap();
        let (mut on, mut plain) = (vec![Vec::new(); n], Vec::new());
        for &(t, u) in &wants {
            let (mut go, mut seen) = (vec![u], vec![false; n]);
            while let Some(a) = go.pop() {
                if !std::mem::replace(&mut seen[a], true) {
                    go.extend(on[a].iter().copied());
                }
            }
            plain.push(!seen[t]);
            if !seen[t] {
                on[t].push(u);
            }
        }
        assert_eq!(kept, plain);
        let loops = kept.iter().filter(|k| !**k).count();
        assert!(loops > 50, "{loops}");
    }
}
