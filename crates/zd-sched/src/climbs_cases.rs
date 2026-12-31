//! Hauls up a rolling ramp (0142, RR4), by hand. The small mine is two strips of three blocks and three benches of 10 m, blocks
//! 100 m long and strips 100 m wide, its top at RL 0 and strip 1's middle at 100 north. Its ramp goes down blocks 1 to 3. A road at
//! RL 0 runs south along 150 west to the dump, 900 south.
//!
//! A truck does 30 km/h loaded and 60 empty on the flat, so 0.3 minutes a 100 m there and back over the ground. Up a bench a block
//! it's 10 km/h and back down 30: 0.8 minutes. Down one loaded is 30 and back up it empty 20: 0.5. The road is held to 30 km/h, 0.4
//! minutes a 100 m. 3 more minutes are fixed. Minutes are held to a billionth.

use std::sync::Arc;

use zd_core::{Table, TableColumn};

use crate::climbs::Up;
use crate::dumps_cases::{dumped, holds};
use crate::hauls::{On, cycle};
use crate::ramps_cases::{ground, lines_table, whole};
use crate::roads::{Ground, RoadString};
use crate::trucks_cases::{Case, Ran};
use crate::way_out::{Pit, no_way_out};

const NEAR: f64 = 1e-9;

fn road(name: &str, points: &[[f64; 3]]) -> RoadString {
    RoadString { name: name.into(), closed: false, points: points.to_vec() }
}

/// EX1 on a made-up mine with a ramp, all its waste to a dump at the south end of the road.
fn mine(strips: usize, blocks: usize, benches: usize, ramps: &[(&str, &str, &str)]) -> Case {
    benched(strips, blocks, benches, 10.0, ramps)
}

/// The same with benches of a thickness.
fn benched(strips: usize, blocks: usize, benches: usize, thick: f64, ramps: &[(&str, &str, &str)]) -> Case {
    let mut t: Table = whole(strips, blocks, benches);
    let n = t.rows();
    t.columns.push(TableColumn::number("Scheduled\\Waste\\volume", "m³", vec![Some(1_000.0); n]));
    t.columns.push(TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![Some(0.0); n]));
    let strips = ground(&t, 100.0, &vec![thick; benches]);
    let words = t.level_words();
    let at = |l: usize, r: usize| words[l][r].parse::<f64>().unwrap();
    let middles = (0..n).map(|r| Some([at(1, r) * 100.0 - 50.0, at(0, r) * 100.0, at(2, r) * -thick])).collect();
    let mut c = dumped(&[], &[("1", "1", 1e7, 0.0)]);
    c.cycles = Vec::new();
    c.roads = vec![["Main", "", "", "30", ""]];
    c.speeds = vec![["", "-10", "30", "30"], ["", "0", "30", "60"], ["", "10", "10", "20"]];
    c.fixed = vec![["3", ""]];
    c.lines = Some(lines_table(benches, ramps, &[]));
    c.strips = Some(Arc::new(strips));
    c.ground = Some(Arc::new(Ground { strings: vec![road("Main", &[[-150.0, 5_000.0, 0.0], [-150.0, -900.0, 0.0]])], blocks: middles, dumps: vec![Some([-150.0, -900.0, 0.0])] }));
    c.scheduled = t;
    c
}

fn small() -> Case {
    mine(2, 3, 3, &[("West", "", "blocks 1 to 3")])
}

fn finished(r: &Ran) -> Vec<Option<f64>> {
    let mut out = vec![None; r.at.plan.tasks.len()];
    r.s.events.iter().for_each(|e| out[e.task] = Some(e.finish));
    out
}

/// The ways up from a task's block at a moment of a run that finished its tasks so.
fn up_at(r: &Ran, finished: &[Option<f64>], task: usize, at: f64) -> Option<Up> {
    let h = r.at.haulage.as_ref().unwrap();
    let mut pits = h.pits_of_run(&r.at.plan, finished)?;
    pits.on_to(at);
    h.up(0, &r.at.plan.tasks[task], Some(&pits))
}

fn task(r: &Ran, place: &str) -> usize {
    (0..r.at.plan.tasks.len()).find(|&t| r.at.plan.leaf_words(t) == place).unwrap_or_else(|| panic!("no {place}"))
}

/// Up the ramp and off the west end of the strip, over the south side of the pit from a bench down where that's quicker, and once
/// strip 2 has dug past it strip 1's ramp ground goes up strip 2's ramp: the ramp has rolled.
#[test]
fn a_load_goes_up_what_s_standing_and_the_ramp_rolls() {
    let r = small().run();
    holds(&r);
    let took = |place: &str| {
        let t = task(&r, place);
        r.s.events.iter().find(|e| e.task == t).unwrap().haul.unwrap().minutes - 3.0
    };
    let hand = [
        // Off the west end, 100 m over the ground and 1,000 m of road.
        ("1 › 1 › 1", 0.8 + 0.3 + 4.0),
        // Over the south side, 300 m of ground and 900 m of road: 5.3 against 5.4 by the west end.
        ("1 › 2 › 1", 0.8 + 0.9 + 3.6),
        // Up a block to block 1, then off the west end.
        ("1 › 2 › 2", 1.6 + 0.3 + 4.0),
        // Off the east end and 500 m back over the ground.
        ("1 › 3 › 1", 0.8 + 1.5 + 4.0),
        // Level to block 2, and up two.
        ("1 › 3 › 2", 0.3 + 1.6 + 0.3 + 4.0),
        // The whole ramp.
        ("1 › 3 › 3", 2.4 + 0.3 + 4.0),
        // Strip 2 across to strip 1's block 1 on the level, as the road is nearer from there.
        ("2 › 1 › 1", 0.3 + 0.8 + 0.3 + 4.0),
        // Ramp ground, under strip 1's old ramp: across and up to strip 2's, and off its west end.
        ("1 › 1 › 2", 0.8 + 0.8 + 0.3 + 4.4),
    ];
    for (place, minutes) in hand {
        assert!((took(place) - minutes).abs() < NEAR, "{place}: {}, by hand {minutes}", took(place));
    }
}

/// The whole ramp's way, leg by leg, comes to its cycle; and coming back another way it goes down the ramp empty.
#[test]
fn the_ramp_is_a_leg_of_the_way() {
    let c = small();
    let r = c.run();
    let t = task(&r, "1 › 3 › 3");
    let e = r.s.events.iter().find(|e| e.task == t).unwrap();
    let h = r.at.haulage.as_ref().unwrap().hauls.as_ref().unwrap();
    let day = r.at.line.at(e.start).date();
    let up = up_at(&r, &finished(&r), t, e.start);
    let way = h.route(0, day, r.at.plan.tasks[t].row, 0, up.as_ref()).unwrap();
    let legs: Vec<_> = way.there.iter().map(|l| (l.on, l.metres, l.rise(), l.points.len())).collect();
    assert_eq!(legs, [(On::Ramp, 300.0, 30.0, 4), (On::Ground, 100.0, 0.0, 2), (On::Road(0), 1000.0, 0.0, 2)]);
    assert!((way.there[0].loaded.unwrap() - 1.8).abs() < NEAR && (way.there[0].empty.unwrap() - 0.6).abs() < NEAR);
    assert!(way.back.is_empty() && (cycle(way.minutes(), 3.0, 1.0) - e.haul.unwrap().minutes).abs() < NEAR);

    // A steep short road up from the first one to the dump, quicker only empty: back another way, and down the ramp after it.
    let mut c = c;
    let g = Arc::make_mut(c.ground.as_mut().unwrap());
    g.strings = vec![road("Hill", &[[-150.0, 5_000.0, 0.0], [-150.0, 100.0, 0.0], [-150.0, -400.0, 50.0], [-150.0, -900.0, 0.0]]), road("Round", &[[-150.0, 100.0, 0.0], [-750.0, 100.0, 0.0], [-750.0, -900.0, 0.0], [-150.0, -900.0, 0.0]])];
    c.roads = vec![["Hill", "", "", "", ""], ["Round", "", "", "", ""]];
    c.speeds = vec![["", "-10", "30", "60"], ["", "0", "60", "60"], ["", "10", "5", "60"]];
    let r = c.run();
    let e = r.s.events.iter().find(|e| e.task == t).unwrap();
    let up = up_at(&r, &finished(&r), t, e.start);
    let h = r.at.haulage.as_ref().unwrap().hauls.as_ref().unwrap();
    let way = h.route(0, day, r.at.plan.tasks[t].row, 0, up.as_ref()).unwrap();
    let last = way.back.last().unwrap();
    assert_eq!((last.on, last.metres, last.rise(), last.loaded), (On::Ramp, 300.0, -30.0, None));
    assert!((last.empty.unwrap() - 0.3).abs() < NEAR && way.there[0].empty.is_none());
    assert_eq!((last.points[0], last.points[3]), (way.there[0].points[3], way.there[0].points[0]));
    assert!((cycle(way.minutes(), 3.0, 1.0) - e.haul.unwrap().minutes).abs() < NEAR);
}

/// Block 3 dug to its floor with nothing dug beside it is a hole 30 m deep: lifted 300 m at 10 %, then 400 m of ground and 1,000 m
/// of road. A road drawn to its floor is taken in place of that, and of a ramp, where it's quicker.
#[test]
fn a_block_with_no_way_out_is_lifted_and_a_drawn_road_still_counts() {
    let r = small().run();
    let t = task(&r, "1 › 3 › 3");
    let mut only = vec![None; r.at.plan.tasks.len()];
    ["1 › 3 › 1", "1 › 3 › 2"].iter().for_each(|p| only[task(&r, p)] = Some(1.0));
    let up = up_at(&r, &only, t, 2.0).unwrap();
    assert!(up.iter().all(|x| x.lifted));
    let h = r.at.haulage.as_ref().unwrap();
    let got = h.minutes_to(0, &r.at.plan.tasks[t], 2.0, 0, Some(&up)).unwrap();
    assert!((got - (3.0 + 2.4 + 1.2 + 4.0)).abs() < NEAR, "{got}");
    let way = h.hauls.as_ref().unwrap().route(0, r.at.line.start, r.at.plan.tasks[t].row, 0, Some(&up)).unwrap();
    assert_eq!((way.there[0].on, way.there[0].metres, way.there[0].rise()), (On::Lifted, 300.0, 30.0));

    let mut c = small();
    Arc::make_mut(c.ground.as_mut().unwrap()).strings.push(road("Floor", &[[250.0, 100.0, -30.0], [-150.0, -900.0, 0.0]]));
    c.roads.push(["Floor", "", "", "", ""]);
    let r = c.run();
    let long = 400.0f64.hypot(1000.0);
    let grade = 3000.0 / long;
    let hand = long * 0.06 * (1.0 / (30.0 - 2.0 * grade) + 1.0 / (60.0 - 3.0 * grade));
    let e = r.s.events.iter().find(|e| e.task == t).unwrap();
    assert!((e.haul.unwrap().minutes - 3.0 - hand).abs() < NEAR);
}

/// The check says loads go up the ramps, and warns where no road comes to the top of one: then a road at the block's own level is
/// all there is, as with no ramp.
#[test]
fn a_ramp_no_road_comes_to_is_said() {
    let said = |c: &Case| {
        let check = c.check();
        let l = check.lines.iter().find(|l| l.title == "Roads and worked-out cycle times").unwrap();
        (l.ok, l.said.clone())
    };
    let c = small();
    assert_eq!(said(&c), (true, "1 road, 5.9 km. Loads also go up the rolling ramps, then over the ground to a road at that level. They take every block of waste to a dump.".into()));
    let mut low = c.clone();
    let g = Arc::make_mut(low.ground.as_mut().unwrap());
    g.strings[0].points.iter_mut().for_each(|p| p[2] = -30.0);
    g.dumps = vec![Some([-150.0, -900.0, -30.0])];
    let (ok, words) = said(&low);
    assert!(!ok && words.contains("No road comes to the top of the pit with a rolling ramp, so nothing is hauled up it."), "{words}");
}

/// Strips 50 m apart: over the south side is 10 m up in 50, twice the ramp's grade, so it takes 100 m of road like any other bench, 0.8
/// minutes and not 0.4. That's 5.3 minutes from block 2, and by block 1's top and the west end it's 5.2.
#[test]
fn a_step_steeper_than_the_ramp_takes_the_road_its_grade_needs() {
    let mut c = small();
    Arc::make_mut(c.ground.as_mut().unwrap()).blocks.iter_mut().for_each(|b| b.as_mut().unwrap()[1] /= 2.0);
    let r = c.run();
    let t = task(&r, "1 › 2 › 1");
    let up = up_at(&r, &vec![None; r.at.plan.tasks.len()], t, 0.0).unwrap();
    let h = r.at.haulage.as_ref().unwrap();
    let got = h.minutes_to(0, &r.at.plan.tasks[t], 0.0, 0, Some(&up)).unwrap() - 3.0;
    assert!((got - (0.8 + 0.6 + 3.8)).abs() < NEAR, "{got}");
    assert!(up.iter().all(|x| x.minutes > 0.8 - NEAR), "{up:?}");
}

/// The surface falls 6 m a block to the east, so the road at RL 0 only comes to block 1, one at RL -16 only to block 3 and none to block
/// 2. The first piece of block 1 gets to that one too: up 4 m to block 2's top, on down 6 m to block 3's, 200 m over the ground and 1,000 m
/// of road.
#[test]
fn a_way_goes_on_over_the_ground_to_a_road_that_comes_to_part_of_the_top() {
    let mut c = small();
    let words = c.scheduled.level_words();
    let falls = |r: usize| 6.0 * (words[1][r].parse::<f64>().unwrap() - 1.0);
    let strips = Arc::make_mut(c.strips.as_mut().unwrap());
    strips.leaves.iter_mut().enumerate().for_each(|(r, l)| {
        let l = l.as_mut().unwrap();
        (l.top, l.floor) = (l.top - falls(r), l.floor - falls(r));
    });
    let g = Arc::make_mut(c.ground.as_mut().unwrap());
    g.blocks.iter_mut().enumerate().for_each(|(r, b)| b.as_mut().unwrap()[2] -= falls(r));
    g.strings.push(road("East", &[[450.0, 5_000.0, -16.0], [450.0, -900.0, -16.0]]));
    g.dumps.push(Some([450.0, -900.0, -16.0]));
    c.roads.push(["East", "", "", "30", ""]);
    c.dumps = dumped(&[], &[("1", "1", 1e7, 0.0), ("1", "2", 1e7, 0.0)]).dumps;
    let r = c.run();
    let t = task(&r, "1 › 1 › 1");
    let h = r.at.haulage.as_ref().unwrap();
    let up = up_at(&r, &vec![None; r.at.plan.tasks.len()], t, 0.0);
    let to = |dump: usize| h.minutes_to(0, &r.at.plan.tasks[t], 0.0, dump, up.as_ref()).unwrap() - 3.0;
    // 22 km/h up 4 % and 48 back down it, 30 down 6 % and 36 back up.
    let over = 6.0 / 22.0 + 6.0 / 48.0 + 6.0 / 30.0 + 6.0 / 36.0;
    assert!((to(0) - (0.8 + 0.3 + 4.0)).abs() < NEAR, "{}", to(0));
    assert!((to(1) - (over + 0.6 + 4.0)).abs() < NEAR, "{} against {}", to(1), over + 4.6);
}

/// On a bigger mine with a ramp each way of a block part way along, every load's cycle is the one its way comes to with the pits
/// dug again from the run's own dates; and its ways up are those a search of every way there is comes to.
#[test]
fn every_load_of_a_run_is_worked_out_again_the_same() {
    let r = mine(4, 9, 4, &[("Mid", "", "from block 4 east, at 10 %")]).run();
    let (plan, haulage) = (&r.at.plan, r.at.haulage.as_ref().unwrap());
    let hauls = haulage.hauls.as_ref().unwrap();
    let done = finished(&r);
    assert!(r.s.events.len() > 100, "{}", r.s.events.len());
    let stuck = no_way_out(&plan.ramps, &plan.dug(|t| r.s.events.iter().find(|e| e.task == t).map(|e| [e.start, e.finish])));
    let (mut ways, mut lifted, mut sunk) = (0, 0, 0);
    for e in &r.s.events {
        let up = up_at(&r, &done, e.task, e.start);
        let row = plan.tasks[e.task].row;
        let way = hauls.route(0, r.at.line.at(e.start).date(), row, 0, up.as_ref()).unwrap();
        let used = e.haul.unwrap().minutes;
        assert!((cycle(way.minutes(), 3.0, 1.0) - used).abs() < NEAR, "{}: {} and {used}", plan.leaf_words(e.task), cycle(way.minutes(), 3.0, 1.0));
        ways += usize::from(way.there[0].on == On::Ramp);
        // From under it; or else out of its own cut, a bench at 10 %, and on from the floor it's dug from.
        let under = least_of_every_way(&r, &done, row, e.start, true);
        let every = if under.is_finite() { under } else { 0.8 + least_of_every_way(&r, &done, row, e.start, false) };
        sunk += usize::from(under.is_infinite() && every.is_finite());
        if way.there[0].on == On::Lifted {
            assert!(every.is_infinite() && stuck.contains(&row), "{}", plan.leaf_words(e.task));
            lifted += 1;
            continue;
        }
        assert!((every - (used - 3.0)).abs() < NEAR, "{}: {} against {every}", plan.leaf_words(e.task), used - 3.0);
    }
    assert_eq!(ways + lifted, r.s.events.len());
    assert!(ways > 90 && lifted > 0 && sunk > 0, "{ways} went up a ramp, {sunk} of them out of a cut of their own, {lifted} had no way out");
}

/// The least minutes from a piece to the dump by trying every stretch between two blocks over and over till none helps, and every
/// way out that gives: from under the piece, or from the floor its block is dug to.
fn least_of_every_way(r: &Ran, done: &[Option<f64>], row: usize, at: f64, under: bool) -> f64 {
    let plan = &r.at.plan;
    let mut pit = Pit::new(&plan.ramps.pits[0]);
    let dug = plan.dug(|t| done[t].map(|f| [0.0, f]));
    let (mut block, mut piece) = (0, 0);
    for b in 0..pit.blocks.len() {
        for i in 0..pit.blocks[b].leaves.len() {
            let leaf = pit.blocks[b].leaves[i] as usize;
            if leaf == row {
                (block, piece) = (b, i);
            }
            if dug[leaf].is_some_and(|d| d[1] <= at) {
                pit.dig(b, i);
            }
        }
    }
    let floor = |b: usize| if b == block && under { pit.floor_under(b, piece) } else { pit.floor(b) };
    let level = |b: usize| -10.0 * if b == block && under { piece + 1 } else { pit.gone(b) } as f64;
    let blocks = pit.blocks.len() / plan.ramps.pits[0].len();
    let place = |b: usize| [(b % blocks) as f64 * 100.0 + 50.0, (b / blocks) as f64 * 100.0 + 100.0];
    let step = |rise: f64| if rise > 0.0 { 0.8 } else if rise < 0.0 { 0.5 } else { 0.3 };
    let mut far = vec![f64::INFINITY; pit.blocks.len()];
    far[block] = 0.0;
    loop {
        let mut better = false;
        for a in 0..far.len() {
            for &n in pit.next(a) {
                let b = n.block as usize;
                if Pit::goes_from(floor(a), floor(b), n) && far[a] + step(level(b) - level(a)) < far[b] - 1e-12 {
                    far[b] = far[a] + step(level(b) - level(a));
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    // Over the ground to the road and down it.
    let on = |x: f64, y: f64| (x + 150.0) * 0.003 + (y + 900.0) * 0.004;
    let mut least = f64::INFINITY;
    for b in (0..far.len()).filter(|&b| pit.out_at(b, floor(b))) {
        let [x, y] = place(b);
        let m = if floor(b).is_ground() {
            on(x, y)
        } else {
            let [bx, by] = place(pit.before(b).unwrap());
            0.8 + on(2.0 * x - bx, 2.0 * y - by)
        };
        least = least.min(far[b] + m);
    }
    least
}

/// How long a check and a run take on 140,000 pieces, 50 strips of 40 blocks and 70 benches of 2 m, ten diggers' waste hauled to 10,000 dump
/// blocks by 510 road points: with a 10 % ramp in every strip, the same with typed times, and with no lines at all.
#[test]
#[ignore = "a timing"]
fn timing_hauls_up_a_ramp_at_the_large_mine_s_size() {
    use zd_core::TableLevel;
    const EX: [&str; 10] = ["EX1", "EX2", "EX3", "EX4", "EX5", "EX6", "EX7", "EX8", "EX9", "EX10"];
    let words = |f: &dyn Fn(usize) -> usize| (0..10_000).map(|i| Some((f(i) + 1).to_string())).collect::<Vec<_>>();
    let mut dumps = Table {
        columns: vec![TableColumn::text("Strip", words(&|i| i / 100)), TableColumn::text("Block", words(&|i| i / 10 % 10)), TableColumn::text("Lift", words(&|i| i % 10)), TableColumn::number("room", "m³", vec![Some(185_000.0); 10_000])],
        ..Table::default()
    };
    dumps.start_levels(vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::new("Lift")]);
    let mut c = benched(50, 40, 70, 2.0, &[("West", "", "from block 5 east, at 10 %")]);
    c.units = EX.iter().map(|u| [*u, "", "", ""]).collect();
    c.rates = EX.iter().map(|u| [*u, "Waste dig", "", "3000"]).collect();
    c.share = crate::trucks::TruckShare::Soonest;
    c.dumps = Some(dumps);
    c.tips = vec![["", "", "", "", "", "", ""]];
    c.releases = Vec::new();
    c.trucks = vec![["Trucks", "", "400", "", "100", "100"]];
    let g = Arc::make_mut(c.ground.as_mut().unwrap());
    g.strings = vec![road("Main", &(0..510).map(|k| [-150.0, 5_200.0 - 15.0 * k as f64, 0.0]).collect::<Vec<_>>())];
    g.dumps = (0..10_000).map(|i| Some([-400.0 - (i / 10 % 10) as f64 * 100.0, (i / 100) as f64 * 50.0, (i % 10) as f64 * 10.0])).collect();
    c.roads = vec![["Main", "", "", "", ""]];
    let mut none = c.clone();
    none.lines = None;
    // Without a ramp the roads only meet what's at their level, so they go to every block's.
    let g = Arc::make_mut(none.ground.as_mut().unwrap());
    g.blocks.iter_mut().flatten().for_each(|b| b[2] = 0.0);
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    // The ramp's own share of the check, with nothing hauled up it.
    let mut typed = c.clone();
    (typed.roads, typed.speeds, typed.ground) = (Vec::new(), Vec::new(), None);
    (typed.cycles, typed.cycle_dumps) = (vec![["", "", "", "", "", "18"]], vec![""]);
    for (what, c) in [("no ramp", &none), ("a ramp, times typed", &typed), ("a ramp", &c)] {
        let t = std::time::Instant::now();
        let read = c.check();
        assert!(read.ready(), "{}", read.refusal());
        let checked = ms(t);
        let at = read.prepared.unwrap();
        let t = std::time::Instant::now();
        let s = crate::sequence::sequence_with(&at.plan, &at.reach, &at.clocks, &at.line, at.haulage.as_deref(), true, at.dumps.as_deref());
        println!("{what}: {} tasks, {} pieces, {} left, checked in {checked:.0} ms, run in {:.0} ms", at.plan.tasks.len(), s.events.len(), s.undone.len(), ms(t));
    }
}
