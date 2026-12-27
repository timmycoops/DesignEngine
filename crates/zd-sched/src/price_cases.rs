//! Products made by price against answers worked out by hand ("Product pricing plan", "Tests with known answers"), by both
//! solvers. Tonnes are held to a part in ten thousand of the coal, which is how near the campaigns are chosen, and money to
//! that many tonnes at the dearest price, unless a test says closer.
//!
//! The plan's coal is 100 kt: 40 % floats at 1.40 at 5 % ash, 30 % more at 1.60 at 15 %, and the rest is 60 % ash. Washed at
//! 1.40 it makes 40 kt of coking at $200. Washed at 1.60 it makes 70 kt of thermal, at 650 / 70 = 9.286 % ash.

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::blend::*;
use crate::blend_cases::{Plain, adds_up, as_dug, at_most, fraction, near, plan_coal};
use crate::blend_highs::Highs;
use crate::calendar::{Calendar, CalendarRow, UnitClock};
use crate::campaign::*;
use crate::plant_run::*;

fn at(price: f64, p: Product) -> Product {
    Product { price: Some(Price { tonne: price, moves: Vec::new() }), ..p }
}

/// Coking at up to 5 % ash and $200, and thermal at up to 12 % at a price.
fn two(thermal: f64) -> [Product; 2] {
    [at(200.0, at_most("Coking", 1, 5.0)), at(thermal, at_most("Thermal", 2, 12.0))]
}

fn plant() -> Plant {
    Plant { densities: vec![1.4, 1.6], two: false, shortest: 1.0, most_changes: Some(4) }
}

fn month(sources: Vec<Source>) -> Dug {
    Dug { group: (0..sources.len()).collect(), sources, days: 30.0, limits: None }
}

/// Each period's products and what the plan's worth, both solvers alike.
fn planned(periods: &[Dug], products: &[Vec<Product>], plant: &Plant) -> Vec<(Plan, f64)> {
    let [h, p] = [&Highs as &(dyn Solver + Sync), &Plain].map(|s| {
        let plans = campaign_plans(periods, products, plant, s).expect("a plan");
        plans.into_iter().zip(periods).zip(products).map(|((plan, d), x)| (plan.blend.worth(&d.sources, x), plan)).map(|(w, p)| (p, w)).collect::<Vec<_>>()
    });
    for (((a, b), d), x) in h.iter().zip(&p).zip(periods).zip(products) {
        let coal: f64 = d.sources.iter().map(|s| s.tonnes).sum();
        near(a.1, b.1, coal * 2.0 * NEAR * dearest(x));
        adds_up(&d.sources, &a.0.blend);
    }
    h
}

fn made(p: &Plan) -> Vec<f64> {
    p.blend.products.iter().map(|m| m.tonnes).collect()
}

/// 40 kt of coking at $200 is $8.0 M, and 70 kt of thermal is as much at $114.29. Under that it's all coking, over it all
/// thermal, whatever their ranks. At $114 thermal is $7.98 M and at $115 $8.05 M.
#[test]
fn the_product_worth_more_is_made() {
    for (price, want, worth) in [(100.0, [40_000.0, 0.0], 8.0e6), (114.0, [40_000.0, 0.0], 8.0e6), (115.0, [0.0, 70_000.0], 8.05e6), (120.0, [0.0, 70_000.0], 8.4e6)] {
        let (plan, got) = planned(&[month(vec![plan_coal(2)])], &[two(price).to_vec()], &plant()).remove(0);
        for (m, w) in made(&plan).iter().zip(want) {
            near(*m, w, 10.0);
        }
        near(got, worth, 2_000.0);
        // By rank it's coking at any price.
        let ranked: Vec<Product> = two(price).into_iter().map(|p| Product { price: None, ..p }).collect();
        near(made(&planned(&[month(vec![plan_coal(2)])], &[ranked], &plant())[0].0)[0], 40_000.0, 10.0);
    }
}

/// $120 at 10 % ash and $2 for each 1 %: at 9.286 % it's $121.43, and 70 kt is $8.5 M. A dearer ash works the other way,
/// $117 at 11.5 %, both ways from the base.
#[test]
fn a_price_moves_with_its_ash_both_ways() {
    let moves = |base: f64, off: f64| {
        let [coking, thermal] = two(120.0);
        vec![coking, Product { price: Some(Price { tonne: 120.0, moves: vec![Move { quality: 0, base, off }] }), ..thermal }]
    };
    let (plan, worth) = planned(&[month(vec![plan_coal(2)])], &[moves(10.0, 2.0)], &plant()).remove(0);
    near(made(&plan)[1], 70_000.0, 10.0);
    near(worth, 8.5e6, 2_000.0);
    let p = Price { tonne: 120.0, moves: vec![Move { quality: 0, base: 18.0, off: 1.5 }] };
    near(p.of(1.0, |_| 20.0), 117.0, 1e-9);
    near(p.of(1.0, |_| 16.0), 123.0, 1e-9);
    // Under 5 % ash at $20 a 1 % the thermal is worth 120 - 20 x 4.286 = $34.3 a tonne, and coking wins.
    near(made(&planned(&[month(vec![plan_coal(2)])], &[moves(5.0, 20.0)], &plant())[0].0)[0], 40_000.0, 10.0);
}

/// Thermal at $120 and at least 20 kt of coking: half the coal makes 20 kt of it, $4.0 M, and the other half 35 kt of
/// thermal, $4.2 M. By rank the same promise the other way: at least 35 kt of thermal, and the rest coking. The promise
/// holds even where it sells at a loss, and what can't be made of one is made as far as the coal goes.
#[test]
fn contract_tonnes_come_first() {
    let mut products = two(120.0);
    products[0].least_tonnes = Some(20_000.0);
    let (plan, worth) = planned(&[month(vec![plan_coal(2)])], &[products.to_vec()], &plant()).remove(0);
    near(made(&plan)[0], 20_000.0, 2.0);
    near(made(&plan)[1], 35_000.0, 10.0);
    near(worth, 8.2e6, 2_000.0);

    let ranked = |least: [Option<f64>; 2]| two(1.0).into_iter().zip(least).map(|(p, least_tonnes)| Product { price: None, least_tonnes, ..p }).collect::<Vec<_>>();
    let plan = planned(&[month(vec![plan_coal(2)])], &[ranked([None, Some(35_000.0)])], &plant()).remove(0).0;
    near(made(&plan)[0], 20_000.0, 10.0);
    near(made(&plan)[1], 35_000.0, 2.0);
    // The first rank's least is made first: 60 kt of coking can't be, so all the coal goes to it and none to thermal.
    let plan = planned(&[month(vec![plan_coal(2)])], &[ranked([Some(60_000.0), Some(35_000.0)])], &plant()).remove(0).0;
    near(made(&plan)[0], 40_000.0, 10.0);
    near(made(&plan)[1], 0.0, 10.0);

    // At $10 to wash and $5 a tonne nothing is worth making but what's promised: 7 kt of 10 kt fed, $35,000 less $100,000.
    let mut loses = [at(5.0, at_most("Thermal", 1, 12.0))];
    loses[0].least_tonnes = Some(7_000.0);
    let dear = Source { wash_cost: 10.0, ..plan_coal(1) };
    let (plan, worth) = planned(&[month(vec![dear])], &[loses.to_vec()], &Plant { densities: vec![1.6], ..plant() }).remove(0);
    near(made(&plan)[0], 7_000.0, 2.0);
    near(worth, 35_000.0 - 100_000.0, 200.0);
}

/// The most of a product is kept to by price too: 14 kt of thermal takes 20 kt of the coal and the rest is coking, 32 kt.
#[test]
fn the_most_of_a_product_is_kept_to() {
    let mut products = two(120.0);
    products[1].most_tonnes = Some(14_000.0);
    let (plan, worth) = planned(&[month(vec![plan_coal(2)])], &[products.to_vec()], &plant()).remove(0);
    near(made(&plan)[0], 32_000.0, 10.0);
    near(made(&plan)[1], 14_000.0, 10.0);
    near(worth, 6.4e6 + 1.68e6, 2_500.0);
}

/// Thermal at $100 in December and $120 in January: coking then thermal, $8.0 M and $8.4 M.
#[test]
fn prices_change_from_a_period_to_the_next() {
    let plans = planned(&[month(vec![plan_coal(2)]), month(vec![plan_coal(2)])], &[two(100.0).to_vec(), two(120.0).to_vec()], &plant());
    near(made(&plans[0].0)[0], 40_000.0, 10.0);
    near(made(&plans[1].0)[1], 70_000.0, 10.0);
    near(plans.iter().map(|p| p.1).sum(), 16.4e6, 4_000.0);
}

/// 100 t yielding 10 % at $80 makes $8 a tonne fed, and washing costs $10: it's left and said. At $7 to wash it makes $1 a
/// tonne fed, $100. Coal sold as dug costs nothing to wash.
#[test]
fn nothing_is_washed_at_a_loss() {
    let poor = |wash_cost: f64| Source { tonnes: 100.0, fractions: vec![fraction(Some(1.6), 0.1, 9.0), fraction(None, 0.9, 70.0)], wash_cost, ..plan_coal(1) };
    let products = [at(80.0, at_most("Thermal", 1, 12.0))];
    let one = Plant { densities: vec![1.6], ..plant() };
    let (plan, worth) = planned(&[month(vec![poor(10.0)])], &[products.to_vec()], &one).remove(0);
    assert_eq!((made(&plan)[0], worth, plan.at_a_loss.clone()), (0.0, 0.0, vec![0]));
    near(plan.blend.sources[0].not_placed, 100.0, 1e-9);
    let (plan, worth) = planned(&[month(vec![poor(7.0)])], &[products.to_vec()], &one).remove(0);
    near(made(&plan)[0], 10.0, 0.01);
    near(worth, 100.0, 0.5);
    assert!(plan.at_a_loss.is_empty());
    let past = Source { wash_cost: 1_000.0, ..as_dug("As dug", 100.0, 9.0) };
    near(planned(&[month(vec![past])], &[products.to_vec()], &one)[0].1, 8_000.0, 1.0);
}

/// The perfect cut by price may send any fraction to either product. All 30 kt at 15 % goes to thermal at $120 with the clean
/// coal that brings it to 12 %, 3 x 30 / 7 = 12.857 kt, and the other 27.143 kt is coking at $200: $10.571 M. The sinks would
/// need 48 / 7 of clean coal each at $80 less, so none go. A wash cost of $2 a tonne takes $200,000 off and changes nothing.
#[test]
fn the_perfect_cut_by_price() {
    for wash_cost in [0.0, 2.0] {
        let s = [Source { wash_cost, ..plan_coal(2) }];
        let clean = 90_000.0 / 7.0;
        for solver in [&Highs as &dyn Solver, &Plain] {
            let b = ideal(&s, &two(120.0), solver).unwrap();
            near(b.products[0].tonnes, 40_000.0 - clean, 0.2);
            near(b.products[1].tonnes, 30_000.0 + clean, 0.2);
            near(b.worth(&s, &two(120.0)), 200.0 * (40_000.0 - clean) + 120.0 * (30_000.0 + clean) - wash_cost * 100_000.0, 30.0);
            near(b.washed(&s)[0], 100_000.0, 0.1);
            // One more per cent of ash: clean coal in it is 30 (15 - m) / (m - 5) kt, 300 / 49 less, at $80 more in coking.
            near(b.products[1].specs[0].worth, 300_000.0 / 49.0 * 80.0, 20.0);
            adds_up(&s, &b);
        }
    }
}

fn clock() -> UnitClock {
    let from = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    UnitClock::new(from, &Calendar::new("Plant", vec![CalendarRow { from, hours: 24.0, availability: 1.0, utilisation: 1.0, count: 1.0 }]).unwrap(), &[], None, None, 1.0)
}

/// A run of months of 30 days: `dug` the tonnes of each source in the first ones, each source a group of its own.
fn run(dug: &[Vec<f64>], coal: &[Source], products: &[Product], plant: &Plant, works: &Works<'_>, solver: &(dyn Solver + Sync)) -> Run {
    let heap = |s: usize, t: f64| Heap { coal: [(s, t)].into(), stone: 0.0 };
    let source = |s: usize, h: &Heap| Source { tonnes: h.tonnes(), ..coal[s].clone() };
    let supply = Supply {
        group: (0..coal.len()).collect(),
        start: vec![Heap::default(); coal.len()],
        dug: dug.iter().map(|m| m.iter().enumerate().filter(|t| *t.1 > 0.0).map(|(s, t)| (s, heap(s, *t))).collect::<BTreeMap<_, _>>()).collect(),
        periods: (0..60).map(|n| Stretch { from: 720.0 * f64::from(n), to: 720.0 * f64::from(n + 1), months: 1.0 }).collect(),
        source: &source,
    };
    let run = plant_run(&supply, &vec![products.to_vec(); 60], plant, works, solver).expect("a run");
    let all: f64 = dug.iter().flatten().sum();
    let out: f64 = run.ran.iter().map(|r| r.plan.blend.products.iter().map(|m| m.tonnes).sum::<f64>() + r.plan.blend.sources.iter().map(|s| s.rejects).sum::<f64>()).sum();
    let left: f64 = run.ran.last().map_or(0.0, |r| r.end.iter().sum());
    near(out + left, all, all * 1e-6 + 1.0);
    run
}

/// 50 kt at 5 % ash in the first month and 50 kt at 15 % in the second, all of it recovered, and hours for 100 kt a month.
/// A tonne sells for $100 at up to 10 % ash and $60 over it. Washed as it comes that's $5.0 M and $3.0 M. Kept a month,
/// they make 100 kt at 10 %, $10.0 M.
#[test]
fn good_coal_is_kept_for_a_better_blend() {
    let c = clock();
    let clean = |ash: f64| Source { fractions: vec![fraction(Some(1.6), 1.0, ash)], ..plan_coal(2) };
    let products = [at(100.0, at_most("Low ash", 1, 10.0)), at(60.0, at_most("High ash", 2, 20.0))];
    let works = Works { rate: 100_000.0 / 720.0, clock: &c, rooms: vec![None; 2], products: vec![ProductPile::default(); 2], trains: None };
    for solver in [&Highs as &(dyn Solver + Sync), &Plain] {
        let r = run(&[vec![50_000.0, 0.0], vec![0.0, 50_000.0]], &[clean(5.0), clean(15.0)], &products, &Plant { densities: vec![1.6], ..plant() }, &works, solver);
        let b = r.beside.unwrap();
        assert!(!b.rank_kept);
        near(b.by_price.worth, 10.0e6, 2_500.0);
        near(b.by_rank.worth, 8.0e6, 2_500.0);
        near(b.by_price.made[0], 100_000.0, 25.0);
        assert_eq!(r.ran.iter().map(|r| r.held).collect::<Vec<_>>(), [Held::Kept, Held::Hours]);
        near(r.ran[0].kept, 50_000.0, 10.0);
        near(r.ran[1].kept, 0.0, 1e-9);
    }
}

/// With nothing to blend it for, nothing is kept: the plan's coal two months running is washed as it's dug, and the run is
/// worth what the months are worth alone, $16.8 M.
#[test]
fn nothing_is_kept_for_nothing() {
    let c = clock();
    let works = Works { rate: 1_000.0, clock: &c, rooms: vec![None], products: vec![ProductPile::default(); 2], trains: None };
    let r = run(&[vec![100_000.0], vec![100_000.0]], &[plan_coal(2)], &two(120.0), &plant(), &works, &Highs);
    assert_eq!(r.ran.iter().map(|r| r.held).collect::<Vec<_>>(), [Held::Coal, Held::Coal]);
    let b = r.beside.unwrap();
    near(b.by_price.worth, 16.8e6, 5_000.0);
    near(b.by_rank.worth, 16.0e6, 5_000.0);
}

/// Trains take the dearest first: 30 kt of each made, room for all, and 30 kt a month railed. The second rank sells for more,
/// so it goes first.
#[test]
fn trains_take_the_dearest_first() {
    let c = clock();
    let coal = [as_dug("Low", 30_000.0, 8.0), as_dug("High", 30_000.0, 20.0)].map(|s| Source { efficiency: vec![1.0; 2], ..s });
    let products = [at(50.0, at_most("Low ash", 1, 8.0)), at(90.0, Product { specs: vec![Spec { quality: 0, limit: Limit::AtLeast(15.0) }], ..at_most("High ash", 2, 0.0) })];
    let works = Works { rate: 1_000.0, clock: &c, rooms: vec![None; 2], products: vec![ProductPile::default(); 2], trains: Some(30_000.0) };
    let r = run(&[vec![30_000.0, 30_000.0]], &coal, &products, &plant(), &works, &Highs);
    near(r.ran[0].products[0].railed, 0.0, 1.0);
    near(r.ran[0].products[1].railed, 30_000.0, 1.0);
    near(r.ran[1].products[0].railed, 30_000.0, 1.0);
}

/// Made-up mines, short of hours and not: coal adds up (in `run`), and by price is never worth less than by rank.
#[test]
fn by_price_is_never_worth_less_than_by_rank() {
    let c = clock();
    let mut seed = 7_u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31)
    };
    let mut kept = [0; 2];
    for _ in 0..24 {
        let coal: Vec<Source> = (0..3)
            .map(|n| {
                let by = 0.7 + 0.9 * next();
                let fractions = (0..8).map(|k| fraction((k < 7).then_some(1.3 + 0.05 * f64::from(k)), 0.125, (3.0 + 7.0 * f64::from(k)) * by)).collect();
                Source { name: format!("S{n}"), fractions, wash_cost: 5.0, ..plan_coal(2) }
            })
            .collect();
        let dug: Vec<Vec<f64>> = (0..5).map(|_| (0..3).map(|_| 60_000.0 * next()).collect()).collect();
        let a_month = dug.iter().flatten().sum::<f64>() / 5.0;
        let products = [at(200.0, at_most("Coking", 1, 6.0 + 3.0 * next())), at(90.0 + 90.0 * next(), at_most("Thermal", 2, 14.0 + 6.0 * next()))];
        let works = Works { rate: a_month / 720.0 * (0.8 + 0.6 * next()), clock: &c, rooms: vec![None; 3], products: vec![ProductPile::default(); 2], trains: None };
        let b = run(&dug, &coal, &products, &Plant { densities: vec![1.35, 1.5], ..plant() }, &works, &Highs).beside.unwrap();
        kept[usize::from(b.rank_kept)] += 1;
        let given = if b.rank_kept { &b.by_rank } else { &b.by_price };
        assert!(given.worth >= b.by_rank.worth);
    }
    println!("price kept {} times, rank {}", kept[0], kept[1]);
    assert!(kept[0] > kept[1], "{kept:?}");
}

#[test]
fn prices_and_tonnes_that_cannot_be_are_refused() {
    let s = [plan_coal(2)];
    let e = |p: [Product; 2]| ideal(&s, &p, &Highs).unwrap_err();
    let [a, b] = two(120.0);
    assert_eq!(e([a.clone(), Product { price: None, ..b.clone() }]), "Thermal has no price and other products have");
    assert_eq!(e([a.clone(), Product { least_tonnes: Some(10.0), most_tonnes: Some(5.0), ..b.clone() }]), "Thermal's least tonnes isn't a tonnage up to its most");
    assert_eq!(e([a.clone(), Product { price: Some(Price { tonne: 1.0, moves: vec![Move { quality: 3, base: 1.0, off: 1.0 }] }), ..b.clone() }]), "Thermal's price isn't a price, or moves with a quality the coal hasn't");
    assert_eq!(ideal(&[Source { wash_cost: -1.0, ..plan_coal(2) }], &[a, b], &Highs).unwrap_err(), "A's wash cost isn't a cost");
}
