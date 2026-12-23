//! The mined-out ground: a starting surface with solids dug out of it one after another, at any time (Schedule side plan,
//! SS6; decision 0123). Lowest wins, as the merge of 0094: each solid takes the ground over it down to its floor. It
//! comes out on a grid's nodes, where every later time costs next to nothing, or as exact surfaces, a step at a time. And
//! the outline in plan of what was dug, as closed strings.

use std::collections::HashMap;
use std::time::Instant;

use manifold_csg::{CrossSection, Manifold};
use zd_core::{Grid, Polyline, TriMesh};

use crate::cut::{from_manifold, to_manifold};
use crate::plan::signed_area;
use crate::polygon_ops::rings_on;
use crate::tol::{MINED_OUT_FLAT as FLAT, MINED_OUT_ON_A_NODE as ON_A_NODE, MINED_OUT_PAST as PAST, POLYGON_OPS_ON_A_POLYGON as ON_A_POLYGON};
use crate::{GeomError, PolygonBoolean, Side, at_most, close_surface_to_halfspace, solid_outline};

/// A solid and when it's dug: its ground is out from then on. Any clock will do, as long as they share it.
#[derive(Debug, Clone, Copy)]
pub struct Dug<'a> {
    pub solid: &'a TriMesh,
    pub when: f64,
}

/// A solid's floor on a grid's nodes: every node under a triangle facing down, with the floor's height there, the edges
/// counted in. A node on an edge two triangles share comes twice.
pub fn floor_on_nodes(solid: &TriMesh, lattice: &Grid, mut each: impl FnMut(usize, f64)) {
    let [x0, y0] = lattice.origin;
    let [dx, dy] = lattice.cell_size;
    // The nodes from `lo` to `hi` along one side, those a hair outside counted in: rounding in mine grid coordinates.
    let span = |lo: f64, hi: f64, origin: f64, cell: f64, count: usize| {
        let first = ((lo - origin - ON_A_NODE) / cell).ceil().max(0.0) as usize;
        let past = (((hi - origin + ON_A_NODE) / cell).floor() + 1.0).max(0.0) as usize;
        first..past.min(count).max(first)
    };
    for &t in &solid.triangles {
        let [a, b, c] = t.map(|i| solid.vertices[i as usize]);
        // Worked from corner a, so mine grid coordinates keep their digits.
        let (bx, by) = (b[0] - a[0], b[1] - a[1]);
        let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
        let det = bx * cy - by * cx;
        // Facing down is clockwise in plan; a wall has no area in plan and covers no node.
        if det >= 0.0 {
            continue;
        }
        // A corner's weight runs from 0 to 1 over the triangle's height to that corner: `ON_A_NODE` m, as a weight.
        let longest = bx.hypot(by).max(cx.hypot(cy)).max((cx - bx).hypot(cy - by));
        let over = ON_A_NODE * longest / det.abs();
        let cols = span(a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]), x0, dx, lattice.cols);
        for row in span(a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]), y0, dy, lattice.rows) {
            let py = y0 + row as f64 * dy - a[1];
            for col in cols.clone() {
                let px = x0 + col as f64 * dx - a[0];
                let wb = (px * cy - py * cx) / det;
                let wc = (bx * py - by * px) / det;
                let wa = 1.0 - wb - wc;
                if wa >= -over && wb >= -over && wc >= -over {
                    each(lattice.index(col, row), wa * a[2] + wb * b[2] + wc * c[2]);
                }
            }
        }
    }
}

/// The mined-out ground on a grid's nodes: the starting height at each, and each time the ground there drops.
#[derive(Debug, Clone)]
pub struct MinedOut {
    /// The starting surface on the grid, null where it has no height.
    pub start: Grid,
    /// Node n's drops are `first[n]..first[n + 1]` of `when` and `z`, in the order dug, each lower than the one before.
    pub first: Vec<u32>,
    pub when: Vec<f64>,
    pub z: Vec<f64>,
    /// Nodes something was dug at where the starting surface has no height: they take the floor alone.
    pub past_start: usize,
    pub ms: f64,
}

impl MinedOut {
    /// `start` on its own lattice, with `dug` taken out of it as each is dug. A floor above the ground already there, or
    /// above the starting surface, drops nothing.
    pub fn new(start: Grid, dug: &[Dug<'_>]) -> Self {
        let started = Instant::now();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        // Each solid's lowest floor once a node, in runs of solids so a block of a few triangles isn't a job of its own.
        let run = dug.len().div_ceil(cores * 8).max(1);
        let runs: Vec<&[Dug]> = dug.chunks(run).collect();
        let mut floors: Vec<(u32, f64, f64)> = at_most(runs.len(), cores, |k| {
            let (mut out, mut own) = (Vec::new(), Vec::new());
            for d in runs[k] {
                own.clear();
                floor_on_nodes(d.solid, &start, |n, z| own.push((n as u32, z)));
                own.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
                own.dedup_by_key(|x| x.0);
                out.extend(own.iter().map(|&(n, z)| (n, d.when, z)));
            }
            out
        })
        .into_iter()
        .flatten()
        .collect();
        floors.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));

        let nodes = start.z.len();
        let mut first = Vec::with_capacity(nodes + 1);
        let (mut when, mut z, mut past_start, mut k) = (Vec::new(), Vec::new(), 0, 0);
        for n in 0..nodes {
            first.push(when.len() as u32);
            let ground = start.z[n];
            let mut low = if ground.is_finite() { ground } else { f64::INFINITY };
            past_start += (!ground.is_finite() && floors.get(k).is_some_and(|f| f.0 as usize == n)) as usize;
            while let Some(&(_, t, floor)) = floors.get(k).filter(|f| f.0 as usize == n) {
                if floor < low {
                    low = floor;
                    when.push(t);
                    z.push(floor);
                }
                k += 1;
            }
        }
        first.push(when.len() as u32);
        MinedOut { start, first, when, z, past_start, ms: started.elapsed().as_secs_f64() * 1e3 }
    }

    /// The ground at a time, everything dug by then out, whatever was dug at that very time included.
    pub fn at(&self, when: f64) -> Grid {
        let mut ground = self.start.clone();
        for (n, z) in ground.z.iter_mut().enumerate() {
            let own = self.first[n] as usize..self.first[n + 1] as usize;
            let out = self.when[own.clone()].partition_point(|&t| t <= when);
            if out > 0 {
                *z = self.z[own.start + out - 1];
            }
        }
        ground
    }
}

/// The exact mined-out surface, a step at a time: every crest, toe and floor where it is, joined where they meet. Each
/// solid is dug from its floor up to the sky, so a skin of ground between a block's top and the starting surface goes
/// with it.
pub struct ExactGround {
    kept: Manifold,
    /// Where there's ground in plan: the starting surface, and what's been dug past its edge.
    covered: CrossSection,
    origin: [f64; 3],
    floor: f64,
    sky: f64,
    /// The plan area dug past the starting surface's edge, where only the floors stand (m²).
    pub past_start: f64,
}

impl ExactGround {
    /// `start` before anything is dug. `solids` is everything that will be, for how deep and how high to work.
    pub fn new<'a>(start: &TriMesh, solids: impl IntoIterator<Item = &'a TriMesh>) -> Result<Self, GeomError> {
        let ground = start.bounds().filter(|_| !start.triangles.is_empty()).ok_or_else(|| GeomError::InvalidInput("the starting surface is empty".into()))?;
        let (mut lo, mut hi) = (ground.min, ground.max);
        for b in solids.into_iter().filter_map(TriMesh::bounds) {
            for k in 0..3 {
                lo[k] = lo[k].min(b.min[k]);
                hi[k] = hi[k].max(b.max[k]);
            }
        }
        let origin = [((lo[0] + hi[0]) / 2.0).round(), ((lo[1] + hi[1]) / 2.0).round(), 0.0];
        let floor = lo[2] - 10.0 - 0.01 * (hi[2] - lo[2]);
        let below = close_surface_to_halfspace(start, Side::Below, floor)?;
        let kept = to_manifold(&below.mesh, [-origin[0], -origin[1], 0.0], "the starting surface closed down")?;
        let covered = CrossSection::from_polygons(&kept.project());
        Ok(ExactGround { kept, covered, origin, floor, sky: hi[2] + 10.0, past_start: 0.0 })
    }

    /// Digs `solids` out. A refusal gives the place in the list of the one it's for, where it's
    /// for one; nothing is dug.
    pub fn dig(&mut self, solids: &[&TriMesh]) -> Result<(), (Option<usize>, GeomError)> {
        if solids.is_empty() {
            return Ok(());
        }
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let to_local = [-self.origin[0], -self.origin[1], 0.0];
        let columns = at_most(solids.len(), cores, |k| {
            close_surface_to_halfspace(&part_at_corners(&whole_skin(solids[k], false)), Side::Above, self.sky).and_then(|c| to_manifold(&c.mesh, to_local, "a floor carried up")).map_err(|e| (Some(k), e))
        })
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
        let dug = Manifold::batch_union(&columns);
        let past = CrossSection::from_polygons(&dug.project()).difference(&self.covered);
        // Past the starting surface's edge there's no ground to dig: what's under the floor stands there, alone.
        let mut kept = None;
        if past.area() > PAST {
            self.past_start += past.area();
            kept = Some(self.kept.union(&Manifold::extrude(&past, self.sky - 5.0 - self.floor).translate(0.0, 0.0, self.floor)));
            self.covered = self.covered.union(&past);
        }
        let kept = kept.as_ref().unwrap_or(&self.kept).difference(&dug);
        kept.status().map_err(|e| (None, GeomError::Manifold(e.to_string())))?;
        self.kept = kept;
        Ok(())
    }

    /// The ground as it stands.
    pub fn surface(&self) -> TriMesh {
        part_at_corners(&whole_skin(&from_manifold(&self.kept, self.origin), true))
    }
}

/// The outline in plan of what was dug: the solids' footprints joined where they touch or overlap, as closed strings,
/// each vertex at the floor of the solid it's on, the lowest solid's where several are. Neighbours that share a face to
/// within rounding leave slivers along it, parts and holes with no width: they're left out, and how many is
/// given. `at_once` solids are worked at a time.
pub fn dug_outline(solids: &[&TriMesh], at_once: usize) -> Result<(PolygonBoolean, usize), GeomError> {
    let started = Instant::now();
    let mut outlines = at_most(solids.len(), at_once, |k| solid_outline(solids[k])).into_iter().collect::<Result<Vec<_>, _>>()?;
    outlines.retain(|rings| !rings.is_empty());
    outlines.sort_by(|a, b| a[0].points[0][2].total_cmp(&b[0].points[0][2]));
    let first = outlines.first().ok_or_else(|| GeomError::InvalidInput("nothing dug to outline".into()))?[0].points[0];
    let origin = [first[0].round(), first[1].round()];
    let areas: Vec<CrossSection> = outlines
        .iter()
        .map(|rings| CrossSection::from_polygons(&rings.iter().map(|r| r.points.iter().map(|p| [p[0] - origin[0], p[1] - origin[1]]).collect()).collect::<Vec<Vec<[f64; 2]>>>()))
        .collect();
    let rings: Vec<Polyline> = outlines.into_iter().flatten().map(|r| Polyline { vertices: r.points, closed: true }).collect();
    let joined = CrossSection::batch_union(&areas);
    let mut made = rings_on(&joined, &rings.iter().collect::<Vec<_>>(), origin);
    let all = made.rings.len();
    let mut parts = 0;
    let (mut part, mut outside) = (usize::MAX, false);
    made.rings.retain_mut(|ring| {
        let wide = width(&ring.line, origin) > ON_A_POLYGON;
        if !ring.hole {
            (part, outside) = (parts, wide);
            parts += wide as usize;
        }
        ring.part = part;
        // A sliver's holes go with it.
        wide && outside
    });
    made.parts = parts;
    made.holes = made.rings.iter().filter(|r| r.hole).count();
    made.ms = started.elapsed().as_secs_f64() * 1e3;
    let slivers = all - made.rings.len();
    Ok((made, slivers))
}

/// A closed string's mean width in plan (m): its area over half its length round.
fn width(ring: &Polyline, origin: [f64; 2]) -> f64 {
    let plan: Vec<[f64; 2]> = ring.vertices.iter().map(|v| [v[0] - origin[0], v[1] - origin[1]]).collect();
    let round: f64 = (0..plan.len()).map(|k| (plan[k], plan[(k + 1) % plan.len()])).map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum();
    if round > 0.0 { 2.0 * signed_area(&plan).abs() / round } else { 0.0 }
}

/// Each edge of a mesh's triangles: its vertices, low then high, and the triangle's corner (three a triangle) at each.
/// Sorted, so an edge two triangles share is a pair side by side.
fn edges_of(triangles: &[[u32; 3]]) -> Vec<([u32; 2], [u32; 2])> {
    let mut edges: Vec<([u32; 2], [u32; 2])> = Vec::with_capacity(3 * triangles.len());
    for (t, v) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (i, j) = (k, (k + 1) % 3);
            let (ci, cj) = ((3 * t + i) as u32, (3 * t + j) as u32);
            edges.push(if v[i] < v[j] { ([v[i], v[j]], [ci, cj]) } else { ([v[j], v[i]], [cj, ci]) });
        }
    }
    edges.sort_unstable();
    edges
}

/// The group a member is in, by the lowest member joined to it.
fn root(of: &mut [u32], mut c: u32) -> u32 {
    while of[c as usize] != c {
        of[c as usize] = of[of[c as usize] as usize];
        c = of[c as usize];
    }
    c
}

fn join(of: &mut [u32], a: u32, b: u32) {
    let (a, b) = (root(of, a), root(of, b));
    of[a.max(b) as usize] = a.min(b);
}

/// A solid's whole skin facing up (its top) or down (its floor), by the patches its triangles make: a patch that faces
/// that way, and one among them with no area in plan, the slivers and vertical steps a floor has in it. A patch facing
/// that way with no area is a scrap of a batter turned over by rounding, and is left with the batter. Without this a
/// skin has pinholes, slits and scraps, and closing it leaves ground standing, or dug, with no width.
fn whole_skin(solid: &TriMesh, top: bool) -> TriMesh {
    let area: Vec<f64> = solid
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| solid.vertices[i as usize]);
            let up = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0;
            if top { up } else { -up }
        })
        .collect();
    let mut facing: Vec<bool> = area.iter().map(|a| *a > FLAT).collect();
    let edges = edges_of(&solid.triangles);
    // Scraps first, then the pinholes and slits left in what faces that way.
    for side in [true, false] {
        let mut of: Vec<u32> = (0..area.len() as u32).collect();
        for pair in edges.windows(2).filter(|p| p[0].0 == p[1].0) {
            let (s, t) = (pair[0].1[0] / 3, pair[1].1[0] / 3);
            if facing[s as usize] == side && facing[t as usize] == side {
                join(&mut of, s, t);
            }
        }
        let mut in_plan = vec![0.0; area.len()];
        for t in (0..area.len()).filter(|&t| facing[t] == side) {
            in_plan[root(&mut of, t as u32) as usize] += area[t].abs();
        }
        for t in 0..area.len() {
            if facing[t] == side && in_plan[root(&mut of, t as u32) as usize] <= PAST {
                facing[t] = !side;
            }
        }
    }
    TriMesh { vertices: solid.vertices.clone(), triangles: solid.triangles.iter().zip(&facing).filter(|(_, f)| **f).map(|(t, _)| *t).collect() }
}

/// A surface parted where it only touches itself at a corner: each side of the corner gets a vertex of its own there, so
/// its edge runs past the corner once a side. A block's floor does that where its toe pinches out to a point.
fn part_at_corners(skin: &TriMesh) -> TriMesh {
    // The corners of the triangles, joined across each edge two triangles share.
    let mut of: Vec<u32> = (0..3 * skin.triangles.len() as u32).collect();
    for pair in edges_of(&skin.triangles).windows(2).filter(|p| p[0].0 == p[1].0) {
        join(&mut of, pair[0].1[0], pair[1].1[0]);
        join(&mut of, pair[0].1[1], pair[1].1[1]);
    }
    let mut own: HashMap<u32, u32> = HashMap::new();
    let mut vertices = Vec::with_capacity(skin.vertices.len());
    let triangles = (0..skin.triangles.len())
        .map(|t| {
            std::array::from_fn(|k| {
                let corner = root(&mut of, (3 * t + k) as u32);
                *own.entry(corner).or_insert_with(|| {
                    vertices.push(skin.vertices[skin.triangles[t][k] as usize]);
                    vertices.len() as u32 - 1
                })
            })
        })
        .collect();
    TriMesh { vertices, triangles }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare_surfaces;
    use crate::compare_surfaces::tests::{E, N, level};

    /// A box solid from (x0, y0) to (x1, y1) off (E, N), RL z0 to z1.
    fn block(x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64) -> TriMesh {
        let vertices = (0..8).map(|i| [E + if i & 1 == 0 { x0 } else { x1 }, N + if i >> 1 & 1 == 0 { y0 } else { y1 }, if i >> 2 == 0 { z0 } else { z1 }]).collect();
        let triangles = vec![[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        TriMesh::new(vertices, triangles)
    }

    fn at(g: &Grid, x: f64, y: f64) -> f64 {
        g.z[g.index(((E + x - g.origin[0]) / g.cell_size[0]).round() as usize, ((N + y - g.origin[1]) / g.cell_size[1]).round() as usize)]
    }

    /// Level ground at RL 100, 200 m square, on a 5 m grid.
    fn ground() -> Grid {
        Grid::new([E, N], [5.0, 5.0], 41, 41, vec![100.0; 41 * 41])
    }

    /// Two benches of one block 50 m square, RL 100 to 90 and 90 to 80, and the block beside it, its top bench only.
    fn blocks() -> [TriMesh; 3] {
        [block(50.0, 50.0, 100.0, 100.0, 90.0, 100.0), block(50.0, 50.0, 100.0, 100.0, 80.0, 90.0), block(100.0, 50.0, 150.0, 100.0, 90.0, 100.0)]
    }

    #[test]
    fn the_ground_at_each_time_is_the_floor_of_what_s_dug_by_then() {
        let b = blocks();
        let dug: Vec<Dug> = b.iter().zip([10.0, 20.0, 30.0]).map(|(solid, when)| Dug { solid, when }).collect();
        let m = MinedOut::new(ground(), &dug);
        // The first block's middle, the second's, and the ground outside, before, between and after.
        let read = |t: f64| {
            let g = m.at(t);
            [at(&g, 75.0, 75.0), at(&g, 125.0, 75.0), at(&g, 25.0, 25.0)]
        };
        for (t, expected) in [(0.0, [100.0, 100.0, 100.0]), (10.0, [90.0, 100.0, 100.0]), (19.9, [90.0, 100.0, 100.0]), (20.0, [80.0, 100.0, 100.0]), (30.0, [80.0, 90.0, 100.0])] {
            for (z, e) in read(t).into_iter().zip(expected) {
                assert!((z - e).abs() < 1e-9, "at {t}: {:?}", read(t));
            }
        }
        // 50 m on 5 m nodes, edges in: 11 by 11 a block, dropping twice; the block beside shares a line of 11 with it,
        // already lower, so it drops 10 by 11.
        assert_eq!(m.when.len(), 121 * 2 + 110);
        assert_eq!(m.past_start, 0);
    }

    #[test]
    fn a_lower_floor_dug_first_isn_t_filled_by_a_higher_one_after() {
        let b = blocks();
        let m = MinedOut::new(ground(), &[Dug { solid: &b[1], when: 1.0 }, Dug { solid: &b[0], when: 2.0 }]);
        assert!((at(&m.at(2.0), 75.0, 75.0) - 80.0).abs() < 1e-9);
        // A fill block sitting on the ground takes nothing.
        let above = block(0.0, 0.0, 20.0, 20.0, 105.0, 110.0);
        assert!(MinedOut::new(ground(), &[Dug { solid: &above, when: 0.0 }]).when.is_empty());
    }

    #[test]
    fn exact_surfaces_a_step_at_a_time_take_out_each_block_s_volume() {
        let topo = level(200.0, 8, 100.0);
        let b = blocks();
        let mut ground = ExactGround::new(&topo, &b).unwrap();
        // 50 x 50 x 10 a block: 25,000 m³, still 25,000 with nothing dug, then 75,000.
        for (step, expected) in [(vec![&b[0]], 25_000.0), (vec![], 25_000.0), (vec![&b[1], &b[2]], 75_000.0)] {
            ground.dig(&step).unwrap();
            let c = compare_surfaces(&topo, &ground.surface(), None, 1.0, false).unwrap();
            assert!((c.cut - expected).abs() / expected < 1e-9 && c.fill.abs() < 1e-6, "cut {} fill {}", c.cut, c.fill);
            assert!((c.area - 40_000.0).abs() < 1e-6, "it still covers the starting surface: {}", c.area);
        }
        assert_eq!(ground.past_start, 0.0);
    }

    #[test]
    fn ground_over_a_block_goes_with_it_and_a_block_past_the_edge_leaves_its_floor() {
        // The survey 2 m over the design's top: 12 m comes out of the 50 m square, not 10.
        let topo = level(200.0, 8, 102.0);
        let dig = |solid: &TriMesh| {
            let mut ground = ExactGround::new(&topo, [solid]).unwrap();
            ground.dig(&[solid]).unwrap();
            (ground.surface(), ground.past_start)
        };
        let (surface, _) = dig(&blocks()[0]);
        let c = compare_surfaces(&topo, &surface, None, 1.0, false).unwrap();
        assert!((c.cut - 30_000.0).abs() < 1e-6 && c.fill.abs() < 1e-6, "{} {}", c.cut, c.fill);

        // Half past the east edge: 25 m by 50 m with a floor and no ground, on both the grid and the exact surface.
        let edge = block(175.0, 50.0, 225.0, 100.0, 90.0, 100.0);
        let (surface, past) = dig(&edge);
        assert!((past - 1_250.0).abs() < 1e-6, "{past}");
        assert!((crate::mesh_plan_area(&surface) - 41_250.0).abs() < 1e-6, "{}", crate::mesh_plan_area(&surface));
        let wide = Grid::from_fn([E, N], [5.0, 5.0], 61, 41, |x, _| if x <= E + 200.0 { 102.0 } else { f64::NAN });
        let m = MinedOut::new(wide, &[Dug { solid: &edge, when: 0.0 }]);
        assert_eq!(m.past_start, 5 * 11, "from 205 to 225 m east");
        assert!((at(&m.at(0.0), 220.0, 75.0) - 90.0).abs() < 1e-9 && at(&m.at(0.0), 240.0, 75.0).is_nan());
    }

    #[test]
    fn what_was_dug_is_outlined_once_however_many_benches() {
        // Two benches of one block and its neighbour: one string 100 m by 50 m, 5,000 m², at the floors.
        let b = blocks();
        let (made, _) = dug_outline(&b.iter().collect::<Vec<_>>(), 1).unwrap();
        assert_eq!((made.parts, made.holes, made.off), (1, 0, 0));
        assert!((made.area - 5_000.0).abs() < 1e-6, "{}", made.area);
        let z = |x: f64, y: f64| made.rings[0].line.vertices.iter().find(|p| (p[0] - E - x).abs() < 1e-6 && (p[1] - N - y).abs() < 1e-6).map(|p| p[2]);
        assert_eq!((z(50.0, 50.0), z(150.0, 100.0)), (Some(80.0), Some(90.0)), "each corner at its block's floor");

        // Eight blocks round one left standing: one part with a hole, 80,000 m² of the 90,000.
        let ring: Vec<TriMesh> = (0..9).filter(|k| *k != 4).map(|k| { let (x, y) = ((k % 3) as f64 * 100.0, (k / 3) as f64 * 100.0); block(x, y, x + 100.0, y + 100.0, 90.0, 100.0) }).collect();
        let (made, _) = dug_outline(&ring.iter().collect::<Vec<_>>(), 1).unwrap();
        assert_eq!((made.parts, made.holes), (1, 1));
        assert!((made.area - 80_000.0).abs() < 1e-6, "{}", made.area);
        assert!(dug_outline(&[], 1).is_err());
    }

    #[test]
    fn slivers_between_neighbours_are_left_out_of_the_outline() {
        // The second block's face bows 0.4 microns off the first's at its middle: a gap with no width between them,
        // closed in by a block across each end.
        let mut second = block(100.0, 50.0, 150.0, 100.0, 90.0, 100.0);
        second.vertices.extend([[E + 100.0 + 4e-7, N + 75.0, 90.0], [E + 100.0 + 4e-7, N + 75.0, 100.0]]);
        // Its west face [0, 4, 6], [0, 6, 2] and the floor and top beside it, by way of the two vertices put in.
        second.triangles = vec![[0, 8, 1], [8, 2, 3], [8, 3, 1], [4, 5, 9], [9, 7, 6], [9, 5, 7], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 9], [0, 9, 8], [8, 9, 6], [8, 6, 2], [1, 3, 7], [1, 7, 5]];
        assert!(second.validity().is_watertight());
        let ends = [block(90.0, 50.0, 110.0, 60.0, 90.0, 100.0), block(90.0, 90.0, 110.0, 100.0, 90.0, 100.0)];
        let (made, slivers) = dug_outline(&[&blocks()[0], &second, &ends[0], &ends[1]], 1).unwrap();
        assert_eq!((made.parts, made.holes, made.rings.len(), slivers), (1, 0, 1, 1));
        assert!((made.area - 5_000.0).abs() < 1e-3, "{}", made.area);
    }

    #[test]
    fn a_sliver_in_a_block_s_floor_leaves_no_ground_standing_and_digs_no_needle() {
        // The floor's diagonal from corner 0 to 3 has a vertex a hair off its middle, one side then the other, and a
        // triangle of no width between: facing down by rounding one way, and up the other.
        let topo = level(200.0, 8, 100.0);
        for off in [0.0, 1e-9, -1e-9] {
            let mut b = blocks()[0].clone();
            b.vertices.push([E + 75.0 + off, N + 75.0 - off, 90.0]);
            b.triangles = vec![[0, 2, 3], [0, 8, 1], [8, 3, 1], [0, 3, 8], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
            assert!(b.validity().is_watertight());
            assert_eq!(whole_skin(&b, false).triangles.len(), 4, "the sliver is part of the floor at {off}");
            let mut ground = ExactGround::new(&topo, [&b]).unwrap();
            ground.dig(&[&b]).unwrap();
            let made = ground.surface();
            let inside = |v: &&[f64; 3]| (0..2).all(|k| v[k] > [E, N][k] + 50.1 && v[k] < [E, N][k] + 99.9);
            assert!(made.vertices.iter().filter(inside).all(|v| (v[2] - 90.0).abs() < 1e-9), "no ground stands inside the block at {off}");
            let c = compare_surfaces(&topo, &made, None, 1.0, false).unwrap();
            assert!((c.cut - 25_000.0).abs() < 1e-4 && c.fill.abs() < 1e-6, "cut {} fill {}", c.cut, c.fill);
        }
    }

    #[test]
    fn a_floor_that_touches_itself_at_a_corner_is_parted_there() {
        let v = |x: f64, y: f64| [E + x, N + y, 90.0];
        let bow = TriMesh::new(vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0), v(20.0, 10.0), v(20.0, 20.0), v(10.0, 20.0)], vec![[0, 1, 2], [0, 2, 3], [2, 4, 5], [2, 5, 6]]);
        assert!(crate::boundary_loops(&bow).is_err());
        let parted = part_at_corners(&bow);
        assert_eq!((parted.vertices.len(), crate::boundary_loops(&parted).unwrap().len()), (8, 2));
    }

    /// A block as a mine's are: 384 triangles, its faces in 8 by 8, its floor and top rolling by a metre.
    fn rolling_block(x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64) -> TriMesh {
        const S: usize = 8;
        let mut vertices = Vec::new();
        let mut ids = std::collections::HashMap::new();
        let mut triangles = Vec::new();
        // Each face by the axis it's across, its corners anticlockwise from outside.
        for (axis, far) in [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)] {
            let mut at = |u: usize, v: usize| {
                let w = if far { S } else { 0 };
                let k = match axis { 0 => [w, u, v], 1 => [v, w, u], _ => [u, v, w] };
                *ids.entry(k).or_insert_with(|| {
                    let t = |i: usize, a: f64, b: f64| a + (b - a) * k[i] as f64 / S as f64;
                    let (x, y) = (E + t(0, x0, x1), N + t(1, y0, y1));
                    vertices.push([x, y, t(2, z0, z1) + (x / 70.0).sin() + (y / 90.0).cos()]);
                    vertices.len() as u32 - 1
                })
            };
            for u in 0..S {
                for v in 0..S {
                    let q = [at(u, v), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)];
                    let [a, b, c, d] = if far { q } else { [q[0], q[3], q[2], q[1]] };
                    triangles.extend([[a, b, c], [a, c, d]]);
                }
            }
        }
        TriMesh::new(vertices, triangles)
    }

    /// Timings on made-up blocks of 384 triangles, 30 benches deep: `cargo test -p zd-geom --release --lib --
    /// --ignored --nocapture timing_mined_out`.
    #[test]
    #[ignore = "a timing, run by hand"]
    fn timing_mined_out() {
        for side in [6, 12, 24] {
            let blocks: Vec<TriMesh> = (0..side * side * 30)
                .map(|i| {
                    let (x, y, k) = (50.0 * (i % side) as f64, 50.0 * (i / side % side) as f64, (i / (side * side)) as f64);
                    rolling_block(x, y, x + 50.0, y + 50.0, 90.0 - 10.0 * k, 100.0 - 10.0 * k)
                })
                .collect();
            let all: Vec<&TriMesh> = blocks.iter().collect();
            let t = Instant::now();
            let (outline, _) = dug_outline(&all, 48).unwrap();
            println!("{} blocks, {} triangles: outline {:.0} ms, {} rings, {:.1} m²", all.len(), 384 * all.len(), t.elapsed().as_secs_f64() * 1e3, outline.rings.len(), outline.area);
            assert!((outline.area - 2_500.0 * (side * side) as f64).abs() < 1e-3);
            let t = Instant::now();
            let mut ground = ExactGround::new(&level(1_200.0, 8, 102.0), &blocks).unwrap();
            ground.dig(&all).unwrap();
            println!("  exact {:.0} ms, {} triangles", t.elapsed().as_secs_f64() * 1e3, ground.surface().triangles.len());
        }
    }
}
