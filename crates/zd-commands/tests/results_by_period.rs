//! A table's results by when they were dug (the Build Plan's "Table calculations plan", TC4, decision 0153), worked out by
//! hand.
//!
//! Strip S1 of blocks B1 and B2, seam U over L, each leaf 10,000 BCM of waste, 5,000 t of coal and 100 L of diesel, round the
//! clock from 31 January 2027, so January is its first 24 hours: EX1 at 1,000 BCM/h and LD1 at 500 t/h, so every task is 10 h.
//! EX1 digs B1 U from 0 h, B2 U from 10, B1 L from 20 and B2 L from 30; LD1 follows each by 10 h and is done at 50. So
//! January has all of B1 U, B2 U's waste and 4 h of its coal (2,000 t), and 4 h of B1 L's waste (4,000 BCM): 24,000 BCM and
//! 7,000 t of 40,000 and 20,000. Amounts are to 1e-6.

#[path = "common/formula_pit.rs"]
mod formula_pit;

use serde_json::{Value, json};
use zd_commands::Session;
use zd_commands::table_grid::{Cell, Grid, GridAsk, RowKind, grid_with};
use zd_core::{Body, ByPeriod, Every, ObjectId, Table};

const WASTE: &str = "waste";
const COAL: &str = "coal";

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("not a table") };
    (**t).clone()
}

/// A scenario on a table with EX1 on its waste and LD1 on its coal, run.
fn scenario(s: &mut Session, name: &str, t: ObjectId, from: &str, waste: f64, coal: f64) -> ObjectId {
    digging(s, name, t, from, [(WASTE, waste), (COAL, coal)])
}

/// As [`scenario`], on the fields given and at their rates.
fn digging(s: &mut Session, name: &str, t: ObjectId, from: &str, [(waste_field, waste), (coal_field, coal)]: [(&str, f64); 2]) -> ObjectId {
    let processes = import(s, &format!("{name} processes"), &format!("process,field,order,digs\nWaste dig,{waste_field},1,yes\nCoal dig,{coal_field},2,yes\n"));
    let calendars = import(s, &format!("{name} calendars"), &format!("calendar,from,hours\nSite,{from},24\n"));
    let equipment = import(s, &format!("{name} equipment"), "unit,calendar\nEX1,Site\nLD1,Site\n");
    let rates = import(s, &format!("{name} rates"), &format!("unit,process,rate\nEX1,Waste dig,{waste}\nLD1,Coal dig,{coal}\n"));
    s.run("schedule.new", json!({ "name": name, "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(s, name);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    id
}

/// The strip above, run as LOM, and at twice the rates as Fast: done at 25 h, its last hour in February.
fn mine() -> (Session, ObjectId) {
    let mut s = formula_pit::session();
    let t = import(&mut s, "Blocks", &format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t),diesel (L),ash (%)\nS1,B1,U,10000,5000,100,10\nS1,B1,L,10000,5000,100,20\nS1,B2,U,10000,5000,100,12\nS1,B2,L,10000,5000,100,24\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    scenario(&mut s, "LOM", t, "2027-01-31", 1_000.0, 500.0);
    scenario(&mut s, "Fast", t, "2027-01-31", 2_000.0, 1_000.0);
    (s, t)
}

fn put(s: &mut Session, t: ObjectId, name: &str, line: &str, rule: &str) {
    s.run("table.calculate", json!({ "table": t, "column": { "name": name, "script": line, "rule": { "by": rule } } })).unwrap();
}

fn all(v: &[&str]) -> Vec<String> {
    v.iter().map(|w| w.to_string()).collect()
}

fn by_month(s: &Session, t: ObjectId, scenario: &str, group: &[&str], open: &[&[&str]], columns: &[&str]) -> Grid {
    let by = Some(ByPeriod { scenario: named(s, scenario), every: Every::Month });
    grid_with(&table(s, t), &GridAsk { group: all(group), open: open.iter().map(|p| all(p)).collect(), columns: all(columns), by, ..Default::default() }, s.project()).unwrap()
}

/// Each row's label and cells, to 1e-6.
fn rows(g: &Grid) -> Vec<(String, Vec<Value>)> {
    let one = |c: &Option<Cell>| match c {
        Some(Cell::Text(w)) => json!(w),
        Some(Cell::Number(x)) => json!((x * 1e6).round() / 1e6),
        None => Value::Null,
    };
    g.rows.iter().map(|r| (r.label.clone(), r.cells.iter().map(one).collect())).collect()
}

fn row(label: &str, cells: &[f64]) -> (String, Vec<Value>) {
    (label.into(), cells.iter().map(|x| json!(x)).collect())
}

#[test]
fn a_block_dug_over_a_month_s_end_is_split_by_the_hours_either_side() {
    let (mut s, t) = mine();
    put(&mut s, t, "money", "row.coal * 100 - row.waste * 2", "sum");
    put(&mut s, t, "ratio", "row.waste / row.coal", "from_inputs");
    let g = by_month(&s, t, "LOM", &[], &[], &[WASTE, COAL, "money", "ratio"]);
    assert_eq!(g.period.as_deref(), Some("Month"));
    // January's ratio is its own 24,000 over 7,000, and its money 700,000 less 48,000.
    let ratio = |x: f64| (x * 1e6).round() / 1e6;
    assert_eq!(rows(&g), [row("All", &[40_000.0, 20_000.0, 1_920_000.0, 2.0]), row("2027-01", &[24_000.0, 7_000.0, 652_000.0, ratio(24.0 / 7.0)]), row("2027-02", &[16_000.0, 13_000.0, 1_268_000.0, ratio(16.0 / 13.0)])]);
    assert!(g.said.is_empty(), "{:?}", g.said);
    // A leaf in both months: three in January, three in February, of four.
    assert_eq!(g.rows.iter().map(|r| r.leaves).collect::<Vec<_>>(), [4, 3, 3]);
}

/// A month with one block in it is still a month, the block under it.
#[test]
fn a_month_with_one_block_is_still_a_month() {
    let (s, t) = mine();
    let by = Some(ByPeriod { scenario: named(&s, "LOM"), every: Every::Month });
    let when = [("Block".to_string(), "B2".to_string()), ("Seam".to_string(), "L".to_string())].into();
    let g = grid_with(&table(&s, t), &GridAsk { when, open: vec![all(&["2027-02"])], columns: all(&[COAL]), by, ..Default::default() }, s.project()).unwrap();
    assert_eq!(rows(&g), [row("All", &[5_000.0]), row("2027-02", &[5_000.0]), row("S1 B2 L", &[5_000.0])]);
    assert_eq!((g.rows[1].kind, &g.rows[2].path), (RowKind::Group, &all(&["2027-02"])));
}

/// Ash is weighted by the coal dug in the month, and a block's own value isn't shared out.
#[test]
fn a_quality_is_weighted_by_the_coal_dug_in_the_month() {
    let (mut s, t) = mine();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": "ash", "rule": { "by": "weighted_by", "field": COAL } }] })).unwrap_or_else(|e| panic!("{e}"));
    let g = by_month(&s, t, "LOM", &[], &[&["2027-01"]], &[COAL, "ash"]);
    // 5,000 t at 10 and 2,000 at 12; then 3,000 at 12, 5,000 at 20 and 5,000 at 24.
    let ash = |x: f64| json!((x * 1e6).round() / 1e6);
    assert_eq!(rows(&g)[1].1[1], ash(74_000.0 / 7_000.0));
    assert_eq!(rows(&g).last().unwrap().1[1], ash(256_000.0 / 13_000.0));
    let leaves: Vec<_> = g.rows.iter().filter(|r| r.kind == RowKind::Leaf).map(|r| (r.label.as_str(), r.row)).collect();
    assert_eq!(leaves, [("S1 B1 U", Some(0)), ("S1 B1 L", Some(1)), ("S1 B2 U", Some(2))]);
    assert_eq!(rows(&g)[4], ("S1 B2 U".into(), vec![json!(2_000.0), json!(12.0)]));
}

/// The diesel is no process's field: 10 h of 10 in January for B1 U, 14 of 20 h for B2 U, 4 of 20 for B1 L. Named under
/// Reporting fields to go with the waste, it's 1, 1 and 0.4 of them.
#[test]
fn a_field_no_process_digs_goes_by_the_hours_worked_till_the_planner_says_which() {
    let (mut s, t) = mine();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": "diesel", "rule": { "by": "sum" } }] })).unwrap();
    let lom = named(&s, "LOM");
    s.run("schedule.run", json!({ "schedule": lom })).unwrap();
    let g = by_month(&s, t, "LOM", &[], &[], &["diesel"]);
    assert_eq!(rows(&g), [row("All", &[400.0]), row("2027-01", &[190.0]), row("2027-02", &[210.0])]);
    assert_eq!(g.said, ["diesel: shared over the months by the hours worked on each block, since no process of LOM digs it. Name the process it goes with under LOM's Reporting fields"]);
    let fields = import(&mut s, "Fields", "field,process\ndiesel,Waste dig\n");
    s.run("schedule.set", json!({ "schedule": lom, "parts": { "fields": fields } })).unwrap_or_else(|e| panic!("{e}"));
    let g = by_month(&s, t, "LOM", &[], &[], &["diesel"]);
    assert_eq!((rows(&g), g.said.len()), (vec![row("All", &[400.0]), row("2027-01", &[240.0]), row("2027-02", &[160.0])], 0));
}

/// Each process digs a formula, ROM coal through another: 90% of the coal, at 450 t/h, so the same hours as LOM. The in situ
/// coal goes with the ROM coal and the waste with the dirt (decision 0159), by hand as LOM's own months.
#[test]
fn what_a_dug_formula_reads_goes_with_what_digs_it() {
    let (mut s, t) = mine();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": "diesel", "rule": { "by": "sum" } }] })).unwrap();
    put(&mut s, t, "kept", "row.coal + row.diesel * 0", "sum");
    put(&mut s, t, "rom", "row.kept * 0.9", "sum");
    put(&mut s, t, "dirt", "row.waste * 1.1 + row.diesel * 0", "sum");
    digging(&mut s, "ROM", t, "2027-01-31", [("dirt", 1_100.0), ("rom", 450.0)]);
    let g = by_month(&s, t, "ROM", &[], &[], &[WASTE, COAL, "rom", "diesel"]);
    assert_eq!(rows(&g), [row("All", &[40_000.0, 20_000.0, 18_000.0, 400.0]), row("2027-01", &[24_000.0, 7_000.0, 6_300.0, 190.0]), row("2027-02", &[16_000.0, 13_000.0, 11_700.0, 210.0])]);
    // Both formulas read the diesel, so nothing says which it goes with.
    assert_eq!(g.said.len(), 1, "{:?}", g.said);
    assert!(g.said[0].starts_with("diesel: shared over the months by the hours worked"), "{:?}", g.said);
}

/// A formula that isn't in proportion, $1,000 a leaf, counts the two leaves dug over the month's end twice: said.
#[test]
fn months_that_dont_add_up_to_the_whole_are_said() {
    let (mut s, t) = mine();
    put(&mut s, t, "setting_up", "1000", "sum");
    let g = by_month(&s, t, "LOM", &[], &[], &["setting_up"]);
    assert_eq!(rows(&g), [row("All", &[4_000.0]), row("2027-01", &[3_000.0]), row("2027-02", &[3_000.0])]);
    assert_eq!(g.said, ["setting_up: the months add up to 6,000 and the whole is 4,000, 2,000 more. Its formula gives a part of a block something other than that part of the block's own"]);
}

/// What a formula reads of the schedule and of other rows, in a month: the month's part of what was done, the block's own
/// dates, and the whole strip. Another scenario's goes by each block's share of it.
#[test]
fn a_formula_in_a_month_reads_what_was_done_in_it_and_other_rows_whole() {
    let (mut s, t) = mine();
    put(&mut s, t, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, "from_inputs");
    put(&mut s, t, "fast_dug", r#"schedule("Fast", process="Coal dig").done()"#, "sum");
    put(&mut s, t, "of_strip", r#"row.coal / rows(within="Strip").total("coal") * 100"#, "sum");
    s.run("table.calculate", json!({ "table": t, "column": { "name": "out", "script": r#"schedule("LOM", process="Coal dig").finish()"#, "words": true, "rule": { "by": "from_inputs" } } })).unwrap();
    let g = by_month(&s, t, "LOM", &[], &[&["2027-01"]], &["coal_dug", "of_strip", "fast_dug"]);
    // Fast by the hours of LOM: 1, 0.7 and 0.2 of 5,000 t.
    assert_eq!(rows(&g)[0], row("All", &[20_000.0, 100.0, 20_000.0]));
    assert_eq!(rows(&g)[1], row("2027-01", &[7_000.0, 35.0, 9_500.0]));
    assert_eq!(rows(&g).last().unwrap(), &row("2027-02", &[13_000.0, 65.0, 10_500.0]));
    assert!(g.said.is_empty(), "{:?}", g.said);
    let g = by_month(&s, t, "LOM", &["Block"], &[&["2027-01"], &["2027-01", "B2"]], &["coal_dug", "out"]);
    let b2 = rows(&g).into_iter().find(|r| r.0 == "S1 U").unwrap();
    assert_eq!(b2.1, [json!(2_000.0), json!("2027-02-01 06:00")]);
}

/// A table of other blocks by the same names: what wasn't dug is its own group, last, and the rows sorted keep the months
/// in order. B1's 24 h of 40 in January, B2's 14 of 40.
#[test]
fn what_was_never_dug_is_last_and_the_months_stay_in_order() {
    let (mut s, _) = mine();
    let blocks = import(&mut s, "Block costs", "strip,block,cost\ns1,b1,10\ns1,b2,12\ns1,b9,5\n,,1\n");
    s.run("table.fields", json!({ "table": blocks, "fields": [{ "name": "cost", "rule": { "by": "sum" } }] })).unwrap_or_else(|e| panic!("{e}"));
    let by = Some(ByPeriod { scenario: named(&s, "LOM"), every: Every::Month });
    let sort = serde_json::from_value(json!({ "column": "cost", "descending": true })).unwrap();
    let g = grid_with(&table(&s, blocks), &GridAsk { columns: all(&["cost"]), sort, by, ..Default::default() }, s.project()).unwrap();
    assert_eq!(rows(&g), [row("All", &[28.0]), row("2027-01", &[10.2]), row("2027-02", &[11.8]), row("Not dug", &[6.0])]);
    for (every, label) in [(Every::Quarter, "2027 Q1"), (Every::Year, "2027")] {
        let by = Some(ByPeriod { scenario: named(&s, "LOM"), every });
        let g = grid_with(&table(&s, blocks), &GridAsk { columns: all(&["cost"]), by, ..Default::default() }, s.project()).unwrap();
        assert_eq!(rows(&g), [row("All", &[28.0]), row(label, &[22.0]), row("Not dug", &[6.0])]);
    }
}

/// The plan's own answer: margin by month, $k, 11 months adding to 18,296, with each month's cost worked out apart from
/// the engine from the two diggers' hours.
#[test]
fn the_margin_by_month_is_eleven_months_adding_to_the_whole() {
    let (mut s, t) = formula_pit::planned();
    let (waste_rate, coal_rate) = (1_250.0, 500.0);
    scenario(&mut s, "LOM", t, "2027-01-01", waste_rate, coal_rate);
    let g = by_month(&s, t, "LOM", &[], &[], &["cost", "margin"]);
    let months: Vec<&str> = g.rows[1..].iter().map(|r| r.label.as_str()).collect();
    assert_eq!(months, (1..=11).map(|m| format!("2027-{m:02}")).collect::<Vec<_>>());
    let of = |k: usize| g.rows[1..].iter().map(|r| formula_pit::number(&r.cells[k])).collect::<Vec<_>>();
    formula_pit::near(formula_pit::number(&g.rows[0].cells[1]), 18_296.0, "the whole");
    formula_pit::near(of(1).iter().sum(), 18_296.0, "the months");
    assert!(g.said.is_empty(), "{:?}", g.said);
    let ends: Vec<f64> = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30].iter().scan(0.0, |h, d| { *h += f64::from(*d) * 24.0; Some(*h) }).collect();
    let mut cost = [0.0; 11];
    let mut spend = |from: f64, to: f64, each_hour: f64| {
        let mut start = 0.0;
        for (c, end) in cost.iter_mut().zip(&ends) {
            *c += (to.min(*end) - from.max(start)).max(0.0) * each_hour;
            start = *end;
        }
    };
    let (mut waste_at, mut coal_at) = (0.0, 0.0);
    for (w, c) in formula_pit::WASTE.iter().zip(formula_pit::COAL) {
        let to = waste_at + w * 1_000.0 / waste_rate;
        spend(waste_at, to, waste_rate * 7.2 / 1_000.0);
        waste_at = to;
        let from = f64::max(coal_at, to);
        coal_at = from + c * 1_000.0 / coal_rate;
        spend(from, coal_at, coal_rate * 30.0 / 1_000.0);
    }
    of(0).iter().zip(cost).for_each(|(a, b)| formula_pit::near(*a, b, "a month's cost"));
}

/// The run's own output, a row a task, by month; and what's put on it stays through the next run.
#[test]
fn the_output_by_month_and_its_formulas_stay_through_a_run() {
    let (mut s, t) = mine();
    let output = named(&s, "LOM output");
    put(&mut s, output, "haulage", r#"row["Done\\Waste dig"] * 2"#, "sum");
    put(&mut s, output, "margin", r#"row["Done\\Coal dig"] * 100 - row.haulage"#, "from_inputs");
    let lom = named(&s, "LOM");
    s.run("table.save_view", json!({ "table": output, "name": "By month", "columns": ["haulage", "margin"], "by": { "scenario": lom, "every": "month" } })).unwrap();
    let months = [row("All", &[80_000.0, 1_920_000.0]), row("2027-01", &[48_000.0, 652_000.0]), row("2027-02", &[32_000.0, 1_268_000.0])];
    assert_eq!(rows(&by_month(&s, output, "LOM", &[], &[], &["haulage", "margin"])), months);
    // Half the coal rate: each coal task is 20 h, and a block's lower waste waits for its upper coal, so EX1 stops at 20 h
    // till B1 U's is out at 30. January has 20,000 BCM.
    let rates = named(&s, "LOM rates");
    s.run("table.set_rows", json!({ "table": rates, "columns": ["unit", "process", "rate"], "rows": [["EX1", "Waste dig", "1000"], ["LD1", "Coal dig", "250"]] })).unwrap();
    s.run("schedule.run", json!({ "schedule": lom })).unwrap();
    let now = table(&s, output);
    assert_eq!(now.calculated.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["haulage", "margin"]);
    assert_eq!((now.views.len(), now.views[0].by.map(|b| b.every)), (1, Some(Every::Month)));
    // B1 U's coal from 10 h to 30: 14 of its 20 h in January, 3,500 t.
    let g = by_month(&s, output, "LOM", &[], &[], &["haulage", "margin"]);
    assert_eq!(rows(&g)[1], row("2027-01", &[40_000.0, 310_000.0]));
    // And each block's own, off the scenario's table.
    assert_eq!(rows(&by_month(&s, t, "LOM", &[], &[], &[COAL]))[1], row("2027-01", &[3_500.0]));
}

/// A cell in a month is traced on that month's part of it.
#[test]
fn a_month_s_figure_is_traced_on_what_was_dug_in_it() {
    let (mut s, t) = mine();
    put(&mut s, t, "ratio", "row.waste / row.coal", "from_inputs");
    let held = table(&s, t);
    let by = ByPeriod { scenario: named(&s, "LOM"), every: Every::Month };
    let traced = |rows: &[usize]| zd_commands::table_calc::trace_in(&held, &held.calculated[0], rows, "January", s.project(), by, "2027-01").unwrap();
    assert!(traced(&[0, 1, 2, 3]).before.contains(&("coal".into(), Some(7_000.0))), "{:?}", traced(&[0, 1, 2, 3]).before);
    let one = traced(&[2]);
    assert!(one.before.contains(&("coal".into(), Some(2_000.0))) && one.before.contains(&("waste".into(), Some(10_000.0))), "{:?}", one.before);
}

#[test]
fn a_scenario_not_run_or_deleted_is_refused_in_words() {
    let (mut s, t) = mine();
    let lom = named(&s, "LOM");
    let by = Some(ByPeriod { scenario: lom, every: Every::Month });
    s.run("object.delete", json!({ "object": lom })).unwrap();
    let e = grid_with(&table(&s, t), &GridAsk { by, ..Default::default() }, s.project()).unwrap_err();
    assert!(e.contains("since been deleted"), "{e}");
}

/// A large mine's 140,220 leaves, 50 number columns and the four formulas by month, against the same not by month.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_a_large_mine_by_month() {
    let n = 140_220;
    let more: Vec<String> = (0..46).map(|k| format!("f{k}")).collect();
    let mut csv = format!("Strip,Block,Seam,{WASTE} (m3),{COAL} (t),{}\n", more.join(","));
    let tail = vec!["1"; 46].join(",");
    for i in 0..n {
        csv.push_str(&format!("S{},B{},M{},10000,5000,{tail}\n", i / 1_000, i / 10 % 100, i % 10));
    }
    let mut s = formula_pit::session();
    let t = import(&mut s, "Blocks", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    scenario(&mut s, "LOM", t, "2027-01-01", 20_000.0, 10_000.0);
    put(&mut s, t, "revenue", "row.coal * 104 / 1000", "sum");
    put(&mut s, t, "cost", "(row.waste * 7.2 + row.coal * 30) / 1000", "sum");
    put(&mut s, t, "margin", "row.revenue - row.cost", "from_inputs");
    put(&mut s, t, "coal_dug", r#"schedule("LOM", process="Coal dig").done()"#, "sum");
    let lom = named(&s, "LOM");
    let held = table(&s, t);
    let at = std::time::Instant::now();
    zd_commands::builtin::schedule_results(s.project(), lom).unwrap();
    println!("the Output page: {} ms", at.elapsed().as_millis());
    for m in [("waste_coal", "row.waste / row.coal"), ("margin_t", "row.margin / row.coal")] {
        s.run("table.calculate", json!({ "table": t, "column": { "name": m.0, "script": m.1, "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    }
    for what in ["by month", "by day"] {
        let at = std::time::Instant::now();
        let m = zd_commands::builtin::schedule_measures(s.project(), lom, what).unwrap();
        println!("two measures {what}: {} ms, {} periods", at.elapsed().as_millis(), m.measures[0].each.len());
    }
    for (what, columns) in [("four formulas", all(&[WASTE, COAL, "revenue", "cost", "margin", "coal_dug"])), ("three formulas", all(&["revenue", "cost", "margin"])), ("every column", Vec::new())] {
        for by in [None, Some(ByPeriod { scenario: lom, every: Every::Month })] {
            let at = std::time::Instant::now();
            let g = grid_with(&held, &GridAsk { columns: columns.clone(), by, ..Default::default() }, s.project()).unwrap();
            println!("{what}, {}: {} ms, {} groups", if by.is_some() { "by month" } else { "as it is" }, at.elapsed().as_millis(), g.rows.len() - 1);
            assert!(g.said.iter().all(|w| w.contains("by the hours")), "{:?}", g.said);
        }
    }
}
