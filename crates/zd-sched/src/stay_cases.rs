//! Groups, stays, claims, picks and sorts on a path line (decision 0133), each case worked out by hand. Round the clock from 1 January
//! 2027, so a clock hour is an operating hour. `strip_table` leaves hold 10,000 m³ of waste, 10 h at 1,000 m³/h; waste
//! only, the three rules a schedule has without a dependencies table: L after U in a block, a block after the one before
//! it along the strip on the same seam.

use zd_core::{FieldRule, Table, TableColumn};

use crate::assign::Assign;
use crate::calendar::Timeline;
use crate::calendar::tests::day;
use crate::inputs::tests::{table, text};
use crate::inputs::{Fleet, RateOf, RateRow, Unit};
use crate::paths::{Reach, paths_from_table};
use crate::sequence::tests::round_the_clock;
use crate::sequence::{Sequenced, StayEnd, sequence};
use crate::sorts::{Sort, named_apart, sorts_from_table};
use crate::tasks::tests::{dig_processes, strip_table};
use crate::tasks::{Plan, plan_tasks};

/// EX1 at 1,000 m³/h and EX2 as given, anywhere.
fn fleet(names: &[(&str, f64)]) -> Fleet {
    let unit = |n: &str| Unit { name: n.into(), class: String::new(), calendar: String::new(), arrives: None, leaves: None, count: 1.0 };
    let rate = |(k, (n, x)): (usize, &(&str, f64))| RateRow { row: k + 1, who: n.to_string(), process: 0, where_words: String::new(), when: Default::default(), from: None, rate: RateOf::Hourly(*x) };
    Fleet { units: names.iter().map(|n| unit(n.0)).collect(), rows: names.iter().enumerate().map(rate).collect() }
}

/// A Paths table for waste, a row each given as `column=cell; column=cell`; a place's own parts are set off by `,`.
fn paths(rows: &[&str]) -> Table {
    let names = ["unit", "line", "process", "place", "order", "group", "groups by", "stay", "claim", "pick", "label"];
    let cell = |row: &str, name: &str| -> String {
        let of = |n: &str| row.split("; ").find_map(|p| p.split_once('=').filter(|(k, _)| *k == n).map(|(_, v)| v.to_string()));
        match name {
            "process" => of("process").unwrap_or_else(|| "Waste dig".into()),
            "place" => of(name).unwrap_or_default().replace(" & ", "; "),
            _ => of(name).unwrap_or_default(),
        }
    };
    table(names.iter().map(|n| text(n, &rows.iter().map(|r| cell(r, n)).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>())).collect())
}

fn reach_of(t: &Table, plan: &Plan, fleet: &Fleet, rows: &[&str]) -> Result<Reach, String> {
    reach_sorted(t, plan, fleet, rows, &[])
}

fn reach_sorted(t: &Table, plan: &Plan, fleet: &Fleet, rows: &[&str], sorts: &[Sort]) -> Result<Reach, String> {
    let assign = Assign::new(t, plan, fleet)?;
    Reach::new(t, plan, fleet, &assign, paths_from_table(&paths(rows), sorts, &dig_processes()[..1], &[], fleet)?)
}

/// A Sorts table read, a row a name and what it goes by.
fn sorts(rows: &[(&str, &str)]) -> Result<Vec<Sort>, String> {
    let col = |of: fn(&(&'static str, &'static str)) -> &'static str, rows: &[(&'static str, &'static str)]| rows.iter().map(of).collect::<Vec<_>>();
    let rows: Vec<(&'static str, &'static str)> = rows.iter().map(|(a, b)| (&*a.to_string().leak(), &*b.to_string().leak())).collect();
    sorts_from_table(&table(vec![text("sort", &col(|r| r.0, &rows)), text("by", &col(|r| r.1, &rows))]))
}

fn run(t: &Table, plan: &Plan, fleet: &Fleet, rows: &[&str]) -> Sequenced {
    let s = sequence(plan, &reach_of(t, plan, fleet, rows).unwrap(), &round_the_clock(fleet), &Timeline { start: day(2027, 1, 1) });
    assert!(s.undone.is_empty(), "{} tasks undone", s.undone.len());
    s
}

/// What a unit dug and when: `1 B1 U 0`.
fn dug(plan: &Plan, s: &Sequenced, unit: usize) -> Vec<String> {
    s.events.iter().filter(|e| e.unit == unit).map(|e| format!("{} {}", plan.leaf_words(e.task).replace(" › ", " "), e.start)).collect()
}

fn waste(t: &Table) -> Plan {
    plan_tasks(t, &dig_processes()[..1]).unwrap()
}

/// Two strips of two blocks. EX2, slow, digs strip 1's B1 L alone, 10 to 30 h, and strip 1's B2 L waits for it. EX1 on
/// everything digs strip 1's two U by 20 h. With no stay it goes to strip 2 at 20 h and comes back for B2 L at 30 h. Staying,
/// it waits 10 h, finishes strip 1 at 40 h and only then starts strip 2. Let to leave after 5 h, it goes at 25 h, stays in
/// strip 2 till it's mined out at 65 h, and digs strip 1's last after.
#[test]
fn a_unit_stays_in_a_strip_until_it_is_mined_out_or_its_wait_is_up() {
    let t = strip_table(2, 2);
    let (plan, fleet) = (waste(&t), fleet(&[("EX2", 500.0), ("EX1", 1000.0)]));
    let ex2 = "unit=EX2; line=1; place=strip: 1 & block: B1 & seam: L";
    let (off, waits) = {
        let s = run(&t, &plan, &fleet, &[ex2, "unit=EX1; line=1; group=strip"]);
        (dug(&plan, &s, 1), s.waits)
    };
    assert_eq!(off, ["1 B1 U 0", "1 B2 U 10", "2 B1 U 20", "1 B2 L 30", "2 B1 L 40", "2 B2 U 50", "2 B2 L 60"]);
    assert!(waits.is_empty());

    let s = run(&t, &plan, &fleet, &[ex2, "unit=EX1; line=1; group=strip; stay=yes"]);
    assert_eq!(dug(&plan, &s, 1), ["1 B1 U 0", "1 B2 U 10", "1 B2 L 30", "2 B1 U 40", "2 B1 L 50", "2 B2 U 60", "2 B2 L 70"]);
    assert_eq!(s.waits.iter().map(|w| (w.unit, w.piece, w.from, w.to, w.end)).collect::<Vec<_>>(), [(1, 0, 20.0, 30.0, StayEnd::WentOn)]);

    let s = run(&t, &plan, &fleet, &[ex2, "unit=EX1; line=1; group=strip; stay=5 h"]);
    assert_eq!(dug(&plan, &s, 1), ["1 B1 U 0", "1 B2 U 10", "2 B1 U 25", "2 B1 L 35", "2 B2 U 45", "2 B2 L 55", "1 B2 L 65"]);
    assert_eq!(s.waits.iter().map(|w| (w.from, w.to, w.end)).collect::<Vec<_>>(), [(20.0, 25.0, StayEnd::Left)]);
}

/// The same pit, with EX2 (500 m³/h) on all of strip 1's L. EX1 waits there from 20 h; at 30 h EX2 takes the last, B2's L,
/// so EX1 goes to strip 2 then. Its ten hours are counted though it dug nothing more there.
#[test]
fn a_wait_ends_when_another_unit_takes_the_last_task_there() {
    let t = strip_table(2, 2);
    let (plan, fleet) = (waste(&t), fleet(&[("EX2", 500.0), ("EX1", 1000.0)]));
    let s = run(&t, &plan, &fleet, &["unit=EX2; line=1; place=strip: 1 & seam: L", "unit=EX1; line=1; group=strip; stay=yes"]);
    assert_eq!(dug(&plan, &s, 0), ["1 B1 L 10", "1 B2 L 30"]);
    assert_eq!(dug(&plan, &s, 1), ["1 B1 U 0", "1 B2 U 10", "2 B1 U 30", "2 B1 L 40", "2 B2 U 50", "2 B2 L 60"]);
    assert_eq!(s.waits.iter().map(|w| (w.unit, w.from, w.to, w.end)).collect::<Vec<_>>(), [(1, 20.0, 30.0, StayEnd::MinedOut)]);
}

/// Two strips of two blocks, two excavators alike. EX1 stays in strip 1. EX2's path is strip 1, then strip 2: with nothing
/// else in strip 1 released at the start it takes strip 2's first, and at 10 h comes over to strip 1's B2 U. Claimed,
/// strip 1 is EX1's alone and EX2 digs strip 2 through, both done at 40 h.
#[test]
fn a_claim_keeps_other_units_out_of_the_piece() {
    let t = strip_table(2, 2);
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0), ("EX2", 1000.0)]));
    let ex2 = ["unit=EX2; line=1; place=strip: 1", "unit=EX2; line=2; place=strip: 2"];
    let s = run(&t, &plan, &fleet, &["unit=EX1; line=1; group=strip; stay=yes", ex2[0], ex2[1]]);
    assert_eq!(dug(&plan, &s, 1)[..2], ["2 B1 U 0", "1 B2 U 10"]);
    let s = run(&t, &plan, &fleet, &["unit=EX1; line=1; group=strip; stay=yes; claim=yes", ex2[0], ex2[1]]);
    assert_eq!(dug(&plan, &s, 0), ["1 B1 U 0", "1 B1 L 10", "1 B2 U 20", "1 B2 L 30"]);
    assert_eq!(dug(&plan, &s, 1), ["2 B1 U 0", "2 B1 L 10", "2 B2 U 20", "2 B2 L 30"]);
}

/// A strip of four blocks, two excavators alike on all of it, both staying and claiming. By strip EX1 digs it alone, done at
/// 80 h. By strip and seam EX1 has the upper, 0 to 40 h, and EX2 the lower, each block's released as its upper is dug, 10 to
/// 50 h.
#[test]
fn a_claim_on_a_strip_s_seam_lets_another_unit_onto_its_other_seam() {
    let t = strip_table(1, 4);
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0), ("EX2", 1000.0)]));
    let both = |group: &str| ["EX1", "EX2"].map(|u| format!("unit={u}; line=1; group={group}; stay=yes; claim=yes"));
    let of = |rows: [String; 2]| run(&t, &plan, &fleet, &rows.iter().map(String::as_str).collect::<Vec<_>>());
    let s = of(both("strip"));
    assert_eq!((dug(&plan, &s, 0).len(), dug(&plan, &s, 1).len()), (8, 0));
    for group in ["strip / seam", "Seam/Strip"] {
        let s = of(both(group));
        assert_eq!(dug(&plan, &s, 0), ["1 B1 U 0", "1 B2 U 10", "1 B3 U 20", "1 B4 U 30"]);
        assert_eq!(dug(&plan, &s, 1), ["1 B1 L 10", "1 B2 L 20", "1 B3 L 30", "1 B4 L 40"]);
    }
}

/// What a group of several names makes: a strip or a block is one with what's above it, a seam that of every block, a
/// field its word; a name with a stroke in it is found whole. A grouping's groups come in their own order, what's beside
/// them as first met.
#[test]
fn a_group_is_the_tasks_alike_in_every_name() {
    let mut t = strip_table(2, 2);
    t.columns.push(TableColumn::text("t/h", (0..8).map(|r| Some(["fast", "slow"][(r / 2) % 2].to_string())).collect()));
    let made = |t: &Table, plan: &Plan, group: &str| -> Vec<(String, usize)> {
        let fleet = fleet(&[("EX1", 1000.0)]);
        reach_of(t, plan, &fleet, &[&format!("unit=EX1; line=1; group={group}")]).unwrap().steps[0][0].pieces.iter().map(|p| (p.name.clone(), p.end - p.start)).collect()
    };
    let names = |v: Vec<(String, usize)>| v.into_iter().map(|p| p.0).collect::<Vec<_>>();
    let plan = waste(&t);
    let each = |v: &[&str], n: usize| v.iter().map(|w| (w.to_string(), n)).collect::<Vec<_>>();
    assert_eq!(made(&t, &plan, "strip / seam"), each(&["1 / U", "1 / L", "2 / U", "2 / L"], 2));
    assert_eq!(made(&t, &plan, "block / seam").len(), 8);
    assert_eq!(made(&t, &plan, "seam").len(), 8);
    assert_eq!(made(&t, &plan, "strip / t/h"), each(&["1 / fast", "1 / slow", "2 / fast", "2 / slow"], 2));
    let fleet_1 = fleet(&[("EX1", 1000.0)]);
    let why = |group: &str| reach_of(&t, &plan, &fleet_1, &[&format!("unit=EX1; line=1; group={group}")]).unwrap_err();
    assert_eq!(why("strip / Panel"), "paths row 1: group names Panel, which isn't a level (Strip, Block, Seam), a grouping or a field of the table");
    assert_eq!(why("strip / Strip"), "paths row 1: group names Strip twice");
    assert!(why("strip /").contains("nothing between its strokes"));

    // Two pits with a strip 1 each: a strip and seam is one pit's.
    let mut pits = strip_table(2, 2);
    pits.columns[0] = TableColumn::text("Strip", vec![Some("1".into()); 8]);
    pits.columns.insert(0, TableColumn::text("Pit", (0..8).map(|r| Some(["A", "B"][r / 4].to_string())).collect()));
    pits.levels.insert(0, zd_core::TableLevel::new("Pit"));
    assert_eq!(made(&pits, &waste(&pits), "strip / seam"), each(&["1 / U", "1 / L", "1 / U", "1 / L"], 2));

    // South, strip 2, is first by its order.
    let rows = crate::groups::group_rows_from_table(&table(vec![text("grouping", &["Area", "Area"]), text("group", &["North", "South"]), text("how", &["range", "range"]), text("value", &["strip: 1", ""]), text("order", &["2", "1"])])).unwrap();
    let groups = crate::groups::work_out(&t, &rows, &Default::default()).unwrap();
    let on = groups.on(&t);
    let plan = crate::tasks::plan_tasks_grouped(&t, &dig_processes()[..1], &[], &groups).unwrap();
    assert_eq!(names(made(&on, &plan, "Area / seam")), ["South / U", "South / L", "North / U", "North / L"]);
    assert_eq!(names(made(&on, &plan, "seam / Area")), ["U / South", "U / North", "L / South", "L / North"]);
    assert_eq!(names(made(&on, &plan, "Area")), ["South", "North"]);
}

/// Picked horizons in the fewest words that keep only them: B1 whole; B2 and B3 their U; then one leaf the table hasn't.
#[test]
fn picked_horizons_are_said_in_words() {
    let t = strip_table(2, 3);
    let levels = t.level_names();
    let said = |picked: &[&str]| crate::paths::leaves_in_words(&t, &levels, 0, 1, &picked.iter().map(|p| p.split(' ').map(String::from).collect()).collect::<Vec<_>>());
    assert_eq!(said(&["1 B1 U", "1 B1 L", "1 B2 U", "1 B3 U"]).unwrap(), ["strip: 1; block: B1", "strip: 1; block: B2, B3; seam: U"]);
    assert_eq!(said(&["1 B1 l", "2 B1 L"]).unwrap(), ["strip: 1, 2; block: B1; seam: L"]);
    assert_eq!(said(&["1 B9 U"]).unwrap_err(), "it has no 1 › b9 › u");
    assert!(said(&["1 B1"]).unwrap_err().contains("named by its 3 words"));
}

/// Benches under the seams, two to a seam: a seam picked whole is its word alone, and the same bench of two seams one row.
#[test]
fn picked_benches_are_said_by_their_seam_where_all_are() {
    let mut t = strip_table(1, 2);
    let twice: Vec<TableColumn> = (0..3).map(|c| TableColumn::text(&t.columns[c].name, t.level_words()[c].iter().flat_map(|w| [Some(w.clone()), Some(w.clone())]).collect())).collect();
    t.columns = twice;
    t.columns.push(TableColumn::text("Bench", (0..8).map(|r| Some(["110", "100"][r % 2].to_string())).collect()));
    t.levels.push(zd_core::TableLevel::new("Bench"));
    let levels = t.level_names();
    let said = |picked: &[&str]| crate::paths::leaves_in_words(&t, &levels, 0, 1, &picked.iter().map(|p| p.split(' ').map(String::from).collect()).collect::<Vec<_>>()).unwrap();
    assert_eq!(said(&["1 B1 U 110", "1 B1 U 100"]), ["strip: 1; block: B1; seam: U"]);
    assert_eq!(said(&["1 B1 U 110", "1 B1 L 110"]), ["strip: 1; block: B1; seam: U, L; bench: 110"]);
    assert_eq!(said(&["1 B1 U 110", "1 B1 U 100", "1 B1 L 100"]), ["strip: 1; block: B1; seam: U", "strip: 1; block: B1; seam: L; bench: 100"]);
    assert_eq!(said(&["1 B1 U 110", "1 B1 U 100", "1 B1 L 110", "1 B1 L 100", "1 B2 L 110", "1 B2 L 100"]), ["strip: 1; block: B1", "strip: 1; block: B2; seam: L"]);
}

/// Four strips of one block, a Zone on each leaf. EX1 stays in zone N, strip 1's U and strip 2's L; EX2 in zone S, strip
/// 3's U and strip 4's L. Strip 2's L waits for its U, on EX2's next line; strip 4's for its U, on EX1's: at 10 h each
/// waits for the other for ever. EX1's stay is broken, first in the units; it digs strip 4's U 10 to 20 h, which lets EX2
/// go on. Everything is dug.
#[test]
fn a_stay_nothing_would_end_is_broken_and_said() {
    let mut t = strip_table(4, 1);
    let zone = ["N", "x", "x", "N", "S", "x", "x", "S"];
    t.columns.push(TableColumn::text("Zone", zone.iter().map(|z| Some(z.to_string())).collect()));
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0), ("EX2", 1000.0)]));
    let s = run(
        &t,
        &plan,
        &fleet,
        &[
            "unit=EX1; line=1; place=Zone: N; group=Zone; stay=yes",
            "unit=EX1; line=2; place=strip: 4 & seam: U",
            "unit=EX1; line=3; place=strip: 1, 3 & seam: L",
            "unit=EX2; line=1; place=Zone: S; group=Zone; stay=yes",
            "unit=EX2; line=2; place=strip: 2 & seam: U",
        ],
    );
    assert_eq!(dug(&plan, &s, 0)[..2], ["1 B1 U 0", "4 B1 U 10"]);
    assert_eq!(dug(&plan, &s, 1), ["3 B1 U 0", "4 B1 L 20", "2 B1 U 30"]);
    assert_eq!(s.waits.iter().map(|w| (w.unit, w.from, w.to, w.end)).collect::<Vec<_>>(), [(0, 10.0, 10.0, StayEnd::Broken), (1, 10.0, 20.0, StayEnd::WentOn)]);
}

/// Three strips of one block with waste and coal of 30, 10 and 20 to 10 a strip, half on each leaf. By `Waste BCM / Coal t`
/// up the strips go 2, 3, 1, down 1, 3, 2; by the total of a field that adds up, the same as up by it; as written, the
/// line's own way round.
#[test]
fn pieces_go_in_the_order_of_their_totals() {
    let mut t = strip_table(3, 1);
    let by_strip = |v: [f64; 3]| (0..6).map(|r| Some(v[r / 2] / 2.0)).collect::<Vec<_>>();
    t.columns.push(TableColumn { rule: Some(FieldRule::AddsUp), ..TableColumn::number("Waste BCM", "BCM", by_strip([30.0, 10.0, 20.0])) });
    t.columns.push(TableColumn::number("Coal t", "t", by_strip([10.0; 3])));
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0)]));
    let strips = |by: &str| {
        let r = reach_of(&t, &plan, &fleet, &[&format!("unit=EX1; line=1; place=strip: 3-1; group=strip{by}")]).unwrap();
        r.steps[0][0].pieces.iter().map(|p| (p.name.clone(), p.total)).collect::<Vec<_>>()
    };
    let hand = |v: [(&str, Option<f64>); 3]| v.map(|(n, x)| (n.to_string(), x)).to_vec();
    assert_eq!(strips(""), hand([("3", None), ("2", None), ("1", None)]));
    assert_eq!(strips("; groups by=Waste BCM / Coal t up"), hand([("2", Some(1.0)), ("3", Some(2.0)), ("1", Some(3.0))]));
    assert_eq!(strips("; groups by=Waste BCM / Coal t ↓"), hand([("1", Some(3.0)), ("3", Some(2.0)), ("2", Some(1.0))]));
    assert_eq!(strips("; groups by=Waste BCM"), hand([("2", Some(10.0)), ("3", Some(20.0)), ("1", Some(30.0))]));
    let e = reach_of(&t, &plan, &fleet, &["unit=EX1; line=1; group=strip; groups by=Coal t"]).unwrap_err();
    assert!(e.contains("Coal t: the field has no rule to total a piece by"), "{e}");
}

/// Three strips of one block, their middles at 0, 100 and 30 m north. Picking the nearest, EX1 starts on the line's first,
/// finishes strip 1, then strip 3 (30 m), then strip 2. Picking the lowest ash of what's released: 2 U (10), 3 U (15), 3 L (1),
/// 1 U (20), 1 L (5), 2 L (30); ordered by ash instead, the line's order is set before a start: 3 L waits for 3 U all the
/// same, so the first released in it are 2 U, 3 U, 3 L, then 1 U, 1 L, 2 L.
#[test]
fn a_line_picks_the_nearest_or_the_lowest_of_what_is_released() {
    let mut t = strip_table(3, 1);
    t.columns.push(TableColumn::number("Ash", "%", [20.0, 5.0, 10.0, 30.0, 15.0, 1.0].map(Some).to_vec()));
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0)]));
    let mut reach = reach_of(&t, &plan, &fleet, &["unit=EX1; line=1; pick=nearest"]).unwrap();
    assert!(reach.picks_nearest());
    reach.centres = [0.0, 0.0, 100.0, 100.0, 30.0, 30.0].map(|y| Some([0.0, y])).to_vec();
    let s = sequence(&plan, &reach, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
    assert_eq!(dug(&plan, &s, 0), ["1 B1 U 0", "1 B1 L 10", "3 B1 U 20", "3 B1 L 30", "2 B1 U 40", "2 B1 L 50"]);
    let low = ["2 B1 U 0", "3 B1 U 10", "3 B1 L 20", "1 B1 U 30", "1 B1 L 40", "2 B1 L 50"];
    assert_eq!(dug(&plan, &run(&t, &plan, &fleet, &["unit=EX1; line=1; pick=lowest Ash"]), 0), low);
    assert_eq!(dug(&plan, &run(&t, &plan, &fleet, &["unit=EX1; line=1; order=ash up"]), 0), low);
    assert_eq!(dug(&plan, &run(&t, &plan, &fleet, &["unit=EX1; line=1; pick=highest Ash"]), 0)[0], "1 B1 U 0");
    let s = run(&t, &plan, &fleet, &["unit=EX1; line=1; order=strip down"]);
    assert_eq!(dug(&plan, &s, 0)[..2], ["3 B1 U 0", "3 B1 L 10"]);
}

/// What doesn't read is refused, naming the row, and what does names the piece and label of each task.
#[test]
fn a_row_that_does_not_read_is_said() {
    let t = strip_table(2, 1);
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0)]));
    let why = |row: &str| reach_of(&t, &plan, &fleet, &[&format!("unit=EX1; line=1; {row}")]).unwrap_err();
    assert_eq!(why("stay=yes"), "paths row 1: stay needs a group: what it stays in, like strip");
    assert_eq!(why("groups by=x up"), "paths row 1: groups by needs a group: what it puts in order, like strip");
    assert_eq!(why("group=strip; claim=yes"), "paths row 1: claim needs stay: it's what keeps the unit in the group it claims");
    assert!(why("group=strip; stay=soon").contains("stay is \"soon\", yes, no or how long it waits"));
    assert!(why("group=Panel").contains("group names Panel, which isn't a level (Strip, Block, Seam), a grouping or a field"));
    assert!(why("pick=closest").contains("pick is \"closest\": first, nearest, lowest and a field"));
    assert!(why("pick=lowest cv").contains("pick names cv, which isn't a number field"));
    assert!(why("order=cv up").contains("order names cv, which isn't a level of the table (Strip, Block, Seam), a field, a grouping or a sort of yours"));
    let reach = reach_of(&t, &plan, &fleet, &["unit=EX1; line=1; group=strip; label=Box cut"]).unwrap();
    let last = reach.steps[0][0].tasks[3];
    assert_eq!((reach.piece_of(0, last), reach.label_of(0, last)), (Some("2"), Some("Box cut")));
}

/// Three strips of one block with waste of 30, 10 and 20 to coal of 10, 5 and 4 a leaf's half: ratios 3, 2 and 5. A sort
/// named `Leanest first` by the ratio down goes 3, 1, 2 on any line naming it, walked down 2, 1, 3. A column of words goes in the order first met, down the other way, and a
/// leaf with none last. A sort naming what the table hasn't is refused on the line that reads it.
#[test]
fn a_line_goes_by_a_sort_of_the_planners_own() {
    let mut t = strip_table(3, 1);
    let by_strip = |v: [f64; 3]| (0..6).map(|r| Some(v[r / 2])).collect::<Vec<_>>();
    t.columns.push(TableColumn::number("Waste", "BCM", by_strip([30.0, 10.0, 20.0])));
    t.columns.push(TableColumn::number("Coal", "t", by_strip([10.0, 5.0, 4.0])));
    t.columns.push(TableColumn::text("Rock", [Some("hard"), Some("hard"), None, None, Some("soft"), Some("soft")].map(|w| w.map(String::from)).to_vec()));
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0)]));
    let strips = |order: &str| {
        let leanest = sorts(&[("Leanest first", "Waste / Coal ↓, strip")]).unwrap();
        let r = reach_sorted(&t, &plan, &fleet, &[&format!("unit=EX1; line=1; order={order}")], &leanest).unwrap();
        let mut out: Vec<String> = r.steps[0][0].tasks.iter().map(|&k| plan.words[plan.tasks[k].row][0].clone()).collect();
        out.dedup();
        out.concat()
    };
    assert_eq!(strips("leanest FIRST"), "312");
    assert_eq!(strips("Leanest first ↓"), "213");
    assert_eq!(strips("Waste / Coal"), "213");
    assert_eq!(strips("Rock"), "132");
    assert_eq!(strips("Rock down"), "312");
    let odd = sorts(&[("Odd", "cv")]).unwrap();
    let e = reach_sorted(&t, &plan, &fleet, &["unit=EX1; line=1; order=Odd"], &odd).unwrap_err();
    assert!(e.starts_with("paths row 1: its sort Odd goes by cv, which isn't a level of the table (Strip, Block, Seam), a field or a grouping"), "{e}");
    assert!(reach_sorted(&t, &plan, &fleet, &["unit=EX1; line=1"], &odd).is_ok(), "one no line uses stops nothing");
}

/// A Sorts table that can't be read one way is refused, naming its row: a name twice, none, one a line would misread, one
/// the table has already, nothing to go by, and a sort going by another.
#[test]
fn a_sort_that_does_not_read_is_said() {
    let why = |rows: &[(&str, &str)]| sorts(rows).unwrap_err();
    assert_eq!(sorts(&[("Lean", "Waste / Coal ↓, strip"), ("", "")]).unwrap(), [Sort { row: 1, name: "Lean".into(), by: vec!["Waste / Coal ↓".into(), "strip".into()] }]);
    assert_eq!(why(&[("Lean", "strip"), ("LEAN", "block")]), "sorts row 2: LEAN is the name of row 1 too");
    assert_eq!(why(&[("", "strip")]), "sorts row 1: give it a name");
    assert_eq!(why(&[("Lean", ",")]), "sorts row 1: Lean says nothing to go by");
    assert!(why(&[("Lean, rich", "strip")]).contains("can't be a name"));
    assert!(why(&[("Lean / rich", "strip")]).contains("can't be a name"));
    assert!(why(&[("Dig down", "strip")]).contains("reads as a way round"));
    assert_eq!(why(&[("Lean", "strip"), ("Both", "lean down, block")]), "sorts row 2: Both goes by lean, which is a sort itself: write out what that one goes by");
    let e = named_apart(sorts(&[("Lean", "strip"), ("seam", "block")]).unwrap(), &strip_table(1, 1)).unwrap_err();
    assert_eq!(e, "sorts row 2: seam is the name of a level, field or grouping too: name the sort something else");
}

/// Rows sharing a line are one line, so what's said of the line is said on its first row: another row may say the same or
/// nothing. A stay takes a time in hours or days. A row with only a note is none.
#[test]
fn rows_sharing_a_line_agree_on_it() {
    let t = strip_table(3, 1);
    let (plan, fleet) = (waste(&t), fleet(&[("EX1", 1000.0)]));
    let both = |second: &str| reach_of(&t, &plan, &fleet, &["unit=EX1; line=1; place=strip: 1; group=strip; stay=2 days", &format!("unit=EX1; line=1; place=strip: 2-3{second}")]);
    for alike in ["", "; group=Strip", "; group=strip; stay=48h"] {
        let r = both(alike).unwrap();
        assert_eq!((r.steps[0].len(), r.steps[0][0].pieces.len(), r.steps[0][0].stay), (1, 3, Some(48.0)), "{alike}");
    }
    assert_eq!(both("; group=block").unwrap_err(), "paths row 2: its group isn't row 1's, which shares line 1 of EX1. Give them the same, or leave row 2's empty");
    assert!(both("; group=strip; stay=yes").unwrap_err().starts_with("paths row 2: its stay isn't row 1's"));
    let mut noted = paths(&["unit=EX1; line=1", "process="]);
    noted.columns.push(text("note", &["the lot", "the end"]));
    assert_eq!(paths_from_table(&noted, &[], &dig_processes()[..1], &[], &fleet).unwrap().len(), 1);
}
