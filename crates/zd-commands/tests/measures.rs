//! A table's measures (the Build Plan's "Table calculations plan", TC6, decision 0156), worked out by hand: written once on
//! the table, and the same figure on the table, by month, on the Schedule pages, in a case and in the report.
//!
//! Two pits from 16 June 2027, round the clock. EX1 digs North's 480,000 BCM at 1,000 an hour and EX2 South's 240,000 at 500,
//! both done at 480 h, 6 July. LD1 then digs coal at 400 t/h: North's 96,000 t to 720 h, 16 July, and South's 192,000 to
//! 1,200 h, 5 August. So June has 540,000 BCM and no coal, July 180,000 and 249,600 t, August 38,400 t. Rehandle is 48,000 BCM
//! at North and 24,000 at South and goes with the waste: a tenth of it. Waste over coal is 720 / 288 = 2.5 for the whole,
//! where an average of the two blocks' own 5 and 1.25 says 3.125; with rehandle it's 2.75. Figures are to a part in a million
//! million, and amounts a case kept to 1e-6.

#[path = "common/formula_pit.rs"]
mod formula_pit;
mod workbook;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use workbook::{Book, sheet_is};
use zd_commands::Session;
use zd_commands::builtin::{ReportAsk, ReportRow, ReportSheet, RowMade, schedule_cases, schedule_compare_cases, schedule_measures, schedule_report, schedule_run_state, schedule_setup};
use zd_commands::table_chart::{chart_mark_rows, table_chart};
use zd_commands::table_measures::{MeasureDug, table_measures};
use zd_core::{Body, ByPeriod, ChartKind, Every, ObjectId, Table, TableChart};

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

fn mine() -> (Session, ObjectId, ObjectId) {
    let mut s = formula_pit::session();
    let t = import(&mut s, "Blocks", "Pit,Strip,Block,waste (bcm),coal (t),rehandle (bcm),crew (h)\nNorth,S1,B1,480000,96000,48000,8\nSouth,S1,B1,240000,192000,24000,9\n");
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": "rehandle", "rule": { "by": "sum" } }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\nCoal dig,coal,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Prestrip,pit: North,1000\nEX2,Prestrip,pit: South,500\nLD1,Coal dig,,400\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let paths = import(&mut s, "Paths", "unit,line,process,place\nLD1,1,Coal dig,pit: North\nLD1,2,Coal dig,pit: South\n");
    let fields = import(&mut s, "Fields", "field,process\nrehandle,Prestrip\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "paths": paths })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "fields": fields } })).unwrap();
    (s, t, id)
}

fn measure(s: &mut Session, t: ObjectId, name: &str, unit: &str, line: &str) {
    s.run("table.calculate", json!({ "table": t, "column": { "name": name, "unit": unit, "script": line, "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
}

fn run(s: &mut Session, id: ObjectId) {
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
}

fn near(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 1e-12 * want.abs().max(1.0), "{what}: {got} is not {want}");
}

fn same(got: &[Option<f64>], want: &[Option<f64>], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: {got:?}");
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g.is_some(), w.is_some(), "{what}: {got:?}");
        near(g.unwrap_or(0.0), w.unwrap_or(0.0), what);
    }
}

fn of<'a>(m: &'a [MeasureDug], name: &str) -> &'a MeasureDug {
    m.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}"))
}

fn row<'a>(sheet: &'a ReportSheet, group: &str, name: &str) -> &'a ReportRow {
    sheet.rows.iter().find(|r| r.group == group && r.name == name).unwrap_or_else(|| panic!("no {group} · {name}"))
}

/// Waste over coal, with and without rehandle, and a margin at 100 $/t less 20 $/BCM.
fn measured() -> (Session, ObjectId, ObjectId) {
    let (mut s, t, id) = mine();
    measure(&mut s, t, "waste_coal", "BCM/t", "row.waste / row.coal");
    measure(&mut s, t, "all_coal", "BCM/t", "(row.waste + row.rehandle) / row.coal");
    measure(&mut s, t, "margin", "$", "row.coal * 100 - row.waste * 20");
    run(&mut s, id);
    (s, t, id)
}

const JUNE: f64 = 540_000.0;
const JULY: f64 = 180_000.0;

/// The pit of the plan: 9,640 over 1,261, 7.645, and not the 7.681 an average of its blocks gives.
#[test]
fn a_measure_is_worked_on_the_totals_never_averaged() {
    let (mut s, t) = formula_pit::planned();
    measure(&mut s, t, "ratio", "BCM/t", "row.waste / row.coal");
    measure(&mut s, t, "money", "$k", "row.revenue - row.cost");
    let m = table_measures(s.project(), &table(&s, t));
    assert_eq!(m.iter().map(|m| (m.column.name.as_str(), m.column.unit.as_str(), m.said.clone())).collect::<Vec<_>>(), [("ratio", "BCM/t", None), ("money", "$k", None)]);
    near(m[0].whole.unwrap(), 9_640.0 / 1_261.0, "waste over coal");
    formula_pit::near(m[1].whole.unwrap(), 18_296.0, "margin");
}

/// The same call on a table that isn't of blocks: three trucks' 900, 600 and 500 t over 10, 8 and 7 h are 80 t/h between them,
/// not the 78.8 of their own rates.
#[test]
fn a_measure_is_on_any_table() {
    let mut s = formula_pit::session();
    let t = import(&mut s, "Trucks", "truck,moved (t),worked (h)\nT1,900,10\nT2,600,8\nT3,500,7\n");
    measure(&mut s, t, "an_hour", "t/h", "row.moved / row.worked");
    // Hours with no rule have no total, and the measure says so; given one, it's worked.
    let of = table_measures(s.project(), &table(&s, t)).remove(0);
    assert_eq!((of.whole, of.said.as_deref()), (None, Some("worked has no rule yet: say how it adds up, or it won't total")));
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": "worked", "rule": { "by": "sum" } }] })).unwrap();
    assert_eq!(table_measures(s.project(), &table(&s, t))[0].said, None);
    near(table_measures(s.project(), &table(&s, t))[0].whole.unwrap(), 80.0, "t an hour");
}

#[test]
fn a_measure_is_a_number_worked_from_its_inputs() {
    let (mut s, t, _) = mine();
    let mut refused = |more: Value| {
        let mut column = json!({ "name": "m", "script": "row.waste / row.coal", "measure": true });
        column.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.run("table.calculate", json!({ "table": t, "column": column })).unwrap_err().to_string()
    };
    let said = refused(json!({ "rule": { "by": "sum" } }));
    assert!(said.contains("m is a measure, which is worked on the totals"), "{said}");
    let said = refused(json!({ "rule": { "by": "from_inputs" }, "words": true, "script": "'x'" }));
    assert!(said.contains("m is a measure, which is a number"), "{said}");
}

/// By month, and the whole of it on its own totals: June's has no coal under it, so no ratio, and its margin is a loss.
#[test]
fn the_schedule_pages_read_the_table_s_measures() {
    let (mut s, t, id) = measured();
    let m = schedule_measures(s.project(), id, "by month").unwrap();
    assert!(m.said.iter().all(|w| !w.contains("no value")), "{:?}", m.said);
    let july = 249_600.0;
    let ratio = of(&m.measures, "waste_coal");
    same(&ratio.each, &[None, Some(JULY / july), Some(0.0)], "waste over coal");
    near(ratio.whole.unwrap(), 2.5, "the run's");
    let all = of(&m.measures, "all_coal");
    same(&all.each, &[None, Some(1.1 * JULY / july), Some(0.0)], "with rehandle");
    near(all.whole.unwrap(), 2.75, "with rehandle, the run's");
    let margin = of(&m.measures, "margin");
    same(&margin.each, &[Some(-20.0 * JUNE), Some(100.0 * july - 20.0 * JULY), Some(3_840_000.0)], "margin");
    near(margin.whole.unwrap(), 28_800_000.0 - 14_400_000.0, "margin, the run's");
    // One that reads a field with no rule, through another formula too, says which.
    measure(&mut s, t, "a_crew_hour", "t/h", "row.coal / row.crew");
    measure(&mut s, t, "a_shift", "t", "row.a_crew_hour * 12");
    let m = schedule_measures(s.project(), id, "by month").unwrap();
    assert_eq!(of(&m.measures, "a_shift").whole, None);
    for name in ["a_shift", "a_crew_hour"] {
        assert!(m.said.contains(&format!("{name}: crew has no rule yet: say how it adds up, or it won't total")), "{:?}", m.said);
        s.run("table.remove_column", json!({ "table": t, "column": name })).unwrap();
    }
    // By quarter: July and August are one.
    let q = schedule_measures(s.project(), id, "by quarter").unwrap();
    same(&of(&q.measures, "waste_coal").each, &[None, Some(JULY / 288_000.0)], "by quarter");
    assert!(schedule_measures(s.project(), id, "by lunch").unwrap_err().contains("isn't shown by lunch"));

    // By weeks to Monday 12 July, 624 h: the weeks end at 120, 288, 456 and 624 h, so the last has 24 h of waste, 36,000 BCM,
    // and 144 h of coal, 57,600 t. What's dug after it is on none of them and still counted in the whole.
    let periods = schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == "periods").unwrap().id.unwrap();
    s.run("table.set_rows", json!({ "table": periods, "columns": ["period", "length", "to"], "rows": [["week", "", "2027-07-12"]] })).unwrap();
    let m = schedule_measures(s.project(), id, "by week").unwrap();
    same(&of(&m.measures, "waste_coal").each, &[None, None, None, Some(36.0 / 57.6)], "four weeks");
    near(of(&m.measures, "waste_coal").whole.unwrap(), 2.5, "all of it still");

    // Taken out, no page has it.
    for name in ["waste_coal", "all_coal", "margin"] {
        s.run("table.remove_column", json!({ "table": t, "column": name })).unwrap();
    }
    assert!(schedule_measures(s.project(), id, "by month").unwrap().measures.is_empty());
}

/// The report has them in place of a strip ratio of the app's: by month, by year and at each pit, North's on its own totals.
#[test]
fn the_report_reads_them_in_place_of_its_own_ratio() {
    let (s, _, id) = measured();
    let ask = ReportAsk { by: Some("months".into()), year_starts: Some("July".into()), ..ReportAsk::default() };
    let v = schedule_report(s.setups(), s.project(), id, &ask).unwrap();
    assert!([&v.physicals, &v.by_month, &v.by_year, &v.pits].iter().all(|p| p.rows.iter().all(|r| r.name != "Strip ratio")));
    let r = row(&v.physicals, "Measures", "waste_coal");
    same(&r.values, &[None, Some(JULY / 249_600.0), Some(0.0)], "by month");
    assert_eq!((r.made.clone(), r.unit.as_str()), (RowMade::Measured, "BCM/t"));
    near(r.total.unwrap(), 2.5, "the run's");
    let y = row(&v.by_year, "Measures", "margin");
    same(&y.values, &[Some(-10_800_000.0), Some(25_200_000.0)], "by year");
    near(y.total.unwrap(), 14_400_000.0, "margin");
    near(row(&v.pits, "North", "waste_coal").total.unwrap(), 5.0, "North");
    near(row(&v.pits, "South", "all_coal").total.unwrap(), 1.375, "South with rehandle");
    same(&row(&v.pits, "North", "waste_coal").values, &[None, Some(1.25), None], "North by month");
    assert_eq!(v.headline.iter().map(|h| h.what.as_str()).collect::<Vec<_>>(), ["Waste", "Coal", "waste_coal", "all_coal", "margin"]);

    let html = s.schedule_report_page(id, &ask, 0).unwrap();
    assert!(html.contains("waste_coal: 2.50 BCM/t; all_coal: 2.75 BCM/t; margin: $14.4 M."), "{}", &html[html.find("id=\"said\"").unwrap()..][..400]);
    assert!(html.contains("data-chart=\"margin\"") && !html.contains("trip ratio"));
    let book = Book::read(&s.schedule_report_workbook(id, &ask, 0).unwrap());
    for (name, sheet) in [("Physicals", &v.physicals), ("Monthly", &v.by_month), ("By pit", &v.pits)] {
        assert!(sheet_is(&book, name, sheet) > 0, "{name}");
    }
    assert!(book.formulas_hold() > 0);
}

/// A case is judged by them on its first twelve months: at half the rate EX1's waste is done at 960 h, and as all of it is dug
/// within a year the ratio is the same 2.5; without South, a case of North alone, it's 5.
/// A measure put on after a run reads nothing the run did, so nothing says the run is old: not the check, nor the
/// scenario's own mark, though the formula editor ties every parameter table to a formula. A change to what the run dug still does.
#[test]
fn a_new_measure_leaves_the_run_as_it_was() {
    let (mut s, t, id) = measured();
    let older = |s: &Session| schedule_setup(s.project(), id).unwrap().check.into_iter().find(|l| l.title == "Run on the table as it is").map(|l| l.said);
    assert_eq!(older(&s), None);
    measure(&mut s, t, "coal_waste", "t/BCM", "row.coal / row.waste");
    assert_eq!(older(&s), None, "one put on");
    s.undo().unwrap();
    measure(&mut s, t, "waste_t", "BCM/t", "row.waste / row.coal");
    assert_eq!(older(&s), None, "one put on after an undo");
    run(&mut s, id);
    measure(&mut s, t, "coal_waste", "t/BCM", "row.coal / row.waste");
    measure(&mut s, t, "all_waste", "BCM", "row.waste + row.rehandle");
    assert_eq!(older(&s), None, "two after a second run");
    let changed = |s: &Session| schedule_run_state(s.setups(), s.project(), id).unwrap().changed.into_iter().map(|c| c.said).collect::<Vec<_>>();
    assert_eq!(changed(&s), Vec::<String>::new());
    let prices: zd_core::ParameterTable = serde_json::from_value(json!({ "filters": [], "columns": [{ "name": "price", "unit": "$/t" }], "rows": [{ "when": {}, "values": { "price": 104.0 } }] })).unwrap();
    s.run("test.put", json!({ "name": "Prices", "parameters": prices })).unwrap();
    let tied = json!({ "name": "earned", "unit": "$", "script": "row.coal * 104", "rule": { "by": "from_inputs" }, "measure": true, "parameters": [named(&s, "Prices")] });
    s.run("table.calculate", json!({ "table": t, "column": tied })).unwrap();
    assert_eq!((older(&s), changed(&s)), (None, Vec::new()), "one tied to a parameter table");
    s.run("table.set_rows", json!({ "table": named(&s, "Rates"), "columns": ["unit", "process", "where", "rate"], "rows": [["EX1", "Prestrip", "pit: North", "999"], ["EX2", "Prestrip", "pit: South", "500"], ["LD1", "Coal dig", "", "400"]] })).unwrap();
    assert_eq!(changed(&s).len(), 1, "a rate is still a change: {:?}", changed(&s));
}

#[test]
fn cases_are_judged_by_them() {
    let (mut s, t, id) = measured();
    let part = |s: &mut Session, part: &str| {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
        schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id.unwrap()
    };
    let (levers, cases) = (part(&mut s, "levers"), part(&mut s, "cases"));
    s.run("table.set_rows", json!({ "table": levers, "columns": ["lever", "part", "where", "column", "how", "low", "high"], "rows": [["Coal rate", "rates", "unit: LD1", "rate", "by %", "-95", "5"], ["Waste rate", "rates", "unit: EX1", "rate", "by %", "", "1"]] })).unwrap();
    s.run("table.set_rows", json!({ "table": cases, "columns": ["case", "change", "part", "where", "column", "how", "to"], "rows": [["Slow coal", "", "rates", "unit: LD1", "rate", "to", "20"]] })).unwrap();
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert_eq!(v.changed, None);
    let base = v.base.as_ref().unwrap();
    let own = |m: &zd_commands::builtin::CaseMeasures, n: &str| m.own(n).unwrap();
    near(own(base.measures.as_ref().unwrap(), "waste_coal"), 2.5, "as it is");
    let months = &base.run.figures.as_ref().unwrap().measures[0];
    assert_eq!((months.name.as_str(), months.unit.as_str()), ("waste_coal", "BCM/t"));
    same(&months.months, &[None, Some(JULY / 249_600.0), Some(0.0)], "by month, as kept");
    // At 20 t/h from 480 h: the first twelve months run from 16 June to 31 May 2028, a leap year: 351 days, 8,424 h,
    // 7,944 of them digging, 158,880 t.
    let slow = v.cases[0].run.as_ref().unwrap();
    assert_eq!(slow.run.refused, None);
    near(own(slow.measures.as_ref().unwrap(), "waste_coal"), 720_000.0 / 158_880.0, "a case's first twelve months");
    near(own(slow.measures.as_ref().unwrap(), "margin"), 15_888_000.0 - 14_400_000.0, "and its margin");
    assert_eq!(v.ranked["own:waste_coal"], ["Coal rate"], "{:?}", v.ranked);
    let c = schedule_compare_cases(s.setups(), s.project(), id, "", "Slow coal", false).unwrap();
    near(own(c.runs[1].measures.as_ref().unwrap(), "waste_coal"), 720_000.0 / 158_880.0, "compared");

    // Another measure is another thing to judge by, so the cases say they're older than it.
    measure(&mut s, t, "coal_waste", "t/BCM", "row.coal / row.waste");
    assert_eq!(schedule_cases(s.setups(), s.project(), id).unwrap().changed.as_deref(), Some("Blocks"));
}

/// A chart along the months a run dug: the same figures as the pages, stacked by pit, a bar's rows the blocks dug in it.
#[test]
fn a_chart_goes_along_the_months() {
    let (s, t, id) = measured();
    let b = table(&s, t);
    let period = Some(ByPeriod { scenario: id, every: Every::Month });
    let chart = |kind: ChartKind, fields: &[&str], by: Option<&str>| TableChart { id: ObjectId::new(), name: "c".into(), kind, when: BTreeMap::new(), fields: fields.iter().map(|f| f.to_string()).collect(), along: None, period, step: None, by: by.map(String::from), count_rows: false };
    let values = |c: &zd_commands::table_chart::ChartView, k: usize| c.series[k].marks.iter().map(|m| m.value).collect::<Vec<_>>();
    let line = table_chart(&b, &chart(ChartKind::Line, &["waste_coal", "waste"], None), s.project()).unwrap();
    assert_eq!((line.across.as_str(), &line.categories[..]), ("Month", &["2027-06".to_string(), "2027-07".into(), "2027-08".into()][..]));
    same(&values(&line, 0), &[None, Some(JULY / 249_600.0), Some(0.0)], "the measure");
    same(&values(&line, 1)[..2], &[Some(JUNE), Some(JULY)], "waste");
    let bars = chart(ChartKind::Bars, &["coal"], Some("Pit"));
    let c = table_chart(&b, &bars, s.project()).unwrap();
    assert_eq!(c.series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["North", "South"]);
    near(values(&c, 1)[1].unwrap(), 153_600.0, "South's coal in July");
    assert_eq!(chart_mark_rows(&b, &bars, 1, 2, s.project()).unwrap(), [1], "only South is dug in August");
    // Saved, it's kept; and it's along one thing, not two.
    let mut s = s;
    let save = |s: &mut Session, more: Value| {
        let mut p = json!({ "table": t, "name": "By month", "kind": "line", "fields": ["waste_coal"], "period": { "scenario": id, "every": "month" } });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.run("table.save_chart", p).map(|_| ()).map_err(|e| e.to_string())
    };
    save(&mut s, json!({})).unwrap();
    assert_eq!(table(&s, t).charts[0].period, period);
    let said = save(&mut s, json!({ "name": "Two ways", "along": "Pit" })).unwrap_err();
    assert!(said.contains("along"), "{said}");
    assert!(save(&mut s, json!({ "name": "Spread", "kind": "histogram" })).unwrap_err().contains("isn't drawn by when"));
}
