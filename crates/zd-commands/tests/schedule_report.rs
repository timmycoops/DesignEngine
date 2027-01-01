//! A scenario's report through the commands (decision 0138, RP1). A small mine worked out by hand: tonnes, BCM and hours to a
//! thousandth, ratios and qualities to a millionth. The same run by months, quarters and years adds to the same totals, to a
//! part in a thousand million. Tonnes a blend makes are held to 0.1 t, its solver's rounding.

mod workbook;

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{ReportAsk, ReportRow, ReportSection, ReportSheet, RowMade, ScheduleReportView, schedule_blend_view, schedule_ran_at, schedule_report, schedule_reports, schedule_results, schedule_run_state, schedule_setup};
use zd_commands::schedule_report_sheet::schedule_reports_listed;
use zd_core::{Body, ObjectId};
use workbook::{Book, Val, sheet_is};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const ASH: &str = "Scheduled\\Coal\\ash";
const WASTE: &str = "Scheduled\\Waste\\volume";
const REPORTS: [&str; 4] = ["report", "section", "periods", "year starts"];

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// A table's rows set by some of its columns, its others left empty.
fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let others: Vec<String> = t.columns.iter().map(|c| c.name.clone()).filter(|c| !columns.contains(&c.as_str())).collect();
    let all: Vec<&str> = columns.iter().copied().chain(others.iter().map(String::as_str)).collect();
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().copied().chain(others.iter().map(|_| "")).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": all, "rows": rows })).unwrap();
}

fn part_id(s: &Session, id: ObjectId, part: &str) -> Option<ObjectId> {
    schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id
}

fn part(s: &mut Session, id: ObjectId, part: &str) -> ObjectId {
    if part_id(s, id, part).is_none() {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    part_id(s, id, part).unwrap()
}

fn run(s: &mut Session, id: ObjectId) {
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
}

fn by(s: &Session, id: ObjectId, by: &str, year: &str) -> ScheduleReportView {
    schedule_report(s.setups(), s.project(), id, &ReportAsk { by: Some(by.into()), year_starts: Some(year.into()), ..ReportAsk::default() }).unwrap()
}

fn near(got: f64, want: f64, within: f64) {
    assert!((got - want).abs() <= within, "{got} is not {want}, within {within}");
}

fn row<'a>(sheet: &'a ReportSheet, group: &str, name: &str) -> &'a ReportRow {
    let of = || sheet.rows.iter().map(|r| format!("{} · {}", r.group, r.name)).collect::<Vec<_>>();
    sheet.rows.iter().find(|r| r.group == group && r.name == name).unwrap_or_else(|| panic!("no {group} · {name} in {:?}", of()))
}

/// A row against its figures by hand, then its total.
fn is(sheet: &ReportSheet, group: &str, name: &str, want: &[Option<f64>], total: Option<f64>, within: f64) {
    let r = row(sheet, group, name);
    assert_eq!(r.values.len(), want.len(), "{name}: {:?}", r.values);
    for (got, want) in r.values.iter().zip(want).chain([(&r.total, &total)]) {
        assert_eq!(got.is_some(), want.is_some(), "{name}: {r:?}");
        near(got.unwrap_or(0.0), want.unwrap_or(0.0), within);
    }
}

fn some(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().copied().map(Some).collect()
}

/// Every total worked out again from the values and the rows its own row names, as a workbook's formula would.
fn totals_are_their_formulas(sheet: &ReportSheet) {
    let of = |id: &str| sheet.rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no {id}"));
    let sum = |r: &ReportRow| r.values.iter().flatten().sum::<f64>();
    for r in &sheet.rows {
        let want = match &r.made {
            RowMade::Adds => Some(sum(r)),
            RowMade::Sum { of: ids } => Some(ids.iter().map(|id| of(id).total.unwrap()).sum()),
            RowMade::Over { of: a, per, times } => (sum(of(per)) != 0.0).then(|| times * sum(of(a)) / sum(of(per))),
            RowMade::Weighted { by } => (sum(of(by)) != 0.0).then(|| r.values.iter().zip(&of(by).values).map(|(v, w)| v.unwrap_or(0.0) * w.unwrap()).sum::<f64>() / sum(of(by))),
            RowMade::Alone => None,
            // A measure's total is its formula's on the whole run: no sum of these makes it.
            RowMade::Measured => r.total,
        };
        assert_eq!(r.total.is_some(), want.is_some(), "{r:?}");
        near(r.total.unwrap_or(0.0), want.unwrap_or(0.0), 1e-9 * want.unwrap_or(0.0).abs());
        assert_eq!(r.values.len(), sheet.labels.len(), "{}", r.name);
    }
}

/// Two pits from 16 June 2027, round the clock: EX1 digs North's 480,000 BCM at 1,000 an hour and EX2 South's 240,000 at 500,
/// both done at 480 h, 6 July. LD1 then digs coal at 400 t/h: North's 96,000 t at 10 % ash to 720 h, 16 July, and South's
/// 192,000 at 20 % to 1,200 h, 5 August. June ends at 360 h and July at 1,104.
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Pit,Strip,Block,{WASTE} (bcm),{COAL} (t),{ASH} (%)\nNorth,S1,B1,480000,96000,10\nSouth,S1,B1,240000,192000,20\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": COAL, "rule": { "by": "sum" } }, { "name": ASH, "rule": { "by": "weighted_by", "field": "tonnes" } }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Prestrip,pit: North,1000\nEX2,Prestrip,pit: South,500\nLD1,Coal dig,,400\n");
    let equipment = import(s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let paths = import(s, "Paths", "unit,line,process,place\nLD1,1,Coal dig,pit: North\nLD1,2,Coal dig,pit: South\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "paths": paths })).unwrap();
    let id = named(s, "Base");
    let fields = part(s, id, "fields");
    rows(s, fields, &["field", "process", "as"], &[&[ASH, "Coal dig", "ROM ash"]]);
    id
}

/// By month. Waste: 1,500 BCM/h for 360 h is 540,000 in June, then 180,000. Coal: none in June; July's 624 h at 400 t/h is
/// 249,600 t, 96,000 at 10 % and 153,600 at 20 %, 16.153846 %; August's 96 h is 38,400 at 20 %. The strip ratio is none in June
/// with no coal, 0.721154 in July, 0 in August, and 720,000 over 288,000, 2.5, of all of it; the ash 4,800,000 over 288,000,
/// 16.666667 %, not the 18.08 an average of the months gives.
#[test]
fn a_small_mine_comes_to_what_it_does_by_hand() {
    let mut s = session();
    let id = mine(&mut s);
    let e = schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap_err();
    assert_eq!(e, "Base hasn't been run, so there's nothing to report: run it first");
    run(&mut s, id);

    let v = by(&s, id, "months", "July");
    let p = &v.physicals;
    assert_eq!((p.labels.as_slice(), p.from[1].as_str(), p.to[1].as_str()), (&["Jun 27".to_string(), "Jul 27".into(), "Aug 27".into()][..], "2027-07-01", "2027-07-31"));
    assert_eq!(p.years, [Some("FY27".to_string()), Some("FY28".into()), Some("FY28".into())]);
    is(p, "Waste", "Prestrip", &some(&[540_000.0, 180_000.0, 0.0]), Some(720_000.0), 1e-3);
    is(p, "Coal", "Coal dig", &some(&[0.0, 249_600.0, 38_400.0]), Some(288_000.0), 1e-3);
    is(p, "Coal", "Strip ratio", &[None, Some(180.0 / 249.6), Some(0.0)], Some(2.5), 1e-6);
    is(p, "Coal", "ROM ash", &[None, Some(4_032.0 / 249.6), Some(20.0)], Some(4_800.0 / 288.0), 1e-6);
    assert_eq!(row(p, "Coal", "Strip ratio").unit, "bcm/t");
    assert_eq!(row(p, "Coal", "ROM ash").made, RowMade::Weighted { by: "done 1".into() }, "weighted by the coal above it, so no row of its weight");
    assert!(p.rows.iter().all(|r| !r.behind) && p.rows.len() == 4, "one process of each, so no total under it: {:?}", p.rows);

    // July 2027 to June 2028 is FY28; by January years it's all 2027.
    is(&v.by_year, "Waste", "Prestrip", &some(&[540_000.0, 180_000.0]), Some(720_000.0), 1e-3);
    is(&v.by_year, "Coal", "ROM ash", &[None, Some(4_800.0 / 288.0)], Some(4_800.0 / 288.0), 1e-6);
    let jan = by(&s, id, "quarters", "January");
    assert_eq!((jan.physicals.labels.as_slice(), jan.by_year.labels.as_slice()), (&["Q2 2027".to_string(), "Q3 2027".into()][..], &["2027".to_string()][..]));

    // By pit: North 480,000 BCM and 96,000 t, 5.0; South 240,000 and 192,000, 1.25.
    is(&v.pits, "North", "Waste", &some(&[360_000.0, 120_000.0, 0.0]), Some(480_000.0), 1e-3);
    is(&v.pits, "North", "Strip ratio", &[None, Some(1.25), None], Some(5.0), 1e-6);
    is(&v.pits, "South", "Coal", &some(&[0.0, 153_600.0, 38_400.0]), Some(192_000.0), 1e-3);
    is(&v.pits, "South", "Strip ratio", &[None, Some(60.0 / 153.6), Some(0.0)], Some(1.25), 1e-6);

    // EX1 works 480 of 1,200 hours, 40 %, and LD1 720, 60 %.
    is(&v.equipment, "EX1", "Prestrip", &some(&[360_000.0, 120_000.0, 0.0]), Some(480_000.0), 1e-3);
    is(&v.equipment, "EX1", "Operating hours", &some(&[360.0, 744.0, 96.0]), Some(1_200.0), 1e-3);
    is(&v.equipment, "EX1", "Share of its hours worked", &some(&[100.0, 100.0 * 120.0 / 744.0, 0.0]), Some(40.0), 1e-6);
    is(&v.equipment, "LD1", "Hours worked", &some(&[0.0, 624.0, 96.0]), Some(720.0), 1e-3);

    assert_eq!((v.end.as_str(), v.tasks, v.changed.len(), v.said.len()), ("2027-08-05 00:00", 4, 0, 0));
    assert_eq!(v.left_out.iter().map(|l| (l.words.as_str(), l.why.as_str())).collect::<Vec<_>>(), [("Trucks", "the run had no trucks"), ("Ramps", "the scenario has none"), ("Costs", "the scenario has none")]);
    assert!(!v.sections.contains(&ReportSection::Trucks) && v.sections.len() == 7);
    assert!(v.checks.iter().all(|c| c.ok) && v.checks.len() == 11, "{:?}", v.checks);
    assert_eq!(v.read.iter().map(|r| (r.part, r.name.as_str())).take(3).collect::<Vec<_>>(), [("Deposit", "Reserves"), ("Processes", "Processes"), ("Rates", "Rates")]);
    for sheet in [&v.physicals, &v.by_month, &v.by_year, &v.pits, &v.equipment] {
        totals_are_their_formulas(sheet);
    }
    assert!(schedule_ran_at(s.project(), s.log(), id).is_some());
}

/// The same mine with a dragline: `no` on its truck load says it loads no trucks, not that it digs no waste. EX1 prestrips
/// 480,000 BCM and DL1 digs 240,000, so there's 720,000 of waste to 288,000 t, 2.5, and a rehandle that isn't dug is neither.
#[test]
fn a_dragline_s_waste_is_waste_though_it_loads_no_trucks() {
    let mut s = session();
    let t = import(&mut s, "Reserves", &format!("Pit,Block,{WASTE} (bcm),Dragline (bcm),Rehandle (bcm),{COAL} (t)\nNorth,B1,480000,240000,60000,288000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Block" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nPrestrip,{WASTE},1,yes,waste\nDragline,Dragline,2,yes,no\nRehandle,Rehandle,3,no,no\nCoal dig,{COAL},4,yes,coal\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nDL1,Dragline,1000\nDL1,Rehandle,1000\nLD1,Coal dig,400\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nDL1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    run(&mut s, id);
    let v = by(&s, id, "years", "January");
    is(&v.physicals, "Waste", "Total waste", &some(&[720_000.0]), Some(720_000.0), 1e-3);
    is(&v.physicals, "Coal", "Strip ratio", &some(&[2.5]), Some(2.5), 1e-6);
    is(&v.physicals, "Other work", "Rehandle", &some(&[60_000.0]), Some(60_000.0), 1e-3);
}

/// Whatever it's by, a report comes to the same totals, and what the Output page shows of a month is what it has.
#[test]
fn months_quarters_and_years_come_to_the_same_totals() {
    let mut s = session();
    let id = pit(&mut s);
    run(&mut s, id);
    let months = by(&s, id, "months", "July");
    let rows_of = |v: &ScheduleReportView| -> Vec<(String, Option<f64>)> {
        [&v.physicals, &v.by_month, &v.by_year, &v.pits, &v.equipment, &v.trucks].iter().flat_map(|sheet| sheet.rows.iter().map(|r| (r.id.clone(), r.total))).collect()
    };
    for (what, year) in [("quarters", "January"), ("years", "July"), ("years", "January"), ("months then quarters", "July"), ("days then months", "July")] {
        let v = by(&s, id, what, year);
        assert_eq!((v.by, v.year_starts), (what, year));
        assert_eq!(rows_of(&v).len(), rows_of(&months).len());
        for ((id, a), (other, b)) in rows_of(&v).iter().zip(&rows_of(&months)) {
            assert_eq!((id, a.is_some()), (other, b.is_some()));
            near(a.unwrap_or(0.0), b.unwrap_or(0.0), 1e-9 * b.unwrap_or(0.0).abs());
        }
        for sheet in [&v.physicals, &v.pits, &v.equipment, &v.trucks] {
            totals_are_their_formulas(sheet);
        }
        assert!(v.checks.iter().all(|c| c.ok), "{:?}", v.checks);
    }
    let shown = schedule_results(s.project(), id).unwrap().unwrap();
    let shown = shown.periods.iter().find(|p| p.what == "by month").unwrap();
    for (q, done) in shown.done.iter().enumerate() {
        let r = months.physicals.rows.iter().find(|r| r.id == format!("done {q}")).unwrap();
        assert_eq!(r.values, some(done), "to the last digit");
    }
    for (k, f) in shown.fields.iter().enumerate() {
        assert_eq!(&row(&months.physicals, "Coal", ["Ash", "Coal in table"][k]).values, f, "to the last digit");
    }
}

/// A table with no pit level is by its top one, and says so: 30,000 BCM from strip S1 and 10,000 from S2, 40,000 between them.
/// By pit where it has that level, wherever it's at; and the section is `By pit` in the rows and as a sheet's name either way.
#[test]
fn by_pit_goes_by_the_name_of_the_level_it_s_at() {
    let mut s = session();
    let pits = mine(&mut s);
    run(&mut s, pits);
    let t = import(&mut s, "Strips", &format!("Strip,Block,{WASTE} (bcm)\nS1,B1,30000\nS2,B1,10000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let processes = import(&mut s, "Strip processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\n"));
    let rates = import(&mut s, "Strip rates", "unit,process,rate\nEX1,Prestrip,1000\n");
    let equipment = import(&mut s, "Strip equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Strip calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    s.run("schedule.new", json!({ "name": "By its strips", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let strips = named(&s, "By its strips");
    run(&mut s, strips);

    for (id, level, other) in [(pits, "pit", "strip"), (strips, "strip", "pit")] {
        let v = by(&s, id, "months", "July");
        assert_eq!((v.pits_by.as_str(), v.sections.contains(&ReportSection::ByPit)), (level, true));
        assert_eq!(schedule_reports_listed(s.project(), id).unwrap().by_pit, format!("By {level}"));
        assert_eq!(schedule_reports_listed(s.project(), id).unwrap().sections[3], "By pit");
        let check = v.checks.iter().find(|c| c.said == format!("Waste: every {level} added up, against what was dug")).unwrap();
        assert!(check.ok && !v.checks.iter().any(|c| c.said.contains(&format!("every {other}"))));
        let ask = ReportAsk { by: Some("months".into()), ..ReportAsk::default() };
        let html = s.schedule_report_page(id, &ask, 600).unwrap();
        assert!(html.contains(&format!("<h2>By {level}</h2>")) && !html.contains(&format!("<h2>By {other}</h2>")));
        let book = Book::read(&s.schedule_report_workbook(id, &ask, 600).unwrap());
        assert!(book.names.iter().any(|n| n == "By pit") && book.stored("By pit", (1, 1)) == Val::S(format!("By {level}")), "{:?}", book.stored("By pit", (1, 1)));
    }
    let v = by(&s, strips, "months", "July");
    is(&v.pits, "S1", "Waste", &some(&[30_000.0]), Some(30_000.0), 1e-3);
    is(&v.pits, "S2", "Waste", &some(&[10_000.0]), Some(10_000.0), 1e-3);
}

/// The mine of `schedule_trucks.rs`: a loader that keeps 5 trucks busy has 4 for the first 48 h from 31 January and 5 for the
/// last 1.6. A day of it is January's: 96 truck hours there, all used, and 4.8 h of the loader's waited, 24 truck hours short.
/// February has as much again and 8 more; over the run it's 200 there, all used, 48 short and 9.6 h waited.
#[test]
fn trucks_come_to_what_they_do_by_hand() {
    let mut s = session();
    let t = import(&mut s, "Reserves", &format!("Strip,Block,{COAL} (t)\nS1,B1,40000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs,truck load\nCoal dig,{COAL},1,yes,coal\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-31,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    let (trucks, cycles) = (part(&mut s, id, "trucks"), part(&mut s, id, "cycles"));
    rows(&mut s, trucks, &["fleet", "from", "trucks", "coal"], &[&["793F", "", "4", "100"], &["793F", "2027-02-02", "5", ""]]);
    rows(&mut s, cycles, &["process", "minutes"], &[&["Coal dig", "30"]]);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    run(&mut s, id);
    let v = by(&s, id, "months", "July");
    is(&v.trucks, "793F", "Truck hours there", &some(&[96.0, 104.0]), Some(200.0), 1e-3);
    is(&v.trucks, "793F", "Truck hours used", &some(&[96.0, 104.0]), Some(200.0), 1e-3);
    is(&v.trucks, "793F", "Truck hours short", &some(&[24.0, 24.0]), Some(48.0), 1e-3);
    is(&v.trucks, "793F", "Share of them used", &some(&[100.0, 100.0]), Some(100.0), 1e-6);
    is(&v.trucks, "793F", "Trucks it has", &some(&[4.0, 104.0 / 25.6]), None, 1e-6);
    is(&v.trucks, "Waited for trucks", "LD1", &some(&[4.8, 4.8]), Some(9.6), 1e-3);
    let left: Vec<_> = v.left_out.iter().map(|l| (l.words.as_str(), l.why.as_str())).collect();
    assert_eq!(left, [("By strip", "all of it is in one strip"), ("Ramps", "the scenario has none"), ("Costs", "the scenario has none")]);
    assert!(!v.physicals.rows.iter().any(|r| r.name == "Strip ratio"), "it digs no waste");
    totals_are_their_formulas(&v.trucks);
}

const CURVES: &str = "Seam,density,mass,ash\nU,1.4,60,8\n,,40,50\nL,1.4,50,12\n,,50,40\n";
const PRODUCTS: &str = "product,rank,quality,at least,at most\nCoking,1,ash,,10\nThermal,2,ash,,42\n";

/// The coal of `schedule_blend.rs` on one loader of 1,000 t/h from 30 January 2027: January has 36,000 t of U and 12,000 of L,
/// February 12,000 of each.
fn blended(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Strip,Block,Seam,{COAL} (t)\nS1,B1,U,36000\nS1,B1,L,24000\nS1,B2,U,12000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": ["U", "L"], "fixed": true }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\nCoal dig,{COAL},1,yes\n"));
    let rates = import(s, "Rates", "unit,process,rate\nLD1,Coal dig,1000\n");
    let equipment = import(s, "Equipment", "unit,calendar\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-30,24,,\nPlant,2027-01-30,24,90,80\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(s, "Base");
    let equipment = part(s, id, "equipment");
    rows(s, equipment, &["unit", "calendar"], &[&["LD1", "Site"]]);
    let (f, p, w) = (import(s, "F", "process\nCoal dig\n"), import(s, "P", PRODUCTS), import(s, "Washability", CURVES));
    s.run("schedule.set", json!({ "schedule": id, "parts": { "feed": f, "products": p, "washability": w } })).unwrap();
    id
}

/// Blended by month it makes 28,640 t of coking in January and 13,280 in February, as `schedule_blend.rs` has by hand. Thermal
/// takes what's left of L's sinks at 40 % and as much of U's at 50 as keeps it to 42, a quarter as much: 4,960 and 1,240 t, then
/// 5,920 and 1,480. That's 34,840 of January's 48,000 t, 72.583333 %, and 20,680 of February's 24,000, 86.166667 %; the rest are
/// rejects. Blended by quarter it comes to the same 55,520 t, spread evenly over the quarter's 61 days from the first dug: 2 are
/// January's, 28 February's and 31 March's.
#[test]
fn products_are_put_on_the_report_s_own_periods() {
    let mut s = session();
    let id = blended(&mut s);
    run(&mut s, id);
    assert_eq!(by(&s, id, "months", "July").said, ["its coal hasn't been blended since it had products, so there's no product here: blend it first"]);
    s.run("schedule.blend", json!({ "schedule": id, "by": "month" })).unwrap();
    let v = by(&s, id, "months", "July");
    is(&v.physicals, "Product", "Coking", &some(&[28_640.0, 13_280.0]), Some(41_920.0), 0.1);
    is(&v.physicals, "Product", "Total product", &some(&[34_840.0, 20_680.0]), Some(55_520.0), 0.1);
    is(&v.physicals, "Product", "Coal to the plant", &some(&[48_000.0, 24_000.0]), Some(72_000.0), 0.1);
    is(&v.physicals, "Product", "Rejects", &some(&[13_160.0, 3_320.0]), Some(16_480.0), 0.1);
    is(&v.physicals, "Product", "Yield", &some(&[72.583_333, 86.166_667]), Some(77.111_111), 1e-3);
    assert!(v.checks.iter().all(|c| c.ok) && v.said.is_empty(), "{:?} {:?}", v.checks, v.said);

    s.run("schedule.blend", json!({ "schedule": id, "by": "quarter" })).unwrap();
    let v = by(&s, id, "months", "July");
    assert_eq!(v.physicals.labels, ["Jan 27", "Feb 27", "Mar 27"], "on to when the last of it is washed");
    let all = 55_520.0 / 61.0;
    is(&v.physicals, "Product", "Total product", &some(&[2.0 * all, 28.0 * all, 31.0 * all]), Some(55_520.0), 0.1);
    is(&v.physicals, "Coal", "Coal dig", &some(&[48_000.0, 24_000.0, 0.0]), Some(72_000.0), 1e-3);
    totals_are_their_formulas(&v.physicals);

    // Run again it's another run's blend, and it says so.
    let rates = part(&mut s, id, "rates");
    rows(&mut s, rates, &["unit", "process", "rate"], &[&["LD1", "Coal dig", "900"]]);
    run(&mut s, id);
    assert_eq!(by(&s, id, "months", "July").said, ["the products are from an older blend: Base has been run since"]);
    s.run("schedule.set", json!({ "schedule": id, "blend": "off" })).unwrap();
    let off = by(&s, id, "months", "July");
    assert!(off.said.is_empty() && !off.physicals.rows.iter().any(|r| r.group == "Product"));
}

/// With a plant of its own hours the coal waits on its pile and is washed after the pit is done. What the plant takes is what was
/// on the pile and what was dug, less what's left: with a pile of 15,000 t to start with, all of it and the 72,000 dug.
#[test]
fn a_plant_that_runs_on_past_the_pit_is_reported_to_its_end() {
    let mut s = session();
    let id = blended(&mut s);
    let plant = part(&mut s, id, "plant");
    rows(&mut s, plant, &["density", "shortest campaign", "most changes", "products a wash", "feed rate", "calendar"], &[&["1.45", "1", "4", "1", "150", "Plant"]]);
    let piles = part(&mut s, id, "stockpiles");
    rows(&mut s, piles, &["pile", "kind", "start"], &[&["U", "ROM", "15000"]]);
    run(&mut s, id);
    s.run("schedule.blend", json!({ "schedule": id, "by": "month" })).unwrap();
    let blend = schedule_blend_view(s.project(), id).unwrap();
    assert!(blend.rated && blend.periods.len() > 1);
    let v = by(&s, id, "months", "July");
    let (fed, made, rejects) = (row(&v.physicals, "Product", "Coal to the plant"), row(&v.physicals, "Product", "Total product"), row(&v.physicals, "Product", "Rejects"));
    near(fed.total.unwrap(), 87_000.0, 0.1);
    near(made.total.unwrap() + rejects.total.unwrap(), 87_000.0, 0.1);
    assert!(!v.physicals.rows.iter().any(|r| r.name == "Water added"), "no moistures given, so none is");
    for (k, p) in blend.periods.iter().enumerate() {
        near(fed.values[k].unwrap(), p.run.as_ref().unwrap().washed, 0.1);
        near(made.values[k].unwrap(), p.made.iter().map(|m| m.plan.as_ref().unwrap().tonnes).sum(), 0.1);
    }
    assert!(v.checks.iter().all(|c| c.ok), "{:?}", v.checks);
}

/// A pit that reads something of every kind: rates from a calculated column that looks one up, a lag from a parameter table, a
/// group by range, paths and a sort, downtime, and trucks that hold it.
fn pit(s: &mut Session) -> ObjectId {
    let mut csv = format!("Pit,Strip,Block,{WASTE} (bcm),{COAL} (t),{ASH} (%)\n");
    for i in 0..48usize {
        csv.push_str(&format!("{},S{},B{},{},{},{}\n", ["North", "South"][i / 24], i / 4 % 6 + 1, i % 4 + 1, 90_000 + (i * 7919) % 40_010, 30_000 + (i * 104_729) % 25_030, 8 + i % 7));
    }
    let t = import(s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": COAL, "rule": { "by": "sum" } }, { "name": ASH, "rule": { "by": "weighted_by", "field": "tonnes" } }] })).unwrap();
    s.run("parameters.save", json!({ "name": "Dig rates", "csv": "when Pit,bcm_per_hour\nNorth,1010\nSouth,730\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Area settings", "csv": "when Area,lag_days (days)\nNear,1\nFar,3\n" })).unwrap();
    s.run("parameters.save", json!({ "name": "Unread", "csv": "n\n1\n" })).unwrap();
    let dig = "def formula(row):\n    row.dig = lookup(\"Dig rates\", \"bcm_per_hour\", pit=row.Pit)\n";
    s.run("table.calculate", json!({ "table": t, "column": { "name": "dig", "unit": "BCM/h", "script": dig, "rule": { "by": "same", "total": "largest" } } })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs,truck load,on\nWaste dig,{WASTE},1,yes,waste,yes\nCoal dig,{COAL},2,yes,coal,yes\n"));
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Waste dig,,dig\nEX2,Waste dig,,870\nLD1,Coal dig,,510\n");
    let calendars = import(s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-20,24,90,80\nLoaders,2027-01-20,20,,\n");
    let equipment = import(s, "Equipment", "unit,class,calendar,arrives,count\nEX1,PC,Site,,\nEX2,PC,Site,2027-01-23,\nLD1,,Loaders,,1\n");
    let downtime = import(s, "Downtime", "who,from,to,why\nEX1,2027-01-25,2027-01-27,Service\n");
    let groups = import(s, "Groups", "grouping,group,how,value\nArea,Near,range,strip: S1-S3\nArea,Far,range,\nUnnamed,One,range,\n");
    let deps = import(s, "Dependencies", "rule,within,lag\nprocess order,,\nalong the strip,,12 h\nacross strips,Area,Area settings › lag_days\n");
    let paths = import(s, "Paths", "unit,line,process,place\nEX1,1,Waste dig,pit: North\nEX2,1,Waste dig,pit: South\nEX1,2,Waste dig,\nEX2,2,Waste dig,\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "calendars": calendars, "equipment": equipment, "downtime": downtime, "groups": groups, "dependencies": deps, "paths": paths })).unwrap();
    let id = named(s, "Base");
    let (trucks, cycles, fields) = (part(s, id, "trucks"), part(s, id, "cycles"), part(s, id, "fields"));
    rows(s, trucks, &["fleet", "trucks", "calendar", "waste", "coal"], &[&["793F", "7", "Site", "90", "200"]]);
    rows(s, cycles, &["process", "minutes"], &[&["Waste dig", "27"], &["Coal dig", "33"]]);
    rows(s, fields, &["field", "process", "as"], &[&[ASH, "Coal dig", "Ash"], &[COAL, "Coal dig", "Coal in table"]]);
    s.run("schedule.set", json!({ "schedule": id, "truck_limit": true })).unwrap();
    let view = schedule_setup(s.project(), id).unwrap();
    assert!(view.ready, "{:?}", view.check);
    id
}

/// One cell of a table typed over, its row from 1.
fn typed(s: &mut Session, table: ObjectId, r: usize, column: &str, to: &str) {
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let written: Vec<&zd_core::TableColumn> = t.columns.iter().collect();
    let word = |c: &zd_core::TableColumn, r: usize| match &c.values {
        zd_core::ColumnValues::Number(v) => v[r].map(|x| x.to_string()).unwrap_or_default(),
        zd_core::ColumnValues::Text(v) => v[r].clone().unwrap_or_default(),
    };
    let mut cells: Vec<Vec<String>> = (0..t.rows()).map(|r| written.iter().map(|c| word(c, r)).collect()).collect();
    cells[r - 1][written.iter().position(|c| c.name == column).unwrap_or_else(|| panic!("no {column}"))] = to.into();
    let columns: Vec<String> = written.iter().map(|c| c.name.clone()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": cells })).unwrap();
}

/// Each kind of input changed after a run is named by the report and by the run's own state, and put back it's as it was. What a
/// run doesn't hang on names nothing.
#[test]
fn each_kind_of_input_changed_since_the_run_is_named() {
    let mut s = session();
    let id = pit(&mut s);
    let state = |s: &Session| schedule_run_state(s.setups(), s.project(), id).unwrap();
    assert_eq!((state(&s).ran, state(&s).changed.len()), (false, 0));
    run(&mut s, id);
    let said = |s: &Session| state(s).changed.into_iter().map(|c| c.said).collect::<Vec<_>>();
    assert!(state(&s).ran && said(&s).is_empty(), "{:?}", said(&s));

    type Edit = fn(&mut Session, ObjectId);
    fn numbers(s: &mut Session, name: &str, csv: &str) {
        let table = named(s, name);
        s.run("parameters.save", json!({ "table": table, "name": name, "csv": csv })).unwrap();
    }
    fn edit(s: &mut Session, table: &str, row: usize, column: &str, to: &str) {
        let table = named(s, table);
        typed(s, table, row, column, to);
    }
    let kinds: Vec<(&str, Edit, Vec<&str>)> = vec![
        ("the reserves", |s, _| edit(s, "Reserves", 1, COAL, "31000"), vec!["Reserves has changed since"]),
        ("a rate", |s, _| edit(s, "Rates", 2, "rate", "900"), vec!["Rates has changed since"]),
        ("a process", |s, _| edit(s, "Processes", 1, "truck load", "coal"), vec!["Processes has changed since"]),
        ("a unit", |s, _| edit(s, "Equipment", 2, "arrives", "2027-01-24"), vec!["Equipment has changed since"]),
        ("the hours", |s, _| edit(s, "Calendars", 1, "utilisation", "75"), vec!["Calendars has changed since"]),
        ("downtime", |s, _| edit(s, "Downtime", 1, "to", "2027-01-28"), vec!["Downtime has changed since"]),
        ("a dependency", |s, _| edit(s, "Dependencies", 2, "lag", "24 h"), vec!["Dependencies has changed since"]),
        ("a group a rule names", |s, _| edit(s, "Groups", 1, "value", "strip: S1-S2"), vec!["Groups has changed since"]),
        ("a path", |s, _| edit(s, "Paths", 1, "place", "pit: South"), vec!["EX1's path has changed since"]),
        ("two paths", |s, _| { edit(s, "Paths", 1, "place", "pit: South"); edit(s, "Paths", 2, "place", "pit: North") }, vec!["the paths of EX1 and 1 other unit have changed since"]),
        ("the trucks", |s, _| edit(s, "Base trucks", 1, "trucks", "9"), vec!["Base trucks has changed since"]),
        ("a cycle time", |s, _| edit(s, "Base cycle times", 1, "minutes", "30"), vec!["Base cycle times has changed since"]),
        ("the truck limit", |s, id| { s.run("schedule.set", json!({ "schedule": id, "truck_limit": false })).unwrap(); }, vec!["Base trucks has changed since"]),
        ("a parameter a lag reads", |s, _| numbers(s, "Area settings", "when Area,lag_days (days)\nNear,2\nFar,3\n"), vec!["Area settings has changed since"]),
        ("a parameter a formula looks up", |s, _| numbers(s, "Dig rates", "when Pit,bcm_per_hour\nNorth,1000\nSouth,730\n"), vec!["Dig rates has changed since"]),
        ("two of them", |s, _| { edit(s, "Rates", 2, "rate", "900"); edit(s, "Calendars", 1, "utilisation", "75") }, vec!["Rates has changed since", "Calendars has changed since"]),
        ("a group nothing names", |s, _| edit(s, "Groups", 3, "group", "Two"), vec![]),
        ("a parameter table nothing reads", |s, _| numbers(s, "Unread", "n\n2\n"), vec![]),
        ("what's reported", |s, _| edit(s, "Base fields", 1, "as", "ROM ash"), vec![]),
        ("a report", |s, id| { part(s, id, "reports"); }, vec![]),
    ];
    for (what, change, want) in kinds {
        let edits = s.log().len();
        change(&mut s, id);
        assert_eq!(said(&s), want, "{what}");
        assert_eq!(schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap().changed, state(&s).changed, "{what}");
        for _ in edits..s.log().len() {
            s.undo().unwrap();
        }
        assert!(said(&s).is_empty(), "{what} put back: {:?}", said(&s));
    }

    // A setup that no longer reads is a change too, named as far as it can be.
    edit(&mut s, "Rates", 2, "unit", "EX9");
    assert!(said(&s).contains(&"Rates has changed since".to_string()), "{:?}", said(&s));
    let rates = named(&s, "Rates");
    s.run("object.delete", json!({ "object": rates })).unwrap();
    assert_eq!(said(&s), ["Base's setup has changed since"]);
    run_is_still_reported(&s, id);
}

fn run_is_still_reported(s: &Session, id: ObjectId) {
    let v = by(s, id, "years", "July");
    assert!(!v.changed.is_empty() && v.physicals.rows.iter().any(|r| r.total.unwrap_or(0.0) > 0.0), "what the run dug is still what it dug");
}

/// A scenario's reports: one made with everything but the pictures and the cases, by months then quarters from July; its sections
/// are in the order its rows are; copied with its scenario and deleted with it; and rows that don't read say why.
#[test]
fn reports_are_a_part_of_the_scenario() {
    let mut s = session();
    let id = mine(&mut s);
    run(&mut s, id);
    assert!(schedule_reports(s.project(), id).unwrap().is_empty());
    let none = schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap();
    let table = part(&mut s, id, "reports");
    let made = schedule_reports(s.project(), id).unwrap();
    assert_eq!((made.len(), made[0].name.as_str(), made[0].by.words(), made[0].year.words()), (1, "Mine plan", "months then quarters", "July"));
    assert_eq!(made[0].sections.iter().map(|x| x.words()).collect::<Vec<_>>(), ["Summary", "Physicals", "Charts", "By pit", "Equipment", "Trucks", "Ramps", "Costs", "Gantt", "Checks"]);
    assert_eq!(schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap(), none, "a scenario with none has what a new one says");

    rows(&mut s, table, &REPORTS, &[&["Board", "Cases", "years", "Jan"], &["Mine plan", "Physicals", "", ""], &["Board", "summary", "", ""], &["Board", "By pit", "", ""], &["Bare", "", "Quarter", ""]]);
    let ask = |name: &str| schedule_report(s.setups(), s.project(), id, &ReportAsk { name: name.into(), ..ReportAsk::default() });
    let board = ask("board").unwrap();
    assert_eq!((board.report.as_str(), board.by, board.year_starts, board.physicals.labels.len()), ("Board", "years", "January", 1));
    assert_eq!((board.sections.as_slice(), board.left_out[0].why.as_str()), (&[ReportSection::Summary, ReportSection::ByPit][..], "the scenario has none"));
    assert_eq!((ask("Mine plan").unwrap().sections, ask("Bare").unwrap().by), (vec![ReportSection::Physicals], "quarters"));
    assert_eq!(ask("Weekly").unwrap_err(), "Base has no report Weekly: it has Board, Mine plan, Bare");
    let odd = schedule_report(s.setups(), s.project(), id, &ReportAsk { by: Some("fortnights".into()), ..ReportAsk::default() }).unwrap_err();
    assert_eq!(odd, "a report isn't by \"fortnights\": months, quarters, years, months then quarters, shifts then months, days then months, weeks then months");

    s.run("schedule.copy", json!({ "schedule": id, "name": "Next" })).unwrap();
    let next = named(&s, "Next");
    let own = part_id(&s, next, "reports").unwrap();
    assert!(own != table && schedule_reports(s.project(), next).unwrap() == schedule_reports(s.project(), id).unwrap());
    s.run("object.delete", json!({ "object": next })).unwrap();
    assert!(s.project().object(own).is_none(), "deleted with it");

    for (wrong, why) in [
        (vec![["Board", "Weather", "", ""]], "reports row 1: a report has no section \"Weather\": Summary, Physicals, Charts, By pit, Equipment, Trucks, Ramps, Costs, Gantt, Pit pictures, Cases, Checks"),
        (vec![["Board", "Cases", "", ""], ["Board", "cases", "", ""]], "reports row 2: Board has Cases already"),
        (vec![["Board", "Cases", "years", ""], ["Board", "Trucks", "months", ""]], "reports row 2: Board is by years above, and a report is by one"),
        (vec![["Board", "Cases", "", "Jan"], ["Board", "Trucks", "", "July"]], "reports row 2: Board's year starts in January above"),
        (vec![["Board", "Cases", "", "April"]], "reports row 1: a year starts in January or July, not \"April\""),
        (vec![["", "Cases", "", ""]], "reports row 1 doesn't say its report"),
    ] {
        let wrong: Vec<&[&str]> = wrong.iter().map(|r| r.as_slice()).collect();
        rows(&mut s, table, &REPORTS, &wrong);
        assert_eq!(schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap_err(), why);
    }
}

/// A page's table: its rows by id, each its unit and its cells as written.
type Read = Vec<(String, String, Vec<String>)>;

fn between<'a>(s: &'a str, a: &str, b: &str) -> &'a str {
    let from = s.find(a).unwrap_or_else(|| panic!("no {a}")) + a.len();
    &s[from..from + s[from..].find(b).unwrap_or_else(|| panic!("no {b} after {a}"))]
}

/// Every table of a sheet on the page: what's on the screen first, then what's printed.
fn tables(html: &str, sheet: &str) -> Vec<Read> {
    let of = |table: &str| {
        let rows = table.split("<tr").filter(|r| r.contains("data-row=\""));
        let read = |r: &str| {
            let cells: Vec<&str> = r.split("<td").skip(1).map(|c| between(c, ">", "</td>")).collect();
            (between(r, "data-row=\"", "\"").to_string(), between(cells[0], "<span>", "</span>").to_string(), cells[1..].iter().map(|c| c.to_string()).collect())
        };
        rows.map(read).collect()
    };
    html.split(&format!("<table data-sheet=\"{sheet}\"")).skip(1).map(|t| of(&t[..t.find("</table>").unwrap()])).collect()
}

/// A cell against its figure: to half its last place, in thousands where its unit says so; a dash where there's none.
fn reads_as(cell: &str, unit: &str, want: Option<f64>) {
    let Some(want) = want else { return assert!(cell == "–" || cell.is_empty(), "{cell} where there's none") };
    let per = if ["kBCM", "kt"].contains(&unit) || unit.ends_with("000 m³") { 1e3 } else { 1.0 };
    let places = cell.split_once('.').map_or(0, |(_, d)| d.len());
    let got: f64 = cell.replace(',', "").parse().unwrap_or_else(|_| panic!("{cell:?} isn't a figure"));
    near(got, want / per, 0.5 * 10f64.powi(-(places as i32)) + 1e-9);
}

/// Every row of a sheet that's shown is on the page once, in its order, with every period and its total; and on paper its blocks
/// have the same cells, no more than 12 periods across. Returns how many figures were read.
fn page_has(html: &str, id: &str, sheet: &ReportSheet, shown: impl Fn(&ReportRow) -> bool) -> usize {
    let rows: Vec<&ReportRow> = sheet.rows.iter().filter(|r| !r.behind && shown(r)).collect();
    let all = tables(html, id);
    // No wider than the page of itself, and with a total that can stay in sight.
    for t in html.split(&format!("<table data-sheet=\"{id}\"")).skip(1) {
        let wide: usize = between(t, "style=\"width:", "%").parse().unwrap();
        assert!(wide <= 100, "{id} is {wide} % of the page");
    }
    assert!(html.split(&format!("<table data-sheet=\"{id}\"")).nth(1).unwrap().contains("<th class=\"t\">Total</th>"), "{id}");
    let screen = &all[0];
    assert_eq!(screen.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), "{id}");
    for ((_, unit, cells), r) in screen.iter().zip(&rows) {
        assert_eq!(cells.len(), sheet.labels.len() + 1, "{id} {}", r.name);
        for (cell, want) in cells.iter().zip(r.values.iter().chain([&r.total])) {
            reads_as(cell, unit, *want);
        }
    }
    if sheet.labels.len() > 12 {
        assert_eq!(all.len(), 1 + sheet.labels.len().div_ceil(12), "{id}");
        assert!(all[1..].iter().flatten().all(|r| r.2.len() <= 13), "{id}");
        for (k, row) in screen.iter().enumerate() {
            let printed: Vec<&String> = all[1..].iter().flat_map(|t| &t[k].2).collect();
            assert_eq!(printed, row.2.iter().collect::<Vec<_>>(), "{id} {} on paper", row.0);
        }
    } else {
        assert_eq!(all.len(), 1, "{id}: the same table on a screen and on paper");
    }
    rows.len() * (sheet.labels.len() + 1)
}

/// Every figure on the page read back against the report's own, whatever it's by; nothing fetched and no script; and the same
/// page from Session.
fn page_is_the_report(s: &Session, id: ObjectId, words: &str) -> usize {
    let ask = ReportAsk { by: Some(words.into()), ..ReportAsk::default() };
    let v = schedule_report(s.setups(), s.project(), id, &ask).unwrap();
    let html = s.schedule_report_page(id, &ask, 600).unwrap();
    for not in ["http", "<script", "src=", "@import", "url("] {
        assert!(!html.contains(not), "{not} on a page that opens with no network");
    }
    // And as a workbook (RP3), every formula worked out again.
    let book = Book::read(&s.schedule_report_workbook(id, &ask, 600).unwrap());
    assert!(book.formulas_hold() > 20);
    sheet_is(&book, "Monthly", &v.by_month);
    let mut read = 0;
    for (sheet, of, section) in [("physicals", &v.physicals, ReportSection::Physicals), ("pits", &v.pits, ReportSection::ByPit), ("equipment", &v.equipment, ReportSection::Equipment), ("trucks", &v.trucks, ReportSection::Trucks)] {
        if v.sections.contains(&section) {
            read += page_has(&html, sheet, of, |_| true);
            sheet_is(&book, ["Physicals", "By pit", "Equipment", "Trucks"][["physicals", "pits", "equipment", "trucks"].iter().position(|n| *n == sheet).unwrap()], of);
        } else {
            assert!(tables(&html, sheet).is_empty(), "{sheet} is left out");
        }
    }
    let products = v.physicals.rows.iter().filter(|r| r.id.starts_with("product ")).count();
    read += page_has(&html, "by_year", &v.by_year, |r| v.headline.iter().any(|h| h.row == r.id) || products > 1 && r.id.starts_with("product "));
    if words != "months" {
        read += page_has(&html, "by_month", &v.by_month, |_| true);
    }
    for c in &v.checks {
        assert!(html.contains(&c.said), "{}", c.said);
    }
    assert_eq!(between(&html, "data-sheet=\"checks\"", "</table>").matches("✓").count(), v.checks.len());
    read
}

/// Every figure of three mines read back off their pages: the small one by hand, one with trucks and more periods than paper is
/// wide, and one with products.
#[test]
fn every_figure_on_the_page_is_the_report_s_own() {
    let mut read = 0;
    let mut s = session();
    let id = mine(&mut s);
    assert!(s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap_err().to_string().contains("Base hasn't been run"));
    run(&mut s, id);
    read += ["months", "years"].map(|by| page_is_the_report(&s, id, by)).iter().sum::<usize>();
    let html = s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap();
    assert_eq!(between(&html, "<p id=\"said\">", "</p>"), "Base finishes on 5 Aug 2027, digging 720 kBCM of waste for 288 kt of coal, a strip ratio of 2.50 BCM/t.");
    assert_eq!(between(&html, "<p id=\"left-out\">", "</p>"), "Trucks, as the run had no trucks; Ramps, as the scenario has none; Costs, as the scenario has none.");
    let top: Vec<&str> = between(&html, "id=\"top\">", "</header>").split("</b>").map(|x| &x[x.rfind('>').unwrap() + 1..]).take(4).collect();
    assert_eq!(top, ["5 Aug 2027", "720 kBCM", "288 kt", "2.50 BCM/t"]);
    // The charts are by month whatever the report is by: 540, 180 and no waste, so two columns, and coal in July and August.
    let chart = |name: &str| between(&html, &format!("data-chart=\"{name}\""), "</svg>").to_string();
    assert!(chart("Waste").contains("Prestrip, Jun 27: 540,000 BCM") && chart("Waste").matches("<rect").count() == 2);
    assert!(chart("Coal").contains("Coal dig, Aug 27: 38,400 t") && chart("Coal").matches("<rect").count() == 2);

    let mut s = session();
    let id = pit(&mut s);
    run(&mut s, id);
    read += ["months", "quarters", "months then quarters", "days then months"].map(|by| page_is_the_report(&s, id, by)).iter().sum::<usize>();
    let v = by(&s, id, "months", "July");
    let waits: Vec<&ReportRow> = v.trucks.rows.iter().filter(|r| r.group == "Waited for trucks").collect();
    assert!(waits.len() < 2 || waits.last().unwrap().name == "All of them", "{waits:?}");
    totals_are_their_formulas(&v.trucks);

    let mut s = session();
    let id = blended(&mut s);
    run(&mut s, id);
    s.run("schedule.blend", json!({ "schedule": id, "by": "month" })).unwrap();
    read += page_is_the_report(&s, id, "months");
    let html = s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap();
    assert!(between(&html, "<p id=\"said\">", "</p>").ends_with("It makes 55.5 kt of product at a yield of 77.1 %."), "{}", between(&html, "<p id=\"said\">", "</p>"));
    assert!(read > 500, "{read} figures");
}

/// A run over more months than paper is wide: 1,000 BCM/h on 13 months' worth prints as two blocks with the same cells.
#[test]
fn a_table_too_wide_for_paper_is_printed_in_blocks() {
    let mut s = session();
    let t = import(&mut s, "Reserves", &format!("Pit,Strip,{WASTE} (bcm),{COAL} (t)\nNorth,S1,18000000,400000\nSouth,S1,600000,400000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }] })).unwrap();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal dig,400\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    run(&mut s, id);
    let v = by(&s, id, "months", "July");
    assert!(v.physicals.labels.len() > 24, "{}", v.physicals.labels.len());
    assert!(page_is_the_report(&s, id, "months") > 500);
}

/// A run older than its setup says so at the top with what changed, a name can't be read as part of the page, and a report made
/// twice in a minute is two files.
#[test]
fn a_page_says_when_its_run_is_old_and_is_never_written_over() {
    let mut s = session();
    let id = mine(&mut s);
    run(&mut s, id);
    assert!(!s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap().contains("id=\"changed\""));
    let (rates, calendars) = (named(&s, "Rates"), named(&s, "Calendars"));
    typed(&mut s, rates, 1, "rate", "900");
    typed(&mut s, calendars, 1, "hours", "20");
    let html = s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap();
    assert_eq!(between(&html, "id=\"changed\">", "</div>"), "<b>From a run older than its setup.</b> Rates has changed since and Calendars has changed since. Run it again for figures that match.");

    let table = part(&mut s, id, "reports");
    rows(&mut s, table, &REPORTS, &[&["<Board> & \"co\"", "Summary", "years", ""]]);
    let page = s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap();
    assert!(page.contains("<h1>Base: &lt;Board&gt; &amp; &quot;co&quot;</h1>") && !page.contains("<Board>"));
    let e = s.write_schedule_report(id, &ReportAsk::default(), 0, None).unwrap_err().to_string();
    assert!(e.contains("save the project first"), "{e}");
    let folder = std::env::temp_dir().join(format!("zd-schedule-report-{}", ObjectId::new()));
    let made: Vec<_> = (0..3).map(|_| s.write_schedule_report(id, &ReportAsk::default(), 0, Some(&folder)).unwrap()).collect();
    assert!(made[0] != made[1] && made[1] != made[2] && made.iter().all(|p| p.is_file()), "{made:?}");
    let name = made[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("Base _Board_ & _co_ 20") && name.ends_with(".html"), "{name}");
    std::fs::remove_dir_all(&folder).unwrap();
}
