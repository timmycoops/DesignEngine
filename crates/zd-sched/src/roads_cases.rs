//! Cycle times worked out from the roads and used in a run (decision 0139, DH3), by hand. The roads are flat: 30 km/h loaded and
//! 60 empty is 3 minutes a kilometre there and back, and 3 more are fixed. EX1 digs 1,000 BCM/h and a truck carries 100, so 6
//! minutes keep one truck busy.
//!
//! Hours are held to a billionth of an hour, and minutes too.

use std::sync::Arc;

use crate::dumps::{RanDumps, Sent, Shut, Unused};
use crate::dumps_cases::{are, dumped, holds};
use crate::roads::{Ground, RoadString};
use crate::trucks_cases::{Case, Ran};

const NEAR: f64 = 1e-9;

fn string(name: &str, points: &[[f64; 3]]) -> RoadString {
    RoadString { name: name.into(), closed: false, points: points.to_vec() }
}

/// Places along the road at so many metres.
fn along(at: &[f64]) -> Vec<Option<[f64; 3]>> {
    at.iter().map(|x| Some([*x, 0.0, 0.0])).collect()
}

/// EX1 on strips of waste at the start of a 10 km road, with dump strips along it, each one lift of 10,000 m³ or 8,000 BCM.
fn hauled(waste: &[f64], dumps: &[(&'static str, f64)]) -> Case {
    let blocks: Vec<(&str, &str, f64, f64)> = dumps.iter().map(|d| (d.0, "1", 10_000.0, 0.0)).collect();
    let mut c = dumped(waste, &blocks);
    c.cycles = Vec::new();
    c.roads = vec![["Main", "", "", "", ""]];
    c.speeds = vec![["", "0", "30", "60"]];
    c.fixed = vec![["3", ""]];
    let ground = Ground { strings: vec![string("Main", &[[0.0, 0.0, 0.0], [10_000.0, 0.0, 0.0]])], blocks: along(&vec![0.0; waste.len()]), dumps: along(&dumps.iter().map(|d| d.1).collect::<Vec<_>>()) };
    c.ground = Some(Arc::new(ground));
    c
}

/// Each piece's minutes, whether they were typed, and its trucks.
fn cycles(r: &Ran) -> Vec<(f64, Option<usize>, f64)> {
    r.s.events.iter().map(|e| e.haul.map(|h| (h.minutes, h.row, h.trucks)).expect("on trucks")).collect()
}

fn took(r: &Ran, hand: &[(f64, Option<usize>, f64)]) {
    let got = cycles(r);
    assert!(got.len() == hand.len() && got.iter().zip(hand).all(|(g, h)| (g.0 - h.0).abs() < NEAR && g.1 == h.1 && (g.2 - h.2).abs() < NEAR), "{got:?}\nby hand {hand:?}");
}

fn roads_line(c: &Case) -> (bool, String) {
    let check = c.check();
    let l = check.lines.iter().find(|l| l.title == "Roads and worked-out cycle times").unwrap_or_else(|| panic!("{:#?}", check.lines));
    (l.ok, l.said.clone())
}

/// Strip 1 is 3 km away and strip 2 one: 6 minutes and a truck to the near one till it's full, then 12 and two. A typed time
/// wins: 2 minutes to strip 1 puts it first.
#[test]
fn the_nearest_by_road_is_first_and_a_typed_time_wins() {
    let mut c = hauled(&[12_000.0], &[("1", 3000.0), ("2", 1000.0)]);
    let r = c.run();
    are(&r, &[("1", "2 › 1", 0.0, 8.0, 8_000.0, 0.0), ("1", "1 › 1", 8.0, 12.0, 4_000.0, 0.0)]);
    took(&r, &[(6.0, None, 1.0), (12.0, None, 2.0)]);
    holds(&r);
    let columns = crate::trucks::truck_columns(r.at.haulage.as_ref().unwrap(), &r.s.events);
    let by = columns.iter().find(|c| c.name == crate::trucks::CYCLE_BY).unwrap();
    assert_eq!(by.values, zd_core::ColumnValues::Text(vec![Some("Roads".into()); 2]));
    let h = r.at.haulage.as_ref().unwrap();
    assert!((h.loading(&r.at.plan, &r.at.reach)[0].minutes.unwrap() - 6.0).abs() < NEAR);
    assert_eq!(roads_line(&c), (true, "1 road, joined at 2 places. They take every block of waste to a dump.".into()));

    c.cycles = vec![["", "", "", "", "", "2"]];
    c.cycle_dumps = vec!["strip: 1"];
    let r = c.run();
    are(&r, &[("1", "1 › 1", 0.0, 8.0, 8_000.0, 0.0), ("1", "2 › 1", 8.0, 12.0, 4_000.0, 0.0)]);
    took(&r, &[(2.0, Some(1), 1.0 / 3.0), (6.0, None, 1.0)]);
    assert!((r.at.haulage.as_ref().unwrap().loading(&r.at.plan, &r.at.reach)[0].minutes.unwrap() - 2.0).abs() < NEAR);
    // A factor of 0.75: 8 minutes to the near one, and the typed one as it's typed.
    c.fixed = vec![["3", "0.75"]];
    took(&c.run(), &[(2.0, Some(1), 1.0 / 3.0), (8.0, None, 4.0 / 3.0)]);
}

/// One truck: all it needs to the near dump, half of what it needs to the far one, so the last 4,000 BCM take 8 h.
#[test]
fn a_longer_haul_slows_a_digger_short_of_trucks() {
    let mut c = hauled(&[12_000.0], &[("1", 3000.0), ("2", 1000.0)]);
    c.trucks = vec![["Trucks", "", "1", "", "100", "100"]];
    c.limit = true;
    for share in crate::trucks::TruckShare::ALL {
        c.share = share;
        let r = c.run();
        are(&r, &[("1", "2 › 1", 0.0, 8.0, 8_000.0, 0.0), ("1", "1 › 1", 8.0, 16.0, 4_000.0, 0.0)]);
        assert!((r.s.events[1].waited - 4.0).abs() < NEAR);
        holds(&r);
    }
}

/// A road that opens on 3 January is 48 h of standing; one that shuts after the 1st sends the second strip the long way, 5 km
/// for 1.
#[test]
fn a_road_opens_and_shuts_by_its_dates() {
    let mut c = hauled(&[4_000.0], &[("1", 1000.0)]);
    c.roads = vec![["Main", "2027-01-03", "", "", ""]];
    let r = c.run();
    are(&r, &[("1", "1 › 1", 48.0, 52.0, 4_000.0, 48.0)]);
    holds(&r);
    let (ok, said) = roads_line(&c);
    assert!(ok && said.contains("changes on 1 day, first 2027-01-03") && said.contains("None is open on the first day"), "{said}");

    let mut c = hauled(&[30_000.0, 4_000.0], &[("1", 1000.0)]);
    c.dumps = Some(crate::dumps_cases::dumps(&[("1", "1", 100_000.0, 0.0)]));
    c.roads = vec![["short", "", "2027-01-01", "", ""], ["LONG", "", "", "", ""]];
    let ground = Ground {
        strings: vec![string("Short", &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]), string("Long", &[[0.0, 0.0, 0.0], [0.0, 2000.0, 0.0], [1000.0, 2000.0, 0.0], [1000.0, 0.0, 0.0]])],
        blocks: along(&[0.0, 0.0]),
        dumps: along(&[1000.0]),
    };
    c.ground = Some(Arc::new(ground));
    // The first strip starts on the 1st and keeps its time till it's dug.
    took(&c.run(), &[(6.0, None, 1.0), (18.0, None, 3.0)]);
}

/// Strip 1 stands 40 m over the road, so no road comes to it: its load goes by the next line, and why it wasn't used is said.
/// A digger that loads no trucks may still use it.
#[test]
fn a_dump_with_no_road_isnt_used_by_trucks() {
    let mut c = hauled(&[4_000.0], &[("1", 1000.0), ("2", 2000.0)]);
    let mut ground = (**c.ground.as_ref().unwrap()).clone();
    ground.dumps[0] = Some([1000.0, 0.0, 40.0]);
    c.ground = Some(Arc::new(ground));
    c.tips = vec![["", "", "strip: 1", "", "", "", ""], ["", "", "strip: 2", "", "", "", ""]];
    let r = c.run();
    are(&r, &[("1", "2 › 1", 0.0, 4.0, 4_000.0, 0.0)]);
    took(&r, &[(9.0, None, 1.5)]);
    assert_eq!(r.s.fills.iter().map(|f| f.unused).collect::<Vec<_>>(), [Some(Unused::NoRoad), None]);
    holds(&r);
    let (ok, said) = roads_line(&c);
    assert!(!ok && said.contains("No road comes to 1 dump block: 1 › 1.") && !said.contains("waste task"), "{said}");
    let d = r.at.dumps.as_ref().unwrap();
    let ran = RanDumps { finished: vec![None; r.at.plan.tasks.len()], full: vec![None; 2] };
    let shut: Vec<_> = d.choices(&r.at.plan, r.at.haulage.as_deref(), &ran, &[0.0; 2], Sent { unit: 0, task: 0, at: 0.0 }).into_iter().map(|c| (c.minutes.is_some(), c.shut)).collect();
    assert_eq!(shut, [(false, Some(Shut::NoRoad)), (true, None)]);

    c.units[0] = ["EX1", "none", "", ""];
    are(&c.run(), &[("1", "1 › 1", 0.0, 4.0, 4_000.0, 0.0)]);

    // With nowhere else to go it's left, and said before and after.
    c.units[0] = ["EX1", "", "", ""];
    c.tips = vec![["", "", "strip: 1", "", "", "", ""]];
    let (ok, said) = roads_line(&c);
    assert!(!ok && said.contains("No road takes 1 waste task to any dump it may go to: strip: 1"), "{said}");
    let r = c.run();
    assert!(r.s.events.is_empty() && r.s.undone == [0] && r.s.nowhere == [0]);
}

/// Coal isn't tipped at a dump, so its times are typed: with none, a limited run is refused and one with no limit goes by the roads
/// all the same.
#[test]
fn what_isnt_tipped_still_needs_a_typed_time() {
    let mut c = hauled(&[12_000.0], &[("1", 3000.0), ("2", 1000.0)]);
    c.scheduled = crate::trucks_cases::strips(&[(12_000.0, 1_000.0)]);
    let r = c.run();
    assert_eq!(r.s.events.iter().filter(|e| e.haul.is_some()).count(), 2);
    assert_eq!(r.s.events[0].tip.unwrap().block, 1);
    c.limit = true;
    assert!(c.refused().contains("Coal dig: 1 task with no cycle time"), "{}", c.refused());
    c.cycles = vec![["", "Coal dig", "", "", "", "24"]];
    took(&c.run(), &[(6.0, None, 1.0), (12.0, None, 2.0), (24.0, Some(1), 2.0)]);
}

/// A pit of strips along a road with a spur, two diggers short of trucks, a road that changes and lifts that wait for the one
/// below, the spur up 20 m to a dump the main road is too low for: everything adds up, and each load's minutes are those of its way measured by hand.
#[test]
fn a_pit_hauled_by_road_adds_up() {
    let waste: Vec<f64> = (0..10).map(|i| 6_000.0 + 1_500.0 * f64::from(i % 4)).collect();
    let mut c = hauled(&waste, &[]);
    let lifts: Vec<(&str, &str, f64, f64)> = ["1", "2", "3"].iter().flat_map(|s| ["1", "2"].map(|l| (*s, l, 20_000.0, 0.0))).collect();
    c.dumps = Some(crate::dumps_cases::dumps(&lifts));
    let place = |s: usize| [[4000.0, 0.0, 0.0], [6000.0, 0.0, 0.0], [2000.0, 1500.0, 20.0]][s];
    let ground = Ground {
        strings: vec![string("Main", &[[0.0, 0.0, 0.0], [10_000.0, 0.0, 0.0]]), string("Spur", &[[2000.0, 0.0, 0.0], [2000.0, 1500.0, 20.0]])],
        blocks: along(&(0..10).map(|i| 200.0 * f64::from(i)).collect::<Vec<_>>()),
        dumps: (0..6).map(|b| Some(place(b / 2))).collect(),
    };
    c.ground = Some(Arc::new(ground));
    // The spur opens on the 3rd.
    c.roads = vec![["Main", "", "", "", ""], ["Spur", "2027-01-03", "", "", ""]];
    c.units[1] = ["EX2", "", "", ""];
    c.rates = vec![["EX1", "Waste dig", "", "1000"], ["EX2", "Waste dig", "", "600"]];
    c.loads = ["waste", "coal"];
    c.trucks = vec![["Trucks", "", "3", "", "100", "100"]];
    c.limit = true;
    for share in crate::trucks::TruckShare::ALL {
        c.share = share;
        let r = c.run();
        holds(&r);
        assert!(r.s.undone.is_empty());
        let mut spur = 0;
        for e in &r.s.events {
            let from = 200.0 * r.at.plan.tasks[e.task].row as f64;
            let to = place(e.tip.unwrap().block / 2);
            assert!(to[1] == 0.0 || e.start >= 48.0 - NEAR, "the spur isn't open");
            spur += usize::from(to[1] > 0.0);
            let km = ((to[0] - from).abs() + to[1]) / 1000.0;
            assert!((e.haul.unwrap().minutes - (3.0 + 3.0 * km)).abs() < NEAR);
        }
        assert!(spur > 0, "the spur's used once it's open");
    }
}

#[test]
fn tables_that_cant_be_read_are_refused() {
    let c = || hauled(&[4_000.0], &[("1", 1000.0)]);
    let with = |change: &dyn Fn(&mut Case)| {
        let mut c = c();
        change(&mut c);
        c.refused()
    };
    let says = |got: String, want: &str| assert!(got.contains(want), "{got}\nwanted {want}");
    says(with(&|c| c.roads[0][0] = "Mian"), "roads row 1: the project has no string called Mian");
    says(with(&|c| c.roads.push(["main", "2027-03-01", "", "", ""])), "roads row 2: main is open on the same days on row 1");
    says(with(&|c| c.roads[0][3] = "0"), "roads row 1: limit is");
    says(with(&|c| c.roads[0] = ["Main", "2027-03-01", "2027-02-01", "", ""]), "2027-02-01 is before 2027-03-01");
    says(with(&|c| c.speeds.push(["", "0", "20", "40"])), "truck speeds: the grade 0 % has two speeds");
    says(with(&|c| c.speeds[0][0] = "Bigs"), "truck speeds row 1: Bigs isn't a fleet of the trucks");
    says(with(&|c| c.speeds[0][2] = ""), "truck speeds row 1: loaded is \"\", a number");
    says(with(&|c| {
        let mut g = (**c.ground.as_ref().unwrap()).clone();
        g.strings.push(g.strings[0].clone());
        c.ground = Some(Arc::new(g));
    }), "more than one string called Main");
    // The trucks' own only stop a run they limit.
    let mut t = c();
    (t.limit, t.fixed) = (true, vec![["", "0.85"]]);
    says(t.refused(), "the fleet Trucks has truck speeds and no fixed minutes");
    t.fixed = vec![["3", "85"]];
    says(t.refused(), "trucks row 1: site factor is");
    // Roads and no speeds: nothing's worked out, and it's said.
    let mut t = c();
    t.speeds.clear();
    t.cycles = vec![["", "", "", "", "", "30"]];
    assert_eq!(roads_line(&t), (false, "It has roads and no truck speeds, so no cycle time is worked out.".into()));
    assert!(t.check().ready());
}
