//! Hauls worked out from the roads (decision 0139, DH3): the roads joined where they meet, a load taken along its bench to
//! the nearest road at that level, the quickest way through the roads open that day, then along the lift to the tip, and
//! back empty the quickest way. Speeds are by grade, from a table, held to a road's limit; acceleration isn't simulated.
//!
//! The times between every two places the roads turn or meet are worked out once for each lot of roads open together, so
//! a haul is a look-up. Lengths are in plan, as a grade is, and a grade is in per cent.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A road's end this near another road, in plan, joins it: within the width of a haul road.
pub const JOIN: f64 = 20.0;
/// Roads that meet in plan with more than this between their heights pass over one another.
pub const JOIN_RISE: f64 = 3.0;
/// A bench reaches a road where the road is within this of its level.
pub const LEVEL: f64 = 5.0;

/// A haul road as it's drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    pub name: String,
    pub points: Vec<[f64; 3]>,
    pub closed: bool,
    /// Its speed limit, km/h.
    pub limit: Option<f64>,
    /// Rolling resistance beyond what the truck speeds are for, in per cent, which slows a truck as so much more grade does.
    pub resistance: f64,
}

/// How fast a truck goes by grade, in km/h, loaded and empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Speeds {
    /// Grade in per cent, up above zero, then loaded and empty; least grade first.
    rows: Vec<[f64; 3]>,
}

impl Speeds {
    pub fn new(mut rows: Vec<[f64; 3]>) -> Result<Speeds, String> {
        if rows.is_empty() {
            return Err("no truck speeds".into());
        }
        if let Some(r) = rows.iter().find(|r| !r[0].is_finite() || r[1..].iter().any(|v| !v.is_finite() || *v <= 0.0)) {
            return Err(format!("at a grade of {} % the speeds are {} and {} km/h, which must be above zero", r[0], r[1], r[2]));
        }
        rows.sort_by(|a, b| a[0].total_cmp(&b[0]));
        if let Some(w) = rows.windows(2).find(|w| w[0][0] == w[1][0]) {
            return Err(format!("the grade {} % has two speeds", w[0][0]));
        }
        Ok(Speeds { rows })
    }

    /// The speed at a grade, in a straight line between the two either side of it; past the steepest given, the steepest's.
    pub fn at(&self, grade: f64, loaded: bool) -> f64 {
        let v = if loaded { 1 } else { 2 };
        let k = self.rows.partition_point(|r| r[0] < grade);
        match (k.checked_sub(1).map(|i| self.rows[i]), self.rows.get(k)) {
            (Some(a), Some(b)) => a[v] + (b[v] - a[v]) * (grade - a[0]) / (b[0] - a[0]),
            (Some(a), None) => a[v],
            (None, b) => b.expect("there's a row")[v],
        }
    }

    /// Minutes over a length at a grade, on a road with a limit.
    fn minutes(&self, metres: f64, grade: f64, limit: Option<f64>, loaded: bool) -> f64 {
        metres * 0.06 / self.at(grade, loaded).min(limit.unwrap_or(f64::INFINITY))
    }
}

/// A straight piece of road, or the join between two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    ends: [usize; 2],
    metres: f64,
    /// Per cent, up from its first end.
    grade: f64,
    /// The road it's of, and the one it joins to where it's a join.
    road: usize,
    joins: Option<usize>,
}

/// The roads joined into one network, whatever days they're open.
#[derive(Debug, Clone)]
pub struct Network {
    pub roads: Vec<Road>,
    nodes: Vec<[f64; 3]>,
    pieces: Vec<Piece>,
}

fn plan(a: [f64; 3], b: [f64; 3]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn along(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// How far along a line in plan the nearest place to a point is.
fn nearest(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) }
}

/// Where two lines cross in plan, how far along each.
fn crossing(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<(f64, f64)> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let cross = r[0] * s[1] - r[1] * s[0];
    if cross.abs() <= 1e-9 * r[0].hypot(r[1]) * s[0].hypot(s[1]) {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let (t, u) = ((q[0] * s[1] - q[1] * s[0]) / cross, (q[0] * r[1] - q[1] * r[0]) / cross);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

impl Network {
    /// The roads joined where they cross, and where one ends beside another.
    pub fn new(roads: Vec<Road>) -> Result<Network, String> {
        // Every straight line of every road, and the places along it another road meets.
        struct Line {
            road: usize,
            ends: [[f64; 3]; 2],
            at: Vec<(f64, usize)>,
        }
        let mut nodes: Vec<[f64; 3]> = Vec::new();
        let mut lines: Vec<Line> = Vec::new();
        let mut tips: Vec<(usize, usize, usize)> = Vec::new();
        for (r, road) in roads.iter().enumerate() {
            let mut points = road.points.clone();
            points.dedup_by(|b, a| plan(*a, *b) == 0.0);
            if road.closed && points.len() > 2 {
                points.push(points[0]);
            }
            if points.len() < 2 {
                return Err(format!("the road {} has no length", road.name));
            }
            if points.iter().flatten().any(|x| !x.is_finite()) {
                return Err(format!("the road {} has a point with no position", road.name));
            }
            let (first, from) = (nodes.len(), lines.len());
            nodes.extend(&points);
            for (k, w) in points.windows(2).enumerate() {
                lines.push(Line { road: r, ends: [w[0], w[1]], at: vec![(0.0, first + k), (1.0, first + k + 1)] });
            }
            tips.push((r, first, from));
            tips.push((r, nodes.len() - 1, lines.len() - 1));
        }
        let mut joins: Vec<(usize, usize, usize, usize)> = Vec::new();
        let place = |line: &mut Line, t: f64, nodes: &mut Vec<[f64; 3]>| match line.at.iter().find(|a| a.0 == t) {
            Some(a) => a.1,
            None => {
                nodes.push(along(line.ends[0], line.ends[1], t));
                line.at.push((t, nodes.len() - 1));
                nodes.len() - 1
            }
        };
        for i in 0..lines.len() {
            for j in i + 1..lines.len() {
                let ([a, b], [c, d]) = (lines[i].ends, lines[j].ends);
                let Some((t, u)) = crossing(a, b, c, d) else { continue };
                // One line of a road and the next share an end already.
                if lines[i].road == lines[j].road && j == i + 1 {
                    continue;
                }
                if (along(a, b, t)[2] - along(c, d, u)[2]).abs() <= JOIN_RISE {
                    let (m, n) = (place(&mut lines[i], t, &mut nodes), place(&mut lines[j], u, &mut nodes));
                    joins.push((m, n, lines[i].road, lines[j].road));
                }
            }
        }
        for (road, node, own) in tips {
            let p = nodes[node];
            let near = (0..lines.len())
                .filter(|&l| lines[l].road != road && l != own)
                .map(|l| (l, nearest(lines[l].ends[0], lines[l].ends[1], p)))
                .map(|(l, t)| (l, t, along(lines[l].ends[0], lines[l].ends[1], t)))
                .filter(|(.., q)| plan(*q, p) <= JOIN && (q[2] - p[2]).abs() <= JOIN_RISE)
                .min_by(|a, b| plan(a.2, p).total_cmp(&plan(b.2, p)));
            if let Some((l, t, _)) = near {
                let to = place(&mut lines[l], t, &mut nodes);
                joins.push((node, to, road, lines[l].road));
            }
        }
        let mut pieces = Vec::new();
        for mut line in lines {
            line.at.sort_by(|a, b| a.0.total_cmp(&b.0));
            for w in line.at.windows(2) {
                let ends = [w[0].1, w[1].1];
                let metres = plan(nodes[ends[0]], nodes[ends[1]]);
                let grade = if metres > 0.0 { 100.0 * (nodes[ends[1]][2] - nodes[ends[0]][2]) / metres } else { 0.0 };
                pieces.push(Piece { ends, metres, grade, road: line.road, joins: None });
            }
        }
        // A join is level: what little it rises is the drawing's.
        pieces.extend(joins.into_iter().map(|(a, b, road, to)| Piece { ends: [a, b], metres: plan(nodes[a], nodes[b]), grade: 0.0, road, joins: Some(to) }));
        Ok(Network { roads, nodes, pieces })
    }

    /// How many places the roads turn or meet.
    pub fn places(&self) -> usize {
        self.nodes.len()
    }

    /// Their length in plan, in metres.
    pub fn metres(&self) -> f64 {
        self.pieces.iter().filter(|p| p.joins.is_none()).map(|p| p.metres).sum()
    }

    /// Where a place meets the roads at its own level, whichever are open: the nearest place on each road that comes to it,
    /// the nearest first. None where no road does.
    pub fn access(&self, at: [f64; 3]) -> Vec<Access> {
        let mut out: Vec<Access> = Vec::new();
        for (p, piece) in self.pieces.iter().enumerate().filter(|(_, p)| p.joins.is_none()) {
            let [a, b] = piece.ends.map(|n| self.nodes[n]);
            // The part of it within reach of the level.
            let (lo, hi) = match b[2] - a[2] {
                0.0 if (a[2] - at[2]).abs() <= LEVEL => (0.0, 1.0),
                0.0 => continue,
                rise => {
                    let (s, e) = ((at[2] - LEVEL - a[2]) / rise, (at[2] + LEVEL - a[2]) / rise);
                    (s.min(e).max(0.0), s.max(e).min(1.0))
                }
            };
            if lo > hi {
                continue;
            }
            let t = nearest(a, b, at).clamp(lo, hi);
            let found = Access { piece: p as u32, road: piece.road as u32, t, metres: plan(along(a, b, t), at) };
            match out.iter_mut().find(|x| x.road == found.road) {
                Some(x) if found.metres < x.metres => *x = found,
                Some(_) => {}
                None => out.push(found),
            }
        }
        out.sort_by(|a, b| a.metres.total_cmp(&b.metres).then(a.road.cmp(&b.road)));
        out
    }

    /// The ways through the roads that are open, `open` a road each.
    pub fn open(&self, open: &[bool]) -> Open<'_> {
        let pieces: Vec<usize> = (0..self.pieces.len()).filter(|&p| open[self.pieces[p].road] && self.pieces[p].joins.is_none_or(|r| open[r])).collect();
        // Which roads reach which: each lot named by its first road.
        let mut lot: Vec<usize> = (0..self.roads.len()).collect();
        fn root(lot: &[usize], mut r: usize) -> usize {
            while lot[r] != r {
                r = lot[r];
            }
            r
        }
        for &p in &pieces {
            if let Some(to) = self.pieces[p].joins {
                let [a, b] = [self.pieces[p].road, to].map(|r| root(&lot, r));
                lot[a.max(b)] = a.min(b);
            }
        }
        let lot = (0..self.roads.len()).map(|r| open[r].then(|| root(&lot, r))).collect();
        Open { network: self, pieces, lot }
    }
}

/// The roads open together.
#[derive(Debug, Clone)]
pub struct Open<'a> {
    network: &'a Network,
    pieces: Vec<usize>,
    /// Which roads that reach one another each road is of; none for one that's shut.
    pub lot: Vec<Option<usize>>,
}

/// Where a bench or a lift meets a road.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Access {
    piece: u32,
    pub road: u32,
    /// How far along the piece, 0 to 1, and how far from the block to it.
    t: f64,
    pub metres: f64,
}

impl Open<'_> {
    /// The times of a truck of these speeds over them.
    pub fn times(&self, speeds: &Speeds) -> Times {
        let n = self.network.nodes.len();
        let over: Vec<[[f64; 2]; 2]> = self
            .network
            .pieces
            .iter()
            .map(|p| {
                let road = &self.network.roads[p.road];
                [true, false].map(|loaded| [p.grade, -p.grade].map(|g| speeds.minutes(p.metres, g + road.resistance, road.limit, loaded)))
            })
            .collect();
        let mut next: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); n];
        for &p in &self.pieces {
            let [a, b] = self.network.pieces[p].ends;
            next[a].push((b, p, 0));
            next[b].push((a, p, 1));
        }
        let [loaded, empty]: [Vec<f64>; 2] = [0, 1].map(|k| (0..n).flat_map(|from| quickest(from, &next, |p, way| over[p][k][way])).collect());
        // Turned over, so that all a block's haul needs, there and back, is beside its own end of the road.
        let back = (0..n * n).map(|k| empty[k % n * n + k / n]).collect();
        Times { n, lot: self.lot.clone(), ends: self.network.pieces.iter().map(|p| p.ends).collect(), over, loaded, back, flat: [true, false].map(|l| speeds.minutes(1.0, 0.0, None, l)) }
    }
}

/// Minutes from one place to every other.
fn quickest(from: usize, next: &[Vec<(usize, usize, usize)>], over: impl Fn(usize, usize) -> f64) -> Vec<f64> {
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
    let mut far = vec![f64::INFINITY; next.len()];
    far[from] = 0.0;
    let mut heap = BinaryHeap::from([Reverse((Far(0.0), from))]);
    while let Some(Reverse((Far(d), n))) = heap.pop() {
        if d > far[n] {
            continue;
        }
        for &(to, piece, way) in &next[n] {
            let there = d + over(piece, way);
            if there < far[to] {
                far[to] = there;
                heap.push(Reverse((Far(there), to)));
            }
        }
    }
    far
}

/// Minutes between every two places on the roads open together, for a truck of one lot of speeds.
#[derive(Debug, Clone)]
pub struct Times {
    n: usize,
    lot: Vec<Option<usize>>,
    ends: Vec<[usize; 2]>,
    /// Each piece's minutes, loaded then empty, from its first end then back.
    over: Vec<[[f64; 2]; 2]>,
    /// Loaded, from the first place to the second; and empty, back from the second to the first.
    loaded: Vec<f64>,
    back: Vec<f64>,
    /// Minutes a metre along a bench or a lift, loaded and empty.
    flat: [f64; 2],
}

impl Times {
    /// The minutes from one place on the roads to another, one way.
    fn way(&self, from: &Access, to: &Access, k: usize) -> f64 {
        let far = |u: usize, v: usize| if k == 0 { self.loaded[u * self.n + v] } else { self.back[v * self.n + u] };
        let (p, q) = (from.piece as usize, to.piece as usize);
        let ([a, b], [c, d]) = (self.ends[p], self.ends[q]);
        let (f, t) = (self.over[p][k], self.over[q][k]);
        // Off its piece by either end, and on to the other's by either.
        let off = [(a, from.t * f[1]), (b, (1.0 - from.t) * f[0])];
        let on = [(c, to.t * t[0]), (d, (1.0 - to.t) * t[1])];
        let mut best = f64::INFINITY;
        if p == q {
            best = if to.t >= from.t { (to.t - from.t) * f[0] } else { (from.t - to.t) * f[1] };
        }
        for (u, x) in off {
            for (v, y) in on {
                best = best.min(x + far(u, v) + y);
            }
        }
        best
    }

    /// Which roads that reach one another a place on them is of; none where its road is shut.
    pub fn lot(&self, at: &Access) -> Option<usize> {
        self.lot[at.road as usize]
    }

    /// As [`Times::lot`], for a road.
    pub fn road_lot(&self, road: usize) -> Option<usize> {
        self.lot[road]
    }

    /// Where a place meets each lot of roads open that reach one another: the nearest of each.
    fn meets<'a>(&'a self, at: &'a [Access]) -> impl Iterator<Item = (usize, &'a Access)> {
        let of = |x: &'a Access| self.lot(x).map(|l| (l, x));
        at.iter().enumerate().filter_map(move |(k, x)| of(x).filter(|(l, _)| at[..k].iter().all(|y| self.lot(y) != Some(*l))))
    }

    /// Travelling minutes there loaded and back empty, from where a block meets the roads to where a dump does
    /// ([`Network::access`]). None where no roads open take it there.
    pub fn there_and_back(&self, from: &[Access], to: &[Access]) -> Option<f64> {
        self.meets(from)
            .filter_map(|(l, a)| to.iter().find(|b| self.lot(b) == Some(l)).map(|b| (a, b)))
            .map(|(a, b)| (a.metres + b.metres) * self.bench() + self.way(a, b, 0) + self.way(b, a, 1))
            .min_by(f64::total_cmp)
    }

    /// Minutes a metre along a bench or a lift, there and back.
    fn bench(&self) -> f64 {
        self.flat[0] + self.flat[1]
    }

    /// The quickest of these dumps from anywhere, worked out once for all of them.
    pub fn quickest<'a>(&self, dumps: impl IntoIterator<Item = &'a [Access]>) -> Quickest<'_> {
        let mut ends = vec![[[f64::INFINITY; 2]; 2]; self.ends.len()];
        let mut on: Vec<Vec<Access>> = vec![Vec::new(); self.ends.len()];
        let (mut there, mut back) = (vec![0.0; self.n], vec![0.0; self.n]);
        for (_, b) in dumps.into_iter().flat_map(|d| self.meets(d)) {
            let q = b.piece as usize;
            let ([c, d], [f, e]) = (self.ends[q], self.over[q]);
            for u in 0..self.n {
                there[u] = (self.loaded[u * self.n + c] + b.t * f[0]).min(self.loaded[u * self.n + d] + (1.0 - b.t) * f[1]);
                back[u] = (b.t * e[1] + self.back[u * self.n + c]).min((1.0 - b.t) * e[0] + self.back[u * self.n + d]);
            }
            let bench = b.metres * self.bench();
            for (p, best) in ends.iter_mut().enumerate() {
                for (i, &u) in self.ends[p].iter().enumerate() {
                    for (j, &v) in self.ends[p].iter().enumerate() {
                        best[i][j] = best[i][j].min(there[u] + back[v] + bench);
                    }
                }
            }
            on[q].push(*b);
        }
        Quickest { times: self, ends, on }
    }
}

/// The quickest of a lot of dumps from anywhere on the roads.
pub struct Quickest<'a> {
    times: &'a Times,
    /// For each piece, the least there from one of its ends and back to one of them.
    ends: Vec<[[f64; 2]; 2]>,
    /// The dumps on each piece, which may be had without going by either end.
    on: Vec<Vec<Access>>,
}

impl Quickest<'_> {
    /// Travelling minutes there and back to the quickest of them; none where no roads open take it to any.
    pub fn from(&self, at: &[Access]) -> Option<f64> {
        let t = self.times;
        t.meets(at)
            .map(|(_, a)| {
                let p = a.piece as usize;
                let [f, e] = t.over[p];
                let (off, on) = ([a.t * f[1], (1.0 - a.t) * f[0]], [a.t * e[0], (1.0 - a.t) * e[1]]);
                let mut best = f64::INFINITY;
                for (i, x) in off.iter().enumerate() {
                    for (j, y) in on.iter().enumerate() {
                        best = best.min(x + self.ends[p][i][j] + y);
                    }
                }
                let here = self.on[p].iter().map(|b| b.metres * t.bench() + t.way(a, b, 0) + t.way(b, a, 1));
                here.fold(best, f64::min) + a.metres * t.bench()
            })
            .min_by(f64::total_cmp)
            .filter(|m| m.is_finite())
    }
}

/// A whole cycle: its travelling, and its loading, spotting, tipping and queueing, over the factor that sets it to the site.
pub fn cycle(travel: f64, fixed: f64, factor: f64) -> f64 {
    (travel + fixed) / factor
}

#[cfg(test)]
#[path = "hauls_cases.rs"]
mod cases;
