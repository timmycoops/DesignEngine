//! The ideal blend against answers worked out by hand (Coal blender plan, "Tests with known answers"). Tonnes are held
//! to a part in a million of the period's coal and qualities to 1e-5 %; coal adding up to a part in a billion.

use crate::blend::*;

/// A second opinion, for the tests alone: a dense two-phase simplex by Bland's rule, slow and plain.
pub struct Plain;

impl Solver for Plain {
    fn most(&self, lp: &Lp) -> Result<Solved, String> {
        let (n, m) = (lp.gain.len(), lp.rows.len());
        // Columns: the variables, a slack a row, an artificial a row, the limit.
        let w = n + 2 * m + 1;
        let mut t = vec![vec![0.0; w]; m];
        let mut sign = vec![1.0; m];
        for (r, (terms, limit)) in lp.rows.iter().enumerate() {
            sign[r] = if *limit < 0.0 { -1.0 } else { 1.0 };
            for (i, a) in terms {
                t[r][*i] += a * sign[r];
            }
            t[r][n + r] = sign[r];
            t[r][n + m + r] = 1.0;
            t[r][w - 1] = limit * sign[r];
        }
        let mut basis: Vec<usize> = (0..m).map(|r| if sign[r] > 0.0 { n + r } else { n + m + r }).collect();
        let phase = |t: &mut Vec<Vec<f64>>, basis: &mut Vec<usize>, cost: &[f64], columns: usize| -> Result<Vec<f64>, String> {
            for _ in 0..100_000 {
                let price = |c: usize| cost[c] - (0..m).map(|r| cost[basis[r]] * t[r][c]).sum::<f64>();
                let Some(enter) = (0..columns).find(|c| price(*c) > 1e-11) else { return Ok((n..n + m).map(|c| -price(c)).collect()) };
                let mut leave: Option<(usize, f64)> = None;
                for r in 0..m {
                    if t[r][enter] > 1e-11 {
                        let ratio = t[r][w - 1] / t[r][enter];
                        if leave.is_none_or(|(l, best)| ratio < best - 1e-14 || (ratio <= best + 1e-14 && basis[r] < basis[l])) {
                            leave = Some((r, ratio));
                        }
                    }
                }
                let (r, _) = leave.ok_or("no limit to the gain")?;
                let by = t[r][enter];
                t[r].iter_mut().for_each(|v| *v /= by);
                let pivot = t[r].clone();
                for (k, row) in t.iter_mut().enumerate().filter(|(k, _)| *k != r) {
                    let by = row[enter];
                    if by != 0.0 {
                        row.iter_mut().zip(&pivot).for_each(|(v, p)| *v -= by * p);
                    }
                    debug_assert!(k != r);
                }
                basis[r] = enter;
            }
            Err("the simplex went round without end".into())
        };
        if basis.iter().any(|b| *b >= n + m) {
            let mut cost = vec![0.0; w];
            cost[n + m..w - 1].fill(-1.0);
            phase(&mut t, &mut basis, &cost, n + m)?;
            if (0..m).any(|r| basis[r] >= n + m && t[r][w - 1] > 1e-9) {
                return Err("no blend fits".into());
            }
        }
        let mut cost = vec![0.0; w];
        cost[..n].copy_from_slice(&lp.gain);
        let worth = phase(&mut t, &mut basis, &cost, n + m)?;
        let mut x = vec![0.0; n];
        for r in 0..m {
            if basis[r] < n {
                x[basis[r]] = t[r][w - 1];
            }
        }
        Ok(Solved { x, worth })
    }
}

fn fraction(to: Option<f64>, mass: f64, ash: f64) -> Fraction {
    Fraction { to, mass, qualities: vec![ash] }
}

/// The plan's coal: 40 % floats at RD 1.40 at 5 % ash, 30 % from 1.40 to 1.60 at 15 %, 30 % sinks at 60 %.
fn plan_coal(products: usize) -> Source {
    Source { name: "A".into(), tonnes: 100_000.0, fractions: vec![fraction(Some(1.4), 0.4, 5.0), fraction(Some(1.6), 0.3, 15.0), fraction(None, 0.3, 60.0)], bypass: false, efficiency: vec![1.0; products] }
}

/// Coal sold as dug, all of one ash.
fn as_dug(name: &str, tonnes: f64, ash: f64) -> Source {
    Source { name: name.into(), tonnes, fractions: vec![fraction(None, 1.0, ash)], bypass: true, efficiency: vec![1.0] }
}

fn at_most(name: &str, rank: u32, ash: f64) -> Product {
    Product { name: name.into(), rank, specs: vec![Spec { quality: 0, limit: Limit::AtMost(ash) }], most_tonnes: None }
}

fn near(got: f64, want: f64, within: f64) {
    assert!((got - want).abs() <= within, "{got} is not {want} within {within}");
}

/// Products, rejects and coal not placed are each source's tonnes, and nothing is below zero.
fn adds_up(sources: &[Source], b: &Blend) {
    for (n, s) in sources.iter().enumerate() {
        let sold: f64 = b.products.iter().flat_map(|m| &m.parts).filter(|p| p.source == n).map(|p| p.washed.iter().sum::<f64>() + p.bypassed).sum();
        let l = b.sources[n];
        near(sold + l.rejects + l.not_placed, s.tonnes, s.tonnes * 1e-9);
        assert!(l.rejects > -s.tonnes * 1e-9 && l.not_placed > -s.tonnes * 1e-9, "{l:?}");
    }
}

#[test]
fn two_coals_blend_to_the_spec() {
    let s = [as_dug("Low", 100_000.0, 10.0), as_dug("High", 100_000.0, 20.0)];
    let b = ideal(&s, &[at_most("Thermal", 1, 14.0)], &Plain).unwrap();
    // 100 kt at 10 % carries x at 20 % to 14 %: 6 x = 400, x = 66.667 kt.
    let m = &b.products[0];
    near(m.tonnes, 500_000.0 / 3.0, 0.2);
    near(m.qualities[0].unwrap(), 14.0, 1e-5);
    near(b.sources[1].rejects + b.sources[1].not_placed, 100_000.0 / 3.0, 0.2);
    // One more per cent of ash: 1,000 / (20 - 14)² = 27.78 kt.
    near(m.specs[0].worth, 1.0e6 / 36.0, 1.0);
    adds_up(&s, &b);
}

#[test]
fn the_ideal_cuts_inside_the_sinks() {
    let s = [plan_coal(1)];
    let b = ideal(&s, &[at_most("Coking", 1, 10.0)], &Plain).unwrap();
    let m = &b.products[0];
    near(m.tonnes, 71_000.0, 0.1);
    near(m.qualities[0].unwrap(), 10.0, 1e-5);
    near(b.sources[0].rejects, 29_000.0, 0.1);
    near(b.sources[0].not_placed, 0.0, 0.1);
    // P = 70 + 0.3 c with c = (70 m - 650) / (18 - 0.3 m) kt: 1.42 kt a per cent at m = 10.
    near(m.specs[0].worth, 1_420.0, 0.1);
    adds_up(&s, &b);
}

#[test]
fn a_spec_eased_a_little_gains_what_it_was_said_to_be_worth() {
    let s = [plan_coal(1), Source { name: "B".into(), tonnes: 60_000.0, ..plan_coal(1) }, as_dug("C", 40_000.0, 18.0)];
    let made = |ash: f64| ideal(&s, &[at_most("P", 1, ash)], &Plain).unwrap().products[0].clone();
    let (at, eased) = (made(10.0), made(10.001));
    near((eased.tonnes - at.tonnes) / 0.001, at.specs[0].worth, at.specs[0].worth * 1e-3);
}

#[test]
fn a_second_product_takes_what_the_first_leaves() {
    let s = [plan_coal(2)];
    let b = ideal(&s, &[at_most("Coking", 1, 5.0), at_most("Thermal", 2, 15.0)], &Plain).unwrap();
    near(b.products[0].tonnes, 40_000.0, 0.1);
    near(b.products[1].tonnes, 30_000.0, 0.1);
    near(b.products[1].qualities[0].unwrap(), 15.0, 1e-4);
    near(b.sources[0].rejects, 30_000.0, 0.2);
    adds_up(&s, &b);
}

#[test]
fn a_spec_no_coal_meets_makes_none_and_is_named() {
    let s = [plan_coal(1)];
    let b = ideal(&s, &[at_most("Coking", 1, 4.0)], &Plain).unwrap();
    assert_eq!((b.products[0].tonnes, b.products[0].unmet.clone()), (0.0, vec![0]));
    assert_eq!(b.sources[0], Left { rejects: 0.0, not_placed: 100_000.0 });
}

#[test]
fn light_coal_is_not_thrown_away_to_reach_a_least_ash() {
    // At least 20 % ash: washed deeper and deeper it comes to 24.5 % with everything in, so 70 kt at 9.2857 % and x of
    // the sinks: 650 + 60 x = 20 (70 + x), x = 18.75 at the least. All 100 kt goes in, no light coal rejected.
    let s = [plan_coal(1)];
    let p = Product { name: "P".into(), rank: 1, specs: vec![Spec { quality: 0, limit: Limit::AtLeast(20.0) }], most_tonnes: None };
    let b = ideal(&s, &[p], &Plain).unwrap();
    near(b.products[0].tonnes, 100_000.0, 0.1);
    // At least 30 %: only by throwing light coal away, so none is made; the sinks alone would have been 60 %.
    let p = Product { name: "P".into(), rank: 1, specs: vec![Spec { quality: 0, limit: Limit::AtLeast(30.0) }], most_tonnes: None };
    let b = ideal(&s, &[p], &Plain).unwrap();
    assert_eq!((b.products[0].tonnes, b.products[0].unmet.clone()), (0.0, vec![0]));
}

#[test]
fn the_plant_loses_tonnes_and_changes_no_quality() {
    let s = [Source { efficiency: vec![0.95], ..plan_coal(1) }];
    let b = ideal(&s, &[at_most("Coking", 1, 10.0)], &Plain).unwrap();
    near(b.products[0].tonnes, 71_000.0 * 0.95, 0.1);
    near(b.products[0].qualities[0].unwrap(), 10.0, 1e-5);
    near(b.sources[0].rejects, 100_000.0 - 67_450.0, 0.1);
    adds_up(&s, &b);
}

#[test]
fn a_market_limit_leaves_coal_not_placed() {
    let s = [as_dug("Low", 100_000.0, 10.0)];
    let p = Product { most_tonnes: Some(30_000.0), ..at_most("Thermal", 1, 14.0) };
    let b = ideal(&s, &[p], &Plain).unwrap();
    near(b.products[0].tonnes, 30_000.0, 0.1);
    adds_up(&s, &b);
}

#[test]
fn coal_that_cannot_be_blended_is_refused() {
    let short = Source { fractions: vec![fraction(None, 0.9, 10.0)], ..as_dug("Low", 1.0, 10.0) };
    let e = ideal(&[short], &[at_most("P", 1, 14.0)], &Plain).unwrap_err();
    assert_eq!(e, "Low's fractions add up to 90 % of it, not 100 %");
    let b = ideal(&[], &[at_most("P", 1, 14.0)], &Plain).unwrap();
    assert_eq!(b.products[0].tonnes, 0.0);
}
