//! Views and charts on a table (decision 0117, the Build a table plan, workstream 3a): kept by name, each change one
//! undo, saved in the `.zdp`; and charts worked out in the engine, every mark added up by its field's own rule.
//!
//! The table: strips 1 to 3, strip 1 one row in seam U (100 t at 10 % ash), strip 2 two (U 120 t at 12 %, L 80 t at
//! 16 %), strip 3 one (U 300 t at 20 %), ash weighted by tonnes. Strip tonnes are 100, 200 and 300 t; the tonnes add to
//! 600 t; strip 2's ash is (120 × 12 + 80 × 16) / 200 = 13.6 %; seam U on strips 1 and 3 is (100 × 10 + 300 × 20) / 400
//! = 17.5 %, where an average of the two rows would say 15 %.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::table_chart::{MOST_POINTS, analyse_lists, chart_mark_rows, mark_rows, saved_chart, table_chart};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, ChartKind, FieldRule, ObjectId, Table, TableChart, TableColumn, TableLevel, WeightBy};
use zd_io::ProjectStore;

/// Sums of a few tonnes and their weighted averages: exact but for rounding.
const TOLERANCE: f64 = 1e-9;

struct PutTable;

#[derive(Serialize, Deserialize)]
struct PutTableParams {
    name: String,
    table: Table,
}

impl Command for PutTable {
    type Params = PutTableParams;
    const NAME: &'static str = "test.put_table";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "put a table", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, _: &Inputs<'_>, p: &PutTableParams) -> Result<Outcome, CommandError> {
        Ok(Outcome::new(vec![Change::CreateAs { id: ObjectId::new(), name: p.name.clone(), layer: "tables".into(), attributes: Attributes::new(), body: Body::Table(Arc::new(p.table.clone())) }]))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, PutTable);
    Session::new(registry)
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= TOLERANCE * b.abs().max(1.0), "{what}: {a} against {b}");
}

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| Some(w.to_string())).collect()
}

fn numbers(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x)).collect()
}

/// The table the module's note sets out.
fn strips() -> Table {
    Table {
        columns: vec![
            TableColumn::text("strip", words(&["1", "2", "2", "3"])),
            TableColumn::text("seam", words(&["U", "U", "L", "U"])),
            TableColumn::adding("tonnes", "t", FieldRule::AddsUp, numbers(&[100.0, 120.0, 80.0, 300.0])),
            TableColumn::adding("ash", "%", FieldRule::WeightedBy(WeightBy { field: "tonnes".into(), times: None }), numbers(&[10.0, 12.0, 16.0, 20.0])),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel { name: "seam".into(), default: None, positions: vec!["U".into(), "L".into()], fixed: false, seam: None }],
        ..Default::default()
    }
}

fn put(s: &mut Session, table: Table) -> ObjectId {
    created(&s.run("test.put_table", json!({ "name": "Strips", "table": table })).unwrap())[0]
}

fn table(s: &Session, id: ObjectId) -> Table {
    match &s.project().object(id).unwrap().body {
        Body::Table(t) => (**t).clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn chart(kind: ChartKind, fields: &[&str]) -> TableChart {
    TableChart { id: ObjectId::new(), name: "c".into(), kind, when: BTreeMap::new(), fields: fields.iter().map(|f| f.to_string()).collect(), along: None, period: None, step: None, by: None, count_rows: false }
}

fn none(_: ObjectId) -> Option<Arc<zd_core::Object>> {
    None
}

#[test]
fn bars_by_strip_are_the_strips_tonnes() {
    let t = strips();
    let c = table_chart(&t, &TableChart { along: Some("strip".into()), ..chart(ChartKind::Bars, &["tonnes"]) }, &none).unwrap();
    assert_eq!(c.categories, ["1", "2", "3"]);
    assert_eq!(c.series.len(), 1);
    let values: Vec<f64> = c.series[0].marks.iter().map(|m| m.value.unwrap()).collect();
    for (v, want) in values.iter().zip([100.0, 200.0, 300.0]) {
        near(*v, want, "a strip's tonnes");
    }
    assert!(c.series[0].adds_up, "tonnes stack");
    assert_eq!(c.series[0].marks[1].rows, 2);
    assert_eq!(c.series[0].marks[1].words, BTreeMap::from([("strip".to_string(), "2".to_string())]), "a bar's words pick its rows");

    // Stacked by seam, in the seam level's own order (U over L): strip 2 is 120 t of U and 80 t of L, the stack 200 t.
    let c = table_chart(&t, &TableChart { along: Some("strip".into()), by: Some("seam".into()), ..chart(ChartKind::Bars, &["tonnes"]) }, &none).unwrap();
    let names: Vec<&str> = c.series.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["U", "L"]);
    near(c.series[0].marks[1].value.unwrap(), 120.0, "strip 2 U");
    near(c.series[1].marks[1].value.unwrap(), 80.0, "strip 2 L");
    assert_eq!(c.series[1].marks[0].value, None, "strip 1 has no L: no bar, not 0");
    assert_eq!(c.series[1].marks[1].words, BTreeMap::from([("strip".to_string(), "2".to_string()), ("seam".to_string(), "L".to_string())]));
    for i in 0..3 {
        let stack: f64 = c.series.iter().filter_map(|s| s.marks[i].value).sum();
        near(stack, [100.0, 200.0, 300.0][i], "a stack adds to its strip");
    }
    assert_eq!(chart_mark_rows(&t, &TableChart { along: Some("strip".into()), by: Some("seam".into()), ..chart(ChartKind::Bars, &["tonnes"]) }, 1, 1, &none).unwrap(), [2], "the rows under strip 2's L");
}

#[test]
fn ash_is_weighted_by_tonnes_never_averaged() {
    let t = strips();
    let mut c = TableChart { along: Some("seam".into()), ..chart(ChartKind::Bars, &["ash"]) };
    c.when = BTreeMap::from([("strip".to_string(), "1, 3".to_string())]);
    let v = table_chart(&t, &c, &none).unwrap();
    assert_eq!(v.categories, ["U"]);
    near(v.series[0].marks[0].value.unwrap(), 17.5, "U ash on strips 1 and 3 by tonnes");
    assert!((v.series[0].marks[0].value.unwrap() - 15.0).abs() > 1.0, "not the rows' average");
    assert!(!v.series[0].adds_up, "a quality's bars sit side by side");
    assert_eq!(v.rows, 2);

    // A line of ash along strip: 10, 13.6 and 20 %.
    let line = table_chart(&t, &TableChart { along: Some("strip".into()), ..chart(ChartKind::Line, &["ash", "tonnes"]) }, &none).unwrap();
    assert_eq!(line.series.len(), 2, "a series a field");
    for (m, want) in line.series[0].marks.iter().zip([10.0, 13.6, 20.0]) {
        near(m.value.unwrap(), want, "a strip's ash");
    }
}

#[test]
fn a_histogram_s_bins_add_up_to_the_total() {
    let t = strips();
    let h = table_chart(&t, &TableChart { step: Some(5.0), ..chart(ChartKind::Histogram, &["ash"]) }, &none).unwrap();
    assert_eq!(h.categories, ["10–15", "15–20", "20–25"]);
    let tonnes: Vec<f64> = h.series[0].marks.iter().map(|m| m.value.unwrap()).collect();
    for (v, want) in tonnes.iter().zip([220.0, 80.0, 300.0]) {
        near(*v, want, "a bin's tonnes");
    }
    near(tonnes.iter().sum(), 600.0, "the bins add up to the total tonnes");
    assert_eq!(h.series[0].name, "tonnes");
    assert_eq!(h.series[0].unit, "t");
    assert!(h.said.is_empty(), "{:?}", h.said);
    // Its rows exactly: 15 falls in the second bin, [15, 20); 20 in the third.
    assert_eq!(chart_mark_rows(&t, &TableChart { step: Some(5.0), ..chart(ChartKind::Histogram, &["ash"]) }, 0, 2, &none).unwrap(), [3]);

    // Count rows: 2, 1 and 1.
    let n = table_chart(&t, &TableChart { step: Some(5.0), count_rows: true, ..chart(ChartKind::Histogram, &["ash"]) }, &none).unwrap();
    let counts: Vec<f64> = n.series[0].marks.iter().map(|m| m.value.unwrap()).collect();
    assert_eq!(counts, [2.0, 1.0, 1.0]);
    assert_eq!(n.series[0].name, "rows");

    // Tonnes have no weight of their own: rows counted, and said. 20 even bins without a width, the most in the last.
    let w = table_chart(&t, &chart(ChartKind::Histogram, &["tonnes"]), &none).unwrap();
    assert_eq!(w.categories.len(), 20);
    assert_eq!(w.series[0].marks.iter().map(|m| m.rows).sum::<usize>(), 4);
    assert_eq!(w.series[0].marks.last().unwrap().rows, 1, "300 t closes the last bin");
    assert!(w.said.iter().any(|s| s == "rows counted: tonnes has no weight of its own"), "{:?}", w.said);
}

#[test]
fn a_scatter_has_a_point_a_row_then_an_even_sample() {
    let t = strips();
    let mut c = TableChart { by: Some("seam".into()), ..chart(ChartKind::Scatter, &["tonnes", "ash"]) };
    let v = table_chart(&t, &c, &none).unwrap();
    assert_eq!(v.points.len(), 4, "a point a row");
    assert_eq!(v.colours, ["U", "L"]);
    assert_eq!(v.points[2].by, Some(1), "strip 2's L row coloured L");
    assert_eq!((v.points[3].x, v.points[3].y), (300.0, 20.0));
    c.when = BTreeMap::from([("strip".to_string(), "2".to_string())]);
    assert_eq!(table_chart(&t, &c, &none).unwrap().points.len(), 2, "a point a row the filter keeps");

    // 140,000 rows: 50,000 shown, evenly, and said.
    let rows = 140_000;
    let big = Table {
        columns: vec![
            TableColumn::text("block", (0..rows).map(|i| Some(format!("B{i}"))).collect()),
            TableColumn::adding("tonnes", "t", FieldRule::AddsUp, (0..rows).map(|i| Some(i as f64)).collect()),
            TableColumn::adding("ash", "%", FieldRule::WeightedBy(WeightBy { field: "tonnes".into(), times: None }), (0..rows).map(|i| Some((i % 30) as f64)).collect()),
        ],
        ..Default::default()
    };
    let started = std::time::Instant::now();
    let v = table_chart(&big, &chart(ChartKind::Scatter, &["tonnes", "ash"]), &none).unwrap();
    let scatter_ms = started.elapsed().as_secs_f64() * 1e3;
    assert_eq!(v.points.len(), MOST_POINTS);
    assert_eq!(v.of, Some(rows));
    assert!(v.said.iter().any(|s| s == "50,000 of 140,000 rows shown, an even sample"), "{:?}", v.said);
    assert_eq!(v.points[0].row, 0);
    assert_eq!(v.points[1].row, 2, "every 2.8th row");
    let started = std::time::Instant::now();
    let h = table_chart(&big, &TableChart { step: Some(1.0), ..chart(ChartKind::Histogram, &["ash"]) }, &none).unwrap();
    let histogram_ms = started.elapsed().as_secs_f64() * 1e3;
    let all: f64 = (0..rows).map(|i| i as f64).sum();
    near(h.series[0].marks.iter().map(|m| m.value.unwrap()).sum(), all, "every row's tonnes in a bin");
    println!("140,000 rows: scatter {scatter_ms:.1} ms, histogram {histogram_ms:.1} ms");
}

#[test]
fn a_line_along_a_field_goes_in_steps() {
    let t = strips();
    let c = table_chart(&t, &TableChart { along: Some("tonnes".into()), step: Some(100.0), ..chart(ChartKind::Line, &["ash"]) }, &none).unwrap();
    assert_eq!(c.categories, ["0–100", "100–200", "200–300", "300–400"], "from a whole step below the least, 80 t");
    near(c.series[0].marks[0].value.unwrap(), 16.0, "below 100 t, strip 2's L");
    near(c.series[0].marks[1].value.unwrap(), (100.0 * 10.0 + 120.0 * 12.0) / 220.0, "100 to 200 t by tonnes");
    assert_eq!(c.series[0].marks[2].value, None, "nothing from 200 to 300 t");
    assert_eq!(c.series[0].marks[1].words, BTreeMap::from([("tonnes".to_string(), "100-200".to_string())]));
    let rows = table_chart(&t, &TableChart { along: Some("tonnes".into()), ..chart(ChartKind::Line, &["ash"]) }, &none).unwrap_err();
    assert!(rows.contains("needs the width of a step"), "{rows}");
}

#[test]
fn views_and_charts_are_saved_by_name_each_one_undo() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("range.save", json!({ "table": id, "name": "Near", "words": { "strip": "1-2" } })).unwrap();
    let near_id = table(&s, id).ranges[0].id;

    s.run("table.save_view", json!({ "table": id, "name": "By strip", "when": { "range": "Near" }, "group": ["strip"], "columns": ["tonnes", "ash"], "sort": { "column": "tonnes", "descending": true } })).unwrap();
    let r = s.run("table.save_chart", json!({ "table": id, "name": "Tonnes by strip", "kind": "bars", "when": { "range": "Near" }, "fields": ["tonnes"], "along": "strip", "by": "seam" })).unwrap();
    assert!(r.notes.iter().any(|n| n.text == "saved chart Tonnes by strip (bars) on Strips"), "{:?}", r.notes);
    let t = table(&s, id);
    assert_eq!(t.views.len(), 1);
    assert_eq!(t.views[0].when.get("range"), Some(&near_id.to_string()), "a range kept by id");
    assert_eq!(t.charts[0].when.get("range"), Some(&near_id.to_string()));

    // Worked out by name, the range followed: strips 1 and 2 only.
    let c = saved_chart(s.project(), id, "tonnes by strip").unwrap();
    assert_eq!(c.categories, ["1", "2"]);

    // Renaming the range: the chart still reads it. Deleting it is refused while the chart and view use it.
    s.run("range.rename", json!({ "table": id, "range": "Near", "name": "Close" })).unwrap();
    assert_eq!(saved_chart(s.project(), id, "Tonnes by strip").unwrap().categories, ["1", "2"]);
    let refused = s.run("range.delete", json!({ "table": id, "range": "Close" })).unwrap_err().to_string();
    assert!(refused.contains("view By strip") && refused.contains("chart Tonnes by strip"), "{refused}");

    // Changed by name: one revision; undone, back as it was.
    let before = table(&s, id).charts[0].clone();
    s.run("table.save_chart", json!({ "table": id, "chart": "Tonnes by strip", "name": "Tonnes by strip", "kind": "bars", "fields": ["tonnes"], "along": "strip" })).unwrap();
    let after = table(&s, id).charts[0].clone();
    assert_eq!(after.id, before.id, "the same chart, changed");
    assert!(after.when.is_empty() && after.by.is_none());
    s.undo();
    assert_eq!(table(&s, id).charts[0], before, "one undo puts it back");

    // Refused: a name taken, a field of words charted, bars along a field of numbers, a scatter of one field.
    let no = |s: &mut Session, p: serde_json::Value| s.run("table.save_chart", p).unwrap_err().to_string();
    let e = no(&mut s, json!({ "table": id, "name": "tonnes BY strip", "kind": "histogram", "fields": ["ash"] }));
    assert!(e.contains("has a chart tonnes BY strip already"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "histogram", "fields": ["seam"] }));
    assert!(e.contains("no field of numbers seam"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "bars", "fields": ["ash"], "along": "tonnes" }));
    assert!(e.contains("bars go along a level or a column of words"), "{e}");
    let e = no(&mut s, json!({ "table": id, "name": "x", "kind": "scatter", "fields": ["ash"] }));
    assert!(e.contains("scatter takes two fields"), "{e}");
    let e = s.run("table.save_view", json!({ "table": id, "name": "y", "group": ["tonnes"] })).unwrap_err().to_string();
    assert!(e.contains("no column of words tonnes to group by"), "{e}");

    // Removed, each one undo.
    s.run("table.remove_chart", json!({ "table": id, "chart": "Tonnes by strip" })).unwrap();
    s.run("table.remove_view", json!({ "table": id, "view": "By strip" })).unwrap();
    let t = table(&s, id);
    assert!(t.views.is_empty() && t.charts.is_empty());
    s.undo();
    assert_eq!(table(&s, id).views.len(), 1);
    s.run("range.delete", json!({ "table": id, "range": "Close" })).unwrap_err();
}

#[test]
fn views_and_charts_are_kept_in_the_project_file() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("table.save_view", json!({ "table": id, "name": "U only", "when": { "seam": "U" }, "group": ["strip"] })).unwrap();
    s.run("table.save_chart", json!({ "table": id, "name": "Ash", "kind": "histogram", "fields": ["ash"], "step": 5.0, "count_rows": true })).unwrap();
    let dir = std::env::temp_dir().join(format!("zd-charts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("charts.zdp");
    ProjectStore::create(&path).unwrap().save(s.project(), "[]").unwrap();
    let opened = Session::open(&path).unwrap();
    let (was, now) = (table(&s, id), table(&opened, id));
    assert_eq!(now.views, was.views);
    assert_eq!(now.charts, was.charts);
    assert_eq!(saved_chart(opened.project(), id, "Ash").unwrap().series[0].marks.iter().map(|m| m.rows).collect::<Vec<_>>(), [2, 1, 1]);

    // A table saved before views and charts opens with none.
    let older: Table = serde_json::from_value(json!({ "columns": [{ "name": "strip", "kind": "text", "values": ["1"] }] })).unwrap();
    assert!(older.views.is_empty() && older.charts.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chart_on_a_calculated_column_adds_up_by_its_rule() {
    let mut t = strips();
    // Ash plus 1, weighted by tonnes: seam U on strips 1 and 3 is 18.5 %.
    t.calculated.push(zd_core::CalculatedColumn {
        name: "ash_plus".into(),
        unit: "%".into(),
        script: "def formula(row):
    row.ash_plus = row.ash + 1
".into(),
        words: false,
        rule: FieldRule::WeightedBy(WeightBy { field: "tonnes".into(), times: None }),
        parameters: Vec::new(),
        scripts: Vec::new(),
        lookups: Vec::new(),
        lookup_names: Vec::new(),
        measure: false,
    });
    let mut c = TableChart { along: Some("seam".into()), ..chart(ChartKind::Bars, &["ash_plus"]) };
    c.when = BTreeMap::from([("strip".to_string(), "1, 3".to_string())]);
    let v = table_chart(&t, &c, &none).unwrap();
    near(v.series[0].marks[0].value.unwrap(), 18.5, "a calculated column by its own rule");
}

/// A cube of solid with the strip and seam it sits on.
fn block(s: &mut Session, strip: &str, seam: &str, x: f64) -> ObjectId {
    let v: Vec<[f64; 3]> = (0..8).map(|i| [x + (i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64]).collect();
    let triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    let id = created(&s.run("solid.from_mesh", json!({ "name": format!("{strip}{seam}"), "layer": "solids", "vertices": v, "triangles": triangles })).unwrap())[0];
    s.run("object.set_attributes", json!({ "cells": [{ "object": id, "attribute": "strip", "value": strip }, { "object": id, "attribute": "seam", "value": seam }] })).unwrap();
    id
}

/// Clicking strip 2's bar (workstream 3b) shows its two rows, U and L, with their tonnes, and picks the two solids on
/// them, not strip 1's or 3's; a scatter's point is its own row.
#[test]
fn a_bar_clicked_shows_its_rows_and_their_solids() {
    let mut s = session();
    let id = put(&mut s, strips());
    let solids: Vec<ObjectId> = [("1", "U"), ("2", "U"), ("2", "L"), ("3", "U")].iter().enumerate().map(|(k, (strip, seam))| block(&mut s, strip, seam, 2.0 * k as f64)).collect();
    let mut bars = chart(ChartKind::Bars, &["tonnes"]);
    bars.along = Some("strip".into());
    let rows = mark_rows(s.project(), id, &bars, 0, 1, 100).unwrap();
    assert_eq!(rows.count, 2);
    assert_eq!(rows.columns, vec!["tonnes".to_string()]);
    let shown: Vec<(&str, Option<f64>)> = rows.rows.iter().map(|r| (r.label.as_str(), r.values[0])).collect();
    assert_eq!(shown, vec![("2 U", Some(120.0)), ("2 L", Some(80.0))]);
    let mut picked = rows.solids.clone();
    picked.sort();
    let mut want = vec![solids[1], solids[2]];
    want.sort();
    assert_eq!(picked, want);
    // Capped: one row shown, both counted, both solids still picked.
    let one = mark_rows(s.project(), id, &bars, 0, 1, 1).unwrap();
    assert_eq!((one.count, one.rows.len(), one.solids.len()), (2, 1, 2));
    // A scatter's point is its row.
    let mut scatter = chart(ChartKind::Scatter, &["tonnes", "ash"]);
    scatter.along = None;
    let point = mark_rows(s.project(), id, &scatter, 0, 3, 100).unwrap();
    assert_eq!(point.rows.iter().map(|r| r.row).collect::<Vec<_>>(), vec![3]);
    assert_eq!(point.rows[0].values, vec![Some(300.0), Some(20.0)]);
    assert_eq!(point.solids, vec![solids[3]]);
    assert!(mark_rows(s.project(), id, &scatter, 0, 9, 100).is_err());
}

/// What Analyse lists: views and charts with their filters naming ranges by name, the columns of words a chart goes
/// along, and each field of numbers with its rule in words.
#[test]
fn analyse_lists_a_table_s_views_charts_and_fields() {
    let mut s = session();
    let id = put(&mut s, strips());
    s.run("range.save", json!({ "table": id, "name": "Upper", "words": { "seam": "U" } })).unwrap();
    s.run("table.save_chart", json!({ "table": id, "name": "Tonnes by strip", "kind": "bars", "fields": ["tonnes"], "along": "strip", "when": { "range": "Upper" } })).unwrap();
    s.run("table.save_view", json!({ "table": id, "name": "Upper by strip", "when": { "range": "Upper" }, "group": ["strip"] })).unwrap();
    let lists = analyse_lists(&table(&s, id));
    assert_eq!(lists.charts[0].when.get("range").map(String::as_str), Some("Upper"));
    assert_eq!(lists.views[0].when.get("range").map(String::as_str), Some("Upper"));
    assert_eq!(lists.ranges, vec!["Upper".to_string()]);
    assert_eq!(lists.words, vec!["strip".to_string(), "seam".to_string()]);
    let fields: Vec<(&str, &str, bool)> = lists.fields.iter().map(|f| (f.name.as_str(), f.rule.as_str(), f.adds_up)).collect();
    assert_eq!(fields, vec![("tonnes", "adds up", true), ("ash", "weighted by tonnes", false)]);
}

/// A calculated column whose parameter table has been deleted says which it was, wherever the column is shown: the grid
/// (the column empty, the rest as they were), the pivot, a chart and a check. It says so by the name the
/// table had last, before and after the project is saved and opened again; undo works the column out as before: coal at
/// $80 a tonne, 600 t and $48,000.
#[test]
fn a_calculated_column_names_its_deleted_parameter_table() {
    use zd_commands::table_checks::{CheckOutcome, table_checks};
    use zd_commands::table_grid::{Cell, GridAsk, grid_with};
    use zd_commands::table_pivot::{PivotAsk, pivot_with};
    let mut s = session();
    let id = put(&mut s, strips());
    let prices = created(&s.run("parameters.save", json!({ "name": "Prices", "csv": "when seam,price ($/t)\n,80\n" })).unwrap())[0];
    let column = json!({ "name": "value", "unit": "$", "script": "def formula(row, p):\n    row.value = row.tonnes * p.price\n", "rule": { "by": "sum" }, "parameters": [prices] });
    s.run("table.calculate", json!({ "table": id, "column": column })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "Worth", "kind": "total", "field": "value", "against": { "number": 48_000.0 } })).unwrap();
    s.run("object.rename", json!({ "object": prices, "name": "Coal prices" })).unwrap();

    let grid = |s: &Session| {
        let Body::Table(t) = &s.project().object(id).unwrap().body else { unreachable!() };
        grid_with(t, &GridAsk { columns: vec!["tonnes".into(), "value".into()], ..Default::default() }, s.project()).unwrap()
    };
    let total = |s: &Session, c: usize| match &grid(s).rows[0].cells[c] {
        Some(Cell::Number(x)) => Some(*x),
        _ => None,
    };
    near(total(&s, 1).unwrap(), 48_000.0, "the coal's value");
    assert!(grid(&s).said.is_empty());

    s.run("object.delete", json!({ "object": prices })).unwrap();
    let names_it = |s: &Session| {
        let says = "value: it reads Coal prices, a parameter table since deleted";
        assert_eq!(grid(s).said, [says]);
        near(total(s, 0).unwrap(), 600.0, "the tonnes as they were");
        assert_eq!(total(s, 1), None);
        let Body::Table(t) = &s.project().object(id).unwrap().body else { unreachable!() };
        let ask: PivotAsk = serde_json::from_value(json!({ "down": "strip", "across": "seam", "field": "value" })).unwrap();
        assert_eq!(pivot_with(t, &ask, s.project()).unwrap_err(), says);
        let bars = TableChart { along: Some("strip".into()), ..chart(ChartKind::Bars, &["value"]) };
        assert_eq!(table_chart(t, &bars, s.project()).unwrap_err(), says);
        let check = table_checks(s.project(), id).unwrap().pop().unwrap();
        assert_eq!((check.outcome, check.said.as_str()), (CheckOutcome::CantTell, says));
    };
    names_it(&s);

    let dir = std::env::temp_dir().join(format!("zd-columns-gone-{}-{}", std::process::id(), zd_core::RunId::new()));
    let path = dir.join("pit.zdp");
    s.save(&path).unwrap();
    names_it(&Session::open(&path).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();

    s.undo().unwrap();
    near(total(&s, 1).unwrap(), 48_000.0, "worked out again once the table is back");
    // A lookup that knows no names says what it can.
    let none = |_: ObjectId| None;
    let Body::Table(t) = &s.project().object(id).unwrap().body else { unreachable!() };
    assert_eq!(grid_with(t, &GridAsk { columns: vec!["value".into()], ..Default::default() }, &none).unwrap().said, ["value: it reads a parameter table since deleted"]);
}
