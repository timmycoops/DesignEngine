//! The plant's hours, piles and trains against answers worked out by hand (Coal blender plan, CB4), by both solvers. Tonnes
//! are held to a part in ten thousand of what's on the piles, which is how near the campaigns are chosen, unless a test
//! says closer; qualities to 1e-5 %.
//!
//! The coal is the plan's: 40 % floats at 1.40 at 5 % ash, 30 % more at 1.60 at 15 %, and the rest is 60 % ash. Washed at
//! 1.60 it makes 70 % at 650 / 70 = 9.286 %.

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::blend::*;
use crate::blend_cases::{Plain, at_most, near, plan_coal};
use crate::blend_highs::Highs;
use crate::calendar::{Calendar, CalendarRow, Downtime, Timeline, UnitClock};
use crate::campaign::Plant;
use crate::campaign_cases::every;
use crate::plant_run::*;

fn plant() -> Plant {
    Plant { densities: vec![1.6], two: false, shortest: 1.0, most_changes: Some(4) }
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
}

/// Round the clock, but for some days down.
fn clock(down: Option<(u32, u32)>) -> UnitClock {
    let c = Calendar::new("Plant", vec![CalendarRow { from: day(1), hours: 24.0, availability: 1.0, utilisation: 1.0, count: 1.0 }]).unwrap();
    let down = down.map(|(a, b)| Downtime { who: "Plant".into(), from: day(a), to: day(b), hours: None, reason: String::new() });
    UnitClock::new(day(1), &c, &down.iter().collect::<Vec<_>>(), None, None, 1.0)
}

fn works(rate: f64, clock: &UnitClock, groups: usize, products: usize) -> Works<'_> {
    Works { rate, clock, rooms: vec![None; groups], products: vec![ProductPile::default(); products], trains: None }
}

fn heap(curve: usize, tonnes: f64) -> Heap {
    Heap { coal: [(curve, tonnes)].into(), stone: 0.0 }
}

/// Periods of 30 days, as a month each, and `dug` the tonnes of each source in the first ones. A source's curve is its own
/// number; `coal` says how a curve's coal is.
struct Mine {
    dug: Vec<Vec<f64>>,
    start: Vec<f64>,
    group: Vec<usize>,
    coal: Vec<Source>,
}

fn run(mine: &Mine, products: &[Product], plant: &Plant, works: &Works<'_>) -> Vec<Ran> {
    let source = |s: usize, h: &Heap| Source { tonnes: h.tonnes(), ..mine.coal[s].clone() };
    let supply = Supply {
        group: mine.group.clone(),
        start: mine.start.iter().enumerate().map(|(s, t)| heap(s, *t)).collect(),
        dug: mine.dug.iter().map(|m| m.iter().enumerate().filter(|t| *t.1 > 0.0).map(|(s, t)| (s, heap(s, *t))).collect::<BTreeMap<_, _>>()).collect(),
        periods: (0..40).map(|n| Stretch { from: 720.0 * f64::from(n), to: 720.0 * f64::from(n + 1), months: 1.0 }).collect(),
        source: &source,
    };
    let each = every(supply.periods.len(), products);
    let (highs, plain) = (plant_run(&supply, &each, plant, works, &Highs).expect("highs").ran, plant_run(&supply, &each, plant, works, &Plain).expect("plain").ran);
    assert_eq!(highs.len(), plain.len());
    let all: f64 = mine.start.iter().chain(mine.dug.iter().flatten()).sum();
    for (h, p) in highs.iter().zip(&plain) {
        for (a, b) in h.products.iter().zip(&p.products) {
            near(a.made, b.made, all * 3e-4);
        }
    }
    adds_up(mine, works, &highs, all);
    highs
}

/// Every pile starts where it ended; all the coal is in products, rejects or on a pile; no product pile is over its room,
/// nothing past the hours or the trains, and campaigns follow one another inside their period.
fn adds_up(mine: &Mine, works: &Works<'_>, ran: &[Ran], all: f64) {
    let mut on = mine.start.clone();
    let mut stock: Vec<f64> = works.products.iter().map(|p| p.start).collect();
    for r in ran {
        for (k, s) in r.of.iter().enumerate() {
            near(r.start[k], on[*s], 1e-6);
            let into: f64 = r.plan.blend.products.iter().flat_map(|m| &m.parts).filter(|a| a.source == k).map(|a| a.washed.iter().sum::<f64>() / r.sources[k].water.product + a.bypassed).sum();
            near(r.start[k] + r.dug[k], into + r.plan.blend.sources[k].rejects / r.sources[k].water.rejects + r.end[k], all * 1e-9 + DUST);
            on[*s] = r.end[k];
        }
        for (p, s) in r.products.iter().enumerate() {
            near(s.start, stock[p], 1e-9);
            near(s.start + s.made - s.railed, s.end, 1e-6);
            assert!(works.products[p].room.is_none_or(|room| s.end <= room + all * 1e-6), "{s:?}");
            stock[p] = s.end;
        }
        assert!(r.washed <= r.most + all * 1e-6);
        assert!(r.trains.is_none_or(|t| r.products.iter().map(|s| s.railed).sum::<f64>() <= t + 1e-6));
        let mut at = 0.0;
        for c in &r.plan.campaigns {
            assert!(c.starts >= at - 1e-6 && c.starts + c.days <= 30.0 + 1e-6, "{c:?}");
            at = c.starts + c.days;
        }
    }
}

/// The plan's own case: more coal than hours in one period, less in the next. 100 t/h for 720 h is 72 kt. 100 kt of A is
/// dug, so 28 kt waits; then 20 kt, and all 48 is washed: 50.4 then 33.6 kt at 9.286 % both times.
#[test]
fn coal_waits_for_hours_and_comes_back_as_it_went_in() {
    let c = clock(None);
    let mine = Mine { dug: vec![vec![100_000.0], vec![20_000.0]], start: vec![0.0], group: vec![0], coal: vec![plan_coal(1)] };
    let ran = run(&mine, &[at_most("Coking", 1, 10.0)], &plant(), &works(100.0, &c, 1, 1));
    assert_eq!(ran.iter().map(|r| r.held).collect::<Vec<_>>(), [Held::Hours, Held::Coal]);
    for (r, (washed, end)) in ran.iter().zip([(72_000.0, 28_000.0), (48_000.0, 0.0)]) {
        near(r.washed, washed, 0.1);
        near(r.end[0], end, 0.1);
        near(r.products[0].made, washed * 0.7, 0.1);
        near(r.products[0].railed, washed * 0.7, 0.1);
        near(r.plan.blend.products[0].qualities[0].unwrap(), 650.0 / 70.0, 1e-5);
    }
    near(ran[1].plan.campaigns[0].days, 20.0, 1e-3);
}

/// Coal of two ashes on one pile comes off mixed. 50 kt of A with 50 of B, twice A's ash in every fraction: 72 kt washed
/// is 36 of each, and the 14 of each left makes 19.6 kt at 1.5 times A's 9.286 %.
#[test]
fn a_pile_comes_off_mixed() {
    let c = clock(None);
    let twice = |mut s: Source| {
        s.fractions.iter_mut().for_each(|f| f.qualities[0] *= 2.0);
        s
    };
    let mine = Mine { dug: vec![vec![50_000.0, 50_000.0]], start: vec![0.0; 2], group: vec![0, 0], coal: vec![plan_coal(1), twice(plan_coal(1))] };
    let ran = run(&mine, &[at_most("Thermal", 1, 20.0)], &plant(), &works(100.0, &c, 1, 1));
    assert_eq!(ran.len(), 2, "the pit is done and the pile isn't");
    near(ran[0].end[0], 14_000.0, 0.1);
    near(ran[0].end[1], 14_000.0, 0.1);
    near(ran[1].products[0].made, 19_600.0, 0.1);
    near(ran[1].plan.blend.products[0].qualities[0].unwrap(), 1.5 * 650.0 / 70.0, 1e-5);
}

/// A shutdown takes its days off the hours, and off the campaigns' dates: ten days down leave 480 h, 48 kt, and the first
/// campaign starts on the eleventh day.
#[test]
fn a_shutdown_takes_its_hours() {
    let c = clock(Some((1, 10)));
    let mine = Mine { dug: vec![vec![60_000.0]], start: vec![0.0], group: vec![0], coal: vec![plan_coal(1)] };
    let ran = run(&mine, &[at_most("Coking", 1, 10.0)], &plant(), &works(100.0, &c, 1, 1));
    near(ran[0].hours, 480.0, 1e-9);
    near(ran[0].washed, 48_000.0, 0.1);
    near(ran[0].plan.campaigns[0].starts, 10.0, 1e-6);
    near(ran[0].plan.campaigns[0].days, 20.0, 1e-3);
    // And the shortest campaign is a running day's coal, 2.4 kt, not a thirtieth of what the hours allow.
    near(ran[1].washed, 12_000.0, 0.1);
}

/// A full pile goes first, though the other's coal is worth more: B makes only the second product. With no room said, A's
/// 60 kt is all washed and 12 kt of B; with 30 kt of room on B's pile its 70 kt is 40 over, so 40 of B and 32 of A.
#[test]
fn a_full_pile_is_washed_first() {
    let c = clock(None);
    let dull = Source { fractions: vec![Fraction { to: Some(1.6), mass: 0.8, qualities: vec![20.0] }, Fraction { to: None, mass: 0.2, qualities: vec![70.0] }], ..plan_coal(2) };
    let mine = Mine { dug: vec![vec![60_000.0, 70_000.0]], start: vec![0.0; 2], group: vec![0, 1], coal: vec![plan_coal(2), dull] };
    let products = [at_most("Coking", 1, 10.0), at_most("Thermal", 2, 25.0)];
    let free = run(&mine, &products, &plant(), &works(100.0, &c, 2, 2));
    near(free[0].end[0], 0.0, 13.0);
    near(free[0].end[1], 58_000.0, 13.0);
    let ran = run(&mine, &products, &plant(), &Works { rooms: vec![None, Some(30_000.0)], ..works(100.0, &c, 2, 2) });
    near(ran[0].end[1], 30_000.0, 13.0);
    near(ran[0].end[0], 28_000.0, 13.0);
    near(ran[0].products[1].made, 32_000.0, 13.0);
}

/// Trains hold it: 70 kt a month could be made, 20 kt railed, and the pile holds 30 with 10 on it. So 40 kt is made the first
/// month, 40 / 0.7 = 57.14 kt washed, then 20 a month: 100 kt of coal makes 70, and 80 is railed over four months. The last
/// of the coal is washed in the third.
#[test]
fn trains_hold_the_plant() {
    let c = clock(None);
    let mine = Mine { dug: vec![vec![100_000.0]], start: vec![0.0], group: vec![0], coal: vec![plan_coal(1)] };
    let w = Works { products: vec![ProductPile { start: 10_000.0, room: Some(30_000.0) }], trains: Some(20_000.0), ..works(1_000.0, &c, 1, 1) };
    let ran = run(&mine, &[at_most("Coking", 1, 10.0)], &plant(), &w);
    let list = |f: fn(&Ran) -> f64| ran.iter().map(f).collect::<Vec<_>>();
    for (got, want) in [(list(|r| r.products[0].made), [40_000.0, 20_000.0, 10_000.0, 0.0]), (list(|r| r.products[0].railed), [20_000.0; 4]), (list(|r| r.products[0].end), [30_000.0, 30_000.0, 20_000.0, 0.0])] {
        assert_eq!(got.len(), 4, "{got:?}");
        got.iter().zip(want).for_each(|(g, w)| near(*g, w, 0.5));
    }
    assert_eq!(ran.iter().map(|r| r.held).collect::<Vec<_>>(), [Held::Trains, Held::Trains, Held::Coal, Held::Coal]);
}

/// What a pile has no room for is railed before better product: with 15 kt of trains and no room for the second product's
/// 10, it takes 10 of them and the first gets 5.
#[test]
fn a_full_product_pile_is_railed_first() {
    let c = clock(None);
    let sold = |ash: f64, tonnes: f64| Source { tonnes, fractions: vec![Fraction { to: None, mass: 1.0, qualities: vec![ash] }], bypass: true, ..plan_coal(2) };
    let mine = Mine { dug: vec![vec![20_000.0, 10_000.0]], start: vec![0.0; 2], group: vec![0, 1], coal: vec![sold(8.0, 0.0), sold(20.0, 0.0)] };
    let w = Works { products: vec![ProductPile::default(), ProductPile { start: 0.0, room: Some(0.0) }], trains: Some(15_000.0), ..works(100.0, &c, 2, 2) };
    let ran = run(&mine, &[at_most("Coking", 1, 8.0), at_most("Thermal", 2, 25.0)], &plant(), &w);
    near(ran[0].products[1].railed, 10_000.0, 1.0);
    near(ran[0].products[0].railed, 5_000.0, 1.0);
    near(ran[1].products[0].railed, 15_000.0, 1.0);
}

/// Once the last coal is dug, what's left of a pile is washed though it's under a day's coal: 73 kt at 72 kt a month leaves
/// 1 kt, under the 2.4 a day, which waits while more may come and goes in the last month. Coal that meets no spec stays, and the run ends.
#[test]
fn the_piles_are_emptied_after_the_pit() {
    let c = clock(None);
    let mine = Mine { dug: vec![vec![73_000.0], vec![0.0], vec![0.0]], start: vec![0.0], group: vec![0], coal: vec![plan_coal(1)] };
    let ran = run(&mine, &[at_most("Coking", 1, 10.0)], &plant(), &works(100.0, &c, 1, 1));
    assert_eq!(ran.len(), 3);
    for (r, end) in ran.iter().zip([1_000.0, 1_000.0, 0.0]) {
        near(r.end[0], end, 0.1);
    }
    near(ran[2].products[0].made, 700.0, 0.1);

    let bad = Mine { dug: vec![vec![50_000.0]], start: vec![5_000.0], group: vec![0], coal: vec![plan_coal(1)] };
    let ran = run(&bad, &[at_most("Coking", 1, 8.0)], &plant(), &works(100.0, &c, 1, 1));
    assert_eq!((ran.len(), ran[0].held), (1, Held::Coal));
    near(ran[0].end[0], 55_000.0, 1e-6);
}

/// Water: 10 kt of coal at 10 % moisture has 9 kt of solids. 70 % of them float, 6.3 kt, railed at 12.5 %: 7.2 kt. The other
/// 2.7 leave at 25 %: 3.6 kt. So the plant adds 0.8 kt of water, and the ash is what it was.
#[test]
fn water_goes_on_the_tonnes_and_not_the_ash() {
    let c = clock(None);
    let wet = Source { water: Water { product: 0.9 / 0.875, rejects: 0.9 / 0.75 }, ..plan_coal(1) };
    let mine = Mine { dug: vec![vec![10_000.0]], start: vec![0.0], group: vec![0], coal: vec![wet.clone()] };
    let ran = run(&mine, &[at_most("Coking", 1, 10.0)], &plant(), &works(100.0, &c, 1, 1));
    near(ran[0].products[0].made, 7_200.0, 1e-3);
    near(ran[0].plan.blend.sources[0].rejects, 3_600.0, 1e-3);
    near(ran[0].plan.blend.products[0].qualities[0].unwrap(), 650.0 / 70.0, 1e-5);
    // The ideal's tonnes are at the same moistures: 71 % of the coal's solids at 10 % ash.
    let best = ideal(&[Source { tonnes: 10_000.0, ..wet }], &[at_most("Coking", 1, 10.0)], &Highs).unwrap();
    near(best.products[0].tonnes, 9_000.0 * 0.71 / 0.875, 1e-2);
    near(best.sources[0].rejects, 9_000.0 * 0.29 / 0.75, 1e-2);
}

/// A whole month is 1 whatever its days, and a part of one its days over them; a year is 12.
#[test]
fn a_stretch_s_months() {
    let line = Timeline { start: NaiveDate::from_ymd_opt(2027, 1, 30).unwrap() };
    let at = |y, m, d| line.hours_at(NaiveDate::from_ymd_opt(y, m, d).unwrap());
    near(months_in(&line, 0.0, at(2027, 2, 1)), 2.0 / 31.0, 1e-12);
    near(months_in(&line, at(2027, 2, 1), at(2027, 3, 1)), 1.0, 1e-12);
    near(months_in(&line, at(2028, 1, 1), at(2029, 1, 1)), 12.0, 1e-12);
    near(months_in(&line, 0.0, at(2027, 3, 8)), 2.0 / 31.0 + 1.0 + 7.0 / 31.0, 1e-12);
}

/// A made-up mine dug over so many months on its plant, piles and trains, its coal adding up in every one.
fn mine_with_piles(months: usize, seams: usize, groups: usize, made: usize, densities: &[f64], two: bool) -> Vec<Ran> {
    let c = clock(None);
    let coal: Vec<Source> = (0..seams)
        .map(|n| {
            let by = 1.0 + ((n * 5) % 7) as f64 * 0.05;
            let fractions = (0..12).map(|k| Fraction { to: (k < 11).then_some(1.3 + 0.05 * k as f64), mass: 1.0 / 12.0, qualities: vec![(3.0 + 5.0 * k as f64) * by] }).collect();
            Source { fractions, ..plan_coal(made) }
        })
        .collect();
    let dug: Vec<Vec<f64>> = (0..months).map(|m| (0..seams).map(|n| 5_000.0 + 900.0 * ((n * 7 + m) % 13) as f64).collect()).collect();
    let a_month = dug.iter().flatten().sum::<f64>() / months as f64;
    let mine = Mine { dug, start: vec![5_000.0; seams], group: (0..seams).map(|n| n % groups).collect(), coal };
    let products: Vec<Product> = (0..made).map(|n| at_most(&format!("P{n}"), n as u32 + 1, 8.0 + 4.0 * n as f64)).collect();
    let w = Works { rooms: vec![Some(60_000.0); groups], products: vec![ProductPile { start: 0.0, room: Some(a_month * 0.4) }; made], trains: Some(a_month * 0.6), ..works(a_month / 740.0, &c, groups, made) };
    let source = |s: usize, h: &Heap| Source { tonnes: h.tonnes(), ..mine.coal[s].clone() };
    let supply = Supply { group: mine.group.clone(), start: mine.start.iter().enumerate().map(|(s, t)| heap(s, *t)).collect(), dug: mine.dug.iter().map(|m| m.iter().enumerate().map(|(s, t)| (s, heap(s, *t))).collect()).collect(), periods: (0..200).map(|n| Stretch { from: 720.0 * f64::from(n), to: 720.0 * f64::from(n + 1), months: 1.0 }).collect(), source: &source };
    let ran = plant_run(&supply, &every(supply.periods.len(), &products), &Plant { densities: densities.to_vec(), two, ..plant() }, &w, &Highs).unwrap().ran;
    adds_up(&mine, &w, &ran, a_month * months as f64);
    ran
}

/// Too many campaigns could run for the fewest to be proven (5 groups, 3 products, 3 densities): every tonne is still
/// accounted for in every month, and the changes are no more than the plant's.
#[test]
fn piles_with_many_campaigns_to_choose_from() {
    let ran = mine_with_piles(5, 5, 5, 3, &[1.4, 1.5, 1.6], false);
    assert!(ran.len() >= 5 && ran.iter().all(|r| r.plan.changes <= 4) && ran.iter().any(|r| !r.plan.campaigns.is_empty()));
    assert!(ran.last().unwrap().end.iter().all(|t| *t < EMPTY), "{:?}", ran.last().unwrap().end);
}

/// How long a mine takes: `cargo test -p zd-sched --release a_mine_with_piles -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn a_mine_with_piles() {
    for (seams, groups, made, densities, two) in [(4, 4, 3, vec![1.45], false), (4, 4, 3, vec![1.4, 1.6], true), (4, 2, 3, vec![1.4, 1.6], true), (8, 8, 4, vec![1.45], false), (8, 8, 4, vec![1.4, 1.5, 1.6], false), (24, 24, 4, vec![1.45], false)] {
        let at = std::time::Instant::now();
        let ran = mine_with_piles(60, seams, groups, made, &densities, two);
        println!("60 months, {seams} seams in {groups} groups, {made} products, {} densities{}: {:.0} ms, {} periods, {} campaigns, {} changes", densities.len(), if two { " twice" } else { "" }, at.elapsed().as_secs_f64() * 1e3, ran.len(), ran.iter().map(|r| r.plan.campaigns.len()).sum::<usize>(), ran.iter().map(|r| r.plan.changes).sum::<usize>());
    }
}
