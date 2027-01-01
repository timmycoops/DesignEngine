//! Equipment paths (0130 S5), each case with a known answer worked out by hand. Round the clock from 1 January 2027, so
//! a clock hour is an operating hour. `strip_table` leaves hold 10,000 m³ of waste (10 h at 1,000 m³/h) and 5,000 t of
//! coal (10 h at 500 t/h); the three rules a schedule has with no dependencies table hold: a leaf's coal after its
//! waste, L after U, a block after the one before it along the strip.

use zd_core::{Table, TableColumn};

use crate::assign::Assign;
use crate::calendar::Timeline;
use crate::calendar::tests::day;
use crate::inputs::tests::{table, text};
use crate::inputs::{Fleet, Process, RateOf, RateRow, Unit};
use crate::paths::{Reach, paths_from_table};
use crate::sequence::tests::round_the_clock;
use crate::sequence::{Event, Sequenced, sequence};
use crate::setup::{SetupTables, check};
use crate::tasks::tests::{dig_processes, strip_table};
use crate::tasks::{Plan, plan_tasks};

fn unit(name: &str, class: &str) -> Unit {
    Unit { name: name.into(), class: class.into(), calendar: String::new(), arrives: None, leaves: None, count: 1.0 }
}

fn rate(n: usize, who: &str, process: usize, x: f64) -> RateRow {
    RateRow { row: n, who: who.into(), process, where_words: String::new(), when: Default::default(), from: None, rate: RateOf::Hourly(x) }
}

/// A Paths table as a planner types it: a row `(unit, line, process, place, advance)`.
fn paths(rows: &[(&str, &str, &str, &str, &str)]) -> Table {
    let col = |name: &str, k: usize| text(name, &rows.iter().map(|r| [r.0, r.1, r.2, r.3, r.4][k]).collect::<Vec<_>>());
    table(vec![col("unit", 0), col("line", 1), col("process", 2), col("place", 3), col("advance", 4)])
}

fn run(t: &Table, plan: &Plan, fleet: &Fleet, processes: &[Process], rows: &[(&str, &str, &str, &str, &str)]) -> (Reach, Sequenced) {
    let assign = Assign::new(t, plan, fleet).unwrap();
    let read = paths_from_table(&paths(rows), &[], processes, &[], fleet).unwrap();
    let reach = Reach::new(t, plan, fleet, &assign, read).unwrap();
    let s = sequence(plan, &reach, &round_the_clock(fleet), &Timeline { start: day(2027, 1, 1) });
    (reach, s)
}

/// Each event as (unit, leaf, start, finish), in the order placed.
fn placed(plan: &Plan, fleet: &Fleet, events: &[Event]) -> Vec<(String, String, f64, f64)> {
    events.iter().map(|e| (fleet.units[e.unit].name.clone(), plan.leaf_words(e.task), e.start, e.finish)).collect()
}

/// Three strips of one block, waste only, one excavator. `strip: 3-1` walks the strips from 3 down: 3's U and L, then
/// 2's, then 1's, 10 h each; `strip: 1-3` the table's way.
#[test]
fn a_span_written_backwards_walks_that_level_the_other_way() {
    let t = strip_table(3, 1);
    let processes = &dig_processes()[..1];
    let plan = plan_tasks(&t, processes).unwrap();
    let fleet = Fleet { units: vec![unit("EX1", "")], rows: vec![rate(1, "EX1", 0, 1000.0)] };
    let (reach, s) = run(&t, &plan, &fleet, processes, &[("EX1", "1", "Waste dig", "strip: 3-1", "")]);
    assert_eq!(reach.rows[0].backwards, ["strip"]);
    let order: Vec<(String, f64)> = placed(&plan, &fleet, &s.events).into_iter().map(|e| (e.1, e.2)).collect();
    let hand = [("3 › B1 › U", 0.0), ("3 › B1 › L", 10.0), ("2 › B1 › U", 20.0), ("2 › B1 › L", 30.0), ("1 › B1 › U", 40.0), ("1 › B1 › L", 50.0)];
    assert_eq!(order, hand.map(|(w, h)| (w.to_string(), h)));
    let (_, s) = run(&t, &plan, &fleet, processes, &[("EX1", "1", "Waste dig", "strip: 1-3", "")]);
    assert_eq!(plan.leaf_words(s.events[0].task), "1 › B1 › U");
    assert!(s.events.iter().all(|e| e.line == Some(1)));
}

/// Two strips of one block, waste only. EX2 (500 m³/h) digs strip 1's U alone, 0 to 20 h. EX1's path: line 1 strip
/// 1's L, which waits for that U (down the stack); line 2 strip 2. Advance on, EX1 goes on to strip 2 (U 0-10 h, L 10-20
/// h) and comes back for strip 1's L as it's released at 20 h, done at 30 h. Advance off, it waits on line 1 until 20 h:
/// strip 1's L 20-30 h, then strip 2's U 30-40 h and L 40-50 h.
#[test]
fn advance_off_waits_for_the_line_and_on_goes_on_to_the_next() {
    let t = strip_table(2, 1);
    let processes = &dig_processes()[..1];
    let plan = plan_tasks(&t, processes).unwrap();
    let fleet = Fleet { units: vec![unit("EX1", ""), unit("EX2", "")], rows: vec![rate(1, "EX1", 0, 1000.0), rate(2, "EX2", 0, 500.0)] };
    let rows = |advance: &'static str| [("EX2", "1", "Waste dig", "strip: 1; seam: U", ""), ("EX1", "1", "Waste dig", "strip: 1; seam: L", advance), ("EX1", "2", "Waste dig", "strip: 2", "")];
    let ex1 = |s: &Sequenced| placed(&plan, &fleet, &s.events).into_iter().filter(|e| e.0 == "EX1").map(|e| (e.1, e.2, e.3)).collect::<Vec<_>>();
    let words = |hand: &[(&str, f64, f64)]| hand.iter().map(|&(w, a, b)| (w.to_string(), a, b)).collect::<Vec<_>>();

    let (_, on) = run(&t, &plan, &fleet, processes, &rows("yes"));
    assert_eq!(ex1(&on), words(&[("2 › B1 › U", 0.0, 10.0), ("2 › B1 › L", 10.0, 20.0), ("1 › B1 › L", 20.0, 30.0)]));
    let (_, off) = run(&t, &plan, &fleet, processes, &rows("no"));
    assert_eq!(ex1(&off), words(&[("1 › B1 › L", 20.0, 30.0), ("2 › B1 › U", 30.0, 40.0), ("2 › B1 › L", 40.0, 50.0)]));
    let line_of = |s: &Sequenced, leaf: &str| s.events.iter().find(|e| plan.leaf_words(e.task) == leaf).and_then(|e| e.line);
    assert_eq!((line_of(&off, "1 › B1 › L"), line_of(&off, "2 › B1 › U"), line_of(&off, "1 › B1 › U")), (Some(2), Some(3), Some(1)));
}

/// One strip of two blocks, waste only, both units on the same path (their class's). Both free at 0 h, the unit higher
/// in the Units list takes B1's U; the other waits, as B2's U waits along the strip. At 10 h both are free again: the
/// first takes the first in the line's order, B1's L, the other B2's U. Listed the other way round, they swap.
#[test]
fn two_units_wanting_one_task_go_by_the_units_list() {
    let t = strip_table(1, 2);
    let processes = &dig_processes()[..1];
    let plan = plan_tasks(&t, processes).unwrap();
    for names in [["EX1", "EX2"], ["EX2", "EX1"]] {
        let fleet = Fleet { units: names.iter().map(|n| unit(n, "PC5500")).collect(), rows: vec![rate(1, "PC5500", 0, 1000.0)] };
        let (reach, s) = run(&t, &plan, &fleet, processes, &[("PC5500", "1", "Waste dig", "", "")]);
        assert!(reach.holders.iter().all(|h| h.len() == 2), "every task on both paths");
        let first: Vec<(String, String, f64)> = placed(&plan, &fleet, &s.events).into_iter().take(3).map(|e| (e.0, e.1, e.2)).collect();
        let hand = [(names[0], "1 › B1 › U", 0.0), (names[0], "1 › B1 › L", 10.0), (names[1], "1 › B2 › U", 10.0)];
        assert_eq!(first, hand.map(|(u, w, h)| (u.to_string(), w.to_string(), h)));
    }
}

/// One strip of three blocks, waste only, with a thickness field: B1 5 m, B2 10 m, B3 6 m. The dozer's one line is
/// `Thickness: <8`; the dragline's everywhere. The dozer digs only in B1 and B3, the dragline the rest; both together
/// dig all six leaves.
#[test]
fn a_line_may_be_a_field_compared() {
    let mut t = strip_table(1, 3);
    let thick: Vec<Option<f64>> = (0..t.rows()).map(|r| Some([5.0, 10.0, 6.0][r / 2])).collect();
    t.columns.push(TableColumn::number("Thickness", "m", thick));
    let processes = &dig_processes()[..1];
    let plan = plan_tasks(&t, processes).unwrap();
    let fleet = Fleet { units: vec![unit("DL1", ""), unit("DZ1", "")], rows: vec![rate(1, "DL1", 0, 1000.0), rate(2, "DZ1", 0, 1000.0)] };
    let (reach, s) = run(&t, &plan, &fleet, processes, &[("DZ1", "1", "Waste dig", "Thickness: <8", ""), ("DL1", "1", "Waste dig", "", "")]);
    assert_eq!(reach.steps[1][0].tasks.len(), 4, "the dozer's line holds B1's and B3's leaves");
    assert!(s.undone.is_empty());
    for e in s.events.iter().filter(|e| e.unit == 1) {
        assert!(!plan.leaf_words(e.task).contains("B2"), "the dozer dug {}", plan.leaf_words(e.task));
    }
}

/// Paths for the waste only: the coal, named by no row, is open to every unit with a rate for it, anywhere, in the
/// table's order, and the run digs it all.
#[test]
fn a_process_no_row_names_is_open_to_every_unit_with_a_rate() {
    let t = strip_table(2, 2);
    let processes = dig_processes();
    let plan = plan_tasks(&t, &processes).unwrap();
    let fleet = Fleet { units: vec![unit("EX1", ""), unit("LD1", "")], rows: vec![rate(1, "EX1", 0, 1000.0), rate(2, "LD1", 1, 500.0)] };
    let (reach, s) = run(&t, &plan, &fleet, &processes, &[("EX1", "1", "Waste dig", "strip: 2", ""), ("EX1", "2", "Waste dig", "strip: 1", "")]);
    assert_eq!(reach.open, [false, true]);
    assert!(s.undone.is_empty());
    assert_eq!(plan.leaf_words(s.events[0].task), "2 › B1 › U", "strip 2 first");
    assert!(s.events.iter().filter(|e| e.unit == 1).all(|e| e.line.is_none()), "the coal from no line");
}

/// A row naming a unit the equipment hasn't, a process the schedule hasn't, a line that isn't a number, or a place
/// naming a column the table hasn't is refused, naming the row.
#[test]
fn a_paths_row_that_does_not_read_is_said() {
    let t = strip_table(1, 1);
    let processes = dig_processes();
    let plan = plan_tasks(&t, &processes).unwrap();
    let fleet = Fleet { units: vec![unit("EX1", "PC5500")], rows: vec![rate(1, "EX1", 0, 1000.0)] };
    let read = |rows: &[(&str, &str, &str, &str, &str)]| paths_from_table(&paths(rows), &[], &processes, &[], &fleet);
    assert_eq!(read(&[("EX9", "1", "Waste dig", "", "")]).unwrap_err(), "paths row 1: EX9 is no unit or class of the equipment");
    assert_eq!(read(&[("pc5500", "1", "Dig", "", "")]).unwrap_err(), "paths row 1: \"Dig\" isn't a process");
    assert_eq!(read(&[("EX1", "first", "Waste dig", "", "")]).unwrap_err(), "paths row 1: line is \"first\", a number, 1 first");
    assert_eq!(read(&[("EX1", "", "Waste dig", "", "")]).unwrap_err(), "paths row 1 has no line: a number, 1 first");
    assert_eq!(read(&[("EX1", "1", "Waste dig", "", "maybe")]).unwrap_err(), "paths row 1: advance is \"maybe\", yes or no");
    assert_eq!(read(&[("", "", "", "", ""), ("EX1", "1", "Waste dig", "", "")]).unwrap()[0].row, 2, "a blank row passed over");
    let rows = read(&[("EX1", "1", "Waste dig", "Bench: Pre-strip", "")]).unwrap();
    let err = Reach::new(&t, &plan, &fleet, &Assign::new(&t, &plan, &fleet).unwrap(), rows).unwrap_err();
    assert_eq!(err, "paths row 1: place names Bench, which the table hasn't");
}

/// The check on six strips of two blocks. Coal: LD2 on U in strips 1-3, LD1 on strips 1-4, so strips 5 and 6 (two
/// blocks, two seams each: 8 tasks, 40,000 t) are on no path and the run is refused, saying where; strips 1-3's U is
/// shared (6 tasks). Waste: EX1 strips 1-3, then 1-2 (held by the line above), then everywhere.
#[test]
fn the_check_says_the_gap_the_shared_blocks_and_a_line_held_above() {
    let t = strip_table(6, 2);
    let processes = table(vec![text("process", &["Waste dig", "Coal dig"]), TableColumn::number("order", "", vec![Some(1.0), Some(2.0)]), text("field", &["Scheduled\\Waste\\volume", "Scheduled\\Coal\\tonnes"])]);
    let rates = table(vec![text("unit", &["EX1", "LD1", "LD2"]), text("process", &["Waste dig", "Coal dig", "Coal dig"]), TableColumn::number("rate", "", vec![Some(1000.0), Some(500.0), Some(500.0)])]);
    let calendars = table(vec![text("from", &["2027-01-01"]), TableColumn::number("hours", "", vec![Some(24.0)])]);
    let rows = |ld1: &'static str| {
        paths(&[
            ("LD2", "1", "Coal dig", "seam: U; strip: 1-3", ""),
            ("LD1", "1", "Coal dig", ld1, ""),
            ("EX1", "1", "Waste dig", "strip: 1-3", ""),
            ("EX1", "2", "Waste dig", "strip: 1-2", ""),
            ("EX1", "3", "Waste dig", "", ""),
        ])
    };
    let p = rows("strip: 1-4");
    let s = SetupTables { table: &t, processes: &processes, rates: &rates, paths: Some(&p), sorts: None, equipment: None, calendars: &calendars, downtime: None, dependencies: None, sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: None, dump_strips: None };
    let c = check(s);
    let said = |title: &str| c.lines.iter().find(|l| l.title == title).unwrap_or_else(|| panic!("no line {title}")).clone();
    let tasks = said("Every task has a unit that may do it");
    assert!(!tasks.ok);
    assert_eq!(tasks.said, "Coal dig: 8 tasks on no path (40,000 t): strip: 5, 6; block: B1, B2.");
    let cover = said("What the paths cover").said;
    assert!(cover.contains("Coal dig: LD1 16, LD2 6 tasks; 6 shared by two paths or more (strip: 1-3; block: B1, B2)."), "{cover}");
    assert!(cover.contains("EX1's line 2 digs nothing the lines above it don't."), "{cover}");
    assert!(cover.starts_with("Waste dig: EX1 24 tasks."), "{cover}");

    let p = rows("");
    let c = check(SetupTables { paths: Some(&p), ..s });
    assert!(c.ready(), "{}", c.refusal());
    let p = paths(&[]);
    let c = check(SetupTables { paths: Some(&p), ..s });
    assert_eq!(c.lines.iter().find(|l| l.title == "What the paths cover").unwrap().said, "no paths, so each unit digs wherever its rates allow, in the table's order.");
    assert!(c.ready());
}

/// A Paths table with the equipment window's columns (0131): a row `(unit, line, process, place, order, add, leave out)`.
fn paths_by_hand(rows: &[(&str, &str, &str, &str, &str, &str, &str)]) -> Table {
    let col = |name: &str, k: usize| text(name, &rows.iter().map(|r| [r.0, r.1, r.2, r.3, r.4, r.5, r.6][k]).collect::<Vec<_>>());
    table(vec![col("unit", 0), col("line", 1), col("process", 2), col("place", 3), col("order", 4), col("add", 5), col("leave out", 6)])
}

/// One excavator digging waste on its one line: the paths read against the table.
fn reach_of(t: &Table, rows: &[(&str, &str, &str, &str, &str, &str, &str)]) -> Result<(Plan, Fleet, Reach), String> {
    let processes = &dig_processes()[..1];
    let plan = plan_tasks(t, processes).unwrap();
    let fleet = Fleet { units: vec![unit("EX1", "")], rows: vec![rate(1, "EX1", 0, 1000.0)] };
    let read = paths_from_table(&paths_by_hand(rows), &[], processes, &[], &fleet)?;
    let reach = Reach::new(t, &plan, &fleet, &Assign::new(t, &plan, &fleet).unwrap(), read)?;
    Ok((plan, fleet, reach))
}

/// EX1's line 1 as its leaves, in the line's order.
fn line_one(plan: &Plan, reach: &Reach) -> Vec<String> {
    reach.steps[0][0].tasks.iter().map(|&t| plan.leaf_words(t)).collect()
}

/// Four strips of one block, waste only (strips wait on nothing). `strip: 3, 1-2` digs strip 3, then 1, then 2, each
/// U then L, 10 h a leaf: 3 at 0 h, 1 at 20 h, 2 at 40 h. `strip: 4, 2-1` digs 4, 2, 1 and leaves 3 alone.
#[test]
fn a_list_is_dug_in_the_order_written() {
    let t = strip_table(4, 1);
    let (plan, fleet, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 3, 1-2", "", "", "")]).unwrap();
    let s = sequence(&plan, &reach, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
    let order: Vec<(String, f64)> = placed(&plan, &fleet, &s.events).into_iter().map(|e| (e.1, e.2)).collect();
    let hand = [("3 › B1 › U", 0.0), ("3 › B1 › L", 10.0), ("1 › B1 › U", 20.0), ("1 › B1 › L", 30.0), ("2 › B1 › U", 40.0), ("2 › B1 › L", 50.0)];
    assert_eq!(order, hand.map(|(w, h)| (w.to_string(), h)));

    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 4, 2-1", "", "", "")]).unwrap();
    assert_eq!(line_one(&plan, &reach), ["4 › B1 › U", "4 › B1 › L", "2 › B1 › U", "2 › B1 › L", "1 › B1 › U", "1 › B1 › L"]);
}

/// Two strips of two blocks. `order: block, strip` walks across the strips: B1 on strip 1 then strip 2, then B2 on each,
/// down the stack in each. The run digs it so too, as a block waits only on the one before it along its own strip.
#[test]
fn across_the_strips_walks_a_block_row_over_every_strip_first() {
    let t = strip_table(2, 2);
    let (plan, fleet, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "", "block, strip", "", "")]).unwrap();
    let hand = ["1 › B1 › U", "1 › B1 › L", "2 › B1 › U", "2 › B1 › L", "1 › B2 › U", "1 › B2 › L", "2 › B2 › U", "2 › B2 › L"];
    assert_eq!(line_one(&plan, &reach), hand);
    let s = sequence(&plan, &reach, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
    let dug: Vec<String> = s.events.iter().map(|e| plan.leaf_words(e.task)).collect();
    assert_eq!(dug, hand);

    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "", "strip, block", "", "")]).unwrap();
    assert_eq!(line_one(&plan, &reach)[2], "1 › B2 › U", "along each strip is the table's way");
    let err = reach_of(&t, &[("EX1", "1", "Waste dig", "", "bench", "", "")]).err().unwrap();
    assert_eq!(err, "paths row 1: order names bench, which isn't a level of the table (Strip, Block, Seam), a field, a grouping or a sort of yours");
}

/// Four strips of two blocks. `strip: 1-2` with strip 3's B1 added by hand digs strips 1 and 2, then 3's B1, where it
/// falls: 10 leaves. Written `strip: 2-1`, the added block comes first, as if the place were `3-1`: 3's B1, then 2, then 1.
#[test]
fn a_block_added_by_hand_is_dug_where_it_falls_in_the_line() {
    let t = strip_table(4, 2);
    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 1-2", "", "3 › B1", "")]).unwrap();
    let line = line_one(&plan, &reach);
    assert_eq!(line.len(), 10);
    assert_eq!(&line[8..], ["3 › B1 › U", "3 › B1 › L"]);
    assert_eq!(reach.added[0].len(), 2, "its two leaves taken on by hand");

    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 2-1", "", "3_B1 @ 3 › B1", "")]).unwrap();
    let line = line_one(&plan, &reach);
    let hand = ["3 › B1 › U", "3 › B1 › L", "2 › B1 › U", "2 › B1 › L", "2 › B2 › U", "2 › B2 › L", "1 › B1 › U", "1 › B1 › L", "1 › B2 › U", "1 › B2 › L"];
    assert_eq!(line, hand);
}

/// Two strips of two blocks, the line everywhere. Strip 1's B2 left out by hand is on no path (its 2 leaves); a node no
/// leaf is under (strip 9) is listed, not refused. Left out wins over added: B2 added and its L left out keeps only U.
#[test]
fn a_block_left_out_by_hand_is_not_taken_and_a_gone_one_is_listed() {
    let t = strip_table(2, 2);
    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 2", "", "", "")]).unwrap();
    assert_eq!(line_one(&plan, &reach).len(), 4);
    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "", "", "", "1 › B2, 9 › B1")]).unwrap();
    assert_eq!(line_one(&plan, &reach).len(), 6);
    assert_eq!(reach.left[0].len(), 2);
    assert_eq!(reach.gone, [(1, "9 › B1".to_string())]);
    let off: Vec<String> = (0..plan.tasks.len()).filter(|&k| reach.holders[k].is_empty()).map(|k| plan.leaf_words(k)).collect();
    assert_eq!(off, ["1 › B2 › U", "1 › B2 › L"]);

    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "strip: 2", "", "1 › B2", "1 › B2 › L")]).unwrap();
    let line = line_one(&plan, &reach);
    assert_eq!(line.len(), 5);
    assert!(line.contains(&"1 › B2 › U".to_string()) && !line.contains(&"1 › B2 › L".to_string()));
}

/// A line naming a range (0113) digs in the order the range's words are written: Box cut is `strip: 2, 1`.
#[test]
fn a_line_naming_a_range_digs_in_the_range_s_written_order() {
    let mut t = strip_table(3, 1);
    let words = zd_core::filter_from_words("strip: 2, 1").unwrap();
    t.ranges.push(zd_core::Range { id: zd_core::ObjectId::new(), name: "Box cut".into(), words, nodes: Vec::new() });
    let (plan, _, reach) = reach_of(&t, &[("EX1", "1", "Waste dig", "range: Box cut", "", "", "")]).unwrap();
    assert_eq!(line_one(&plan, &reach), ["2 › B1 › U", "2 › B1 › L", "1 › B1 › U", "1 › B1 › L"]);
}
