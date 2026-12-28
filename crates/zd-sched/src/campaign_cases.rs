//! The campaign plan against answers worked out by hand (Coal blender plan, "Tests with known answers"), and against a
//! second solver on made-up coal. Tonnes are held to a part in a million of the period's coal, qualities to 1e-5 %.

use crate::blend::*;
use crate::blend_cases::{Plain, adds_up, as_dug, at_most, fraction, made_up, near, plan_coal};
use crate::blend_highs::Highs;
use crate::campaign::*;

fn plant(densities: &[f64]) -> Plant {
    Plant { densities: densities.to_vec(), two: false, shortest: 1.0, most_changes: Some(4) }
}

/// A month of 30 days, each source a feed group of its own.
fn month(sources: Vec<Source>) -> Dug {
    Dug { group: (0..sources.len()).collect(), sources, days: 30.0, limits: None }
}

/// The same products in every period.
pub fn every(periods: usize, products: &[Product]) -> Vec<Vec<Product>> {
    vec![products.to_vec(); periods]
}

/// The plans of some periods by both solvers, HiGHS's given back: the same tonnes of every product, coal adding up, and
/// every campaign as long as the plant's shortest, one after another inside its period.
fn both(periods: &[Dug], products: &[Product], plant: &Plant) -> Vec<Plan> {
    let each = every(periods.len(), products);
    let (highs, plain) = (campaign_plans(periods, &each, plant, &Highs).expect("highs"), campaign_plans(periods, &each, plant, &Plain).expect("plain"));
    for ((d, h), p) in periods.iter().zip(&highs).zip(&plain) {
        let total: f64 = d.sources.iter().map(|s| s.tonnes).sum();
        for (a, b) in h.blend.products.iter().zip(&p.blend.products) {
            near(a.tonnes, b.tonnes, total * 2.0 * NEAR);
        }
        holds(d, products, plant, h);
    }
    highs
}

fn holds(d: &Dug, products: &[Product], plant: &Plant, plan: &Plan) {
    let total: f64 = d.sources.iter().map(|s| s.tonnes).sum();
    if total > 0.0 {
        adds_up(&d.sources, &plan.blend);
    }
    let mut day = 0.0;
    let mut densities: Vec<Wash> = Vec::new();
    for c in &plan.campaigns {
        near(c.starts, day, 1e-9);
        assert!(c.days >= plant.shortest * (1.0 - 1e-4), "{c:?}");
        day += c.days;
        near(c.fed, total * c.days / d.days, total * 1e-9);
        if densities.last() != Some(&c.wash) {
            assert!(!densities.contains(&c.wash), "a density is gone back to: {:?}", plan.campaigns);
            densities.push(c.wash);
        }
        for l in &c.lots {
            assert!(products[l.product].highest_cut.is_none_or(|h| c.wash.first <= h + SAME_CUT));
        }
    }
    assert!(day <= d.days * (1.0 + 1e-9));
    assert!(plan.changes == densities.len() || plan.changes + 1 == densities.len() || densities.is_empty());
    // The campaigns' products and what's sold as dug are the products.
    for (p, m) in plan.blend.products.iter().enumerate() {
        let lots: f64 = plan.campaigns.iter().flat_map(|c| &c.lots).filter(|l| l.product == p).map(|l| l.tonnes).sum();
        near(lots + m.parts.iter().map(|a| a.bypassed).sum::<f64>(), m.tonnes, total * 1e-9);
    }
}

/// The plan's coal washed at 1.60: (40 x 5 + 30 x 15) / 70 = 9.286 % ash, 70 kt, 1 kt under the ideal's 71.
#[test]
fn one_density_costs_a_thousand_tonnes() {
    let d = [month(vec![plan_coal(1)])];
    let products = [at_most("Coking", 1, 10.0)];
    let plan = both(&d, &products, &plant(&[1.6])).remove(0);
    let m = &plan.blend.products[0];
    near(m.tonnes, 70_000.0, 0.1);
    near(m.qualities[0].unwrap(), 650.0 / 70.0, 1e-5);
    near(plan.blend.sources[0].rejects, 30_000.0, 0.1);
    near(ideal(&d[0].sources, &products, &Highs).unwrap().products[0].tonnes - m.tonnes, 1_000.0, 0.2);
    // All of that is the density's: the campaign rules cost nothing.
    near(plan.at_densities[0], 70_000.0, 0.1);
    let c = &plan.campaigns[0];
    assert_eq!((plan.campaigns.len(), plan.changes, c.starts), (1, 0, 0.0));
    near(c.days, 30.0, 1e-6);
    near(c.lots[0].qualities[0], 650.0 / 70.0, 1e-5);
}

/// The same coal cut at 1.40 and its sinks again at 1.60: 40 kt at 5 %, 30 kt at 15 %, 30 kt of rejects.
#[test]
fn two_products_from_one_wash() {
    let d = [month(vec![plan_coal(2)])];
    let products = [at_most("Coking", 1, 5.0), at_most("Thermal", 2, 15.0)];
    let twice = Plant { two: true, ..plant(&[1.4, 1.6]) };
    let plan = both(&d, &products, &twice).remove(0);
    let made: Vec<(f64, f64)> = plan.blend.products.iter().map(|m| (m.tonnes, m.qualities[0].unwrap())).collect();
    for ((t, q), (tonnes, ash)) in made.into_iter().zip([(40_000.0, 5.0), (30_000.0, 15.0)]) {
        near(t, tonnes, 0.1);
        near(q, ash, 1e-5);
    }
    near(plan.blend.sources[0].rejects, 30_000.0, 0.1);
    assert_eq!((plan.campaigns.len(), plan.campaigns[0].wash), (1, Wash { first: 1.4, second: Some(1.6) }));
    // One product a wash: all of it is wanted at 1.40 for the first, so there's no thermal.
    let once = both(&d, &products, &plant(&[1.4, 1.6])).remove(0);
    near(once.blend.products[0].tonnes, 40_000.0, 0.1);
    assert_eq!(once.blend.products[1].tonnes, 0.0);
}

/// 100 kt and 2 kt over 30 days: a day is 3.4 kt, so the small group is never washed on its own, and is with the other.
/// Alike, they make 70 kt and 1.4 kt.
#[test]
fn a_group_under_a_day_is_not_washed_on_its_own() {
    let small = Source { name: "B".into(), tonnes: 2_000.0, ..plan_coal(1) };
    let products = [at_most("Coking", 1, 10.0)];
    let apart = month(vec![plan_coal(1), small]);
    let together = Dug { group: vec![0, 0], ..apart.clone() };
    let plan = both(&[apart], &products, &plant(&[1.6])).remove(0);
    near(plan.blend.products[0].tonnes, 70_000.0, 0.2);
    near(plan.blend.sources[1].not_placed, 2_000.0, 1e-6);
    assert_eq!(plan.too_little, [1]);
    // What it could have made is the campaign rules' cost.
    near(plan.at_densities[0], 71_400.0, 0.2);
    let plan = both(&[together], &products, &plant(&[1.6])).remove(0);
    near(plan.blend.products[0].tonnes, 71_400.0, 0.2);
    assert_eq!((plan.too_little.len(), plan.campaigns.len()), (0, 1));
}

/// 30 kt that floats at 10 % ash up to one density and is stone past it: `by` its floats at 1.3, 1.4 and 1.5.
fn clean_to(name: &str, by: [f64; 3]) -> Source {
    let steps = [(1.3, by[0], 0.0), (1.4, by[1], by[0]), (1.5, by[2], by[1])];
    let mut fractions: Vec<Fraction> = steps.iter().map(|(d, to, from)| fraction(Some(*d), (to - from).abs(), if to > from { 10.0 } else { 90.0 })).collect();
    let rest = 1.0 - fractions.iter().map(|f| f.mass).sum::<f64>();
    fractions.push(fraction(None, rest, 90.0));
    Source { name: name.into(), tonnes: 30_000.0, fractions, bypass: false, efficiency: vec![1.0], water: Water::default(), plant: None, wash_cost: 0.0 }
}

/// Three coals best at 1.3, 1.4 and 1.5, 15 kt each there. A: half floats at 1.3 and stone comes in past it. B: a fifth at
/// 1.3, half at 1.4, then stone. C: a tenth, a quarter, then half at 1.5. With two changes, 45 kt. With one, two of the
/// densities: 1.3 and 1.4 make 15 + 15 + 7.5 = 37.5, 1.3 and 1.5 make 15 + 6 + 15 = 36, 1.4 and 1.5 only 30. With none, 1.3
/// makes 15 + 6 + 3 = 24 and 1.4 makes 22.5.
#[test]
fn the_density_changes_only_so_often() {
    let coal = || month(vec![clean_to("A", [0.5, 0.3, 0.1]), clean_to("B", [0.2, 0.5, 0.3]), clean_to("C", [0.1, 0.25, 0.5])]);
    let products = [at_most("Coking", 1, 10.0)];
    let made = |changes: Option<u32>, periods: usize| {
        let periods: Vec<Dug> = (0..periods).map(|_| coal()).collect();
        both(&periods, &products, &Plant { most_changes: changes, ..plant(&[1.3, 1.4, 1.5]) })
    };
    for (most, tonnes) in [(None, 45_000.0), (Some(2), 45_000.0), (Some(1), 37_500.0), (Some(0), 24_000.0)] {
        let plans = made(most, 3);
        for (n, p) in plans.iter().enumerate() {
            near(p.blend.products[0].tonnes, tonnes, 0.5);
            near(p.at_densities[0], 45_000.0, 0.5);
            assert!(most.is_none_or(|m| p.changes <= m as usize), "month {n}: {} changes", p.changes);
        }
        // Each month starts at the density the last ended on.
        for w in plans.windows(2) {
            assert_eq!(w[0].campaigns.last().unwrap().wash, w[1].campaigns[0].wash);
        }
    }
    // Four a month is no limit on three densities.
    assert_eq!(made(Some(4), 2).iter().map(|p| p.changes).collect::<Vec<_>>(), [2, 2]);
}

/// A month at 1.3 and 1.4, then one of coal best at 1.4 and 1.5: with one change a month the first ends at 1.4 so the
/// second needs only the one.
#[test]
fn a_month_ends_where_the_next_can_start() {
    let first = month(vec![clean_to("A", [0.5, 0.3, 0.1]), clean_to("B", [0.2, 0.5, 0.3])]);
    let second = month(vec![clean_to("B", [0.2, 0.5, 0.3]), clean_to("C", [0.1, 0.25, 0.5])]);
    let plans = both(&[first, second], &[at_most("Coking", 1, 10.0)], &Plant { most_changes: Some(1), ..plant(&[1.3, 1.4, 1.5]) });
    let at = |p: &Plan| p.campaigns.iter().map(|c| c.wash.first).collect::<Vec<_>>();
    assert_eq!((at(&plans[0]), at(&plans[1])), (vec![1.3, 1.4], vec![1.4, 1.5]));
    assert_eq!((plans[0].changes, plans[1].changes), (1, 1));
    near(plans[1].blend.products[0].tonnes, 30_000.0, 0.2);
}

/// Coal sold as dug goes past the plant as the ideal has it: 166.7 kt at 14 %. A highest cut keeps a denser campaign out.
#[test]
fn coal_past_the_plant_and_a_highest_cut() {
    let s = vec![as_dug("Low", 100_000.0, 10.0), as_dug("High", 100_000.0, 20.0)];
    let plan = both(&[month(s)], &[at_most("Thermal", 1, 14.0)], &plant(&[1.45])).remove(0);
    near(plan.blend.products[0].tonnes, 500_000.0 / 3.0, 0.4);
    assert!(plan.campaigns.is_empty());
    let held = Product { highest_cut: Some(1.5), ..at_most("Coking", 1, 10.0) };
    let plan = both(&[month(vec![plan_coal(1)])], &[held.clone()], &plant(&[1.4, 1.6])).remove(0);
    near(plan.blend.products[0].tonnes, 40_000.0, 0.1);
    let plan = both(&[month(vec![plan_coal(1)])], &[held], &plant(&[1.6])).remove(0);
    assert_eq!((plan.blend.products[0].tonnes, plan.blend.products[0].open), (0.0, false));
}

#[test]
fn a_spec_no_campaign_meets_is_named() {
    // 9.29 % at 1.60, so 8 % can't be met there though the ideal could.
    let plan = both(&[month(vec![plan_coal(1)])], &[at_most("Coking", 1, 8.0)], &plant(&[1.6])).remove(0);
    let m = &plan.blend.products[0];
    assert_eq!((m.tonnes, m.unmet.clone(), m.open), (0.0, vec![0], true));
    near(plan.blend.sources[0].not_placed, 100_000.0, 1e-6);
    // A month with no coal has no campaigns.
    let none = both(&[month(vec![Source { tonnes: 0.0, ..plan_coal(1) }])], &[at_most("Coking", 1, 8.0)], &plant(&[1.6])).remove(0);
    assert!(none.campaigns.is_empty() && none.blend.products[0].tonnes == 0.0);
}

#[test]
fn a_plant_that_does_not_read_is_refused() {
    let e = |p: Plant| campaign_plans(&[month(vec![plan_coal(1)])], &every(1, &[at_most("P", 1, 10.0)]), &p, &Highs).unwrap_err().1;
    assert!(e(plant(&[])).contains("lightest first"));
    assert!(e(plant(&[1.6, 1.4])).contains("lightest first"));
    assert!(e(Plant { shortest: -1.0, ..plant(&[1.4]) }).contains("shortest campaign"));
}

/// Made-up coal over two months, both solvers: the same tonnes, every rule kept, and the first rank never more than at the
/// standard densities alone, nor that than the ideal.
#[test]
fn made_up_coal_by_both_solvers() {
    let (mut gaps, mut changed) = (0, 0);
    for seed in 1..=60 {
        let (sources, products) = made_up(seed);
        let sources: Vec<Source> = sources.into_iter().take(3).collect();
        let products: Vec<Product> = products.into_iter().take(2).collect();
        let sources: Vec<Source> = sources.into_iter().map(|mut s| { s.efficiency.truncate(products.len()); s }).collect();
        let d = Dug { group: (0..sources.len()).map(|n| n % 2).collect(), sources, days: 30.0, limits: None };
        let plant = Plant { densities: vec![1.3, 1.5], two: seed % 3 == 0, shortest: 4.0, most_changes: Some((seed % 2) as u32) };
        let best = ideal(&d.sources, &products, &Highs).unwrap();
        let total: f64 = d.sources.iter().map(|s| s.tonnes).sum();
        let first = products.iter().map(|p| p.rank).min().unwrap();
        for plan in both(&[d.clone(), d.clone()], &products, &plant) {
            let rank = |of: &dyn Fn(usize) -> f64| -> f64 { (0..products.len()).filter(|p| products[*p].rank == first).map(of).sum() };
            let (ideal, at, plan_made) = (rank(&|p| best.products[p].tonnes), rank(&|p| plan.at_densities[p]), rank(&|p| plan.blend.products[p].tonnes));
            assert!(plan_made <= at + total * 1e-6 && at <= ideal + total * 1e-6, "seed {seed}: {plan_made} {at} {ideal}");
            assert!(plan.changes <= seed as usize % 2, "seed {seed}");
            gaps += usize::from(at - plan_made > total * 1e-4);
            changed += plan.changes;
        }
    }
    assert!(gaps > 10 && changed > 5, "{gaps} held back by the rules, {changed} changes");
}

/// 50 kt with nothing between 1.40 and 1.60: 40 % floats at 5 % ash, so 20 kt whatever it's washed at.
fn washes_alike(name: &str) -> Source {
    let fractions = vec![fraction(Some(1.4), 0.4, 5.0), fraction(None, 0.6, 60.0)];
    Source { name: name.into(), tonnes: 50_000.0, fractions, ..plan_coal(1) }
}

/// Without the proof, by both solvers: two groups that wash alike at every density are a campaign each at one density, and
/// one that makes its most at 1.60 alone (35 kt at 650 / 70 % ash) takes the other there with it: 55 kt, no change.
#[test]
fn a_density_that_is_not_needed_goes() {
    let best = Source { tonnes: 50_000.0, ..plan_coal(1) };
    for (first, made, ash) in [(washes_alike("A"), 40_000.0, 5.0), (best, 55_000.0, (35.0 * 650.0 / 70.0 + 20.0 * 5.0) / 55.0)] {
        let d = month(vec![first, washes_alike("B")]);
        for solver in [&Highs as &dyn Solver, &Plain] {
            let plan = plan_proven(&d, &[at_most("P", 1, 10.0)], &plant(&[1.4, 1.5, 1.6]), solver, false).unwrap();
            holds(&d, &[at_most("P", 1, 10.0)], &plant(&[1.4, 1.5, 1.6]), &plan);
            assert_eq!((plan.campaigns.len(), plan.changes), (2, 0), "{:?}", plan.campaigns);
            near(plan.blend.products[0].tonnes, made, 0.1);
            near(plan.blend.products[0].qualities[0].unwrap(), ash, 1e-5);
        }
    }
}

/// Made-up coal with the fewest campaigns proven and without: the first rank the same to twice the tolerance, every rule
/// kept, and few campaigns and changes more.
#[test]
fn without_the_proof_it_makes_the_same() {
    // One in three washes for two products, which takes the proof the longest.
    let made = crate::side_by_side(30, |n| {
        let seed = n as u64 + 1;
        let (sources, products) = made_up(seed);
        let d = Dug { group: (0..sources.len()).map(|n| n % 3).collect(), sources, days: 30.0, limits: None };
        let most = 1 + (seed % 2) as u32;
        let plant = Plant { densities: vec![1.3, 1.4, 1.5], two: seed % 3 == 0, shortest: 2.0, most_changes: Some(most) };
        let [a, b] = [true, false].map(|proven| plan_proven(&d, &products, &plant, &Highs, proven).unwrap());
        holds(&d, &products, &plant, &a);
        holds(&d, &products, &plant, &b);
        assert!(b.changes <= most as usize, "seed {seed}");
        let first = products.iter().map(|p| p.rank).min().unwrap();
        let rank = |p: &Plan| -> f64 { (0..products.len()).filter(|k| products[*k].rank == first).map(|k| p.blend.products[k].tonnes).sum() };
        near(rank(&b), rank(&a), d.sources.iter().map(|s| s.tonnes).sum::<f64>() * 2.0 * NEAR);
        [a, b].map(|p| (p.campaigns.len(), p.changes))
    });
    let [fewest, found] = [0, 1].map(|k| made.iter().fold((0, 0), |n, m| (n.0 + m[k].0, n.1 + m[k].1)));
    println!("{fewest:?} proven, {found:?} without");
    assert!(found.0 <= fewest.0 + fewest.0 / 20 && found.1 <= fewest.1 + fewest.1 / 4, "{fewest:?} proven, {found:?} without");
}

/// How long a mine takes: `cargo test -p zd-sched --release a_mine_of_campaigns -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn a_mine_of_campaigns() {
    let products: Vec<Product> = (0..4).map(|n| at_most(&format!("P{n}"), n + 1, 8.0 + 4.0 * n as f64)).collect();
    let coal = |m: usize, seams: usize, made: usize| {
        let sources = (0..seams)
            .map(|n| {
                let by = 1.0 + ((n * 5 + m) % 7) as f64 * 0.05;
                let fractions = (0..12).map(|k| fraction((k < 11).then_some(1.3 + 0.05 * k as f64), 1.0 / 12.0, (3.0 + 5.0 * k as f64) * by)).collect();
                Source { name: format!("S{n}"), tonnes: 5_000.0 + 900.0 * ((n * 7 + m) % 13) as f64, fractions, ..plan_coal(made) }
            })
            .collect();
        month(sources)
    };
    let three = vec![1.4, 1.5, 1.6];
    for (seams, made, densities, two, most) in [(8, 4, vec![1.45], false, 4), (24, 4, vec![1.45], false, 4), (8, 4, three.clone(), false, 1), (8, 2, vec![1.4, 1.6], true, 4), (8, 4, three, true, 4)] {
        let products = &products[..made];
        let periods: Vec<Dug> = (0..60).map(|m| coal(m, seams, made)).collect();
        let p = Plant { densities, two, shortest: 1.0, most_changes: Some(most) };
        let at = std::time::Instant::now();
        let plans = campaign_plans(&periods, &every(60, products), &p, &Highs).unwrap();
        println!("60 months, {seams} feed groups, {made} products, {} densities{}, {most} changes: {:.0} ms, {} campaigns, {} changes", p.densities.len(), if two { " twice" } else { "" }, at.elapsed().as_secs_f64() * 1e3, plans.iter().map(|p| p.campaigns.len()).sum::<usize>(), plans.iter().map(|p| p.changes).sum::<usize>());
    }
}
