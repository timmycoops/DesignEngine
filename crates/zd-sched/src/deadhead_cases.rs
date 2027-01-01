//! Deadheads on a unit's path (decision 0141), each case worked out by hand. From 1 January 2027, round the clock unless it
//! says otherwise, so a clock hour is an operating hour. `strip_table` leaves hold 10,000 m³ of waste, 10 h at 1,000 m³/h;
//! waste only, the three rules a schedule has without a dependencies table: L after U in a block, a block after the one
//! before it along the strip on the same seam. Hours are exact.

use crate::assign::Assign;
use crate::calendar::tests::{day, row};
use crate::calendar::{Calendar, Timeline, UnitClock};
use crate::inputs::tests::{table, text};
use crate::inputs::{Fleet, RateOf, RateRow, Unit};
use crate::paths::{Reach, deadheads_from_table, paths_from_table};
use crate::periods::deadhead_hours;
use crate::sequence::tests::round_the_clock;
use crate::sequence::{HeldAt, Sequenced, sequence};
use crate::tasks::tests::{dig_processes, strip_table};
use crate::tasks::{Plan, plan_tasks};
use crate::trucks_cases::case;

/// EX1 at 1,000 m³/h and EX2 at 500, anywhere, both of class PC.
fn fleet() -> Fleet {
    let unit = |n: &str| Unit { name: n.into(), class: "PC".into(), calendar: String::new(), arrives: None, leaves: None, count: 1.0 };
    let rate = |row: usize, n: &str, x: f64| RateRow { row, who: n.into(), process: 0, where_words: String::new(), when: Default::default(), from: None, rate: RateOf::Hourly(x) };
    Fleet { units: vec![unit("EX2"), unit("EX1")], rows: vec![rate(1, "EX2", 500.0), rate(2, "EX1", 1000.0)] }
}

fn waste(strips: usize, blocks: usize) -> (zd_core::Table, Plan) {
    let t = strip_table(strips, blocks);
    let plan = plan_tasks(&t, &dig_processes()[..1]).unwrap();
    (t, plan)
}

/// Rows of `unit, place, deadhead`, a line each from 1 for each unit; a row with a place digs waste there.
fn reach(t: &zd_core::Table, plan: &Plan, rows: &[(&str, &str, &str)]) -> Result<Reach, String> {
    let line = |i: usize| rows[..=i].iter().filter(|r| r.0 == rows[i].0).count().to_string();
    let lines: Vec<String> = (0..rows.len()).map(line).collect();
    let col = |of: &dyn Fn(usize) -> String| (0..rows.len()).map(of).collect::<Vec<_>>();
    let cells = |v: &[String], name: &str| text(name, &v.iter().map(String::as_str).collect::<Vec<_>>());
    let paths = table(vec![
        cells(&col(&|i| rows[i].0.into()), "unit"),
        cells(&lines, "line"),
        cells(&col(&|i| if rows[i].1.is_empty() { String::new() } else { "Waste dig".into() }), "process"),
        cells(&col(&|i| rows[i].1.into()), "place"),
        cells(&col(&|i| rows[i].2.into()), "deadhead"),
    ]);
    let fleet = fleet();
    let assign = Assign::new(t, plan, &fleet)?;
    Reach::new(t, plan, &fleet, &assign, paths_from_table(&paths, &[], &dig_processes()[..1], &[], &fleet)?)?.walking(&fleet, &deadheads_from_table(&paths, &fleet)?)
}

fn on(t: &zd_core::Table, plan: &Plan, clocks: &[UnitClock], rows: &[(&str, &str, &str)]) -> Sequenced {
    sequence(plan, &reach(t, plan, rows).unwrap(), clocks, &Timeline { start: day(2027, 1, 1) })
}

/// What a unit dug and when: `1 B1 U 0`.
fn dug(plan: &Plan, s: &Sequenced, unit: usize) -> Vec<String> {
    s.events.iter().filter(|e| e.unit == unit).map(|e| format!("{} {}", plan.leaf_words(e.task).replace(" › ", " "), e.start)).collect()
}

/// Each walk: its unit, its paths row, from, to and its operating hours.
fn walked(s: &Sequenced) -> Vec<(usize, usize, f64, f64, f64)> {
    s.walks.iter().map(|w| (w.unit, w.row, w.start, w.finish, w.hours)).collect()
}

/// Strip 1 is 20 h of digging, strip 2 the same. EX1 digs strip 1, walks 36 h from 20 to 56 h, digs strip 2 from 56 to
/// 76 h, walks a day and a half back and digs strip 3 from 112 h. A path with none has no walk.
#[test]
fn a_unit_digs_what_is_above_then_walks_then_digs_below() {
    let (t, plan) = waste(3, 1);
    let clocks = round_the_clock(&fleet());
    let s = on(&t, &plan, &clocks, &[("EX1", "strip: 1", ""), ("EX1", "", "36h"), ("EX1", "strip: 2", ""), ("EX1", "", "1.5 days"), ("EX1", "strip: 3", "")]);
    assert_eq!(dug(&plan, &s, 1), ["1 B1 U 0", "1 B1 L 10", "2 B1 U 56", "2 B1 L 66", "3 B1 U 112", "3 B1 L 122"]);
    assert_eq!(walked(&s), [(1, 2, 20.0, 56.0, 36.0), (1, 4, 76.0, 112.0, 36.0)]);
    assert!(s.undone.is_empty() && s.held.is_empty());

    let s = on(&t, &plan, &clocks, &[("EX1", "strip: 1", ""), ("EX1", "strip: 2-3", "")]);
    assert_eq!(s.end(), 60.0);
    assert!(s.walks.is_empty());
}

/// Two strips of two blocks. EX2 digs strip 1's L, B1 from 10 to 30 h and B2 to 50 h. EX1 has strip 1 then strip 2: with no
/// deadhead it's in strip 2 at 20 h. With one it waits till EX2 has dug the last of strip 1 at 50 h, and only then walks,
/// though strip 2 was ready all along.
#[test]
fn it_waits_for_what_is_above_whoever_digs_it() {
    let (t, plan) = waste(2, 2);
    let clocks = round_the_clock(&fleet());
    let ex2 = ("EX2", "strip: 1; seam: L", "");
    let s = on(&t, &plan, &clocks, &[ex2, ("EX1", "strip: 1", ""), ("EX1", "strip: 2", "")]);
    assert_eq!(dug(&plan, &s, 1)[..3], ["1 B1 U 0", "1 B2 U 10", "2 B1 U 20"]);
    let s = on(&t, &plan, &clocks, &[ex2, ("EX1", "strip: 1", ""), ("EX1", "", "5 h"), ("EX1", "strip: 2", "")]);
    assert_eq!(dug(&plan, &s, 0), ["1 B1 L 10", "1 B2 L 30"]);
    assert_eq!(dug(&plan, &s, 1), ["1 B1 U 0", "1 B2 U 10", "2 B1 U 55", "2 B1 L 65", "2 B2 U 75", "2 B2 L 85"]);
    assert_eq!(walked(&s), [(1, 3, 50.0, 55.0, 5.0)]);
}

/// Twelve hours a day, spread over it, and none on the 3rd: strip 1's 20 h take 40 clock hours; the 6 h walk takes the last
/// 8 clock hours of the 2nd for 4 h of it, none of the 3rd, and 4 clock hours of the 4th, to 76 h.
#[test]
fn a_walk_takes_operating_hours_and_none_through_a_shutdown() {
    let (t, plan) = waste(2, 1);
    let cal = Calendar::new("", vec![row(day(2027, 1, 1), 12.0), row(day(2027, 1, 3), 0.0), row(day(2027, 1, 4), 12.0)]).unwrap();
    let clocks: Vec<UnitClock> = (0..2).map(|_| UnitClock::new(day(2027, 1, 1), &cal, &[], None, None, 1.0)).collect();
    let s = on(&t, &plan, &clocks, &[("EX1", "strip: 1", ""), ("EX1", "", "6 h"), ("EX1", "strip: 2", "")]);
    assert_eq!(walked(&s), [(1, 2, 40.0, 76.0, 6.0)]);
    assert_eq!(dug(&plan, &s, 1)[2], "2 B1 U 76");

    // By day: 4 h of it on the 2nd, none on the 3rd, 2 on the 4th.
    let some: Vec<Option<UnitClock>> = clocks.into_iter().map(Some).collect();
    let hours = deadhead_hours(&[(1, 40.0, 76.0)], 2, &[0.0, 24.0, 48.0, 72.0], &some);
    assert_eq!(hours, [vec![0.0; 4], vec![0.0, 4.0, 0.0, 2.0]]);
}

/// Strip 1's L waits for its U, which is below the deadhead on the only path that has it: EX1 is held there for good, and
/// says by what. One with nothing below it isn't walked, and holds nothing up.
#[test]
fn a_unit_held_at_a_deadhead_says_what_was_never_dug() {
    let (t, plan) = waste(1, 1);
    let clocks = round_the_clock(&fleet());
    let s = on(&t, &plan, &clocks, &[("EX1", "seam: L", ""), ("EX1", "", "5 h"), ("EX1", "seam: U", "")]);
    assert!(s.events.is_empty() && s.walks.is_empty());
    assert_eq!(s.held.len(), 1);
    assert_eq!((s.held[0].row, plan.leaf_words(s.held[0].task.unwrap()).as_str()), (2, "1 › B1 › L"));

    let s = on(&t, &plan, &clocks, &[("EX1", "strip: 1", ""), ("EX1", "", "5 h")]);
    assert!(s.undone.is_empty() && s.walks.is_empty() && s.held.is_empty());
}

/// EX1 leaves at the end of the 1st: strip 1 done at 20 h, it has 4 h left and the walk takes 5.
#[test]
fn a_unit_that_leaves_before_it_could_walk_stays_where_it_is() {
    let (t, plan) = waste(2, 1);
    let cal = Calendar::new("", vec![row(day(2027, 1, 1), 24.0)]).unwrap();
    let clocks: Vec<UnitClock> = (0..2).map(|_| UnitClock::new(day(2027, 1, 1), &cal, &[], None, Some(day(2027, 1, 1)), 1.0)).collect();
    let s = on(&t, &plan, &clocks, &[("EX1", "strip: 1", ""), ("EX1", "", "5 h"), ("EX1", "strip: 2", "")]);
    assert_eq!((dug(&plan, &s, 1).len(), s.walks.len()), (2, 0));
    assert_eq!(s.held, [HeldAt { unit: 1, row: 2, task: None }]);
}

/// A deadhead first on a path is walked before any digging, and two together are walked one after the other: 5 h and 7 h,
/// so digging starts at 12 h. One given to the class is walked by each of its units.
#[test]
fn one_first_two_together_and_one_for_a_class() {
    let (t, plan) = waste(2, 1);
    let clocks = round_the_clock(&fleet());
    let s = on(&t, &plan, &clocks, &[("EX1", "", "5"), ("EX1", "", "7 h"), ("EX1", "strip: 1-2", "")]);
    assert_eq!(walked(&s), [(1, 1, 0.0, 5.0, 5.0), (1, 2, 5.0, 12.0, 7.0)]);
    assert_eq!(dug(&plan, &s, 1)[0], "1 B1 U 12");
    let s = on(&t, &plan, &clocks, &[("PC", "", "5 h"), ("PC", "strip: 1-2", "")]);
    assert_eq!(walked(&s), [(0, 1, 0.0, 5.0, 5.0), (1, 1, 0.0, 5.0, 5.0)]);
}

/// A path's mark moves with a deadhead, its time and where it is, and is what it was where there's none.
#[test]
fn a_path_s_mark_follows_its_deadheads() {
    let (t, plan) = waste(3, 1);
    let mark = |rows: &[(&str, &str, &str)]| reach(&t, &plan, rows).unwrap().path_marks()[1].clone();
    let of = |time: &'static str, first: bool| {
        let (a, w, b) = (("EX1", "strip: 1", ""), ("EX1", "", time), ("EX1", "strip: 2-3", ""));
        if first { mark(&[w, a, b]) } else { mark(&[a, w, b]) }
    };
    let none = mark(&[("EX1", "strip: 1", ""), ("EX1", "strip: 2-3", "")]);
    let all = [none, of("36 h", false), of("37 h", false), of("36 h", true)];
    assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), 4);
    assert_eq!(of("36 h", false), of("1.5 days", false));
}

#[test]
fn one_that_cannot_be_read_is_refused_naming_its_row() {
    let (t, plan) = waste(1, 1);
    let why = |rows: &[(&str, &str, &str)]| reach(&t, &plan, rows).unwrap_err();
    assert_eq!(why(&[("EX1", "strip: 1", "5 h")]), "paths row 1: a deadhead digs nothing, so it needs a line of its own");
    assert_eq!(why(&[("EX1", "", "soon")]), "paths row 1: deadhead is \"soon\", how long the walk takes, like 36 h or 2 days");
    assert_eq!(why(&[("EX1", "", "0 h")]), "paths row 1: deadhead is \"0 h\", how long the walk takes, like 36 h or 2 days");
    assert_eq!(why(&[("EX9", "", "5 h")]), "paths row 1: EX9 is no unit or class of the equipment");
    // The class's line 1 is EX1's line 1 too.
    assert_eq!(why(&[("EX1", "strip: 1", ""), ("PC", "", "5 h")]), "paths row 2: a deadhead needs a line of its own, and EX1 digs on line 1 too");
}

/// Short of trucks a dig finishes late, and the walk starts from then: EX1 wants 5 and has 2 whose 10,000 BCM on strip 1
/// takes 25 h, not 10, so it walks from 25 to 30 h.
#[test]
fn with_a_truck_limit_it_walks_once_the_last_of_it_is_dug() {
    let mut c = case(&[(10_000.0, 0.0), (10_000.0, 0.0)], "2");
    c.paths = vec![["EX1", "1", "Waste dig", "strip: 1", ""], ["EX1", "3", "Waste dig", "strip: 2", ""]];
    c.deadheads = vec![["EX1", "2", "5 h"]];
    let ran = c.run();
    assert_eq!(ran.s.events.iter().map(|e| (e.start, e.finish)).collect::<Vec<_>>(), [(0.0, 25.0), (30.0, 55.0)]);
    assert_eq!(ran.s.walks.iter().map(|w| (w.start, w.finish)).collect::<Vec<_>>(), [(25.0, 30.0)]);
}
