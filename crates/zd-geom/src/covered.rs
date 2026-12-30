//! Which triangles of a set of closed solids lie against another of them, so can't be seen while both are drawn
//! (decision 0097): a coal block's roof under the interburden's floor, though the two are triangulated differently.
//! For drawing only; no cut or volume reads it.

use parry3d_f64::math::Vector;
use parry3d_f64::query::{Ray, RayCast};
use parry3d_f64::shape::TriMesh as ParryTriMesh;
use std::sync::Arc;
use zd_core::TriMesh;

/// How far off a face the next solid is looked for (m): a gap wider than this leaves the face drawn.
pub const COVER_GAP: f64 = 0.02;

/// Where a triangle is tested: its middle, then near each corner and the middle of each side.
const PLACES: [[f64; 3]; 7] = [[1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], [0.9, 0.05, 0.05], [0.05, 0.9, 0.05], [0.05, 0.05, 0.9], [0.48, 0.48, 0.04], [0.04, 0.48, 0.48], [0.48, 0.04, 0.48]];

struct Indexed {
    bvh: ParryTriMesh,
    lo: Vector,
    hi: Vector,
}

impl Indexed {
    /// Whether `p` is inside: the first wall a ray from it meets along `n` is one it goes out by.
    fn holds(&self, p: Vector, n: Vector) -> bool {
        if p.x < self.lo.x || p.y < self.lo.y || p.z < self.lo.z || p.x > self.hi.x || p.y > self.hi.y || p.z > self.hi.z {
            return false;
        }
        let ray = Ray::new(p, n);
        let hit = self.bvh.bvh().cast_ray(&ray, f64::MAX, |t, best| self.bvh.triangle(t).cast_local_ray(&ray, best, false));
        hit.is_some_and(|(t, _)| self.bvh.triangle(t).scaled_normal().dot(n) > 0.0)
    }
}

/// A set of closed solids, to ask which of their triangles lie against another of them.
pub struct Cover {
    origin: [f64; 3],
    solids: Vec<Option<Indexed>>,
}

impl Cover {
    pub fn new(solids: &[Arc<TriMesh>]) -> Self {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let origin = solids.iter().find_map(|m| m.vertices.first().copied()).unwrap_or([0.0; 3]);
        let solids = crate::at_most(solids.len(), cores, |k| {
            let vertices: Vec<Vector> = solids[k].vertices.iter().map(|&p| about(p, origin)).collect();
            let (mut lo, mut hi) = (Vector::splat(f64::MAX), Vector::splat(f64::MIN));
            for p in &vertices {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
            ParryTriMesh::new(vertices, solids[k].triangles.clone()).ok().map(|bvh| Indexed { bvh, lo, hi })
        });
        Cover { origin, solids }
    }

    /// Which of `triangles` (three of `vertices` each, `of[v]` the solid each is of) lie against another solid: a little
    /// out from the triangle is inside another. Every triangle is tested at its middle; one that touches a triangle left
    /// bare, or a vertex `edge` names, is tested near its corners and sides too, so a face partly covered stays bare.
    pub fn covered(&self, vertices: &[[f64; 3]], of: &[u32], triangles: &[[u32; 3]], edge: &[bool]) -> Vec<bool> {
        let gap = Vector::splat(2.0 * COVER_GAP);
        // The solids near each solid met, by box, found once; the one that covered the last triangle is tried first.
        let mut near: std::collections::HashMap<u32, Vec<&Indexed>> = std::collections::HashMap::new();
        let mut against = |t: usize, places: &[[f64; 3]]| {
            let k = of[triangles[t][0] as usize];
            let near = near.entry(k).or_insert_with(|| {
                let Some(own) = self.solids.get(k as usize).and_then(|s| s.as_ref()) else { return Vec::new() };
                let (lo, hi) = (own.lo - gap, own.hi + gap);
                let touches = |s: &Indexed| s.lo.x <= hi.x && s.lo.y <= hi.y && s.lo.z <= hi.z && s.hi.x >= lo.x && s.hi.y >= lo.y && s.hi.z >= lo.z;
                self.solids.iter().enumerate().filter(|(j, _)| *j != k as usize).filter_map(|(_, s)| s.as_ref()).filter(|s| touches(s)).collect()
            });
            let [a, b, c] = triangles[t].map(|v| about(vertices[v as usize], self.origin));
            let across = (b - a).cross(c - a);
            let length = across.length();
            if length <= 0.0 {
                return false;
            }
            let n = across / length;
            places.iter().all(|w| {
                let p = a * w[0] + b * w[1] + c * w[2] + n * COVER_GAP;
                let holds = near.iter().position(|s| s.holds(p, n));
                if let Some(i) = holds {
                    near.swap(0, i);
                }
                holds.is_some()
            })
        };
        let mut bare = edge.to_vec();
        bare.resize(vertices.len(), false);
        let mut covered: Vec<bool> = (0..triangles.len()).map(|t| against(t, &PLACES[..1])).collect();
        for (tri, _) in triangles.iter().zip(&covered).filter(|(_, c)| !**c) {
            for &v in tri {
                bare[v as usize] = true;
            }
        }
        for (t, tri) in triangles.iter().enumerate() {
            if covered[t] && tri.iter().any(|&v| bare[v as usize]) {
                covered[t] = against(t, &PLACES[1..]);
            }
        }
        covered
    }
}

fn about(p: [f64; 3], origin: [f64; 3]) -> Vector {
    Vector::new(p[0] - origin[0], p[1] - origin[1], p[2] - origin[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cuboid(lo: [f64; 3], hi: [f64; 3], flip: bool) -> Arc<TriMesh> {
        let v = (0..8).map(|i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i >> 1 & 1 == 0 { lo[1] } else { hi[1] }, if i >> 2 == 0 { lo[2] } else { hi[2] }]).collect();
        let (floor, roof) = if flip { ([[0, 2, 1], [1, 2, 3]], [[4, 5, 6], [5, 7, 6]]) } else { ([[0, 2, 3], [0, 3, 1]], [[4, 5, 7], [4, 7, 6]]) };
        let mut t = vec![[0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        t.extend(floor);
        t.extend(roof);
        Arc::new(TriMesh::new(v, t))
    }

    fn count(solids: &[Arc<TriMesh>]) -> Vec<usize> {
        let cover = Cover::new(solids);
        let of = |k: usize| vec![k as u32; solids[k].vertices.len()];
        solids.iter().enumerate().map(|(k, m)| cover.covered(&m.vertices, &of(k), &m.triangles, &[]).iter().filter(|c| **c).count()).collect()
    }

    /// Mine grid coordinates, 10 m cubes. The one on top is split on the other diagonal, so no triangle matches.
    #[test]
    fn a_roof_under_a_floor_split_otherwise_is_covered() {
        let (e, n) = (650_000.0, 7_450_000.0);
        let low = cuboid([e, n, 0.0], [e + 10.0, n + 10.0, 10.0], false);
        let on = |x: f64, z: f64| cuboid([e + x, n, z], [e + x + 10.0, n + 10.0, z + 10.0], true);
        assert_eq!(count(&[low.clone(), on(0.0, 10.0)]), [2, 2], "the roof and the floor on it");
        assert_eq!(count(&[low.clone(), on(0.0, 10.1)]), [0, 0], "a 10 cm gap is seen into");
        assert_eq!(count(&[low.clone(), on(4.0, 10.0)]), [0, 0], "partly covered stays drawn");
        assert_eq!(count(&[low]), [0]);
    }
}
