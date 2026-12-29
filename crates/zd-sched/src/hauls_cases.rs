//! Hauls by hand, to a billionth of a minute. The truck goes 32 km/h loaded and 40 empty on the flat, 14 up 8 % loaded, 24 down it loaded, 34
//! down it empty and 26 up it empty.

use super::*;

const NEAR: f64 = 1e-9;

fn speeds() -> Speeds {
    Speeds::new(vec![[0.0, 32.0, 40.0], [8.0, 14.0, 26.0], [-8.0, 24.0, 34.0]]).unwrap()
}

fn road(name: &str, points: &[[f64; 3]]) -> Road {
    Road { name: name.into(), points: points.to_vec(), closed: false, limit: None, resistance: 0.0 }
}

/// Travelling minutes there and back over roads all open.
fn travel(roads: Vec<Road>, from: [f64; 3], to: [f64; 3]) -> Option<f64> {
    let net = Network::new(roads).unwrap();
    let open = net.open(&vec![true; net.roads.len()]);
    open.times(&speeds()).there_and_back(&net.access(from), &net.access(to))
}

fn flat(metres: f64) -> f64 {
    metres * 0.06 * (1.0 / 32.0 + 1.0 / 40.0)
}

fn climb(metres: f64) -> f64 {
    metres * 0.06 * (1.0 / 14.0 + 1.0 / 34.0)
}

fn is(got: Option<f64>, hand: f64) {
    assert!(got.is_some_and(|x| (x - hand).abs() < NEAR), "{got:?}, by hand {hand}");
}

/// The plan's: 660 m of bench, up 24 m at 8 %, 200 m of road, 360 m of dump, 4.5 minutes fixed, over 0.85.
#[test]
fn the_plans_haul_takes_12_27_minutes() {
    let ramp = road("Ramp", &[[0.0, 0.0, 0.0], [300.0, 0.0, 24.0], [500.0, 0.0, 24.0]]);
    let t = travel(vec![ramp], [0.0, -660.0, 0.0], [500.0, 360.0, 24.0]);
    is(t, flat(1220.0) + climb(300.0));
    let whole = cycle(t.unwrap(), 4.5, 0.85);
    assert!((whole - 12.274).abs() < 0.001, "{whole}");
    // 1,000 BCM an hour at 90 a load keeps 2.27 trucks busy.
    assert!((1000.0 / 90.0 * whole / 60.0 - 2.273).abs() < 0.001);
}

/// The way a haul goes over roads all open, with its travelling minutes.
fn route(roads: Vec<Road>, from: [f64; 3], to: [f64; 3]) -> (Route, f64) {
    let net = Network::new(roads).unwrap();
    let open = net.open(&vec![true; net.roads.len()]);
    let times = open.times(&speeds());
    let (a, b) = (net.access(from), net.access(to));
    (open.route(&times, (from, &a), (to, &b)).unwrap(), times.there_and_back(&a, &b).unwrap())
}

/// What each leg is on, its metres, how far it climbs, and its minutes loaded and empty, against those by hand.
fn legs(got: &[Leg], hand: &[(On, f64, f64, Option<f64>, Option<f64>)]) {
    let near = |a: Option<f64>, b: Option<f64>| a.is_some() == b.is_some() && a.zip(b).is_none_or(|(a, b)| (a - b).abs() < NEAR);
    assert!(got.len() == hand.len() && got.iter().zip(hand).all(|(g, h)| g.on == h.0 && (g.metres - h.1).abs() < NEAR && (g.rise() - h.2).abs() < NEAR && near(g.loaded, h.3) && near(g.empty, h.4)), "{got:#?}\nby hand {hand:?}");
}

/// The same haul leg by leg: the bench, the ramp, the level road above it, and the lift; back the way it came.
#[test]
fn the_plans_haul_leg_by_leg() {
    let ramp = road("Ramp", &[[0.0, 0.0, 0.0], [300.0, 0.0, 24.0], [500.0, 0.0, 24.0]]);
    let (r, whole) = route(vec![ramp], [0.0, -660.0, 0.0], [500.0, 360.0, 24.0]);
    let level = |m: f64| (Some(m * 0.06 / 32.0), Some(m * 0.06 / 40.0));
    let of = |on, m: f64, rise, (l, e)| (on, m, rise, l, e);
    legs(&r.there, &[of(On::Bench, 660.0, 0.0, level(660.0)), of(On::Road(0), 300.0, 24.0, (Some(18.0 / 14.0), Some(18.0 / 34.0))), of(On::Road(0), 200.0, 0.0, level(200.0)), of(On::Lift, 360.0, 0.0, level(360.0))]);
    assert!(r.back.is_empty() && (r.minutes() - whole).abs() < NEAR);
}

/// Loaded round the hill and empty back over it: the way there has no empty minutes, and the way back is up then down.
#[test]
fn a_haul_back_another_way_has_legs_of_its_own() {
    let over = road("Over", &[[0.0, 0.0, 0.0], [500.0, 0.0, 40.0], [1000.0, 0.0, 0.0]]);
    let round = Road { limit: Some(20.0), ..road("Round", &[[0.0, 0.0, 0.0], [500.0, 160.0, 0.0], [1000.0, 0.0, 0.0]]) };
    let (r, whole) = route(vec![over, round], [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
    let long = 2.0 * 500f64.hypot(160.0);
    legs(&r.there, &[(On::Road(1), long, 0.0, Some(long * 0.06 / 20.0), None)]);
    legs(&r.back, &[(On::Road(0), 500.0, 40.0, None, Some(30.0 / 26.0)), (On::Road(0), 500.0, -40.0, None, Some(30.0 / 34.0))]);
    assert!(r.back[0].points[0] == [1000.0, 0.0, 0.0] && (r.minutes() - whole).abs() < NEAR);
}

/// Over roads that climb, meet and stand apart, from many blocks to many dumps: the legs' minutes are the haul's, they run on
/// from the block to the tip and back, and their lengths are the points' own.
#[test]
fn every_haul_s_legs_add_up_to_it() {
    let net = Network::new(vec![
        road("Ramp", &[[0.0, 0.0, 0.0], [300.0, 50.0, 24.0], [900.0, 80.0, 30.0]]),
        Road { limit: Some(18.0), ..road("Round", &[[0.0, 0.0, 0.0], [200.0, 600.0, 6.0], [900.0, 80.0, 30.0]]) },
        Road { resistance: 2.0, ..road("Across", &[[150.0, 0.0, 12.0], [160.0, 500.0, 5.0]]) },
        road("Apart", &[[2000.0, 0.0, 0.0], [2600.0, 0.0, 30.0]]),
    ])
    .unwrap();
    let place = |i: usize, n: usize| [(i * n % 2700) as f64, (i * n * 7 % 700) as f64, (i * 13 % 34) as f64];
    let (mut found, mut apart) = (0, 0);
    for open in [[true; 4], [true, false, true, true], [false, true, true, false]] {
        let ways = net.open(&open);
        let times = ways.times(&speeds());
        for (from, to) in (0..60).flat_map(|i| (0..40).map(move |j| (place(i, 947), place(j, 1301)))) {
            let (a, b) = (net.access(from), net.access(to));
            let (r, whole) = match (ways.route(&times, (from, &a), (to, &b)), times.there_and_back(&a, &b)) {
                (Some(r), Some(m)) => (r, m),
                (None, None) => continue,
                x => panic!("{x:?}"),
            };
            found += 1;
            apart += usize::from(!r.back.is_empty());
            assert!((r.minutes() - whole).abs() < NEAR, "{} against {whole}: {r:#?}", r.minutes());
            for (legs, ends) in [(&r.there, [from, to]), (&r.back, [to, from])].into_iter().filter(|x| !x.0.is_empty()) {
                let near = |p: [f64; 3], q: [f64; 3]| plan(p, q) < 1e-6 && (p[2] - q[2]).abs() < 1e-6;
                // A block on the road has no bench, though the road may be up to a level's reach off its floor.
                let (first, last) = (legs[0].points[0], *legs[legs.len() - 1].points.last().unwrap());
                assert!(plan(first, ends[0]) < 1e-6 && plan(last, ends[1]) < 1e-6);
                assert!(legs.windows(2).all(|w| near(*w[0].points.last().unwrap(), w[1].points[0]) || w[0].points.len() > 2), "{legs:#?}");
                for l in legs {
                    let metres: f64 = l.points.windows(2).map(|w| plan(w[0], w[1])).sum();
                    assert!((metres - l.metres).abs() < 1e-6, "{metres} m of points: {l:?}");
                }
            }
        }
    }
    assert!(found > 1000 && apart > 20, "{found} hauls, {apart} back another way");
}

/// A bench meets a ramp where the ramp is at its level, though the road above it is nearer in plan.
#[test]
fn a_bench_meets_a_road_at_its_own_level() {
    let ramp = || road("Ramp", &[[0.0, 0.0, 0.0], [500.0, 0.0, 40.0]]);
    let net = Network::new(vec![ramp()]).unwrap();
    // Beside the top of it, 40 m down: the nearest it gets is where the ramp is 5 m up.
    let a = net.access([500.0, 100.0, 0.0]);
    assert!(a.len() == 1 && (a[0].t - 0.125).abs() < NEAR && (a[0].metres - 437.5f64.hypot(100.0)).abs() < NEAR, "{a:?}");
    assert!(net.access([0.0, 0.0, 60.0]).is_empty());
    assert_eq!(travel(vec![ramp()], [0.0, 0.0, 60.0], [0.0, 0.0, 0.0]), None);
}

/// A second road is taken where it's quicker, and not on the days it's shut.
#[test]
fn the_quickest_way_through_the_roads_open() {
    let long = road("Long", &[[0.0, 0.0, 0.0], [0.0, 1000.0, 0.0], [1000.0, 1000.0, 0.0], [1000.0, 0.0, 0.0]]);
    // Ends 5 m short of the long road at one end and on it at the other.
    let cut = road("Cut", &[[5.0, 500.0, 0.0], [1000.0, 500.0, 0.0]]);
    let net = Network::new(vec![long, cut]).unwrap();
    let (from, to) = ([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
    for (open, metres) in [([true, true], 2000.0), ([true, false], 3000.0)] {
        let o = net.open(&open);
        is(o.times(&speeds()).there_and_back(&net.access(from), &net.access(to)), flat(metres));
    }
    // What each is, whichever are open: the cut stops 5 m short of one side of the long road and ends on the other.
    assert_eq!(net.road_facts(), [(3000.0, 0.0, vec![1]), (995.0, 0.0, vec![0])]);
    let o = net.open(&[false, true]);
    assert!(net.access(from).len() == 2 && o.lot == [None, Some(1)]);
    is(o.times(&speeds()).there_and_back(&net.access([5.0, 500.0, 0.0]), &net.access([1000.0, 500.0, 0.0])), flat(995.0));
}

/// Roads that cross join at the crossing, unless one passes over the other.
#[test]
fn roads_that_cross_join_unless_one_passes_over() {
    let ew = || road("East west", &[[-500.0, 0.0, 0.0], [500.0, 0.0, 0.0]]);
    let ns = |z: f64| road("North south", &[[0.0, -500.0, z], [0.0, 500.0, z]]);
    is(travel(vec![ew(), ns(0.0)], [-500.0, 0.0, 0.0], [0.0, 500.0, 0.0]), flat(1000.0));
    assert_eq!(travel(vec![ew(), ns(12.0)], [-500.0, 0.0, 0.0], [0.0, 500.0, 12.0]), None);
}

/// A loaded truck goes the long flat way where the short one climbs; the way back is its own.
#[test]
fn there_and_back_may_go_different_ways() {
    let over = road("Over", &[[0.0, 0.0, 0.0], [500.0, 0.0, 40.0], [1000.0, 0.0, 0.0]]);
    let round = road("Round", &[[0.0, 0.0, 0.0], [500.0, 160.0, 0.0], [1000.0, 0.0, 0.0]]);
    let long = 2.0 * 500f64.hypot(160.0);
    // Over: 500 m up and 500 down. Loaded 3.39 minutes against 1.97 round; empty 2.04 against 1.57.
    is(travel(vec![over.clone(), round], [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]), flat(long));
    // Round five times as far empty only: a limit of 20 km/h makes it 3.15 each way, so loaded takes it and empty goes over.
    let slow = Road { limit: Some(20.0), ..road("Round", &[[0.0, 0.0, 0.0], [500.0, 160.0, 0.0], [1000.0, 0.0, 0.0]]) };
    let empty_over = 500.0 * 0.06 * (1.0 / 26.0 + 1.0 / 34.0);
    is(travel(vec![over, slow], [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]), long * 0.06 / 20.0 + empty_over);
}

/// A limit holds a truck back only where it would go faster; resistance slows it as so much more grade would.
#[test]
fn a_limit_and_a_soft_road() {
    let r = |limit, resistance| vec![Road { limit, resistance, ..road("Road", &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]) }];
    let ends = ([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
    is(travel(r(Some(35.0), 0.0), ends.0, ends.1), 60.0 / 32.0 + 60.0 / 35.0);
    // 4 % more is half way to 8 %: 23 km/h loaded, 33 empty.
    is(travel(r(None, 4.0), ends.0, ends.1), 60.0 / 23.0 + 60.0 / 33.0);
    // Past the steepest given, the steepest's.
    assert_eq!((speeds().at(12.0, true), speeds().at(-12.0, false)), (14.0, 34.0));
}

/// The quickest of many dumps from anywhere, worked out once, is the least of them one at a time, on roads that climb, a
/// lot of them apart from the rest.
#[test]
fn the_quickest_of_many_is_the_least_of_each() {
    let net = Network::new(vec![
        road("Ramp", &[[0.0, 0.0, 0.0], [300.0, 50.0, 24.0], [900.0, 80.0, 30.0]]),
        Road { limit: Some(18.0), ..road("Round", &[[0.0, 0.0, 0.0], [200.0, 600.0, 6.0], [900.0, 80.0, 30.0]]) },
        road("Apart", &[[2000.0, 0.0, 0.0], [2600.0, 0.0, 30.0]]),
    ])
    .unwrap();
    let at = |i: usize, n: usize| net.access([(i * n % 2700) as f64, (i * n * 7 % 700) as f64, (i * 13 % 34) as f64]);
    let dumps: Vec<_> = (0..60).map(|i| at(i, 1301)).collect();
    for open in [[true; 3], [true, false, true], [false, true, false]] {
        let times = net.open(&open).times(&speeds());
        let quickest = times.quickest(dumps.iter().map(Vec::as_slice));
        for from in (0..200).map(|i| at(i, 947)) {
            let each = dumps.iter().filter_map(|d| times.there_and_back(&from, d)).min_by(f64::total_cmp);
            let one = quickest.from(&from);
            assert!(each.is_some() == one.is_some() && each.zip(one).is_none_or(|(a, b)| (a - b).abs() < NEAR), "{one:?}, one at a time {each:?}");
        }
    }
}

#[test]
fn speeds_and_roads_that_cant_be_read_are_refused() {
    assert!(Speeds::new(vec![]).unwrap_err().contains("no truck speeds"));
    assert!(Speeds::new(vec![[0.0, 32.0, 0.0]]).unwrap_err().contains("above zero"));
    assert!(Speeds::new(vec![[8.0, 14.0, 26.0], [8.0, 15.0, 26.0]]).unwrap_err().contains("two speeds"));
    assert!(Network::new(vec![road("Dot", &[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]])]).unwrap_err().contains("Dot has no length"));
}

/// Timing, run by hand in release: 500 road points, 100,000 blocks and 10,000 dumps, a million picks.
#[test]
#[ignore = "timing"]
fn time_a_large_network() {
    use std::time::Instant;
    let roads: Vec<Road> = (0..25).map(|k| road(&format!("R{k}"), &(0..20).map(|i| [if k == 0 { 400.0 * f64::from(i) } else { 300.0 * f64::from(k) }, if k == 0 { 0.0 } else { 200.0 * f64::from(i) }, 0.0]).collect::<Vec<_>>())).collect();
    let at = Instant::now();
    let net = Network::new(roads).unwrap();
    let open = net.open(&[true; 25]);
    println!("joined {} places in {} us", net.places(), at.elapsed().as_micros());
    let at = Instant::now();
    let times = open.times(&speeds());
    println!("every way {} ms", at.elapsed().as_millis());
    let at = Instant::now();
    let place = |i: usize, n: usize| net.access([(i * 7919 % 7200) as f64, (i * n % 3800) as f64, 0.0]);
    let digs: Vec<_> = (0..100_000).map(|i| place(i, 104_729)).collect();
    let dumps: Vec<_> = (0..10_000).map(|i| place(i, 1_299_709)).collect();
    println!("110,000 places on the roads {} ms", at.elapsed().as_millis());
    let at = Instant::now();
    let quickest = times.quickest(dumps.iter().map(Vec::as_slice));
    let least: f64 = digs.iter().map(|d| quickest.from(d).unwrap()).sum();
    println!("the quickest dump of each block {} ms, {:.2} minutes each", at.elapsed().as_millis(), least / 1e5);
    let at = Instant::now();
    let sum: f64 = (0..1_000_000).map(|i| times.there_and_back(&digs[i % 100_000], &dumps[i * 31 % 10_000]).unwrap()).sum();
    println!("a million hauls {} ms, {:.2} minutes each", at.elapsed().as_millis(), sum / 1e6);
}
