//! Templates (the Build Plan's "Table calculations plan", TC7, decision 0158): a table's formulas, measures and scenarios saved to
//! the library and put on a table in another project, whose fields have other names, give the same answers.
//!
//! The plan's pit has a margin of 18,296 $k and 9,640 / 1,261 = 7.645 BCM a tonne. The scheduled one is the measures tests': two
//! pits from 16 June 2027, both prestripped at 480 h, and LD1's coal out at 720 h and 1,200 h. Money is to 1e-9 of itself, and
//! hours are to the minute an output writes.

#[path = "common/formula_pit.rs"]
mod formula_pit;

use std::collections::BTreeMap;

use formula_pit::{near, number, pit, planned, put, session, table};
use serde_json::{Value, json};
use zd_commands::builtin::{TemplatePart, library_add_preview, library_changes, library_save, template_holds, templates_on};
use zd_commands::table_measures::table_measures;
use zd_commands::{RunRecord, Session};
use zd_core::recipe::{LibraryBody, Template, owner_of};
use zd_core::{Body, ColumnValues, ObjectId, Schedule, Table, TableColumn};

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn said(record: &RunRecord) -> String {
    record.notes.iter().map(|n| n.text.clone()).collect::<Vec<_>>().join(" | ")
}

/// A library file of its own for a test, taken away when it's done.
struct Lib(std::path::PathBuf);

impl Lib {
    fn new(name: &str) -> Lib {
        let dir = std::env::temp_dir().join(format!("zd-templates-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Lib(dir)
    }

    fn path(&self) -> String {
        self.0.join("site.zdlib").to_string_lossy().to_string()
    }

    fn template(&self, name: &str) -> Template {
        let lib = zd_io::read_library(self.path()).unwrap();
        let item = lib.item(name, None).unwrap();
        assert_eq!(item.kind(), "template");
        let LibraryBody::Recipe(t) = &item.body else { panic!("a template") };
        (**t).clone()
    }
}

impl Drop for Lib {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn add(s: &mut Session, t: ObjectId, lib: &Lib, item: &str, map: Value, parts: Value) -> RunRecord {
    s.run("library.add", json!({ "table": t, "library": lib.path(), "item": item, "map": map, "parts": parts })).unwrap()
}

/// The plan's pit with its columns under another site's names.
fn other_pit() -> Table {
    let mut t = pit();
    for (c, name) in t.columns.iter_mut().zip(["Panel", "Cut", "Coal t", "waste_bcm", "ash", "Coal day"]) {
        c.name = name.into();
    }
    t.columns[4].rule = Some(zd_core::FieldRule::WeightedBy(zd_core::WeightBy { field: "Coal t".into(), times: None }));
    t.levels = vec![zd_core::TableLevel::new("Panel"), zd_core::TableLevel::new("Cut")];
    t
}

fn to_other() -> Value {
    json!({ "strip": "Panel", "block": "Cut", "coal": "Coal t", "waste": "waste_bcm", "coal_out": "Coal day" })
}

fn whole(s: &Session, t: ObjectId, name: &str) -> f64 {
    let m = table_measures(s.project(), &table(s, t));
    let m = m.iter().find(|m| m.column.name == name).unwrap_or_else(|| panic!("no {name}"));
    m.whole.unwrap_or_else(|| panic!("{name}: {:?}", m.said))
}

/// The plan's pit with formulas that read one another, other rows and two tables of prices, saved and added elsewhere.
#[test]
fn formulas_and_measures_give_the_same_on_a_table_with_other_names() {
    let lib = Lib::new("formulas");
    let (mut s, a) = planned();
    for (name, script) in [("share", r#"row.coal / rows(within="strip").total("coal")"#), ("so_far", r#"rows(by="margin down", upto=True).total("margin")"#)] {
        s.run("table.calculate", json!({ "table": a, "column": { "name": name, "script": script, "rule": { "by": "same", "total": "last" } } })).unwrap();
    }
    for (name, script) in [("money", "row.revenue - row.cost"), ("ratio", "row.waste / row.coal")] {
        s.run("table.calculate", json!({ "table": a, "column": { "name": name, "script": script, "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    }
    let holds = template_holds(s.project(), a).unwrap();
    assert_eq!(holds.holds, ["the levels strip › block and 4 fields", "6 formulas, 2 measures", "2 tables and scripts they read: Prices, Costs"]);
    assert!(holds.left.is_empty(), "{:?}", holds.left);
    assert_eq!(library_save(s.project(), &lib.path(), a, None, "Margin", "what it earns").unwrap(), 1);
    let t = lib.template("Margin");
    let needs: Vec<(&str, &str, bool)> = t.needs.iter().map(|n| (n.name.as_str(), n.unit.as_str(), n.words)).collect();
    assert_eq!(needs, [("strip", "", true), ("coal", "t", false), ("waste", "BCM", false), ("coal_out", "", true)], "not block or ash, which nothing reads");
    assert!(t.needs[1].read_by.contains(&"share".to_string()) && !t.needs[1].read_by.contains(&"margin".to_string()), "{:?}", t.needs[1]);

    let mut other = session();
    let b = put(&mut other, "Reserves", &other_pit());
    let read = zd_io::read_library(lib.path()).unwrap();
    let preview = library_add_preview(other.project(), b, &read, "Margin", None, &BTreeMap::new(), &[]).unwrap();
    assert!(preview.fields.iter().all(|f| f.to.is_none()), "none has its name here");
    assert_eq!(preview.parts, [TemplatePart::Formulas]);
    assert!(preview.field_choices.iter().any(|c| c.name == "Coal t" && c.unit == "t" && !c.words));
    let record = add(&mut other, b, &lib, "Margin", to_other(), json!([]));
    assert!(said(&record).contains("Margin rev 1 added 6 formulas, 2 measures"), "{}", said(&record));
    assert!(said(&record).contains("Costs was made: the project had none"), "{}", said(&record));
    near(whole(&other, b, "money"), 18_296.0, "margin");
    near(whole(&other, b, "ratio"), 9_640.0 / 1_261.0, "waste over coal");
    // Every formula, block by block, as the first table has it.
    let names = ["revenue", "cost", "margin", "strip_ratio", "share", "so_far"];
    let rows = |s: &Session, t: ObjectId, level: &str| {
        let ask = zd_commands::table_grid::GridAsk { group: vec![level.into()], open: (1..=4).map(|k| vec![k.to_string()]).collect(), columns: names.iter().map(|c| c.to_string()).collect(), ..Default::default() };
        let g = zd_commands::table_grid::grid_with(&table(s, t), &ask, s.project()).unwrap();
        g.rows.iter().map(|r| r.cells.clone()).collect::<Vec<_>>()
    };
    let (was, now) = (rows(&s, a, "strip"), rows(&other, b, "Panel"));
    assert_eq!((was.len(), now.len()), (21, 21), "the pit, its strips and their blocks");
    for (w, n) in was.iter().zip(&now) {
        for (k, name) in names.iter().enumerate() {
            if w[k].is_some() {
                near(number(&n[k]), number(&w[k]), name);
            } else {
                assert_eq!(n[k], None, "{name}");
            }
        }
    }
    let of = |n: &str| table(&other, b).calculated.iter().find(|c| c.name == n).unwrap().script.clone();
    assert!(of("share").contains(r#"row["Coal t"] / rows(within="Panel").total("Coal t")"#), "{}", of("share"));
    // It's noted on the table, for the library's next revision.
    let on = templates_on(&other.project().object(b).unwrap().attributes);
    assert_eq!((on.len(), on[0].item.as_str(), on[0].revision, on[0].map["coal"].as_deref()), (1, "Margin", 1, Some("Coal t")));
    // Put on again, the table's own are kept, and the one undo takes it all off.
    let again = add(&mut other, b, &lib, "Margin", to_other(), json!([]));
    assert!(said(&again).contains("the table has revenue, cost, margin, strip_ratio, share, so_far, money, ratio already, so its own are kept"), "{}", said(&again));
    assert_eq!(table(&other, b).calculated.len(), 8);
    other.undo().unwrap();
    other.undo().unwrap();
    assert!(table(&other, b).calculated.is_empty() && !other.project().objects().any(|o| o.name == "Prices"));
}

/// What the table hasn't is said with what reads it, and nothing is guessed: a formula weighted by it can't go on.
#[test]
fn what_isn_t_matched_is_left_as_written_and_said() {
    let lib = Lib::new("unmatched");
    let (mut s, a) = planned();
    s.run("table.calculate", json!({ "table": a, "column": { "name": "dirt", "script": "row.ash / 100", "rule": { "by": "weighted_by", "field": "coal" } } })).unwrap();
    library_save(s.project(), &lib.path(), a, None, "Margin", "").unwrap();
    let mut other = session();
    // Its own prices, dearer, and a margin it typed itself.
    let mut dear = formula_pit::prices();
    dear.columns[1] = TableColumn::number("thermal", "$/t", vec![Some(200.0), Some(200.0), Some(200.0)]);
    put(&mut other, "Prices", &dear);
    let mut t = other_pit();
    t.columns.push(TableColumn::adding("Margin", "$k", zd_core::FieldRule::AddsUp, vec![Some(1.0); 16]));
    let b = put(&mut other, "Reserves", &t);
    let mut map = to_other();
    map.as_object_mut().unwrap().remove("coal");
    let notes = said(&add(&mut other, b, &lib, "Margin", map, json!([])));
    assert!(notes.contains("1 field this table hasn't, left as written: coal (revenue, cost, strip_ratio, dirt)"), "{notes}");
    assert!(notes.contains("Prices differs from the template's: the project's is read"), "{notes}");
    assert!(notes.contains("the table has margin already, so its own is kept"), "{notes}");
    assert!(notes.contains("dirt wasn't added: dirt is weighted by coal, which the table hasn't"), "{notes}");
    assert_eq!(table(&other, b).calculated.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["revenue", "cost", "strip_ratio"]);
    // Matched, revenue is at the project's own price.
    other.undo().unwrap();
    add(&mut other, b, &lib, "Margin", to_other(), json!(["formulas"]));
    s = other;
    s.run("table.calculate", json!({ "table": b, "column": { "name": "all", "script": "row.revenue", "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    near(whole(&s, b, "all"), 1_261.0 * 200.0, "at 200 $/t");
}

/// A second pit in the same project shares its losses, which go by Seam, and calls its seams Ply: matched, its formula reads
/// each ply's own losses. 100 t of U less 6% and 200 t of L less 4% is 94 + 192 = 286 t, to 1e-9 of itself.
#[test]
fn a_project_s_own_losses_by_seam_are_read_by_what_the_table_calls_its_seams() {
    let lib = Lib::new("losses");
    let mut s = session();
    s.run("parameters.save", json!({ "name": "Losses", "csv": "when Seam,loss (%)\nU,6\n,4\n" })).unwrap();
    let a = import(&mut s, "North", "Seam,coal (t)\nU,50\nL,50\n");
    s.run("table.calculate", json!({ "table": a, "column": { "name": "left", "script": r#"row.coal * (1 - lookup("Losses", "loss", row) / 100)"#, "rule": { "by": "sum" } } })).unwrap();
    library_save(s.project(), &lib.path(), a, None, "Left", "").unwrap();
    let b = import(&mut s, "South", "Ply,tonnes (t)\nU,100\nL,200\n");
    add(&mut s, b, &lib, "Left", json!({ "Seam": "Ply", "coal": "tonnes" }), json!([]));
    let script = table(&s, b).calculated[0].script.clone();
    assert!(script.contains(r#"lookup("Losses", "loss", row, Seam=row["Ply"])"#), "{script}");
    let grid = zd_commands::table_grid::grid_with(&table(&s, b), &zd_commands::table_grid::GridAsk { columns: vec!["left".into()], ..Default::default() }, s.project()).unwrap();
    near(number(&grid.rows[0].cells[0]), 286.0, "left after losses");
    assert!(grid.said.is_empty(), "nothing is passed over: {:?}", grid.said);
}

/// The measures tests' two pits, LD1's rate looked up by pit and EX2's by formula, with a chart by month.
fn mine() -> (Session, ObjectId) {
    let mut s = session();
    let t = import(&mut s, "Blocks", "Pit,Strip,Block,waste (bcm),coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n");
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    s.run("parameters.save", json!({ "name": "Loading", "csv": "when Pit,rate (t/h)\nNorth,400\nSouth,400\n" })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\nCoal dig,coal,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Prestrip,pit: North,1000\nEX2,Prestrip,pit: South,=row.waste / 480\nLD1,Coal dig,,Loading › rate\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nEX2,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let paths = import(&mut s, "Paths", "unit,line,process,place,order\nLD1,1,Coal dig,pit: North,\nLD1,2,Coal dig,pit: South,coal down\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "paths": paths })).unwrap();
    s.run("table.calculate", json!({ "table": t, "column": { "name": "ratio", "unit": "BCM/t", "script": "row.waste / row.coal", "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    s.run("table.calculate", json!({ "table": t, "column": { "name": "coal_out", "script": r#"schedule("Base", process="Coal dig").finish"#, "words": true, "rule": { "by": "same", "total": "last" } } })).unwrap();
    let chart = json!({ "table": t, "name": "Coal by month", "kind": "bars", "fields": ["coal"], "period": { "scenario": named(&s, "Base"), "every": "month" } });
    s.run("table.save_chart", chart).unwrap();
    s.run("schedule.run", json!({ "schedule": named(&s, "Base") })).unwrap();
    (s, t)
}

/// A run's output, a row a task: what dug it, and its start and finish.
fn dug(s: &Session, scenario: &str) -> Vec<[String; 4]> {
    let t = table(s, named(s, &format!("{scenario} output")));
    let words = |n: &str| match &t.column(n).unwrap_or_else(|| panic!("no {n}")).values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ColumnValues::Number(v) => v.iter().map(|x| x.unwrap_or(f64::NAN).to_string()).collect(),
    };
    let (unit, process, start, finish) = (words("Unit"), words("Process"), words("Start"), words("Finish"));
    (0..t.rows()).map(|r| [unit[r].clone(), process[r].clone(), start[r].clone(), finish[r].clone()]).collect()
}

fn schedule(s: &Session, name: &str) -> Schedule {
    let Body::Schedule(x) = &s.project().object(named(s, name)).unwrap().body else { panic!("a scenario") };
    (**x).clone()
}

#[test]
fn a_scenario_runs_the_same_on_a_table_with_other_names() {
    let lib = Lib::new("scenario");
    let (mut s, a) = mine();
    let was = dug(&s, "Base");
    assert_eq!(was.iter().map(|d| d[3].as_str()).max(), Some("2027-08-05 00:00"), "1,200 h from 16 June");
    let holds = template_holds(s.project(), a).unwrap();
    assert!(holds.holds.iter().any(|h| h.starts_with("the scenario Base, ")), "{:?}", holds.holds);
    library_save(s.project(), &lib.path(), a, None, "Two pits", "").unwrap();
    let t = lib.template("Two pits");
    assert_eq!(t.needs.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Pit", "waste", "coal"]);
    assert_eq!(t.scenarios[0].schedule.table, None, "not the pit it dug");

    // A project that has something called Base already, and its calendar.
    let mut other = session();
    import(&mut other, "Base", "what\nsomething\n");
    import(&mut other, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    let b = import(&mut other, "Reserves", "Area,Strip,Block,Waste in situ (bcm),ROM coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n");
    other.run("table.levels", json!({ "table": b, "levels": [{ "name": "Area" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let before = other.project().objects().filter(|o| o.name == "Calendars").count();
    let notes = said(&add(&mut other, b, &lib, "Two pits", json!({ "Pit": "Area", "waste": "Waste in situ", "coal": "ROM coal" }), json!([])));
    assert!(notes.contains("the scenario Base 2"), "{notes}");
    assert!(notes.contains("the scenario Base is Base 2 here"), "{notes}");
    assert_eq!(other.project().objects().filter(|o| o.name.starts_with("Calendars")).count(), before, "the same calendar is shared, not made again");
    let made = schedule(&other, "Base 2");
    assert_eq!((made.table, made.calendars), (Some(b), Some(named(&other, "Calendars"))));
    for (part, id) in made.owned_parts() {
        assert_eq!(owner_of(&other.project().object(id).unwrap().attributes), Some(named(&other, "Base 2")), "{part} is its own");
    }
    other.run("schedule.run", json!({ "schedule": named(&other, "Base 2") })).unwrap();
    assert_eq!(dug(&other, "Base 2"), was, "the same diggers, dates and order");
    // Its formula reads the scenario by the name it has here, and its chart goes by the same one.
    let at = table(&other, b);
    let c = at.calculated.iter().find(|c| c.name == "coal_out").unwrap();
    assert!(c.script.contains(r#"schedule("Base 2", process="Coal dig").finish"#), "{}", c.script);
    assert_eq!((c.lookups.as_slice(), c.lookup_names.as_slice()), ([named(&other, "Base 2")].as_slice(), ["Base 2".to_string()].as_slice()));
    assert_eq!(at.charts[0].period.unwrap().scenario, named(&other, "Base 2"));
    assert_eq!(at.charts[0].fields, ["ROM coal"]);
    near(whole(&other, b, "ratio"), 720_000.0 / 288_000.0, "waste over coal");
    // The first project isn't changed by saving, and its own run stands.
    s.run("schedule.run", json!({ "schedule": named(&s, "Base") })).unwrap();
    assert_eq!(dug(&s, "Base"), was);
}

/// Only the parts asked for come, and with them only what they read.
#[test]
fn a_part_comes_without_the_others() {
    let lib = Lib::new("parts");
    let (s, a) = mine();
    library_save(s.project(), &lib.path(), a, None, "Two pits", "").unwrap();
    let mut other = session();
    let b = import(&mut other, "Blocks", "Pit,Strip,Block,waste (bcm),coal (t)\nNorth,S1,B1,480000,96000\n");
    other.run("table.levels", json!({ "table": b, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    let notes = said(&add(&mut other, b, &lib, "Two pits", json!({}), json!(["formulas", "analysis"])));
    assert!(notes.contains("the chart Coal by month wasn't added"), "{notes}");
    assert!(notes.contains("it reads Base, which"), "{notes}");
    assert_eq!(other.project().objects().filter(|o| matches!(o.body, Body::Schedule(_))).count(), 0);
    assert!(!other.project().objects().any(|o| o.name == "Loading" || o.name == "Calendars"), "only its scenario reads those");
    assert_eq!(table(&other, b).calculated.len(), 2);
    let error = other.run("library.add", json!({ "table": b, "library": lib.path(), "item": "Two pits", "parts": ["dataflow"] })).unwrap_err().to_string();
    assert!(error.contains("Two pits has none of the parts asked for"), "{error}");
}

/// A table with nothing worked out on it has nothing to keep, and a table too big to carry is left out and said.
#[test]
fn what_isn_t_kept_is_said_before_it_s_saved() {
    let mut s = session();
    let a = put(&mut s, "Blocks", &pit());
    assert_eq!(template_holds(s.project(), a).unwrap().holds, ["the levels strip › block and 4 fields"], "its structure alone (0160)");
    let empty = put(&mut s, "Empty", &Table::default());
    assert!(template_holds(s.project(), empty).unwrap_err().contains("nothing to keep as a template"));
    let big = Table { columns: vec![TableColumn::text("id", (0..5_001).map(|i| Some(i.to_string())).collect()), TableColumn::number("x", "", vec![Some(1.0); 5_001])], ..Default::default() };
    put(&mut s, "Assays", &big);
    s.run("table.calculate", json!({ "table": a, "column": { "name": "x", "script": r#"lookup("Assays", "x", id=row.block)"#, "rule": { "by": "same", "total": "last" } } })).unwrap();
    let holds = template_holds(s.project(), a).unwrap();
    assert_eq!(holds.left, ["x reads Assays, a table of 5001 rows: it isn't kept, and a project's own of that name is read where it has one"]);
}

/// The template changed where it came from, and changed here: what the library changed is taken, what was changed here is kept, and
/// what both changed is said and kept.
#[test]
fn the_library_s_newer_one_is_taken_and_changes_made_here_are_kept() {
    let lib = Lib::new("update");
    let (mut s, a) = mine();
    let plain = |name: &str, script: &str| json!({ "name": name, "script": script, "rule": { "by": "sum" } });
    for (name, script) in [("price", "row.coal * 100"), ("digging", "row.waste * 7")] {
        s.run("table.calculate", json!({ "table": a, "column": plain(name, script) })).unwrap();
    }
    library_save(s.project(), &lib.path(), a, None, "Two pits", "").unwrap();
    let mut other = session();
    let b = import(&mut other, "Reserves", "Area,Strip,Block,Waste in situ (bcm),ROM coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n");
    other.run("table.levels", json!({ "table": b, "levels": [{ "name": "Area" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    add(&mut other, b, &lib, "Two pits", json!({ "Pit": "Area", "waste": "Waste in situ", "coal": "ROM coal" }), json!([]));
    let changes = |s: &Session| library_changes(s.project(), b, None, &zd_io::read_library(lib.path()).unwrap()).unwrap().0;
    let same = changes(&other);
    assert_eq!((same.from, same.to, same.library.len(), same.local.len(), same.both.len()), (1, 1, 0, 0, 0), "{same:?}");

    // Here: digging at 8, and EX1 slower. There: price at 110, digging at 9, a new formula that looks something up, LD1 quicker.
    other.run("table.calculate", json!({ "table": b, "column": plain("digging", r#"row["Waste in situ"] * 8"#) })).unwrap();
    let rates = json!([["EX1", "Prestrip", "Area: North", "800"], ["EX2", "Prestrip", "Area: South", "=row[\"Waste in situ\"] / 480"], ["LD1", "Coal dig", "", "Loading › rate"]]);
    let slower = named(&other, "Base rates");
    other.run("table.set_rows", json!({ "table": slower, "columns": ["unit", "process", "where", "rate"], "rows": rates })).unwrap();
    put(&mut s, "Costs", &formula_pit::costs());
    for (name, script) in [("price", "row.coal * 110"), ("digging", "row.waste * 9"), ("loading", r#"row.coal * lookup("Costs", "rate", what="coal")"#)] {
        s.run("table.calculate", json!({ "table": a, "column": plain(name, script) })).unwrap();
    }
    let equipment = named(&s, "Equipment");
    s.run("table.set_rows", json!({ "table": equipment, "columns": ["unit", "calendar"], "rows": [["EX1", "Site"], ["EX2", "Site"], ["LD1", "Site"], ["LD2", "Site"]] })).unwrap();
    library_save(s.project(), &lib.path(), a, None, "Two pits", "dearer").unwrap();
    let c = changes(&other);
    assert_eq!((c.from, c.to), (1, 2));
    assert_eq!(c.library, ["the formula price changed", "the formula loading added", "Base Equipment changed"]);
    assert_eq!(c.local, ["Base Rates"]);
    assert_eq!(c.both, ["the formula digging"]);
    let record = other.run("library.update", json!({ "object": b, "library": lib.path() })).unwrap();
    assert!(said(&record).contains("Two pits rev 1 to 2, 3 from the library") && said(&record).contains("1 changed in both, the table's kept: the formula digging"), "{}", said(&record));
    let t = table(&other, b);
    let script = |n: &str| t.calculated.iter().find(|c| c.name == n).unwrap().script.clone();
    assert!(script("price").contains(r#"row["ROM coal"] * 110"#), "{}", script("price"));
    assert!(script("digging").contains("* 8"), "{}", script("digging"));
    assert_eq!(t.calculated.iter().find(|c| c.name == "loading").unwrap().lookups, [named(&other, "Costs")]);
    assert_eq!(t.calculated.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["ratio", "coal_out", "price", "digging", "loading"]);
    assert_eq!(table(&other, named(&other, "Base equipment")).rows(), 4);
    assert_eq!(other.project().objects().filter(|o| matches!(o.body, Body::Schedule(_))).count(), 1, "the same scenario, not another");
    let after = changes(&other);
    assert_eq!((after.from, after.to, after.library.len(), after.both.len()), (2, 2, 0, 0), "{after:?}");
    assert_eq!(after.local, ["the formula digging", "Base Rates"], "still its own");
    // EX1 at 800 an hour is 600 h, so LD1's first coal is 5 days later than at 1,000.
    other.run("schedule.run", json!({ "schedule": named(&other, "Base") })).unwrap();
    assert!(dug(&other, "Base").iter().any(|d| d[0] == "EX1" && d[3] == "2027-07-11 00:00"), "{:?}", dug(&other, "Base"));
}

/// A parameter's rows for a range (0157), and a view of one, go by the range's name in the template and by this table's id for it
/// here: haulage at 2 $/t, 3 $/t in Far (the south pit), is 96,000 x 2 + 192,000 x 3 = $768,000. A table with a Far of its own, the
/// north pit, keeps it, and the template's rows still read the template's. A row that comes in an update names this table's too.
#[test]
fn a_parameter_s_rows_for_a_range_read_it_on_the_table_they_re_added_to() {
    let lib = Lib::new("ranges");
    let mut s = session();
    let a = import(&mut s, "Blocks", "Pit,Strip,Block,waste (bcm),coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n");
    s.run("table.levels", json!({ "table": a, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
    s.run("range.save", json!({ "table": a, "name": "Far", "words": { "Pit": "South" } })).unwrap();
    // One of the table's own, so its rows keep the range by id.
    let own = |s: &mut Session, name: &str, near: f64, far: f64| {
        let id = s.run("parameters.save", json!({ "name": name, "csv": "when range,rate ($/t)\n,1\n" })).unwrap().outputs[0].id;
        s.run("object.set_attributes", json!({ "cells": [{ "object": id, "attribute": "owner", "value": a.to_string() }] })).unwrap();
        s.run("parameters.save", json!({ "table": id, "name": name, "csv": format!("when range,rate ($/t)\nFar,{far}\n,{near}\n") })).unwrap();
        id
    };
    let row_range = |s: &Session, id: ObjectId| {
        let Body::ParameterTable(t) = &s.project().object(id).unwrap().body else { panic!("a parameter table") };
        t.rows[0].when["range"].clone()
    };
    let range = |s: &Session, t: ObjectId, name: &str| table(s, t).ranges.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no range {name}")).id.to_string();
    let formula = |s: &mut Session, t: ObjectId, name: &str, of: &str| {
        let script = format!(r#"row.coal * lookup("{of}", "rate", row)"#);
        s.run("table.calculate", json!({ "table": t, "column": { "name": name, "unit": "$", "script": script, "rule": { "by": "sum" } } })).unwrap();
        s.run("table.calculate", json!({ "table": t, "column": { "name": format!("{name}_all"), "script": format!("row.{name}"), "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    };
    let haul = own(&mut s, "Haulage", 2.0, 3.0);
    assert_eq!(row_range(&s, haul), range(&s, a, "Far"), "kept by id");
    formula(&mut s, a, "haul", "Haulage");
    near(whole(&s, a, "haul_all"), 768_000.0, "on the first table");
    s.run("table.save_view", json!({ "table": a, "name": "Far blocks", "when": { "range": "Far" } })).unwrap();
    library_save(s.project(), &lib.path(), a, None, "Haul", "").unwrap();
    let t = lib.template("Haul");
    let zd_core::recipe::HeldBody::ParameterTable(held) = &t.held[0].what else { panic!("a parameter table") };
    assert_eq!(held.rows[0].when["range"], "Far", "by name in the library");

    let blocks = "Area,Strip,Block,Waste (bcm),ROM coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n";
    let site = |s: &mut Session, far: Option<&str>| {
        let t = import(s, "Reserves", blocks);
        s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Area" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
        if let Some(area) = far {
            s.run("range.save", json!({ "table": t, "name": "Far", "words": { "Area": area } })).unwrap();
        }
        let notes = said(&add(s, t, &lib, "Haul", json!({ "Pit": "Area", "coal": "ROM coal" }), json!([])));
        (t, notes)
    };
    let made = |s: &Session, like: &str| s.project().objects().find(|o| o.name.starts_with(like) && matches!(o.body, Body::ParameterTable(_))).unwrap().id;
    let view = |s: &Session, t: ObjectId| table(s, t).views[0].when["range"].clone();
    let (mut plain, mut taken) = (session(), session());
    let (b, notes) = site(&mut plain, None);
    assert!(!notes.contains("there's no range"), "{notes}");
    near(whole(&plain, b, "haul_all"), 768_000.0, "on a table with no ranges");
    assert_eq!((row_range(&plain, made(&plain, "Haulage")), view(&plain, b)), (range(&plain, b, "Far"), range(&plain, b, "Far")));
    let (c, notes) = site(&mut taken, Some("North"));
    assert!(notes.contains("the table has another range Far: the template's is Far (2)"), "{notes}");
    near(whole(&taken, c, "haul_all"), 768_000.0, "its own Far is the other pit");
    assert_eq!((row_range(&taken, made(&taken, "Haulage")), view(&taken, c)), (range(&taken, c, "Far (2)"), range(&taken, c, "Far (2)")));

    // The next revision reads another, by range too: 96,000 x 1 + 192,000 x 4 = $864,000.
    own(&mut s, "Rehandle", 1.0, 4.0);
    formula(&mut s, a, "rehandle", "Rehandle");
    library_save(s.project(), &lib.path(), a, None, "Haul", "").unwrap();
    let record = plain.run("library.update", json!({ "object": b, "library": lib.path() })).unwrap();
    assert!(!said(&record).contains("there's no range"), "{}", said(&record));
    assert_eq!(row_range(&plain, made(&plain, "Rehandle")), range(&plain, b, "Far"));
    near(whole(&plain, b, "rehandle_all"), 864_000.0, "after the update");
}

/// Saved again from the second table, whose scenario is another with the same name: a third table's own is brought up, not added
/// beside. A scenario taken out here stays out.
#[test]
fn a_template_saved_again_from_another_table_finds_what_stands_here() {
    let lib = Lib::new("again");
    let (s, a) = mine();
    library_save(s.project(), &lib.path(), a, None, "Two pits", "").unwrap();
    let blocks = "Pit,Strip,Block,waste (bcm),coal (t)\nNorth,S1,B1,480000,96000\nSouth,S1,B1,240000,192000\n";
    let site = |s: &mut Session| {
        let t = import(s, "Blocks", blocks);
        s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Pit" }, { "name": "Strip" }, { "name": "Block" }] })).unwrap();
        add(s, t, &lib, "Two pits", json!({}), json!([]));
        t
    };
    let (mut second, mut third, mut fourth) = (session(), session(), session());
    let (b, c, d) = (site(&mut second), site(&mut third), site(&mut fourth));
    let equipment = named(&second, "Base equipment");
    second.run("table.set_rows", json!({ "table": equipment, "columns": ["unit", "calendar"], "rows": [["EX1", "Site"], ["EX2", "Site"], ["LD1", "Site"], ["LD2", "Site"]] })).unwrap();
    library_save(second.project(), &lib.path(), b, None, "Two pits", "").unwrap();
    let read = || zd_io::read_library(lib.path()).unwrap();
    let scenarios = |s: &Session| s.project().objects().filter(|o| matches!(o.body, Body::Schedule(_))).count();

    let changes = library_changes(third.project(), c, None, &read()).unwrap().0;
    assert_eq!((changes.library.as_slice(), changes.local.len(), changes.both.len()), (["Base Equipment changed".to_string()].as_slice(), 0, 0), "{changes:?}");
    third.run("library.update", json!({ "object": c, "library": lib.path() })).unwrap();
    assert_eq!((scenarios(&third), table(&third, named(&third, "Base equipment")).rows()), (1, 4));
    assert!(library_changes(third.project(), c, None, &read()).unwrap().0.library.is_empty());

    // A copy of a table with the template on it: its formulas are brought up, and the first one's scenario isn't touched.
    let copy = fourth.run("table.copy", json!({ "table": d, "name": "Copy" })).unwrap();
    let copy = copy.outputs.iter().find(|o| matches!(&fourth.project().object(o.id).unwrap().body, Body::Table(_)) && fourth.project().object(o.id).unwrap().name == "Copy").unwrap().id;
    fourth.run("library.update", json!({ "object": copy, "library": lib.path() })).unwrap();
    assert_eq!((scenarios(&fourth), table(&fourth, named(&fourth, "Base equipment")).rows()), (1, 3), "the first one's own");
    assert_eq!(templates_on(&fourth.project().object(d).unwrap().attributes)[0].revision, 1);

    let base = named(&fourth, "Base");
    fourth.run("object.delete", json!({ "object": base })).unwrap();
    let changes = library_changes(fourth.project(), d, None, &read()).unwrap().0;
    assert_eq!((changes.library.len(), changes.local.as_slice()), (0, ["the scenario Base, not on this table now".to_string()].as_slice()), "{changes:?}");
    fourth.run("library.update", json!({ "object": d, "library": lib.path() })).unwrap();
    assert_eq!(scenarios(&fourth), 0);
}

/// Timing (`cargo test --release -p zd-commands --test templates -- --ignored --nocapture`): a mine of 140,220 blocks with eight
/// formulas and measures and a scenario, saved, previewed, added to another as big with other names, and held against the next
/// revision. Prints times; the measure is checked against the blocks added up here.
#[test]
#[ignore = "timing: 140,220 rows; run with --release"]
fn timing_a_large_mine() {
    use zd_core::{FieldRule, TableLevel};
    let n = 140_220;
    let text = |f: &dyn Fn(usize) -> String| (0..n).map(|i| Some(f(i))).collect::<Vec<_>>();
    let (coal, waste) = (|i: usize| 1_000.0 + (i % 97) as f64, |i: usize| 7_000.0 + (i % 331) as f64);
    let big = |names: [&str; 4]| Table {
        columns: vec![
            TableColumn::text(names[0], text(&|i| (i / 1_000).to_string())),
            TableColumn::text(names[1], text(&|i| format!("B{}", i % 1_000))),
            TableColumn::adding(names[2], "t", FieldRule::AddsUp, (0..n).map(|i| Some(coal(i))).collect()),
            TableColumn::adding(names[3], "BCM", FieldRule::AddsUp, (0..n).map(|i| Some(waste(i))).collect()),
        ],
        levels: vec![TableLevel::new(names[0]), TableLevel::new(names[1])],
        ..Default::default()
    };
    let lib = Lib::new("timing");
    let mut s = session();
    put(&mut s, "Costs", &formula_pit::costs());
    let a = put(&mut s, "Mine", &big(["strip", "block", "coal", "waste"]));
    for k in 0..6 {
        let script = format!(r#"row.coal * lookup("Costs", "rate", what="coal") + row.waste * {k}"#);
        s.run("table.calculate", json!({ "table": a, "column": { "name": format!("cost_{k}"), "script": script, "rule": { "by": "sum" } } })).unwrap();
    }
    for name in ["ratio", "ratio_2"] {
        s.run("table.calculate", json!({ "table": a, "column": { "name": name, "script": "row.waste / row.coal", "rule": { "by": "from_inputs" }, "measure": true } })).unwrap();
    }
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\nCoal dig,coal,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,where,rate\nEX1,Prestrip,,9000\nLD1,Coal dig,,2000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-06-16,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": a, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let mut other = session();
    let b = put(&mut other, "Other mine", &big(["Panel", "Cut", "ROM coal", "Overburden"]));
    let map = json!({ "strip": "Panel", "block": "Cut", "coal": "ROM coal", "waste": "Overburden" });
    let timed = |what: &str, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        println!("{what}: {} ms", t.elapsed().as_millis());
    };
    timed("what it keeps", &mut || _ = template_holds(s.project(), a).unwrap());
    timed("save", &mut || _ = library_save(s.project(), &lib.path(), a, None, "Mine", "").unwrap());
    println!("library file: {} bytes", std::fs::metadata(lib.path()).unwrap().len());
    timed("preview", &mut || _ = library_add_preview(other.project(), b, &zd_io::read_library(lib.path()).unwrap(), "Mine", None, &BTreeMap::new(), &[]).unwrap());
    timed("add", &mut || _ = add(&mut other, b, &lib, "Mine", map.clone(), json!([])));
    timed("against the library", &mut || _ = library_changes(other.project(), b, None, &zd_io::read_library(lib.path()).unwrap()).unwrap());
    let want = (0..n).map(waste).sum::<f64>() / (0..n).map(coal).sum::<f64>();
    near(whole(&other, b, "ratio"), want, "waste over coal");
}
