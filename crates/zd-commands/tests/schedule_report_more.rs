//! A report's Gantt, its pictures of the pit and its cases (decision 0138, RP5), on a mine worked out by hand: hours to a
//! millionth, amounts to a thousandth. Each is read back off the page and the workbook.

mod workbook;

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::{PictureLook, PictureTaken, PicturesTaken, ReportAsk, ReportSection, ScheduleReportView, schedule_cases, schedule_report, schedule_report_days, schedule_setup};
use zd_commands::schedule_report_sheet::schedule_reports_listed;
use zd_core::{Body, ObjectId};
use workbook::{Book, Val};

const COAL: &str = "Scheduled\\Coal\\tonnes";
const WASTE: &str = "Scheduled\\Waste\\volume";

/// A picture one dot across, as a PNG.
const DOT: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x50, 0xad, 0x7d, 0x00,
    0x00, 0x02, 0x4d, 0x01, 0x83, 0xf0, 0x63, 0xfa, 0xe6, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn session() -> Session {
    Session::new(zd_commands::Registry::with_builtins())
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn part(s: &mut Session, id: ObjectId, part: &str) -> ObjectId {
    let of = |s: &Session| schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == part).unwrap().id;
    if of(s).is_none() {
        s.run("schedule.make_part", json!({ "schedule": id, "part": part })).unwrap();
    }
    of(s).unwrap()
}

/// A table's rows set by some of its columns, its others left empty.
fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let Body::Table(t) = &s.project().object(table).unwrap().body else { panic!("a table") };
    let others: Vec<String> = t.columns.iter().map(|c| c.name.clone()).filter(|c| !columns.contains(&c.as_str())).collect();
    let all: Vec<&str> = columns.iter().copied().chain(others.iter().map(String::as_str)).collect();
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().copied().chain(others.iter().map(|_| "")).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": all, "rows": rows })).unwrap();
}

/// Two pits from 16 June 2027, round the clock. EX1 digs North's strips S1 and S2, 240,000 BCM each at 1,000 an hour: to 240 h
/// and 480 h. EX2 digs South's S1, two blocks of 120,000 at 500: 240 h each, one stay of 480. LD1 follows at 400 t/h, 120 h
/// on each of North's strips and 240 on each of South's blocks: North S1 to 360 h, then South's B1 to 600 as North S2 isn't
/// stripped yet, back to North S2 to 720, and South's B2 to 960, 26 July.
fn mine(s: &mut Session) -> ObjectId {
    let t = import(s, "Reserves", &format!("Pit,Strip,Block,{WASTE} (bcm),{COAL} (t)\nNorth,S1,B1,240000,48000\nNorth,S2,B1,240000,48000\nSouth,S1,B1,120000,96000\nSouth,S1,B2,120000,96000\n"));
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let processes = import(s, "Processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"));
    let rates = import(s, "Rates", "unit,process,where,rate\nEX1,Prestrip,pit: North,1000\nEX2,Prestrip,pit: South,500\nLD1,Coal dig,,400\n");
    let equipment = import(s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n");
    let calendars = import(s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let paths = import(s, "Paths", "unit,line,process,place\nLD1,1,Coal dig,pit: North\nLD1,2,Coal dig,pit: South\n");
    let id = s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "paths": paths })).unwrap();
    let id = id.outputs.iter().map(|o| o.id).find(|id| s.project().object(*id).unwrap().name == "Base").unwrap();
    let reports = part(s, id, "reports");
    let all = ["Summary", "Gantt", "Pit pictures", "Cases", "Checks"].map(|section| ["Board", section, "months", "July"]);
    rows(s, reports, &["report", "section", "periods", "year starts"], &all.iter().map(|r| r.as_slice()).collect::<Vec<_>>());
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    id
}

fn report(s: &Session, id: ObjectId, ask: &ReportAsk) -> ScheduleReportView {
    schedule_report(s.setups(), s.project(), id, ask).unwrap()
}

fn near(got: f64, want: f64, within: f64) {
    assert!((got - want).abs() <= within, "{got} is not {want}, within {within}");
}

/// Pictures of every day the report asks for.
fn taken(v: &ScheduleReportView) -> ReportAsk {
    let each = v.pictures.iter().map(|p| PictureTaken { hour: p.hour, file: DOT.to_vec() }).collect();
    ReportAsk { pictures: PicturesTaken { each, key: vec![PictureLook { words: "EX1".into(), colour: "#257de0".into(), of: String::new() }], none: None }, ..ReportAsk::default() }
}

/// Every unit's stays, by hand, and together what was dug and the hours worked.
#[test]
fn a_bar_is_a_unit_s_stay_in_one_strip() {
    let mut s = session();
    let id = mine(&mut s);
    let v = report(&s, id, &ReportAsk::default());
    let g = v.gantt.as_ref().unwrap();
    assert_eq!((g.levels.as_slice(), &g.instead_of), (&["Pit".to_string(), "Strip".into()][..], &None));
    let of = |unit: &str| g.units.iter().find(|u| u.name == unit).unwrap().bars.iter().map(|b| (b.place.join(" "), b.start, b.finish, b.tasks, b.hours, b.done.clone())).collect::<Vec<_>>();
    let is = |unit: &str, want: &[(&str, f64, f64, usize, [f64; 2])]| {
        let got = of(unit);
        assert_eq!(got.len(), want.len(), "{unit}: {got:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0.as_str(), g.3), (w.0, w.3), "{unit}");
            near(g.1, w.1, 1e-6);
            near(g.2, w.2, 1e-6);
            near(g.4, w.2 - w.1, 1e-6);
            near(g.5[0], w.4[0], 1e-3);
            near(g.5[1], w.4[1], 1e-3);
        }
    };
    is("EX1", &[("North S1", 0.0, 240.0, 1, [240_000.0, 0.0]), ("North S2", 240.0, 480.0, 1, [240_000.0, 0.0])]);
    is("EX2", &[("South S1", 0.0, 480.0, 2, [240_000.0, 0.0])]);
    is("LD1", &[("North S1", 240.0, 360.0, 1, [0.0, 48_000.0]), ("South S1", 360.0, 600.0, 1, [0.0, 96_000.0]), ("North S2", 600.0, 720.0, 1, [0.0, 48_000.0]), ("South S1", 720.0, 960.0, 1, [0.0, 96_000.0])]);
    let bars = || g.units.iter().flat_map(|u| &u.bars);
    assert_eq!(bars().map(|b| b.tasks).sum::<usize>(), v.tasks);
    assert_eq!((g.units[0].bars[0].from.as_str(), g.units[0].bars[0].to.as_str()), ("2027-06-16 00:00", "2027-06-26 00:00"));

    // On the page a rectangle a bar, its hover the same words; in the workbook a row a bar, its days in each month adding to it.
    let html = s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap();
    let chart = &html[html.find("id=\"gantt\"").unwrap()..];
    let chart = &chart[..chart.find("</svg>").unwrap()];
    assert_eq!(chart.matches("<rect").count(), bars().count());
    assert!(chart.contains("EX1, North S2: 26 Jun 2027 to 6 Jul 2027, 240 kBCM"), "{chart}");
    let book = Book::read(&s.schedule_report_workbook(id, &ReportAsk::default(), 600).unwrap());
    assert_eq!(book.names, ["Summary", "Monthly", "Gantt", "Tasks", "Checks"]);
    book.formulas_hold();
    for (k, b) in bars().enumerate() {
        let row = 5 + k as u32;
        near(book.worked("Gantt", (row, 6)).n(), (b.finish - b.start) / 24.0, 1e-5);
        let months: f64 = (12..30).map(|c| book.worked("Gantt", (row, c)).n()).sum();
        near(months, (b.finish - b.start) / 24.0, 1e-5);
    }
}

/// The same mine with EX2 walking ten days between South's two blocks, both in S1, and LD1 a day and a half from North to
/// South: EX2 digs to 240 h, walks to 480 and digs to 720, so S1 is two bars. LD1 finishes North first, S2 once it's stripped
/// at 480 h, to 600, walks to 636 and digs South's coal: B1 to 876, then B2 to 1,116. June ends at 360 h, so EX2's walk is 120 h
/// in each month, on a row of its own that no hour worked is in.
#[test]
fn a_deadhead_is_a_dashed_bar_and_a_row_of_hours() {
    let mut s = session();
    let id = mine(&mut s);
    let paths = schedule_setup(s.project(), id).unwrap().parts.into_iter().find(|p| p.part == "paths").unwrap().id.unwrap();
    s.run("table.set_rows", json!({ "table": paths, "columns": ["unit", "line", "process", "place", "deadhead"], "rows": [
        ["EX1", "1", "Prestrip", "pit: North", ""],
        ["EX2", "1", "Prestrip", "pit: South; block: B1", ""], ["EX2", "2", "", "", "10 days"], ["EX2", "3", "Prestrip", "pit: South; block: B2", ""],
        ["LD1", "1", "Coal dig", "pit: North", ""], ["LD1", "2", "", "", "36 h"], ["LD1", "3", "Coal dig", "pit: South", ""],
    ] })).unwrap();
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let v = report(&s, id, &ReportAsk::default());
    let g = v.gantt.as_ref().unwrap();
    let is = |unit: &str, bars: &[(&str, f64, f64)], walks: &[(f64, f64, f64)]| {
        let u = g.units.iter().find(|u| u.name == unit).unwrap();
        assert_eq!(u.bars.iter().map(|b| b.place.join(" ")).collect::<Vec<_>>(), bars.iter().map(|b| b.0).collect::<Vec<_>>(), "{unit}");
        assert_eq!(u.walks.len(), walks.len(), "{unit}");
        for (b, w) in u.bars.iter().map(|b| (b.start, b.finish)).zip(bars.iter().map(|b| (b.1, b.2))).chain(u.walks.iter().map(|w| (w.start, w.finish)).zip(walks.iter().map(|w| (w.0, w.1)))) {
            near(b.0, w.0, 1e-6);
            near(b.1, w.1, 1e-6);
        }
        u.walks.iter().zip(walks).for_each(|(w, want)| near(w.hours, want.2, 1e-6));
    };
    is("EX1", &[("North S1", 0.0, 240.0), ("North S2", 240.0, 480.0)], &[]);
    is("EX2", &[("South S1", 0.0, 240.0), ("South S1", 480.0, 720.0)], &[(240.0, 480.0, 240.0)]);
    is("LD1", &[("North S1", 240.0, 360.0), ("North S2", 480.0, 600.0), ("South S1", 636.0, 1_116.0)], &[(600.0, 636.0, 36.0)]);

    // Its hours, where a unit has any; EX2 works 480 h in all, and none of its walk is among them.
    let of = |unit: &str, name: &str| v.equipment.rows.iter().find(|r| r.group == unit && r.name == name);
    let walked = of("EX2", "Deadhead hours").unwrap();
    [120.0, 120.0].iter().enumerate().for_each(|(p, want)| near(walked.values[p].unwrap(), *want, 1e-6));
    near(walked.total.unwrap(), 240.0, 1e-6);
    near(of("EX2", "Hours worked").unwrap().total.unwrap(), 480.0, 1e-6);
    near(of("LD1", "Deadhead hours").unwrap().total.unwrap(), 36.0, 1e-6);
    assert!(of("EX1", "Deadhead hours").is_none());

    // On the page a dashed bar each; in the workbook a row each, in the order they happen, its days in each month adding to it.
    let html = s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap();
    assert_eq!(html.matches("class=\"walk\"").count(), 2);
    assert!(html.contains("EX2, deadhead: 26 Jun 2027 to 6 Jul 2027, 240 operating hours"));
    let book = Book::read(&s.schedule_report_workbook(id, &ReportAsk::default(), 600).unwrap());
    book.formulas_hold();
    // EX1's two rows, then EX2's: its first bar, its walk and its second.
    let row = 5 + 3;
    near(book.worked("Gantt", (row, 6)).n(), 10.0, 1e-5);
    let months: Vec<f64> = (12..30).map(|c| book.worked("Gantt", (row, c)).n()).filter(|d| *d > 0.0).collect();
    assert_eq!(months.len(), 2, "{months:?}");
    months.iter().for_each(|d| near(*d, 5.0, 1e-5));
}

/// By hand: June ends at 360 h, just as the first block's coal is done, and all four are by the finish, 960 h, on 25 July.
#[test]
fn a_picture_says_how_much_is_dug() {
    let mut s = session();
    let id = mine(&mut s);
    let none = report(&s, id, &ReportAsk::default());
    assert_eq!(none.left_out.iter().map(|l| (l.words.as_str(), l.why.as_str())).collect::<Vec<_>>(), [("Pit pictures", "only the app can take them, from its Report sheet"), ("Cases", "the scenario has none")]);
    let v = report(&s, id, &taken(&none));
    assert!(v.sections.contains(&ReportSection::Pictures));
    assert_eq!(v.pictures.iter().map(|p| (p.day.as_str(), p.dug, p.of, p.by.as_str())).collect::<Vec<_>>(), [("2027-06-30", 1, 4, "Block"), ("2027-07-25", 4, 4, "Block")]);
    near(v.pictures[0].hour, 360.0, 1e-9);
    near(v.pictures[1].hour, 960.0, 1e-6);

    let html = s.schedule_report_page(id, &taken(&none), 600).unwrap();
    assert_eq!(html.matches("src=\"data:image/png;base64,iVBORw0KGgo").count(), v.pictures.len());
    assert!(html.contains("4 of 4 blocks dug") && !html.contains("http"));
    let book = Book::read(&s.schedule_report_workbook(id, &taken(&none), 600).unwrap());
    assert!(book.names.contains(&"Pit pictures".to_string()), "{:?}", book.names);
    assert!(book.parts.iter().any(|p| p.starts_with("xl/media/image")));
    // Its key's words beside a cell of its colour, then each day over its picture, two across.
    let sheets = s.schedule_report_from(id).workbook_sheets(&taken(&none), 600, 60).unwrap().made;
    let sheet = sheets.iter().find(|b| b.name == "Pit pictures").unwrap();
    let cell = |row: u32, column: u16| sheet.cells.iter().find(|c| (c.row, c.column) == (row, column)).unwrap();
    assert_eq!((cell(3, 0).fill.as_deref(), cell(3, 1).shown.as_str()), (Some("#257de0"), "EX1"));
    assert_eq!((cell(5, 0).shown.as_str(), cell(5, 10).shown.as_str()), ("30 Jun 2027", "25 Jul 2027"));
    assert_eq!(sheet.pictures.iter().map(|p| (p.which, p.row, p.column)).collect::<Vec<_>>(), [(0, 6, 0), (1, 6, 10)]);

    // One that can't be read, or of another run's days, leaves the section out and says so.
    let mut bad = taken(&none);
    bad.pictures.each[0].file = b"not a picture".to_vec();
    assert_eq!(report(&s, id, &bad).left_out[0].why, "one of them isn't a picture that can be read");
    let mut old = taken(&none);
    old.pictures.each[0].hour += 5.0;
    assert_eq!(report(&s, id, &old).left_out[0].why, "the run isn't the one they were taken of");
    let app = ReportAsk { pictures: PicturesTaken { none: Some("its solids aren't on show".into()), ..PicturesTaken::default() }, ..ReportAsk::default() };
    assert_eq!(report(&s, id, &app).left_out[0].why, "its solids aren't on show");
}

/// The report's cases are the Cases page's own figures, and one with a faster loader finishes sooner by the days its finish says.
#[test]
fn its_cases_are_the_cases_page_s() {
    let mut s = session();
    let id = mine(&mut s);
    let cases = part(&mut s, id, "cases");
    let columns = ["case", "change", "part", "where", "column", "how", "to"];
    rows(&mut s, cases, &columns, &[&["Faster loader", "", "rates", "unit: LD1", "rate", "to", "800"], &["Gone", "", "rates", "unit: LD9", "rate", "to", "900"]]);
    assert_eq!(report(&s, id, &ReportAsk::default()).left_out[1].why, "none has been run");
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();

    let v = report(&s, id, &ReportAsk::default());
    let (c, page) = (v.cases.as_ref().unwrap(), schedule_cases(s.setups(), s.project(), id).unwrap());
    assert_eq!(c.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Base", "Faster loader", "Gone"]);
    assert_eq!(c.rows[0].measures, page.base.as_ref().unwrap().measures);
    for (r, p) in c.rows[1..].iter().zip(&page.cases) {
        assert_eq!(r.measures, p.run.as_ref().unwrap().measures, "{}", r.name);
    }
    let later = c.rows[1].measures.as_ref().unwrap().later.unwrap();
    assert!(later < -1.0, "{later}");
    near(later, (c.rows[1].finish_hour.unwrap() - c.rows[0].finish_hour.unwrap()) / 24.0, 1e-9);
    assert!(c.rows[2].finish.is_none() && c.rows[2].note.is_some());
    assert_eq!((c.coal.as_deref(), c.waste.as_deref(), c.changed.as_ref()), (Some("t"), Some("bcm"), None));

    let html = s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap();
    assert!(html.contains("Rates: rate 400 to 800") && html.contains("no row of Rates is unit: LD9"));
    let book = Book::read(&s.schedule_report_workbook(id, &ReportAsk::default(), 600).unwrap());
    book.formulas_hold();
    assert_eq!(book.stored("Cases", (6, 1)), Val::S("Faster loader".into()));
    near(book.worked("Cases", (6, 3)).n(), later, 1e-5);
    assert_eq!(book.stored("Cases", (7, 2)), Val::Empty, "one that wasn't run has no finish");

    // A change to the scenario since is said over them.
    let rates = s.project().objects().find(|o| o.name == "Rates").unwrap().id;
    rows(&mut s, rates, &["unit", "process", "where", "rate"], &[&["EX1", "Prestrip", "pit: North", "900"], &["EX2", "Prestrip", "pit: South", "500"], &["LD1", "Coal dig", "", "400"]]);
    assert!(s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap().contains("id=\"cases-old\""));
}

/// Where its pictures are taken from is kept with the report as it was written, whatever row says it, and two are refused.
#[test]
fn a_report_keeps_where_its_pictures_are_taken_from() {
    let mut s = session();
    let id = mine(&mut s);
    let reports = part(&mut s, id, "reports");
    let columns = ["report", "section", "view", "look"];
    let from = "looking 329, 34 down, at 512340 E 7451200 N 85 RL, 900 m high";
    rows(&mut s, reports, &columns, &[&["Board", "Summary", "", "By seam"], &["Board", "Pit pictures", from, "by seam"], &["Bare", "Summary", "", ""]]);
    let listed = schedule_reports_listed(s.project(), id).unwrap().reports;
    assert_eq!(listed.iter().map(|r| (r.view.as_str(), r.look.as_str())).collect::<Vec<_>>(), [(from, "By seam"), ("", "")]);
    let days = |name: &str| schedule_report_days(s.setups(), s.project(), id, &ReportAsk { name: name.into(), ..ReportAsk::default() }).unwrap();
    assert_eq!((days("Board"), days("Bare").len()), (report(&s, id, &ReportAsk::default()).pictures, 0));
    rows(&mut s, reports, &columns, &[&["Board", "Summary", from, ""], &["Board", "Pit pictures", "plan, at 1 E 2 N 3 RL, 4 m high", ""]]);
    assert_eq!(schedule_reports_listed(s.project(), id).unwrap_err(), "reports row 2: Board's pictures are taken from another view above");
    rows(&mut s, reports, &columns, &[&["Board", "Summary", "", "By seam"], &["Board", "Pit pictures", "", "By ash"]]);
    assert_eq!(schedule_reports_listed(s.project(), id).unwrap_err(), "reports row 2: Board's pictures are in the look By seam above, and a report's are in one");
}

/// The charts and the Gantt have the colours the solids' legends have: a process's and a pit's set by hand, and the rest as asked
/// for by name; the page, the workbook and a key with a legend's name over its rows.
#[test]
fn a_report_has_the_legends_colours() {
    let mut s = session();
    let id = mine(&mut s);
    let set = |field: &str, word: &str, colour| zd_core::FieldLegend { words: [(word.to_string(), colour)].into(), ..zd_core::FieldLegend::new(field) };
    s.set_legend(set("Process", "Prestrip", [10, 20, 30])).unwrap();
    s.set_legend(set("Pit", "North", [200, 0, 0])).unwrap();
    let v = report(&s, id, &ReportAsk::default());
    let of = |list: &[(String, zd_core::Rgb)], name: &str| list.iter().find(|(n, _)| n == name).unwrap().1;
    assert_eq!((of(&v.colours.processes, "Prestrip"), of(&v.colours.places, "North")), ([10, 20, 30], [200, 0, 0]));
    let names = |list: &[(String, zd_core::Rgb)]| list.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    let mut again = s.name_colours(&[zd_commands::builtin::NamesAsked { field: "Process".into(), words: names(&v.colours.processes) }, zd_commands::builtin::NamesAsked { field: "Pit".into(), words: names(&v.colours.places) }]);
    let (places, processes) = (again.pop().unwrap(), again.pop().unwrap());
    assert_eq!((processes, places), (v.colours.processes.iter().map(|p| p.1).collect(), v.colours.places.iter().map(|p| p.1).collect()));

    let mut ask = taken(&v);
    ask.pictures.key = [("U", "#112233"), ("L", "#445566")].map(|(words, colour)| PictureLook { words: words.into(), colour: colour.into(), of: "Seam".into() }).into();
    let page = s.schedule_report_page(id, &ask, 600).unwrap();
    assert!(page.contains("fill=\"#c80000\"") && page.contains("<i style=\"background:#c80000\"></i>North"));
    assert_eq!(page.matches("<b>Seam</b>").count(), 1);
    assert!(page.contains("<b>Seam</b><span><i style=\"background:#112233\"></i>U</span><span><i style=\"background:#445566\"></i>L</span>"));
    let book = s.schedule_report_from(id).workbook_sheets(&ask, 600, 200).unwrap().made;
    let filled = |colour: &str| book.iter().flat_map(|b| &b.cells).filter(|c| c.fill.as_deref() == Some(colour)).count();
    // A pit's days at 55 per cent of its colour over white: 200 to 225, 0 to 115.
    assert!(filled("#e17373") > 0, "{:?}", book.iter().flat_map(|b| &b.cells).filter_map(|c| c.fill.clone()).collect::<std::collections::BTreeSet<_>>());
    assert_eq!((filled("#112233"), filled("#445566")), (1, 1));
}

/// 2,400 strips of one block, dug by a unit a pit, or by one unit with no pits.
fn many_strips(pits: bool) -> (Session, ObjectId) {
    let mut s = session();
    let mut csv = format!("{}Strip,Block,{WASTE} (bcm)\n", if pits { "Pit," } else { "" });
    for i in 0..2_400 {
        csv += &if pits { format!("P{},S{},B1,1000\n", i / 1_200 + 1, i % 1_200 + 1) } else { format!("S{},B1,1000\n", i + 1) };
    }
    let t = import(&mut s, "Reserves", &csv);
    let levels: Vec<_> = ["Pit", "Strip", "Block"][usize::from(!pits)..].iter().map(|l| json!({ "name": l })).collect();
    s.run("table.levels", json!({ "table": t, "levels": levels })).unwrap();
    let rates = if pits { "unit,process,where,rate\nEX1,Prestrip,pit: P1,1000\nEX2,Prestrip,pit: P2,1000\n" } else { "unit,process,rate\nEX1,Prestrip,1000\n" };
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nPrestrip,{WASTE},1,yes\n"));
    let rates = import(&mut s, "Rates", rates);
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-07-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = s.project().objects().find(|o| o.name == "Base").unwrap().id;
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    (s, id)
}

/// A run whose units move too often to draw by strip is drawn by pit, and says so.
#[test]
fn too_many_moves_are_drawn_by_the_level_above() {
    let (s, id) = many_strips(true);
    let g = report(&s, id, &ReportAsk::default()).gantt.unwrap();
    assert_eq!((g.levels.as_slice(), g.instead_of.as_deref()), (&["Pit".to_string()][..], Some("Strip")));
    assert_eq!(g.units.iter().map(|u| (u.bars.len(), u.bars[0].tasks)).collect::<Vec<_>>(), [(1, 1_200), (1, 1_200)]);
    assert!(s.schedule_report_page(id, &ReportAsk::default(), 0).unwrap().contains("By strip there are too many moves to draw."));
}

/// With no level above to draw by, it's left out and says why.
#[test]
fn too_many_moves_with_no_level_above_are_left_out() {
    let (s, id) = many_strips(false);
    let v = report(&s, id, &ReportAsk::default());
    assert!(v.gantt.is_none());
    let why = v.left_out.iter().find(|l| l.section == ReportSection::Gantt).map(|l| l.why.as_str());
    assert_eq!(why, Some("its units change strip more than 2,000 times, too many to draw"));
}
