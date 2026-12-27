//! The ideal blend against answers worked out by hand (Coal blender plan, "Tests with known answers"). Tonnes are held
//! to a part in a million of the period's coal and qualities to 1e-5 %; coal adding up to a part in a billion.

use crate::blend::*;
use crate::blend_highs::Highs;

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
        let pivot = |t: &mut Vec<Vec<f64>>, r: usize, c: usize| {
            let by = t[r][c];
            t[r].iter_mut().for_each(|v| *v /= by);
            let row = t[r].clone();
            for (_, other) in t.iter_mut().enumerate().filter(|(k, _)| *k != r) {
                let by = other[c];
                if by != 0.0 {
                    other.iter_mut().zip(&row).for_each(|(v, p)| *v -= by * p);
                }
            }
        };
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
                pivot(t, r, enter);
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
            // An artificial still in at nothing is swapped for any column its row has, or it could grow again.
            for r in (0..m).filter(|r| basis[*r] >= n + m).collect::<Vec<_>>() {
                if let Some(c) = (0..n + m).max_by(|a, b| t[r][*a].abs().total_cmp(&t[r][*b].abs())).filter(|c| t[r][*c].abs() > 1e-9) {
                    pivot(&mut t, r, c);
                    basis[r] = c;
                }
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

    /// By halves: the variable furthest from 0 or 1 is tried at each, and a half that can't beat the best is let go.
    fn most_whole(&self, lp: &Lp, whole: &[usize], from: &[f64], _near: f64) -> Result<Vec<f64>, String> {
        let mut top = lp.clone();
        top.rows.extend(whole.iter().map(|k| (vec![(*k, 1.0)], 1.0)));
        let gain = |x: &[f64]| -> f64 { x.iter().zip(&lp.gain).map(|(v, g)| v * g).sum() };
        let (mut best, mut open) = ((gain(from), from.to_vec()), vec![top]);
        while let Some(lp) = open.pop() {
            let Ok(s) = self.most(&lp) else { continue };
            let gain = gain(&s.x);
            if gain <= best.0 + 1e-10 {
                continue;
            }
            let off = |k: usize| (s.x[k] - s.x[k].round()).abs();
            let k = whole.iter().copied().max_by(|a, b| off(*a).total_cmp(&off(*b))).filter(|k| off(*k) > 1e-9);
            let Some(k) = k else {
                best = (gain, s.x);
                continue;
            };
            let (mut none, mut all) = (lp.clone(), lp);
            none.rows.push((vec![(k, 1.0)], 0.0));
            all.rows.push((vec![(k, -1.0)], -1.0));
            open.extend([none, all]);
        }
        Ok(best.1)
    }
}

pub fn fraction(to: Option<f64>, mass: f64, ash: f64) -> Fraction {
    Fraction { to, mass, qualities: vec![ash] }
}

/// The plan's coal: 40 % floats at RD 1.40 at 5 % ash, 30 % from 1.40 to 1.60 at 15 %, 30 % sinks at 60 %.
pub fn plan_coal(products: usize) -> Source {
    Source { name: "A".into(), tonnes: 100_000.0, fractions: vec![fraction(Some(1.4), 0.4, 5.0), fraction(Some(1.6), 0.3, 15.0), fraction(None, 0.3, 60.0)], bypass: false, efficiency: vec![1.0; products], water: Water::default(), plant: None, wash_cost: 0.0 }
}

/// Coal sold as dug, all of one ash.
pub fn as_dug(name: &str, tonnes: f64, ash: f64) -> Source {
    Source { name: name.into(), tonnes, fractions: vec![fraction(None, 1.0, ash)], bypass: true, efficiency: vec![1.0], water: Water::default(), plant: None, wash_cost: 0.0 }
}

pub fn at_most(name: &str, rank: u32, ash: f64) -> Product {
    Product { name: name.into(), rank, specs: vec![Spec { quality: 0, limit: Limit::AtMost(ash) }], least_tonnes: None, most_tonnes: None, highest_cut: None, price: None }
}

/// Both solvers' answer to a case, HiGHS's given back: they must make the same tonnes of every product.
fn both(sources: &[Source], products: &[Product]) -> Result<Blend, String> {
    let (highs, plain) = (ideal(sources, products, &Highs), ideal(sources, products, &Plain));
    if let (Ok(h), Ok(p)) = (&highs, &plain) {
        let total: f64 = sources.iter().map(|s| s.tonnes).sum();
        for (a, b) in h.products.iter().zip(&p.products) {
            near(a.tonnes, b.tonnes, total * 1e-6);
        }
    }
    assert_eq!(highs.is_ok(), plain.is_ok());
    highs
}

pub fn near(got: f64, want: f64, within: f64) {
    assert!((got - want).abs() <= within, "{got} is not {want} within {within}");
}

/// Products, rejects and coal not placed are each source's tonnes, and nothing is below zero.
pub fn adds_up(sources: &[Source], b: &Blend) {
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
    let b = both(&s, &[at_most("Thermal", 1, 14.0)]).unwrap();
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
    let b = both(&s, &[at_most("Coking", 1, 10.0)]).unwrap();
    let m = &b.products[0];
    near(m.tonnes, 71_000.0, 0.1);
    near(m.qualities[0].unwrap(), 10.0, 1e-5);
    near(b.sources[0].rejects, 29_000.0, 0.1);
    near(b.sources[0].not_placed, 0.0, 0.1);
    // P = 70 + 0.3 c with c = (70 m - 650) / (18 - 0.3 m) kt: 1.42 kt a per cent at m = 10.
    near(m.specs[0].worth, 1_420.0, 0.1);
    adds_up(&s, &b);
}

/// The plan's coal with a highest cut. No limit cuts inside the sinks: 71 kt at 10 %. At 1.60 the sinks are out: 70 kt at
/// (40 x 5 + 30 x 15) / 70 = 9.286 %, the spec holding nothing. At 1.50 the 1.40 to 1.60 fraction is left out whole, as at
/// 1.40: 40 kt at 5 %. At 1.30 nothing floats.
#[test]
fn a_highest_cut_keeps_heavier_coal_out() {
    let s = [plan_coal(1)];
    let cut = |x: f64| [Product { highest_cut: Some(x), ..at_most("Coking", 1, 10.0) }];
    for (at, tonnes, ash, used) in [(1.8, 70_000.0, 650.0 / 70.0, 1.6), (1.6, 70_000.0, 650.0 / 70.0, 1.6), (1.5, 40_000.0, 5.0, 1.4), (1.4, 40_000.0, 5.0, 1.4)] {
        let b = both(&s, &cut(at)).unwrap();
        let m = &b.products[0];
        near(m.tonnes, tonnes, 0.1);
        near(m.qualities[0].unwrap(), ash, 1e-5);
        assert_eq!((m.densest(&s), m.open), (Some(Some(used)), true));
        near(m.cut_adds, 71_000.0 - tonnes, 0.2);
        near(m.specs[0].worth, 0.0, 0.1);
        adds_up(&s, &b);
    }
    let b = both(&s, &cut(1.3)).unwrap();
    assert_eq!((b.products[0].tonnes, b.products[0].open, b.products[0].densest(&s)), (0.0, false, None));
    near(b.products[0].cut_adds, 71_000.0, 0.2);
    adds_up(&s, &b);
    // With no limit it washes past every cut, and says so.
    assert_eq!(both(&s, &[at_most("Coking", 1, 10.0)]).unwrap().products[0].densest(&s), Some(None));
}

/// A cut that isn't what holds a product back costs it nothing: at 5 % ash only the 1.40 floats fit, cut or no cut. A spec
/// met only by coal the cut keeps out is named: 12 % at the least needs the coal over 1.60 (24.5 % raw; 9.29 % at 1.60).
/// Coal past the plant isn't held to it.
#[test]
fn a_highest_cut_that_costs_nothing_says_so() {
    let s = [plan_coal(1)];
    let m = both(&s, &[Product { highest_cut: Some(1.6), ..at_most("Coking", 1, 5.0) }]).unwrap().products.remove(0);
    near(m.tonnes, 40_000.0, 0.1);
    assert_eq!(m.cut_adds, 0.0);
    let least = Product { specs: vec![Spec { quality: 0, limit: Limit::AtLeast(12.0) }], highest_cut: Some(1.6), ..at_most("Thermal", 1, 0.0) };
    let m = both(&s, std::slice::from_ref(&least)).unwrap().products.remove(0);
    assert_eq!((m.tonnes, m.unmet), (0.0, vec![0]));
    let past = [Source { bypass: true, ..plan_coal(1) }];
    let b = both(&past, &[least]).unwrap();
    // 100 kt at 24.5 % as dug.
    near(b.products[0].tonnes, 100_000.0, 0.1);
    near(b.products[0].qualities[0].unwrap(), 24.5, 1e-5);
    adds_up(&past, &b);
}

#[test]
fn a_spec_eased_a_little_gains_what_it_was_said_to_be_worth() {
    let s = [plan_coal(1), Source { name: "B".into(), tonnes: 60_000.0, ..plan_coal(1) }, as_dug("C", 40_000.0, 18.0)];
    let made = |ash: f64| both(&s, &[at_most("P", 1, ash)]).unwrap().products[0].clone();
    let (at, eased) = (made(10.0), made(10.001));
    near((eased.tonnes - at.tonnes) / 0.001, at.specs[0].worth, at.specs[0].worth * 1e-3);
}

#[test]
fn a_second_product_takes_what_the_first_leaves() {
    let s = [plan_coal(2)];
    let b = both(&s, &[at_most("Coking", 1, 5.0), at_most("Thermal", 2, 15.0)]).unwrap();
    near(b.products[0].tonnes, 40_000.0, 0.1);
    near(b.products[1].tonnes, 30_000.0, 0.1);
    near(b.products[1].qualities[0].unwrap(), 15.0, 1e-4);
    near(b.sources[0].rejects, 30_000.0, 0.2);
    adds_up(&s, &b);
}

#[test]
fn a_spec_no_coal_meets_makes_none_and_is_named() {
    let s = [plan_coal(1)];
    let b = both(&s, &[at_most("Coking", 1, 4.0)]).unwrap();
    assert_eq!((b.products[0].tonnes, b.products[0].unmet.clone()), (0.0, vec![0]));
    assert!(b.products[0].tonnes.is_sign_positive(), "none made reads 0, not -0");
    assert_eq!(b.sources[0], Left { rejects: 0.0, not_placed: 100_000.0 });
}

#[test]
fn light_coal_is_not_thrown_away_to_reach_a_least_ash() {
    // At least 20 % ash: washed deeper and deeper it comes to 24.5 % with everything in, so 70 kt at 9.2857 % and x of
    // the sinks: 650 + 60 x = 20 (70 + x), x = 18.75 at the least. All 100 kt goes in, no light coal rejected.
    let s = [plan_coal(1)];
    let p = Product { name: "P".into(), rank: 1, specs: vec![Spec { quality: 0, limit: Limit::AtLeast(20.0) }], least_tonnes: None, most_tonnes: None, highest_cut: None, price: None };
    let b = both(&s, &[p]).unwrap();
    near(b.products[0].tonnes, 100_000.0, 0.1);
    // At least 30 %: only by throwing light coal away, so none is made; the sinks alone would have been 60 %.
    let p = Product { name: "P".into(), rank: 1, specs: vec![Spec { quality: 0, limit: Limit::AtLeast(30.0) }], least_tonnes: None, most_tonnes: None, highest_cut: None, price: None };
    let b = both(&s, &[p]).unwrap();
    assert_eq!((b.products[0].tonnes, b.products[0].unmet.clone()), (0.0, vec![0]));
}

#[test]
fn the_plant_loses_tonnes_and_changes_no_quality() {
    let s = [Source { efficiency: vec![0.95], ..plan_coal(1) }];
    let b = both(&s, &[at_most("Coking", 1, 10.0)]).unwrap();
    near(b.products[0].tonnes, 71_000.0 * 0.95, 0.1);
    near(b.products[0].qualities[0].unwrap(), 10.0, 1e-5);
    near(b.sources[0].rejects, 100_000.0 - 67_450.0, 0.1);
    adds_up(&s, &b);
}

#[test]
fn a_market_limit_leaves_coal_not_placed() {
    let s = [as_dug("Low", 100_000.0, 10.0)];
    let p = Product { most_tonnes: Some(30_000.0), ..at_most("Thermal", 1, 14.0) };
    let b = both(&s, &[p]).unwrap();
    near(b.products[0].tonnes, 30_000.0, 0.1);
    adds_up(&s, &b);
}

#[test]
fn coal_that_cannot_be_blended_is_refused() {
    let short = Source { fractions: vec![fraction(None, 0.9, 10.0)], ..as_dug("Low", 1.0, 10.0) };
    let e = both(&[short], &[at_most("P", 1, 14.0)]).unwrap_err();
    assert_eq!(e, "Low's fractions add up to 90 % of it, not 100 %");
    let b = both(&[], &[at_most("P", 1, 14.0)]).unwrap();
    assert_eq!(b.products[0].tonnes, 0.0);
}

/// Made-up coal and products from a seed, the same every run: 2 to 7 sources of 2 to 6 fractions, ash and sulphur, 1 to
/// 3 products at up to three ranks.
pub fn made_up(seed: u64) -> (Vec<Source>, Vec<Product>) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let products = 1 + (next() * 3.0) as usize;
    let sources = (0..2 + (next() * 6.0) as usize)
        .map(|n| {
            let mass: Vec<f64> = (0..2 + (next() * 5.0) as usize).map(|_| 0.05 + next()).collect();
            let sum: f64 = mass.iter().sum();
            let last = mass.len() - 1;
            let fractions = mass.iter().enumerate().map(|(k, m)| Fraction { to: (k < last).then_some(1.3 + 0.1 * k as f64), mass: m / sum, qualities: vec![4.0 + 9.0 * k as f64 + 4.0 * next(), 0.3 + next()] }).collect();
            Source { name: format!("S{n}"), tonnes: 10_000.0 + 200_000.0 * next(), fractions, bypass: next() < 0.3, efficiency: (0..products).map(|_| 0.85 + 0.15 * next()).collect(), water: Water::default(), plant: None, wash_cost: 0.0 }
        })
        .collect();
    let products = (0..products)
        .map(|n| {
            let mut specs = vec![Spec { quality: 0, limit: Limit::AtMost(6.0 + 14.0 * next()) }];
            if next() < 0.5 {
                specs.push(Spec { quality: 1, limit: Limit::AtMost(0.5 + 0.5 * next()) });
            }
            Product { name: format!("P{n}"), rank: 1 + (next() * 3.0) as u32, specs, least_tonnes: None, most_tonnes: (next() < 0.3).then(|| 100_000.0 * next()), highest_cut: None, price: None }
        })
        .collect();
    (sources, products)
}

#[test]
fn the_two_solvers_agree_on_made_up_coal() {
    for seed in 1..=300 {
        let (sources, products) = made_up(seed);
        let b = both(&sources, &products).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        adds_up(&sources, &b);
        let total: f64 = sources.iter().map(|s| s.tonnes).sum();
        for (m, p) in b.products.iter().zip(&products) {
            assert!(p.most_tonnes.is_none_or(|t| m.tonnes <= t + total * 1e-7), "seed {seed}");
            for (spec, met) in p.specs.iter().zip(&m.specs) {
                // The spec holds in tonnes of quality, to the solver's part in a billion of the period's coal.
                let Limit::AtMost(limit) = spec.limit else { unreachable!() };
                assert!((met.value - limit) * m.tonnes <= total * 1e-4, "seed {seed}: {} over {limit}", met.value);
            }
        }
    }
}

/// The same made-up coal with a highest cut on the first product, by both solvers: nothing heavier goes into it, what it
/// makes is never more than with no cut, and what the cut is said to cost its rank is what letting it go gains. Within a
/// part in a million of the coal.
#[test]
fn a_highest_cut_on_made_up_coal() {
    let mut held = 0;
    for seed in 1..=150 {
        let (sources, free) = made_up(seed);
        let mut products = free.clone();
        let cut = 1.3 + 0.1 * (seed % 4) as f64;
        products[0].highest_cut = Some(cut);
        let (with, without) = (both(&sources, &products).unwrap(), both(&sources, &free).unwrap());
        adds_up(&sources, &with);
        let total: f64 = sources.iter().map(|s| s.tonnes).sum();
        let m = &with.products[0];
        assert!(m.densest(&sources).is_none_or(|d| d.is_some_and(|d| d <= cut + SAME_CUT)), "seed {seed}");
        // Where nothing is made before its rank, what the cut costs can be read off the two blends.
        if products.iter().all(|p| p.rank >= products[0].rank) {
            let rank = |b: &Blend| -> f64 { b.products.iter().zip(&free).filter(|(_, p)| p.rank == free[0].rank).map(|(m, _)| m.tonnes).sum() };
            near(m.cut_adds, rank(&without) - rank(&with), total * 1e-6);
            held += usize::from(m.cut_adds > 0.0);
        }
    }
    assert!(held > 20, "the cut held back only {held}");
}

/// How long a big month takes: `cargo test -p zd-sched --release a_big_month -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn a_big_month() {
    let one = plan_coal(4);
    let sources: Vec<Source> = (0..60)
        .map(|n| {
            let by = 1.0 + (n % 7) as f64 * 0.05;
            let fractions = (0..12).map(|k| Fraction { to: (k < 11).then_some(1.3 + 0.05 * k as f64), mass: 1.0 / 12.0, qualities: vec![(3.0 + 5.0 * k as f64) * by, 0.3 + 0.02 * ((n + k) % 9) as f64] }).collect();
            Source { name: format!("S{n}"), tonnes: 5_000.0 + 900.0 * n as f64, fractions, ..one.clone() }
        })
        .collect();
    let products: Vec<Product> = (0..4).map(|n| Product { specs: vec![Spec { quality: 0, limit: Limit::AtMost(8.0 + 4.0 * n as f64) }, Spec { quality: 1, limit: Limit::AtMost(0.37) }], ..at_most(&format!("P{n}"), n + 1, 0.0) }).collect();
    let at = std::time::Instant::now();
    let b = ideal(&sources, &products, &Highs).unwrap();
    println!("60 sources, 12 fractions, 4 ranks: {:.1} ms, {:?} t", at.elapsed().as_secs_f64() * 1e3, b.products.iter().map(|m| m.tonnes.round()).collect::<Vec<_>>());
    adds_up(&sources, &b);
}
