//! Plan geometry the tools share (decision 0128): a ring's signed area and whether a point lies inside a ring, each
//! written once.
//!
//! Both were written file by file, the same arithmetic in most and a different order of it in a few. The files whose
//! arithmetic was exactly this use these; the others keep their own until their values are agreed, as the tolerances
//! are (`tol.rs`), because bringing them here moves their answers in the last digit.

/// A point in plan: an easting and a northing, whatever height comes with it.
pub(crate) trait PlanPoint: Copy {
    fn plan(self) -> [f64; 2];
}

impl PlanPoint for [f64; 2] {
    fn plan(self) -> [f64; 2] {
        self
    }
}

impl PlanPoint for [f64; 3] {
    fn plan(self) -> [f64; 2] {
        [self[0], self[1]]
    }
}

/// A ring's signed area in plan (m²): positive anticlockwise, negative clockwise. The ring isn't closed by repeating
/// its first point. Worked about the first corner, so mine grid coordinates lose nothing in the products: an easting
/// times a northing is past what an f64 holds to the square millimetre.
pub(crate) fn signed_area<P: PlanPoint>(ring: &[P]) -> f64 {
    signed_area_by(ring.len(), |k| ring[k].plan())
}

/// The same for a ring given as its number of corners and each corner's place: a ring of indices into a list of
/// points, without copying them out.
pub(crate) fn signed_area_by(corners: usize, at: impl Fn(usize) -> [f64; 2]) -> f64 {
    let o = if corners == 0 { [0.0, 0.0] } else { at(0) };
    (0..corners)
        .map(|k| {
            let (p, q) = (at(k), at((k + 1) % corners));
            (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1])
        })
        .sum::<f64>()
        / 2.0
}

/// Whether a point lies inside a ring in plan, by counting the edges a line east from it crosses. A point on an edge
/// may be said either way: test for that first where it matters.
pub(crate) fn inside<P: PlanPoint>(ring: &[P], p: impl PlanPoint) -> bool {
    let p = p.plan();
    let n = ring.len();
    let mut within = false;
    for k in 0..n {
        let (a, b) = (ring[k].plan(), ring[(k + 1) % n].plan());
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            within = !within;
        }
    }
    within
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mine grid coordinates (MGA), where products of raw coordinates run out of digits.
    const E: f64 = 650_000.0;
    const N: f64 = 7_450_000.0;
    /// Areas here come out exact: every difference from the first corner is a whole number of metres.
    const EXACT: f64 = 0.0;

    fn pad() -> Vec<[f64; 2]> {
        vec![[E, N], [E + 30.0, N], [E + 30.0, N + 20.0], [E, N + 20.0]]
    }

    #[test]
    fn a_thirty_by_twenty_pad_is_six_hundred_square_metres_whichever_way_round_says_its_sign() {
        let ring = pad();
        assert!((signed_area(&ring) - 600.0).abs() <= EXACT, "anticlockwise: {}", signed_area(&ring));
        let back: Vec<[f64; 2]> = ring.iter().rev().copied().collect();
        assert!((signed_area(&back) + 600.0).abs() <= EXACT, "clockwise: {}", signed_area(&back));
    }

    #[test]
    fn a_right_triangle_is_half_its_legs_and_heights_are_left_out() {
        // Legs 12 m and 5 m: 30 m², at any RL.
        let ring = [[E, N, 180.0], [E + 12.0, N, 195.5], [E, N + 5.0, 210.0]];
        assert!((signed_area(&ring) - 30.0).abs() <= EXACT, "{}", signed_area(&ring));
    }

    #[test]
    fn a_ring_of_indices_has_the_area_of_its_points() {
        let points = pad();
        // The same pad, its corners listed out of order in the points and in order in the ring.
        let shuffled = [points[2], points[0], points[3], points[1]];
        let ring = [1usize, 3, 0, 2];
        let area = signed_area_by(ring.len(), |k| shuffled[ring[k]]);
        assert!((area - 600.0).abs() <= EXACT, "{area}");
    }

    #[test]
    fn nothing_and_a_line_have_no_area() {
        assert_eq!(signed_area::<[f64; 2]>(&[]), 0.0);
        assert_eq!(signed_area(&[[E, N], [E + 40.0, N + 40.0]]), 0.0);
    }

    #[test]
    fn a_point_is_inside_a_pad_or_outside_it() {
        let ring = pad();
        assert!(inside(&ring, [E + 15.0, N + 10.0]));
        assert!(inside(&ring, [E + 29.999, N + 19.999, 250.0]), "a point with a height is read in plan");
        for out in [[E - 0.001, N + 10.0], [E + 30.001, N + 10.0], [E + 15.0, N - 0.001], [E + 15.0, N + 20.001]] {
            assert!(!inside(&ring, out), "{out:?} is a millimetre outside");
        }
    }

    #[test]
    fn a_point_in_the_notch_of_a_ring_is_outside_it() {
        // A 30 m by 20 m pad with a notch 10 m wide cut 15 m in from its north side.
        let ring = [
            [E, N],
            [E + 30.0, N],
            [E + 30.0, N + 20.0],
            [E + 20.0, N + 20.0],
            [E + 20.0, N + 5.0],
            [E + 10.0, N + 5.0],
            [E + 10.0, N + 20.0],
            [E, N + 20.0],
        ];
        assert!((signed_area(&ring) - 450.0).abs() <= EXACT, "600 less a 10 by 15 notch: {}", signed_area(&ring));
        assert!(!inside(&ring, [E + 15.0, N + 12.0]), "in the notch");
        assert!(inside(&ring, [E + 15.0, N + 2.5]), "under the notch");
        assert!(inside(&ring, [E + 5.0, N + 12.0]) && inside(&ring, [E + 25.0, N + 12.0]), "either side of it");
        // Either way round, a ring holds the same points.
        let back: Vec<[f64; 2]> = ring.iter().rev().copied().collect();
        assert!(!inside(&back, [E + 15.0, N + 12.0]) && inside(&back, [E + 15.0, N + 2.5]));
    }
}
