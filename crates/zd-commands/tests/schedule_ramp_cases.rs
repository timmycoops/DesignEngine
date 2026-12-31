//! Rolling ramps as options (decision 0142, RR3) through the commands: a ramp moved by a case digs what the scenario with its
//! line typed in would, to the last digit; and what a run's ramps came to is held to its own output, piece by piece.
//!
//! Three strips of five blocks and three benches. Benches 1 and 2 are 100,000 m3 of waste at 1,000 an hour and bench 3 is
//! 50,000 t of coal at 1,000, all by one digger round the clock. A ramp down `blocks B1 to B3` keeps three pieces a strip by
//! hand: block 1's benches 2 and 3 and block 2's bench 3, so 100,000 m3 and 100,000 t.

mod workbook;

use serde_json::json;
use workbook::{Book, Val};
use zd_commands::Session;
use zd_commands::builtin::{CaseChange, CaseKind, ReportAsk, schedule_case_numbers, schedule_case_output, schedule_case_played, schedule_cases, schedule_changes_said, schedule_ramp_options, schedule_report, schedule_results, schedule_try_changes};
use zd_core::{Body, ColumnValues, ObjectId, Table};

const CASES: [&str; 7] = ["case", "change", "part", "where", "column", "how", "to"];

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn table(s: &Session, name: &str) -> Table {
    let Body::Table(t) = &s.project().object(named(s, name)).unwrap().body else { panic!("{name} isn't a table") };
    (**t).clone()
}

fn deps(down: &str) -> String {
    "rule,ramp,down\ndown the stack,,\nrolling ramp,West,\"blocks B1 to B3\"\n".replace("blocks B1 to B3", down)
}

fn mine(down: &str) -> (Session, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let mut csv = String::from("Strip,Block,Horizon,Volume (m3),Tonnes (t)\n");
    for (strip, block, bench) in (0..45).map(|i| (i / 15 + 1, i / 3 % 5 + 1, i % 3 + 1)) {
        csv.push_str(&format!("S{strip},B{block},H{bench},{}\n", if bench < 3 { "100000,0" } else { "0,50000" }));
    }
    let t = import(&mut s, "Reserves", &csv);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Horizon" }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,Volume,1,yes\nCoal dig,Tonnes,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\nEX1,Coal dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(&mut s, "Dependencies", &deps(down));
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps })).unwrap();
    let id = named(&s, "Base");
    (s, id)
}

fn moved(how: &str, to: &str) -> CaseChange {
    CaseChange { part: "dependencies".into(), place: "ramp: West".into(), column: "down".into(), how: how.into(), to: to.into(), ..CaseChange::default() }
}

fn words(t: &Table, c: &str) -> Vec<String> {
    let ColumnValues::Text(v) = &t.column(c).unwrap().values else { panic!("{c} isn't words") };
    v.iter().map(|x| x.clone().unwrap_or_default()).collect()
}

fn hours(t: &Table, c: &str) -> Vec<f64> {
    let ColumnValues::Number(v) = &t.column(c).unwrap().values else { panic!("{c} isn't numbers") };
    v.iter().map(|x| x.unwrap()).collect()
}

/// By blocks along the pit, to another first block, and to another way down altogether: every task and every column of the
/// case's output, the same case played and the scenario made of it are those of the line typed in. No tolerance.
#[test]
fn a_moved_ramp_digs_what_its_line_typed_in_digs() {
    let kinds = [
        ("two along", moved("by", "2"), "blocks B3 to B5"),
        ("from the second", moved("to", "b2"), "blocks B2 to B4"),
        ("the other way", moved("to", "blocks B5 to B3"), "blocks B5 to B3"),
        ("as it is", moved("by", "0"), "blocks B1 to B3"),
    ];
    let (mut s, id) = mine("blocks B1 to B3");
    let written: Vec<Vec<&str>> = kinds.iter().map(|(n, c, _)| vec![*n, "", c.part.as_str(), c.place.as_str(), c.column.as_str(), c.how.as_str(), c.to.as_str()]).collect();
    let cases = import(&mut s, "Options", "case,change,part,where,column,how,to\n-,,,,,,\n");
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": written })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "cases": cases } })).unwrap();
    for (name, change, typed) in &kinds {
        let (mut hand, by) = mine(typed);
        hand.run("schedule.run", json!({ "schedule": by })).unwrap();
        let hand = table(&hand, "Base output");
        let same = |t: &Table, how: &str| {
            assert_eq!(t.columns.len(), hand.columns.len(), "{name}, {how}");
            t.columns.iter().zip(&hand.columns).for_each(|(a, b)| assert!(a == b, "{name}, {how}: {} differs", a.name));
        };
        same(&schedule_case_output(s.setups(), s.project(), id, std::slice::from_ref(change)).unwrap(), "as a case");
        let played = schedule_case_played(s.setups(), s.project(), id, name).unwrap();
        let Body::Table(t) = &played.objects().find(|o| o.name == "Base output").unwrap().body else { panic!("a table") };
        same(t, "played");
        let plan = format!("Plan {name}");
        s.run("schedule.make_case_scenario", json!({ "schedule": id, "case": name, "name": plan })).unwrap();
        let new = named(&s, &plan);
        s.run("schedule.run", json!({ "schedule": new })).unwrap();
        same(&table(&s, &format!("{plan} output")), "made a scenario");
    }
    let said = schedule_changes_said(s.setups(), s.project(), id, &[moved("by", "2")]).unwrap();
    assert_eq!(said[0].said.as_deref(), Some("Dependencies: ramp West goes down blocks B3 to B5, not blocks B1 to B3"), "{said:?}");
}

#[test]
fn a_ramp_that_can_t_be_moved_there_says_why() {
    let (s, id) = mine("blocks B1 to B3");
    let cases = [
        (moved("by", "3"), "rolling ramp West from block B4 would go past block B5, the last it has"),
        (moved("by", "-1"), "rolling ramp West would start past block B1, the first it has"),
        (moved("to", "B4"), "would go past block B5"),
        (moved("to", "B9"), "rolling ramp West has no block B9. In order they are B1, B2, B3, B4, B5"),
        (moved("by", "0.5"), "a ramp moves by whole blocks, not 0.5"),
        (moved("by %", "10"), "a ramp moves by blocks, not by a per cent"),
        (moved("to", "blocks B1 along"), "blocks B1 along"),
        // Made, and then refused as the scenario with it typed in would be.
        (moved("to", "blocks B1 to B9"), "B9"),
        (CaseChange { place: "rule: down the stack".into(), ..moved("by", "1") }, "ramp"),
    ];
    let sets: Vec<Vec<CaseChange>> = cases.iter().map(|c| vec![c.0.clone()]).collect();
    for ((change, says), run) in cases.iter().zip(schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap()) {
        let said = run.refused.unwrap_or_else(|| panic!("{change:?} ran"));
        assert!(said.contains(says), "{change:?}: {said}");
        assert_eq!(run.kind, CaseKind::Case);
    }
}

/// By hand a ramp leaves 2 + 1 pieces a strip, and a first block further along as many again behind it as the strip goes: 3, 5
/// and 6 from blocks 1, 2 and 3; and the same from the other end.
#[test]
fn every_first_block_a_ramp_could_have_is_tried_both_ways() {
    let (s, id) = mine("blocks B1 to B3");
    let v = schedule_ramp_options(s.setups(), s.project(), id, None).unwrap();
    assert_eq!((v.ramps.len(), v.ramp, v.ramps[0].row, v.place.as_str(), v.level.as_str(), v.refused.as_deref()), (1, Some(0), 1, "ramp: West", "Block", None));
    let same: Vec<_> = v.starts.iter().filter(|x| !x.other_way).map(|x| (x.to.as_str(), x.pieces, x.own, x.refused.is_some())).collect();
    assert_eq!(same, [("B1", 9, true, false), ("B2", 15, false, false), ("B3", 18, false, false), ("B4", 0, false, true), ("B5", 0, false, true)]);
    let back: Vec<_> = v.starts.iter().filter(|x| x.other_way && x.refused.is_none()).map(|x| (x.block.as_str(), x.to.as_str(), x.pieces)).collect();
    assert_eq!(back, [("B3", "blocks B3 to B1", 18), ("B4", "blocks B4 to B2", 15), ("B5", "blocks B5 to B3", 9)]);
    assert!(v.starts.iter().all(|x| x.grade.is_none()), "no solids, so no grade");
    // Each fits: a case made of it runs, and leaves standing what was said.
    let fits: Vec<_> = v.starts.iter().filter(|x| x.refused.is_none()).collect();
    let sets: Vec<Vec<CaseChange>> = fits.iter().map(|x| vec![CaseChange { place: v.place.clone(), ..moved("to", &x.to) }]).collect();
    for (x, run) in fits.iter().zip(schedule_try_changes(s.setups(), s.project(), id, &sets).unwrap()) {
        let r = run.figures.unwrap_or_else(|| panic!("{}: {:?}", x.to, run.refused)).ramps.unwrap();
        assert_eq!(r.strips.iter().map(|s| s.pieces).sum::<usize>(), x.pieces, "{}", x.to);
    }
    // The Cases page picks it by its ramp, and can move it.
    let n = schedule_case_numbers(s.setups(), s.project(), id).unwrap().into_iter().find(|n| n.part == "dependencies").unwrap();
    assert!(n.numbers.iter().any(|&c| n.columns[c] == "down") && n.keys.iter().any(|&c| n.columns[c] == "ramp"), "{n:?}");
    let (s, id) = mine("blocks B1 to B9");
    let v = schedule_ramp_options(s.setups(), s.project(), id, None).unwrap();
    assert!(v.starts.is_empty() && v.refused.as_ref().is_some_and(|w| w.contains("block B9, which none of its strips has")), "{v:?}");
    assert!(schedule_ramp_options(s.setups(), s.project(), id, Some(0)).unwrap_err().contains("dependencies row 1 isn't a rolling ramp"));
}

/// The figures against the run's own output: each strip's ramp stands from the strip's first task to its last ramp piece's end,
/// and at each month's end what's standing is those pieces of the strips started that aren't. Hours to a millionth, amounts to
/// a thousandth.
#[test]
fn what_a_run_s_ramps_came_to_is_what_its_output_says() {
    let (mut s, id) = mine("blocks B1 to B3");
    let near = |a: f64, b: f64, within: f64, what: &str| assert!((a - b).abs() <= within, "{what}: {a}, by hand {b}");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = table(&s, "Base output");
    let (strip, block, bench, start, finish) = (words(&out, "Strip"), words(&out, "Block"), words(&out, "Horizon"), hours(&out, "Start hour"), hours(&out, "Finish hour"));
    assert_eq!(out.rows(), 42);
    let in_ramp = |r: usize| matches!((block[r].as_str(), bench[r].as_str()), ("B1", "H2" | "H3") | ("B2", "H3"));
    let from = |w: &str| (0..42).filter(|&r| strip[r] == w).map(|r| start[r]).fold(f64::MAX, f64::min);

    let cases = import(&mut s, "Options", "case,change,part,where,column,how,to\nWest from B2,,dependencies,ramp: West,down,to,B2\n");
    s.run("schedule.set", json!({ "schedule": id, "parts": { "cases": cases } })).unwrap();
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    let base = v.base.as_ref().unwrap();
    let f = base.run.figures.as_ref().unwrap();
    let r = f.ramps.as_ref().unwrap();
    assert_eq!(r.processes.iter().map(|p| (p.name.as_str(), p.unit.as_str())).collect::<Vec<_>>(), [("Waste dig", "m3"), ("Coal dig", "t")]);
    assert_eq!(r.strips.iter().map(|x| (x.ramp.as_str(), x.strip.as_str(), x.pieces, x.stays)).collect::<Vec<_>>(), [("West", "S1", 3, false), ("West", "S2", 3, false), ("West", "S3", 3, true)]);
    for x in &r.strips {
        near(x.from.unwrap(), from(&x.strip), 1e-6, &x.strip);
        let all = [100_000.0, 100_000.0];
        assert_eq!((x.holds.as_slice(), x.left.as_slice()), if x.stays { (&[0.0; 2][..], &all[..]) } else { (&all[..], &[0.0; 2][..]) });
        if !x.stays {
            near(x.until.unwrap(), (0..42).filter(|&r| strip[r] == x.strip && in_ramp(r)).map(|r| finish[r]).fold(0.0, f64::max), 1e-6, "its end");
        }
    }
    assert_eq!((r.no_way_out, r.ramps.len(), r.ramps[0].grade), (0, 1, None));

    let run = schedule_results(s.project(), id).unwrap().unwrap();
    let ends: Vec<f64> = run.periods.iter().find(|p| p.what == "by month").unwrap().edges.iter().skip(1).copied().chain([f64::MAX]).collect();
    assert!(ends.len() > 3);
    for (p, amount) in [("Waste dig", 100_000.0), ("Coal dig", 50_000.0)] {
        let got = r.waiting.iter().find(|w| w.name == p).unwrap();
        assert_eq!(got.months.len(), ends.len());
        for (k, end) in ends.iter().enumerate() {
            let hand = (0..42).filter(|&r| in_ramp(r) && (bench[r] == "H3") == (p == "Coal dig") && from(&strip[r]) < *end && start[r] >= *end).count() as f64 * amount;
            near(got.months[k].unwrap(), hand, 1e-3, &format!("{p} at the end of month {k}"));
        }
    }
    // What it's judged by, the coal: the most at a month's end, and what the last strip keeps.
    let m = base.measures.as_ref().unwrap();
    let most = r.waiting[1].months.iter().flatten().copied().fold(0.0, f64::max);
    assert!(most > 0.0 && v.ramped);
    assert_eq!((m.in_ramps, m.left, m.no_way_out), (most, 100_000.0, Some(0.0)));
    // From block 2 the last strip keeps block 1's coal too, 50,000 t more.
    let other = v.cases[0].run.as_ref().unwrap();
    assert_eq!(other.measures.as_ref().unwrap().left, 150_000.0);

    // Kept, and read back as they were worked out.
    let tried = schedule_try_changes(s.setups(), s.project(), id, &[vec![], vec![moved("to", "B2")]]).unwrap();
    assert_eq!((tried[0].figures.as_ref().unwrap().ramps.as_ref(), tried[1].figures.as_ref().unwrap().ramps.as_ref()), (Some(r), other.run.figures.as_ref().unwrap().ramps.as_ref()));

    // The report has the run's own, the same as the cases' for the scenario as it is, on its page and in its workbook.
    let report = schedule_report(s.setups(), s.project(), id, &ReportAsk::default()).unwrap();
    let own = report.ramps.as_ref().unwrap();
    assert_eq!((own.strips.len(), own.no_way_out, &own.processes), (3, 0, &r.processes));
    for (a, b) in own.strips.iter().zip(&r.strips) {
        near(a.from.unwrap(), b.from.unwrap(), 1e-6, "from");
        near(a.until.unwrap_or(-1.0), b.until.unwrap_or(-1.0), 1e-6, "until");
        assert_eq!((&a.holds, &a.left, a.pieces), (&b.holds, &b.left, b.pieces));
    }
    assert_eq!(own.waiting, r.waiting);
    let page = s.schedule_report_page(id, &ReportAsk::default(), 600).unwrap();
    assert!(page.contains("data-sheet=\"ramps\"") && page.contains("Coal dig left, kt") && page.contains("<td>it stays</td>"), "{}", page.split("<h2>Ramps").nth(1).unwrap().chars().take(2_000).collect::<String>());
    assert!(page.contains("Every piece is dug with a way out for trucks."));
    let book = Book::read(&s.schedule_report_workbook(id, &ReportAsk::default(), 600).unwrap());
    book.formulas_hold();
    assert_eq!((book.stored("Ramps", (5, 1)), book.stored("Ramps", (7, 5)), book.stored("Ramps", (7, 10))), (Val::S("West".into()), Val::S("yes".into()), Val::N(100_000.0)));

    // A scenario with no ramp has none of it.
    s.run("table.set_rows", json!({ "table": named(&s, "Dependencies"), "columns": ["rule", "ramp", "down"], "rows": [["down the stack", "", ""]] })).unwrap();
    s.run("table.set_rows", json!({ "table": cases, "columns": CASES, "rows": [["Quicker", "", "rates", "process: Coal dig", "rate", "by", "100"]] })).unwrap();
    s.run("schedule.run_cases", json!({ "schedule": id })).unwrap();
    let v = schedule_cases(s.setups(), s.project(), id).unwrap();
    assert!(!v.ramped && v.base.unwrap().run.figures.unwrap().ramps.is_none());
    assert_eq!(schedule_ramp_options(s.setups(), s.project(), id, None).unwrap(), Default::default());
}
