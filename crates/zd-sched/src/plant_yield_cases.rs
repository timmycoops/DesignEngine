//! A site's own plant in the blend, against answers worked out by hand (the Build Plan's "Plant step plan", PL3). Tonnes
//! are held to a part in a million of the coal, qualities to 1e-5 %, and coal adding up to a part in a billion.

use crate::blend::*;
use crate::blend_cases::{Plain, adds_up, at_most, made_up, near, plan_coal};
use crate::blend_highs::Highs;
use crate::campaign::*;

/// The plan's coal, and what the plant makes of it: (density, yield %, ash %).
fn made(tonnes: f64, plant: &[(f64, f64, f64)]) -> Source {
    let plant = plant.iter().map(|(density, y, ash)| AtSet { density: *density, part: y / 100.0, qualities: vec![*ash] }).collect();
    Source { tonnes, plant: Some(plant), ..plan_coal(1) }
}

fn plant(densities: &[f64]) -> Plant {
    Plant { densities: densities.to_vec(), two: false, shortest: 1.0, most_changes: Some(4) }
}

fn month(sources: Vec<Source>, group: Vec<usize>) -> Dug {
    Dug { sources, group, days: 30.0, limits: None }
}

/// The best at a plant's densities by both solvers, HiGHS's given back, its coal adding up.
fn best(sources: &[Source], products: &[Product], densities: &[f64], two: bool) -> Blend {
    let [AtDensities { blend: highs, washed }, AtDensities { blend: plain, .. }] = [&Highs as &dyn Solver, &Plain].map(|s| at_the_plant(sources, products, densities, two, s).expect("an answer"));
    let total: f64 = sources.iter().map(|s| s.tonnes).sum();
    // What's washed, sold as dug and not placed is all of each source.
    for (k, s) in sources.iter().enumerate() {
        let sold: f64 = highs.products.iter().flat_map(|p| &p.parts).filter(|a| a.source == k).map(|a| a.bypassed).sum();
        near(washed.iter().filter(|w| w.0 == k).map(|w| w.2).sum::<f64>() + sold + highs.sources[k].not_placed, s.tonnes, total * 1e-6);
    }
    highs.products.iter().zip(&plain.products).for_each(|(a, b)| near(a.tonnes, b.tonnes, total * 1e-6));
    adds_up(sources, &highs);
    highs
}

fn planned(d: &Dug, products: &[Product], plant: &Plant) -> Plan {
    let [highs, plain] = [&Highs as &(dyn Solver + Sync), &Plain].map(|s| campaign_plans(std::slice::from_ref(d), &[products.to_vec()], plant, s).expect("a plan").remove(0));
    let total: f64 = d.sources.iter().map(|s| s.tonnes).sum();
    highs.blend.products.iter().zip(&plain.blend.products).for_each(|(a, b)| near(a.tonnes, b.tonnes, total * 2.0 * NEAR));
    adds_up(&d.sources, &highs.blend);
    highs
}

/// 100 kt making 60 kt at 7 % or 70 kt at 10 %, limit 9 %. With a kt at the first: 60 a x 2 = 70 (100 - a) x 1, a = 36.842,
/// and 0.6 x 36.842 + 0.7 x 63.158 = 66.316 kt. A plant that can't change density makes 60 kt at 7 %.
#[test]
fn a_blend_of_two_densities_and_a_campaign_of_one() {
    let s = [made(100_000.0, &[(1.4, 60.0, 7.0), (1.6, 70.0, 10.0)])];
    let products = [at_most("Coking", 1, 9.0)];
    let b = best(&s, &products, &[1.4, 1.6], false);
    near(b.products[0].tonnes, 1.26e6 / 19.0, 0.1);
    near(b.products[0].qualities[0].unwrap(), 9.0, 1e-5);
    near(b.products[0].specs[0].value, 9.0, 1e-5);
    near(b.sources[0].rejects, 1e5 - 1.26e6 / 19.0, 0.1);
    near(b.sources[0].not_placed, 0.0, 0.1);
    // Tonnes by the density they were washed at.
    near(b.products[0].parts[0].washed[0], 0.6 * 7e5 / 19.0, 0.1);
    near(b.products[0].parts[0].washed[1], 0.7 * 1.2e6 / 19.0, 0.1);
    let fed = at_the_plant(&s, &products, &[1.4, 1.6], false, &Highs).unwrap().washed;
    let of = |d: f64| fed.iter().filter(|w| w.1 == Wash { first: d, second: None }).map(|w| w.2).sum::<f64>();
    near(of(1.4), 7e5 / 19.0, 0.1);
    near(of(1.6), 1.2e6 / 19.0, 0.1);
    // Limits eased by one, m = 9: P = 1000 (60 a + 70 (1 - a)) with a = 70 (10 - m) / (60 (m - 7) + 70 (10 - m)).
    let at = |m: f64| { let a = 70.0 * (10.0 - m) / (60.0 * (m - 7.0) + 70.0 * (10.0 - m)); 1000.0 * (70.0 - 10.0 * a) };
    near(b.products[0].specs[0].worth, (at(9.0 + 1e-5) - at(9.0 - 1e-5)) / 2e-5, 1.0);

    let d = month(s.to_vec(), vec![0]);
    let one = planned(&d, &products, &Plant { most_changes: Some(0), ..plant(&[1.4, 1.6]) });
    near(one.blend.products[0].tonnes, 60_000.0, 0.1);
    near(one.blend.products[0].qualities[0].unwrap(), 7.0, 1e-5);
    near(one.blend.sources[0].rejects, 40_000.0, 0.1);
    assert_eq!((one.campaigns.len(), one.campaigns[0].wash.first), (1, 1.4));
    near(one.at_densities[0], 1.26e6 / 19.0, 0.1);
    // Free to change once, two campaigns make the blend.
    let two = planned(&d, &products, &plant(&[1.4, 1.6]));
    near(two.blend.products[0].tonnes, 1.26e6 / 19.0, 1e5 * NEAR);
    assert_eq!((two.campaigns.len(), two.changes), (2, 1));
    // The perfect cut doesn't read the plant: the plan's coal still makes 70 kt at 9.286 % and more to the limit.
    assert_eq!(ideal(&s, &products, &Highs).unwrap(), ideal(&[plan_coal(1)], &products, &Highs).unwrap());
}

/// Seams on one pile, 100 kt yielding 10 % at 10 % ash and 100 kt yielding 30 % at 5 %: 40 kt at 6.25 %, never 7.5. The
/// plant adds water: a tonne of product at 12.5 % for one fed at 10 % is 0.9 / 0.875.
#[test]
fn a_pile_s_ash_is_by_the_tonnes_made() {
    let s = vec![made(1e5, &[(1.5, 10.0, 10.0)]), made(1e5, &[(1.5, 30.0, 5.0)])];
    let p = planned(&month(s.clone(), vec![0, 0]), &[at_most("Coking", 1, 6.3)], &plant(&[1.5]));
    near(p.blend.products[0].tonnes, 40_000.0, 0.2);
    near(p.blend.products[0].qualities[0].unwrap(), 6.25, 1e-5);
    near(p.campaigns[0].lots[0].qualities[0], 6.25, 1e-5);
    // Kept apart, the best takes all of the clean one and what of the other fits: 30 x 1.3 = 3.7 y, y = 10.54, so all 10.
    near(best(&s, &[at_most("Coking", 1, 6.3)], &[1.5], false).products[0].tonnes, 40_000.0, 0.2);
    // At 6 %: 30 x 1 = 4 y, 7.5 kt of the first's 10; the rest of it isn't washed.
    let b = best(&s, &[at_most("Coking", 1, 6.0)], &[1.5], false);
    near(b.products[0].tonnes, 37_500.0, 0.2);
    near(b.sources[0].not_placed, 25_000.0, 0.2);

    let water = Water { product: 0.9 / 0.875, rejects: 0.9 / 0.75 };
    let wet: Vec<Source> = s.into_iter().map(|s| Source { water, ..s }).collect();
    let b = at_the_plant(&wet, &[at_most("Coking", 1, 6.3)], &[1.5], false, &Highs).unwrap().blend;
    near(b.products[0].tonnes, 40_000.0 * 0.9 / 0.875, 0.2);
    near(b.sources.iter().map(|s| s.rejects).sum(), 160_000.0 * 1.2, 0.2);
}

/// Two products a wash: 50 % at 8 % at 1.40, and 70 % at 12 % at 1.60, so the second is 20 % at (840 - 400) / 20 = 22 %. A
/// denser density that makes no more, or cleaner coal than there can be, has no second product.
#[test]
fn a_second_product_is_what_the_denser_density_adds() {
    let two = |s: Source, products: &[Product]| {
        let s = Source { efficiency: vec![1.0; 2], ..s };
        let p = planned(&month(vec![s.clone()], vec![0]), products, &Plant { two: true, ..plant(&[1.4, 1.6]) });
        let b = best(&[s], products, &[1.4, 1.6], true);
        p.blend.products.iter().zip(&b.products).for_each(|(p, b)| near(p.tonnes, b.tonnes, 1e5 * NEAR));
        p
    };
    let products = [at_most("Coking", 1, 8.0), at_most("Thermal", 2, 22.0)];
    let p = two(made(1e5, &[(1.4, 50.0, 8.0), (1.6, 70.0, 12.0)]), &products);
    for (m, (t, ash)) in p.blend.products.iter().zip([(50_000.0, 8.0), (20_000.0, 22.0)]) {
        near(m.tonnes, t, 0.2);
        near(m.qualities[0].unwrap(), ash, 1e-4);
    }
    near(p.blend.sources[0].rejects, 30_000.0, 0.2);
    assert_eq!((p.campaigns.len(), p.campaigns[0].wash), (1, Wash { first: 1.4, second: Some(1.6) }));
    near(p.campaigns[0].lots[1].qualities[0], 22.0, 1e-4);
    for (y, ash) in [(50.0, 12.0), (45.0, 9.0), (60.0, 5.0)] {
        let p = two(made(1e5, &[(1.4, 50.0, 8.0), (1.6, y, ash)]), &[at_most("Coking", 1, 8.0), Product { highest_cut: Some(1.3), ..at_most("Thermal", 2, 22.0) }]);
        assert!(p.campaigns.iter().all(|c| c.lots.len() == 1), "{y} % at {ash}");
        // At 1.60 and 5 % the first product alone takes the 60.
        near(p.blend.products[0].tonnes, if ash < 8.0 { 60_000.0 } else { 50_000.0 }, 10.0);
    }
}

/// A plant whose yields are a perfect cut's own gives the plans it gave before, on made-up coal; the best at its densities
/// is at least the plan's, and no more than the ideal.
#[test]
fn a_perfect_plant_is_the_perfect_cut_at_its_densities() {
    for seed in 1..=60 {
        let (sources, products) = made_up(seed);
        let products: Vec<Product> = products.into_iter().take(2).collect();
        let sources: Vec<Source> = sources.into_iter().take(3).map(|mut s| { s.efficiency.truncate(products.len()); s }).collect();
        let densities = [1.3, 1.5];
        let own = |s: &Source| {
            let at = |d: f64| {
                let floats = || s.fractions.iter().filter(move |f| f.to.is_some_and(|t| t <= d + SAME_CUT));
                let part: f64 = floats().map(|f| f.mass).sum();
                AtSet { density: d, part, qualities: (0..2).map(|q| floats().map(|f| f.mass * f.qualities[q]).sum::<f64>() / part).collect() }
            };
            Source { plant: Some(densities.map(at).to_vec()), ..s.clone() }
        };
        let two = seed % 3 == 0;
        let plant = Plant { densities: densities.to_vec(), two, shortest: 4.0, most_changes: Some(1) };
        let d = month(sources.clone(), (0..sources.len()).map(|n| n % 2).collect());
        let with = Dug { sources: sources.iter().map(own).collect(), ..d.clone() };
        let (a, b) = (planned(&d, &products, &plant), planned(&with, &products, &plant));
        let total: f64 = sources.iter().map(|s| s.tonnes).sum();
        for k in 0..products.len() {
            near(b.blend.products[k].tonnes, a.blend.products[k].tonnes, total * 2.0 * NEAR);
            near(b.at_densities[k], a.at_densities[k], total * 1e-6);
        }
        let best = best(&with.sources, &products, &densities, two);
        let ideal = ideal(&sources, &products, &Highs).unwrap();
        let first = products.iter().map(|p| p.rank).min().unwrap();
        let rank = |of: &dyn Fn(usize) -> f64| -> f64 { (0..products.len()).filter(|p| products[*p].rank == first).map(of).sum() };
        let (at, best, most) = (rank(&|p| b.at_densities[p]), rank(&|p| best.products[p].tonnes), rank(&|p| ideal.products[p].tonnes));
        assert!(at <= best + total * 1e-6 && best <= most + total * 1e-6, "seed {seed}: {at} {best} {most}");
    }
}

#[test]
fn yields_that_cannot_be_used_are_refused() {
    let e = |s: Source, d: &[f64]| at_the_plant(&[s], &[at_most("P", 1, 10.0)], d, false, &Highs).unwrap_err();
    assert!(e(made(1e5, &[(1.4, 60.0, 7.0)]), &[1.4, 1.5]).contains("the plant's yield of A at 1.5 isn't given"));
    assert!(e(made(1e5, &[(1.4, 101.0, 7.0)]), &[1.4]).contains("isn't from 0 to 100 %"));
    // Nothing made at any density is no refusal: none is made, and none of it is washed.
    let b = best(&[made(1e5, &[(1.4, 0.0, 0.0)])], &[at_most("P", 1, 10.0)], &[1.4], false);
    assert_eq!((b.products[0].tonnes, b.products[0].open, b.sources[0].not_placed), (0.0, false, 1e5));
}

/// How long the best at a plant's densities takes: `cargo test -p zd-sched --release a_mine_at_the_plant -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn a_mine_at_the_plant() {
    let products: Vec<Product> = (0..4).map(|n| at_most(&format!("P{n}"), n + 1, 8.0 + 3.0 * n as f64)).collect();
    let all = [1.35, 1.4, 1.45, 1.5, 1.55, 1.6, 1.7];
    for (seams, densities, two) in [(8, &all[..], false), (100, &all[..], false), (24, &all[1..4], true)] {
        let period = |m: usize| -> Vec<Source> {
            (0..seams).map(|n| Source { efficiency: vec![1.0; 4], ..made(5_000.0 + 900.0 * ((n * 7 + m) % 13) as f64, &std::array::from_fn::<_, 7, _>(|k| (all[k], 40.0 + 6.0 * k as f64 - (n % 5) as f64, 5.0 + 1.2 * k as f64 + (n % 7) as f64 * 0.4))) }).collect()
        };
        let at = std::time::Instant::now();
        let made = crate::side_by_side(60, |m| at_the_plant(&period(m), &products, densities, two, &Highs).unwrap().blend);
        println!("60 months, {seams} sources, 4 products, {} densities{}: {:.0} ms, {:.0} t of the first", densities.len(), if two { " twice" } else { "" }, at.elapsed().as_secs_f64() * 1e3, made.iter().map(|b| b.products[0].tonnes).sum::<f64>());
    }
}
