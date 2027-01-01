//! Other rows in a formula (the Build Plan's "Table calculations plan", TC2, `docs/decisions/0151-other-rows.md`): running
//! totals, shares, the next blocks, averages over some rows and places, on the pit of four strips of four blocks; the same
//! calls on a table with other levels and fields; and another table's rows counted by a date.

#[path = "common/formula_pit.rs"]
mod formula_pit;

use formula_pit::*;
use serde_json::{Value, json};
use zd_commands::Session;
use zd_commands::table_calc::{check_typed, trace};
use zd_commands::table_grid::{GridAsk, grid_with};
use zd_core::{CalculatedColumn, ColumnValues, FieldRule, ObjectId, Table, TableColumn, TableLevel};

fn add(s: &mut Session, id: ObjectId, name: &str, script: &str, rule: Value) {
    s.run("table.calculate", json!({ "table": id, "column": column(name, script, rule) })).unwrap_or_else(|e| panic!("{name}: {e}"));
}

fn nothing() -> Value {
    json!({ "by": "same", "total": "nothing" })
}

fn last() -> Value {
    json!({ "by": "same", "total": "last" })
}

/// A column's value on every block, the pit's in the table's own order, and on the whole pit.
fn values(s: &Session, id: ObjectId, name: &str) -> (Vec<f64>, Option<f64>) {
    let g = grid(s, id, &[name], true);
    assert!(g.said.is_empty(), "{name}: {:?}", g.said);
    let blocks = g.rows.iter().filter(|r| r.row.is_some()).map(|r| r.cells[0].as_ref().map_or(f64::NAN, |_| number(&r.cells[0]))).collect();
    (blocks, g.rows[0].cells[0].as_ref().map(|_| number(&g.rows[0].cells[0])))
}

/// What each block adds to the margin in $k, worked out here.
fn margins() -> Vec<f64> {
    (0..16).map(|i| COAL[i] * (if OUT[i] < "2027-07-01" { 104.0 } else { 94.0 }) - WASTE[i] * 7.2 - COAL[i] * 30.0).collect()
}

/// The best block first, each adds its margin to those before it: the most is 20,672 $k, on the 13th block, and all
/// sixteen end at the pit's own 18,296.
#[test]
fn a_running_margin_best_block_first() {
    let (mut s, id) = planned();
    add(&mut s, id, "so_far", r#"rows(by="margin down", upto=True).total("margin")"#, last());
    add(&mut s, id, "rank", r#"rows(by="margin down").place()"#, nothing());
    let (so_far, pit) = values(&s, id, "so_far");
    let (rank, _) = values(&s, id, "rank");
    let mut best = margins();
    best.sort_by(|a, b| b.total_cmp(a));
    for (k, margin) in margins().iter().enumerate() {
        let place = best.iter().position(|m| m == margin).unwrap();
        near(rank[k], place as f64 + 1.0, "its place");
        near(so_far[k], best[..=place].iter().sum(), "its running margin");
    }
    let most = (0..16).max_by(|&a, &b| so_far[a].total_cmp(&so_far[b])).unwrap();
    assert_eq!((rank[most], so_far[most].round()), (13.0, 20_672.0));
    near(so_far[rank.iter().position(|r| *r == 16.0).unwrap()], 18_296.0, "the last of them");
    // On the pit, the table's own last row: strip 4's B4, wherever it ranks.
    near(pit.unwrap(), so_far[15], "the pit shows its last block's");
}

/// From strip 1's B1 the next four blocks are its B2, B3 and B4 and strip 2's B1: 1,910 kBCM over 307 kt, 6.221.
#[test]
fn the_next_four_blocks_strip_ratio() {
    let (mut s, id) = planned();
    add(&mut s, id, "ahead", r#"rows(next=4).total("waste") / rows(next=4).total("coal")"#, nothing());
    let g = grid(&s, id, &["ahead"], true);
    let blocks: Vec<Option<f64>> = g.rows.iter().filter(|r| r.row.is_some()).map(|r| r.cells[0].as_ref().map(|_| number(&r.cells[0]))).collect();
    near(blocks[0].unwrap(), 1_910.0 / 307.0, "strip 1 B1");
    assert_eq!((blocks[0].unwrap() * 1_000.0).round(), 6_221.0);
    near(blocks[14].unwrap(), 840.0 / 73.0, "only one is left");
    // None after the last: a division by no coal, said.
    assert_eq!((blocks[15], g.rows[0].cells[0].is_none()), (None, true));
    assert!(g.said[0].contains("no value on 1 row") && g.said[0].contains("strip 4, B4") | g.said[0].contains('4'), "{:?}", g.said);
}

/// A share of its strip, the ash of the blocks under 18 % by their tonnes (16.66 %), and how many there are.
#[test]
fn a_share_and_an_average_of_some_rows() {
    let (mut s, id) = planned();
    add(&mut s, id, "share", r#"row.coal / rows(within="strip").total("coal")"#, sum());
    add(&mut s, id, "clean_ash", r#"rows(where="ash: <18").average("ash", by="coal")"#, last());
    add(&mut s, id, "clean_blocks", r#"rows(where="ash: <18", within="strip").count()"#, last());
    let (share, pit) = values(&s, id, "share");
    near(share[0], 78.0 / 305.0, "strip 1 B1's share");
    near(pit.unwrap(), 4.0, "four strips of 1 each");
    let clean: Vec<usize> = (0..16).filter(|&i| ASH[i] < 18.0).collect();
    let want = clean.iter().map(|&i| ASH[i] * COAL[i]).sum::<f64>() / clean.iter().map(|&i| COAL[i]).sum::<f64>();
    let (ash, _) = values(&s, id, "clean_ash");
    ash.iter().for_each(|a| near(*a, want, "the ash of those under 18"));
    assert_eq!((want * 100.0).round(), 1_666.0);
    assert_eq!(values(&s, id, "clean_blocks").0, (0..16).map(|i| clean.iter().filter(|&&c| c / 4 == i / 4).count() as f64).collect::<Vec<_>>());
}

/// A filter on the screen takes rows away and changes no number on those left.
#[test]
fn a_filter_on_the_screen_never_changes_a_number() {
    let (mut s, id) = planned();
    add(&mut s, id, "so_far", r#"rows(by="margin down", upto=True).total("margin")"#, last());
    let all = values(&s, id, "so_far").0;
    let ask = GridAsk { group: vec!["strip".into()], open: vec![vec!["3".into()]], columns: vec!["so_far".into()], when: [("strip".to_string(), "3".to_string())].into(), ..Default::default() };
    let g = grid_with(&table(&s, id), &ask, s.project()).unwrap();
    let left: Vec<f64> = g.rows.iter().filter(|r| r.row.is_some()).map(|r| number(&r.cells[0])).collect();
    assert_eq!(left, all[8..12]);
}

/// The same calls on trucks by area and shift, which know nothing of strips or coal.
#[test]
fn the_same_calls_on_any_table() {
    let mut s = session();
    let trucks = Table {
        columns: vec![
            TableColumn::text("area", words(&["North", "North", "North", "South", "South"])),
            TableColumn::text("shift", words(&["Day", "Night", "Swing", "Day", "Night"])),
            TableColumn::adding("loads", "", FieldRule::AddsUp, [40.0, 30.0, 10.0, 50.0, 20.0].map(Some).to_vec()),
            TableColumn::number("cycle", "min", [20.0, 24.0, 30.0, 18.0, 22.0].map(Some).to_vec()),
        ],
        levels: vec![TableLevel::new("area"), TableLevel::new("shift")],
        ..Default::default()
    };
    let id = put(&mut s, "Trucks", &trucks);
    add(&mut s, id, "so_far", r#"rows(by="cycle up", upto=True).total("loads")"#, last());
    add(&mut s, id, "share", r#"row.loads / rows(within="area").total("loads")"#, sum());
    add(&mut s, id, "mean_cycle", r#"rows(within="area").average("cycle", by="loads")"#, last());
    add(&mut s, id, "change", r#"row.cycle - rows(within="area", last=2).first("cycle")"#, nothing());
    let all = |name: &str| {
        let t = table(&s, id);
        let g = grid_with(&t, &GridAsk { group: vec!["area".into()], open: vec![vec!["North".into()], vec!["South".into()]], columns: vec![name.into()], ..Default::default() }, s.project()).unwrap();
        assert!(g.said.is_empty(), "{:?}", g.said);
        g.rows.iter().filter(|r| r.row.is_some()).map(|r| number(&r.cells[0])).collect::<Vec<_>>()
    };
    for (name, want) in [("so_far", [90.0, 140.0, 150.0, 50.0, 110.0]), ("share", [0.5, 0.375, 0.125, 5.0 / 7.0, 2.0 / 7.0]), ("change", [0.0, 4.0, 6.0, 0.0, 4.0]), ("mean_cycle", [22.75, 22.75, 22.75, 134.0 / 7.0, 134.0 / 7.0])] {
        all(name).iter().zip(want).for_each(|(got, want)| near(*got, want, name));
    }
}

/// The coal out by each month's end, from a table of months, counted by hand here: only `of=` and `where=` are used.
#[test]
fn another_table_s_rows_are_counted_by_a_date() {
    let (mut s, _) = planned();
    let ends = ["2027-01-31", "2027-03-31", "2027-06-30", "2027-07-31", "2027-12-31"];
    let months = Table { columns: vec![TableColumn::text("end", words(&ends))], ..Default::default() };
    let id = put(&mut s, "Months", &months);
    add(&mut s, id, "coal_out", r#"rows(of="Blocks", where="coal_out: <=" + row.end).total("coal") / 1000"#, last());
    // Another table's formula, worked out on it first.
    add(&mut s, id, "margin_out", r#"rows(of="Blocks", where="coal_out: <=" + row.end).total("margin")"#, last());
    let g = grid_with(&table(&s, id), &GridAsk { columns: vec!["coal_out".into(), "margin_out".into()], ..Default::default() }, s.project()).unwrap();
    assert!(g.said.is_empty(), "{:?}", g.said);
    let rows: Vec<&zd_commands::table_grid::GridRow> = g.rows.iter().filter(|r| r.row.is_some()).collect();
    assert_eq!(rows.len(), ends.len());
    for (row, end) in rows.iter().zip(ends) {
        let out = |v: &dyn Fn(usize) -> f64| (0..16).filter(|&i| OUT[i] <= end).map(v).sum::<f64>();
        near(number(&row.cells[0]), out(&|i| COAL[i]), end);
        near(number(&row.cells[1]), out(&|i| margins()[i]), end);
    }
    near(number(&rows[4].cells[1]), 18_296.0, "all of it");
}

/// What an editor says as it's typed: a name mistyped, on its line; a formula that reads itself; words for numbers.
#[test]
fn what_is_wrong_is_said_as_it_is_typed() {
    let (s, id) = planned();
    let t = table(&s, id);
    let said = |name: &str, script: &str| {
        let c = CalculatedColumn { name: name.into(), unit: String::new(), script: script.into(), words: false, rule: FieldRule::AddsUp, parameters: vec![], scripts: vec![], lookups: vec![], lookup_names: vec![], measure: false };
        check_typed(&t, &c, s.project()).problems.into_iter().map(|p| (p.line.unwrap_or(0), p.message)).collect::<Vec<_>>()
    };
    assert_eq!(said("x", r#"rows(by="margin down", upto=True).total("margin")"#), []);
    assert_eq!(said("x", r#"rows(upto=True).total("margn")"#), [(1, "there's no column margn (did you mean `margin`?)".to_string())]);
    assert_eq!(said("x", "def formula(row):\n    r = rows(by=\"grade up\")\n    row.x = r.place()"), [(2, "there's no column grade".to_string())]);
    assert_eq!(said("x", r#"rows(of="Prices", where="fromm: 1").count()"#), [(1, "there's no column fromm in Prices (did you mean `from`?)".to_string())]);
    assert!(said("x", r#"rows(upto=True).total("x")"#)[0].1.contains("x reads itself"));
    // Margin reads revenue; revenue adding up margins over other rows is a ring.
    assert!(said("revenue", r#"rows(within="strip").total("margin")"#)[0].1.contains("read each other"));
    // A value that's also the column's name isn't a read of it.
    assert_eq!(said("B1", r#"rows(where="block: B1").total("coal")"#), []);
    let none = said("x", r#"rows(of="Nowhere").count()"#);
    assert!(none[0].1.contains("can't look up Nowhere"), "{none:?}");
}

/// How a cell was worked out: which rows, how many and what they gave; on a group, why there's no one row to step from.
#[test]
fn a_cell_says_which_rows_it_read() {
    let (mut s, id) = planned();
    add(&mut s, id, "ahead", r#"rows(next=4).total("waste") / rows(next=4).total("coal")"#, again());
    add(&mut s, id, "strip_coal", r#"rows(within="strip").total("coal")"#, again());
    let t = table(&s, id);
    let of = |name: &str| t.calculated.iter().find(|c| c.name == name).unwrap();
    let one = trace(&t, of("ahead"), &[0], "1 B1", s.project()).unwrap();
    assert_eq!(one.reads, [("rows the next 4 (4 rows): total waste".to_string(), "1910000".to_string()), ("rows the next 4 (4 rows): total coal".to_string(), "307000".to_string())]);
    let strip = trace(&t, of("ahead"), &[0, 1, 2, 3], "1", s.project()).unwrap();
    assert!(strip.stopped.unwrap().message.contains("are from one row, and this is a group of them"));
    // Worked again on a strip, its own strip's rows are still known.
    let coal = trace(&t, of("strip_coal"), &[0, 1, 2, 3], "1", s.project()).unwrap();
    assert_eq!(coal.reads, [("rows strip 1 (4 rows): total coal".to_string(), "305000".to_string())]);
    assert_eq!(coal.sets, [("strip_coal".to_string(), "305000".to_string())]);
}

/// A table held out of order is stepped along as its grid lists it, the rows with no strip last.
#[test]
fn the_grid_s_order_and_the_formulas_are_one() {
    let mut s = session();
    let strips = ["10", "2", "", "1", "10", "2", "1", "B 3"];
    let names = ["B2", "B10", "B1", "B1", "B1", "B9", "B11", "B1"];
    let t = Table {
        columns: vec![TableColumn::text("strip", words(&strips)), TableColumn::text("block", words(&names)), TableColumn::text("seam", words(&["U", "L", "U", "U", "L", "U", "U", "U"])), TableColumn::adding("n", "", FieldRule::AddsUp, (1..=8).map(|i| Some(f64::from(i))).collect())],
        levels: vec![TableLevel::new("strip"), TableLevel::new("block"), TableLevel::new("seam")],
        ..Default::default()
    };
    let id = put(&mut s, "Mixed", &t);
    add(&mut s, id, "place", "rows().place()", nothing());
    let open: Vec<Vec<String>> = strips.iter().map(|w| vec![w.to_string()]).chain(strips.iter().zip(names).map(|(w, b)| vec![w.to_string(), b.to_string()])).collect();
    let g = grid_with(&table(&s, id), &GridAsk { group: vec!["strip".into(), "block".into()], open, columns: vec!["place".into()], ..Default::default() }, s.project()).unwrap();
    let places: Vec<f64> = g.rows.iter().filter(|r| r.row.is_some()).map(|r| number(&r.cells[0])).collect();
    assert_eq!(places, (1..=8).map(f64::from).collect::<Vec<_>>());
}

/// The large mine's size, 140,220 rows, each of the editor's examples. Prints times; a running total's end is checked
/// against the rows added up here.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_other_rows_on_a_large_mine() {
    let n = 140_220;
    let at = |f: &dyn Fn(usize) -> f64| (0..n).map(|i| Some(f(i))).collect::<Vec<_>>();
    let text = |f: &dyn Fn(usize) -> String| (0..n).map(|i| Some(f(i))).collect::<Vec<_>>();
    let coal = |i: usize| 1_000.0 + (i * 7_919 % 1_009) as f64;
    let mut s = session();
    let blocks = Table {
        columns: vec![
            TableColumn::text("strip", text(&|i| (i / 1_000).to_string())),
            TableColumn::text("block", text(&|i| format!("B{}", i / 10 % 100))),
            TableColumn::text("seam", text(&|i| format!("S{}", i % 10))),
            TableColumn::adding("coal", "t", FieldRule::AddsUp, at(&coal)),
            TableColumn::adding("waste", "BCM", FieldRule::AddsUp, at(&|i| 7_000.0 + (i % 331) as f64)),
            TableColumn::number("ash", "%", at(&|i| 10.0 + (i * 104_729 % 1_500) as f64 / 100.0)),
            TableColumn::text("coal_out", text(&|i| OUT[i % 16].to_string())),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel::new("block"), TableLevel::new("seam")],
        ..Default::default()
    };
    let id = put(&mut s, "Blocks", &blocks);
    let t0 = std::time::Instant::now();
    assert_eq!(blocks.own_order().len(), n);
    println!("the table's own order: {} ms", t0.elapsed().as_millis());
    add(&mut s, id, "margin", "row.coal * 74 - row.waste * 7.2", sum());
    for (name, script, rule) in [
        ("plain", "row.waste / 1000", sum()),
        ("so_far", r#"rows(by="margin down", upto=True).total("margin")"#, last()),
        ("share", r#"row.coal / rows(within="strip").total("coal")"#, sum()),
        ("ahead", r#"rows(next=4).total("waste") / max(rows(next=4).total("coal"), 1)"#, nothing()),
        ("clean_ash", r#"rows(where="ash: <18").average("ash", by="coal")"#, last()),
        ("rank", r#"rows(by="ash up").place()"#, nothing()),
        ("rank_in_block", r#"rows(within=["strip", "block"], by="ash up").place()"#, nothing()),
    ] {
        add(&mut s, id, name, script, rule);
        let t = std::time::Instant::now();
        let g = grid(&s, id, &[name], false);
        let ms = t.elapsed().as_millis();
        let c = CalculatedColumn { name: "tried".into(), unit: String::new(), script: script.into(), words: false, rule: FieldRule::AddsUp, parameters: vec![], scripts: vec![], lookups: vec![], lookup_names: vec![], measure: false };
        let t = std::time::Instant::now();
        assert!(check_typed(&table(&s, id), &c, s.project()).problems.is_empty());
        println!("{name}: {n} rows by strip in {ms} ms, checked as it's typed in {} ms", t.elapsed().as_millis());
        assert!(g.said.is_empty(), "{:?}", g.said);
    }
    let want: f64 = (0..n).map(|i| coal(i) * 74.0 - (7_000.0 + (i % 331) as f64) * 7.2).sum();
    let worked = zd_commands::table_calc::with_worked_out(&table(&s, id), &|c| c == "so_far" || c == "margin", s.project()).unwrap().0.unwrap();
    let Some(ColumnValues::Number(so_far)) = worked.column("so_far").map(|c| &c.values) else { panic!("numbers") };
    let Some(ColumnValues::Number(margin)) = worked.column("margin").map(|c| &c.values) else { panic!("numbers") };
    let end = (0..n).filter(|&i| margin[i] == margin.iter().copied().min_by(|a, b| a.unwrap().total_cmp(&b.unwrap())).unwrap()).filter_map(|i| so_far[i]).min_by(f64::total_cmp).unwrap();
    near(end, want, "every row's margin");
}
