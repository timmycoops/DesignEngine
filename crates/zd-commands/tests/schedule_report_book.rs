//! A scenario's report as a workbook (decision 0138, RP3): the file read back cell by cell, and every formula in it worked out
//! again by a small reader of its own. A figure is the report's to the last digit written; a formula comes to what's stored with
//! it to a part in a thousand million.

mod workbook;

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{ReportAsk, ReportSection, schedule_report};
use zd_commands::schedule_report_sheet::{schedule_report_files, schedule_reports_listed};
use zd_core::{Body, ObjectId};
use workbook::{Book, Val, sheet_is};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const ASH: &str = "Scheduled\\Coal\\ash";
const WASTE: &str = "Scheduled\\Waste\\volume";

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// The mine of `schedule_report.rs`, by hand: 720,000 BCM over 288,000 t from 16 June 2027, done at 1,200 h on 5 August, its ash
/// weighted. A process's name has a quote in it, as a formula has to carry it.
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Pit,Strip,Task,{WASTE} (bcm),{COAL} (t),{ASH} (%)\nNorth,S1,B1,480000,96000,10\nSouth,S1,B1,240000,192000,20\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Task" }] })).unwrap();
    s.run("table.fields", json!({ "table": t, "fields": [{ "name": COAL, "rule": { "by": "sum" } }, { "name": ASH, "rule": { "by": "weighted_by", "field": "tonnes" } }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\n\"5\"\" Prestrip\",{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,\"5\"\" Prestrip\",pit: North,1000\nEX2,\"5\"\" Prestrip\",pit: South,500\nLD1,Coal dig,,400\n");
    let equipment = import(s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let paths = import(s, "Paths", "unit,line,process,place\nLD1,1,Coal dig,pit: North\nLD1,2,Coal dig,pit: South\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "paths": paths })).unwrap();
    let id = named(s, "Base");
    let fields = zd_commands::builtin::schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == "fields").unwrap().id.unwrap();
    let Body::Table(t) = &s.project().object(fields).unwrap().body else { panic!("a table") };
    let columns: Vec<String> = t.columns.iter().map(|c| c.name.clone()).collect();
    let row: Vec<&str> = columns.iter().map(|c| match c.as_str() { "field" => ASH, "process" => "Coal dig", "as" => "ROM ash", _ => "" }).collect();
    s.run("table.set_rows", json!({ "table": fields, "columns": columns, "rows": [row] })).unwrap();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    id
}

fn ask(by: &str) -> ReportAsk {
    ReportAsk { by: Some(by.into()), ..ReportAsk::default() }
}

/// Whatever it's by, every figure and formula holds; and by hand: 540,000 BCM in June, 180,000 in July, 2.5 BCM a tonne and
/// 16.666667 % ash of all of it.
#[test]
fn every_cell_is_the_report_s_and_every_formula_comes_to_it() {
    let mut s = session();
    let id = mine(&mut s);
    for by in ["months", "quarters", "years", "months then quarters"] {
        let v = schedule_report(s.setups(), s.project(), id, &ask(by)).unwrap();
        let book = Book::read(&s.schedule_report_workbook(id, &ask(by), 600).unwrap());
        assert_eq!(book.names, ["Summary", "Charts", "Physicals", "Monthly", "By pit", "Equipment", "Gantt", "Tasks", "Checks"], "no trucks, so no Trucks");
        assert!(!v.sections.contains(&ReportSection::Trucks));
        let read: usize = [("Physicals", &v.physicals), ("Monthly", &v.by_month), ("By pit", &v.pits), ("Equipment", &v.equipment)].map(|(n, r)| sheet_is(&book, n, r)).iter().sum();
        let formulas = book.formulas_hold();
        assert!(read > 60 && formulas > 60, "{read} figures and {formulas} formulas");
    }

    let book = Book::read(&s.schedule_report_workbook(id, &ask("months"), 600).unwrap());
    let near = |v: Val, want: f64| assert!((v.n() - want).abs() <= 1e-6, "{v:?} is not {want}");
    // Physicals: waste in 8, then coal's group in 9, its tonnes, strip ratio and ash.
    for (at, want) in [((8, 3), 540_000.0), ((8, 4), 180_000.0), ((8, 6), 720_000.0), ((10, 6), 288_000.0)] {
        near(book.worked("Physicals", at), want);
    }
    let row = |name: &str| (8..20).find(|r| book.stored("Physicals", (*r, 1)) == Val::S(name.into())).unwrap_or_else(|| panic!("no {name}"));
    near(book.worked("Physicals", (row("Strip ratio"), 6)), 2.5);
    near(book.worked("Physicals", (row("ROM ash"), 6)), 4_800.0 / 288.0);
    assert_eq!(book.worked("Physicals", (row("Strip ratio"), 3)), Val::S(String::new()), "no coal in June, so no ratio");

    // Every task a row, adding to what was dug; a level called Task beside the count.
    let heads: Vec<Val> = (1..=12).map(|c| book.stored("Tasks", (4, c))).collect();
    assert_eq!(heads[..5], ["Task", "Process", "Dug", "Of", "Unit"].map(|w| Val::S(w.into())));
    assert!(heads.contains(&Val::S("Task 2".into())) && heads.contains(&Val::S("ROM ash, %".into())), "{heads:?}");
    let tasks = schedule_report(s.setups(), s.project(), id, &ask("months")).unwrap().tasks as u32;
    assert_eq!(book.stored("Tasks", (4 + tasks, 1)), Val::N(f64::from(tasks)));
    near(Val::N((5..5 + tasks).map(|r| book.stored("Tasks", (r, 3)).n()).sum()), 1_008_000.0);
    // 16 June 2027 is day 46,554 of Excel's.
    near(book.stored("Tasks", (5, 9)), 46_554.0);

    // Charts are Excel's own, off the Monthly sheet: waste, coal and the ratio.
    assert_eq!(book.parts.iter().filter(|p| p.starts_with("xl/charts/chart")).count(), 3);
    assert_eq!(book.worked("Summary", (6, 3)), Val::N(0.0), "every check agrees");
}

/// A sheet that's full carries on to another; the checks add them both, and the front sheet says so.
#[test]
fn tasks_past_a_sheet_s_rows_go_on_to_another() {
    let mut s = session();
    let id = mine(&mut s);
    let tasks = schedule_report(s.setups(), s.project(), id, &ask("months")).unwrap().tasks;
    let book = Book::read(&s.schedule_report_workbook_in(id, &ask("months"), 0, 4 + tasks - 1).unwrap());
    assert!(book.names.contains(&"Tasks 2".to_string()), "{:?}", book.names);
    assert_eq!(book.stored("Tasks 2", (5, 1)), Val::N(tasks as f64), "the last one, on its own");
    assert_eq!(book.stored("Tasks", (4 + tasks as u32, 1)), Val::Empty);
    book.formulas_hold();
    assert!(book.sheets["Summary"].cells.values().any(|(v, _)| matches!(v, Val::S(s) if s.starts_with("Its tasks go on to Tasks 2"))));
}

/// A run older than its setup says so on every sheet, and a workbook made twice in a minute is two files.
#[test]
fn a_workbook_says_when_its_run_is_old_and_is_never_written_over() {
    let mut s = session();
    let id = mine(&mut s);
    let rates = named(&s, "Rates");
    let Body::Table(t) = &s.project().object(rates).unwrap().body else { panic!("a table") };
    let columns: Vec<String> = t.columns.iter().map(|c| c.name.clone()).collect();
    s.run("table.set_rows", json!({ "table": rates, "columns": columns, "rows": [["EX1", "5\" Prestrip", "pit: North", "900"], ["EX2", "5\" Prestrip", "pit: South", "500"], ["LD1", "Coal dig", "", "400"]] })).unwrap();
    let book = Book::read(&s.schedule_report_workbook(id, &ask("months"), 0).unwrap());
    for name in &book.names {
        assert!(matches!(book.stored(name, (2, 1)), Val::S(s) if s.starts_with("From a run older than its setup.")), "{name}");
    }
    assert_eq!(book.stored("Summary", (3, 1)), Val::S("Rates has changed since. Run it again for figures that match.".into()));
    assert!(book.sheets["Physicals"].xml.contains("topLeftCell=\"C7\""), "headings and names stay put");

    let folder = std::env::temp_dir().join(format!("zd-schedule-book-{}", ObjectId::new()));
    let made: Vec<_> = (0..2).map(|_| s.write_schedule_workbook(id, &ReportAsk::default(), 0, Some(&folder)).unwrap()).collect();
    assert!(made[0] != made[1] && made.iter().all(|p| p.is_file() && p.extension().is_some_and(|e| e == "xlsx")), "{made:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// What the Report sheet shows of a workbook is the file's own: every cell of its first rows, a formula as it's written and a
/// figure to the last digit, and nothing of the file's left out. Twelve rows of each here, where the sheets have more.
#[test]
fn a_workbook_s_preview_is_the_file() {
    let mut s = session();
    let id = mine(&mut s);
    let ask = ask("months then quarters");
    let book = Book::read(&s.schedule_report_workbook(id, &ask, 600).unwrap());
    for upto in [12, 60] {
        let sheets = s.schedule_report_from(id).workbook_sheets(&ask, 600, upto).unwrap().made;
        assert_eq!(sheets.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), book.names);
        let mut read = 0;
        for x in &sheets {
            let file = &book.sheets[&x.name].cells;
            for c in &x.cells {
                let at = (c.row, u32::from(c.column) + 1);
                let (stored, formula) = file.get(&at).unwrap_or_else(|| panic!("{} has no {at:?}", x.name));
                let whole = c.holds.as_deref().unwrap_or(&c.shown);
                match (formula, stored) {
                    (Some(f), _) => assert_eq!(whole.trim_start_matches('='), f, "{} {at:?}", x.name),
                    (None, Val::S(w)) => assert_eq!(whole, w, "{} {at:?}", x.name),
                    (None, Val::Empty) => assert!(whole.is_empty() && c.look == "group", "{} {at:?}", x.name),
                    // A day is shown as one, and is a number in the file.
                    (None, Val::N(n)) => assert!(whole.parse::<f64>().map_or(c.shown.contains("27"), |v| v == *n), "{} {at:?}: {whole} is not {n}", x.name),
                    other => panic!("{} {at:?}: {other:?}", x.name),
                }
                if let (Some(_), Val::N(n)) = (formula, stored) {
                    let shown: f64 = c.shown.replace(',', "").parse().unwrap();
                    let places = c.shown.split_once('.').map_or(0, |(_, d)| d.len() as i32);
                    assert!((shown - n).abs() <= 0.500001 * 10f64.powi(-places), "{} {at:?}: {shown} is not {n}", x.name);
                }
                read += 1;
            }
            let there = |v: &(Val, Option<String>)| v.1.is_some() || !matches!(&v.0, Val::Empty) && v.0 != Val::S(String::new());
            let wanted = file.iter().filter(|(at, v)| at.0 <= upto && there(v)).count();
            // A group's heading is coloured right across, so its empty cells are kept too.
            assert_eq!(x.cells.iter().filter(|c| !c.shown.is_empty() || c.holds.is_some()).count(), wanted, "{}", x.name);
            assert_eq!(x.rows, file.iter().filter(|(_, v)| there(v)).map(|(at, _)| at.0).max().unwrap(), "{}: how many rows the file has", x.name);
        }
        assert!(read > 200, "{read}");
        assert_eq!(sheets[1].charts, ["Waste, kBCM", "Coal, kt", "Strip ratio, BCM/t"]);
    }
}

/// A page's preview is its file, and the files made are listed newest first, a report whose name starts the same left out. With
/// no reports of its own a scenario lists the one it has the figures of.
#[test]
fn a_page_s_preview_is_the_file_and_what_was_made_is_listed() {
    let mut s = session();
    let id = mine(&mut s);
    let listed = schedule_reports_listed(s.project(), id).unwrap();
    assert!(!listed.own && listed.reports.len() == 1 && listed.sections.len() == 12);
    assert_eq!((listed.reports[0].name.as_str(), listed.reports[0].sections.len(), listed.reports[0].by), ("Mine plan", 10, "months then quarters"));

    let ask = ReportAsk::default();
    let from = s.schedule_report_from(id);
    assert!(from.write_page(&ask, 600, None).unwrap_err().to_string().contains("save the project first"));
    let folder = std::env::temp_dir().join(format!("zd-report-sheet-{}", ObjectId::new()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Demo.zdp");
    s.save(&file).unwrap();
    assert_eq!(schedule_report_files(&file, "Base", "Mine plan"), Vec::<std::path::PathBuf>::new());
    let from = s.schedule_report_from(id);
    let (preview, page) = (from.page(&ask, 600).unwrap(), from.write_page(&ask, 600, None).unwrap());
    // All but the minute it was made in.
    let but_when = |h: &str| {
        let at = h.find(" · made ").unwrap() + " · made ".len();
        format!("{}{}", &h[..at], &h[at + h[at..].find(" · ").unwrap()..])
    };
    assert_eq!(but_when(&preview.made), but_when(&std::fs::read_to_string(&page).unwrap()));
    assert_eq!(preview.changed, Vec::<String>::new());
    assert_eq!(preview.left_out.iter().map(|l| (l.section, l.why.as_str())).collect::<Vec<_>>(), [("Trucks", "the run had no trucks"), ("Ramps", "the scenario has none"), ("Costs", "the scenario has none")]);

    let book = from.write_workbook(&ask, 600, None).unwrap();
    std::fs::copy(&page, page.with_file_name("Base Mine plan B 2027-01-01 0900.html")).unwrap();
    std::fs::write(page.with_file_name("Base Mine plan 2027-01-01 0900.txt"), "not a report").unwrap();
    let mut made = schedule_report_files(&file, "Base", "Mine plan");
    made.sort();
    assert_eq!(made, [page, book], "both, by the scenario and the report");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// 140,000 blocks of waste and coal in 7 pits, about 280,000 tasks: what the sheet waits for as a section is ticked. Run with
/// `cargo test --release -p zd-commands --test schedule_report_book -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn previews_of_a_large_mine() {
    let mut s = session();
    let mut csv = format!("Pit,Strip,Block,Seam,{WASTE} (bcm),{COAL} (t)\n");
    for i in 0..140_000 {
        csv += &format!("P{},S{},B{},M{},{},{}\n", i / 20_000 + 1, i / 400 % 50 + 1, i / 10 % 40 + 1, i % 10 + 1, 5000 + i * 7919 % 4001, 2000 + i * 104_729 % 1503);
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let units = |line: &dyn Fn(&str, u32) -> String| (1..=14).map(|k| line("EX", k)).chain((1..=8).map(|k| line("LD", k))).collect::<String>();
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(&mut s, "Rates", &format!("unit,process,rate\n{}", units(&|u, k| format!("{u}{k},{}\n", if u == "EX" { "Prestrip,2500" } else { "Coal dig,1200" }))));
    let equipment = import(&mut s, "Equipment", &format!("unit,calendar\n{}", units(&|u, k| format!("{u}{k},Site\n"))));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours,availability,utilisation\nSite,2027-01-01,24,88,80\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    for turn in 1..=2 {
        let start = std::time::Instant::now();
        let from = s.schedule_report_from(id);
        let held = start.elapsed();
        let page = from.page(&ReportAsk::default(), 0).unwrap();
        let paged = start.elapsed();
        let book = from.workbook_sheets(&ReportAsk::default(), 0, 60).unwrap();
        println!("turn {turn}: held {held:.1?}, the page {:.2?} ({} kB), the workbook's first rows {:.2?} ({} rows in the file)", paged - held, page.made.len() / 1024, start.elapsed() - paged, book.made.iter().map(|b| b.rows).max().unwrap());
    }
}
