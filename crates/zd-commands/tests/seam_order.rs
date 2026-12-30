//! A table's seams listed top down by every block's own order, whichever strip comes first (decision 0111, amended
//! 30 December 2026). By hand: strip 1 is at the subcrop with only OB and L, strip 2 has OB, U and L, each an hour's dig, so
//! strip 2 goes OB, U, L from hours 2, 3 and 4.

use serde_json::json;
use zd_commands::Session;
use zd_commands::builtin::schedule_setup;
use zd_core::{Body, ColumnValues, ObjectId, Table};

const SUBCROP: &str = "Strip,Block,Seam,Volume (m3)\nS1,B1,OB,1000\nS1,B1,L,1000\nS2,B1,OB,1000\nS2,B1,U,1000\nS2,B1,L,1000\n";
const TITLE: &str = "Seams in order down the pit";

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn table(s: &Session, id: ObjectId) -> Table {
    let Body::Table(t) = &s.project().object(id).unwrap().body else { panic!("not a table") };
    (**t).clone()
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

/// The reserves and a schedule on them that only goes down the stack.
fn scheduled() -> (Session, ObjectId, ObjectId) {
    let mut s = Session::new(zd_commands::Registry::with_builtins());
    let t = import(&mut s, "Reserves", SUBCROP);
    s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam" }] })).unwrap();
    let processes = import(&mut s, "Processes", "process,field,order,digs\nDig,Volume,1,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    let deps = import(&mut s, "Dependencies", "rule\ndown the stack\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars, "dependencies": deps })).unwrap();
    let id = named(&s, "Base");
    (s, t, id)
}

/// The order the run dug strip 2 in.
fn dug_in_strip_2(s: &mut Session, id: ObjectId) -> Vec<String> {
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let out = table(s, named(s, "Base output"));
    let words = |n: &str| match &out.columns.iter().find(|c| c.name.eq_ignore_ascii_case(n)).unwrap().values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default()).collect::<Vec<_>>(),
        _ => panic!("{n} isn't words"),
    };
    let ColumnValues::Number(start) = &out.columns.iter().find(|c| c.name.eq_ignore_ascii_case("start hour")).unwrap().values else { panic!("no start hour") };
    let (strip, seam) = (words("Strip"), words("Seam"));
    let mut rows: Vec<usize> = (0..out.rows()).filter(|&r| strip[r] == "S2").collect();
    rows.sort_by(|&a, &b| start[a].unwrap().total_cmp(&start[b].unwrap()));
    rows.into_iter().map(|r| seam[r].clone()).collect()
}

#[test]
fn the_seam_above_is_dug_first_though_the_first_strip_hasnt_got_it() {
    let (mut s, t, id) = scheduled();
    assert_eq!(table(&s, t).positions("Seam").unwrap(), ["OB", "U", "L"]);
    assert_eq!(dug_in_strip_2(&mut s, id), ["OB", "U", "L"]);
    assert!(schedule_setup(s.project(), id).unwrap().check.iter().all(|l| l.title != TITLE), "nothing to say of a list in order");
}

#[test]
fn a_list_made_the_old_way_is_said_in_the_check_and_put_right_from_the_blocks() {
    let (mut s, t, id) = scheduled();
    let set = |s: &mut Session, seams: &[&str]| s.run("table.levels", json!({ "table": t, "levels": [{ "name": "Strip" }, { "name": "Block" }, { "name": "Seam", "positions": seams }] })).unwrap();
    set(&mut s, &["OB", "L", "U"]);
    assert_eq!(dug_in_strip_2(&mut s, id), ["OB", "L", "U"], "a saved list is kept as it is, wrong or not");
    let view = schedule_setup(s.project(), id).unwrap();
    let line = view.check.iter().find(|l| l.title == TITLE).expect("said in the check");
    assert!(!line.ok && !line.refuses && view.ready, "said, never in the way");
    assert_eq!(line.said, "The Seam list of Reserves has L above U, and its blocks have U on top, so what's above what is wrong. In Levels… on Reserves, pick Seam, then As the data brings them.");
    // What As the data brings them orders by: OB, L and U are first, third and second down the blocks.
    let model = zd_commands::reserves_view::table_model(s.project(), &table(&s, t));
    assert_eq!(model.first_at[2], [Some(0), Some(2), Some(1)]);
    assert_eq!(model.first_at[0], [Some(0), Some(2)], "any other level by its first row, as it was");
    // A planner's own order is theirs: nothing said.
    set(&mut s, &["L", "U", "OB"]);
    assert!(schedule_setup(s.project(), id).unwrap().check.iter().all(|l| l.title != TITLE));
}
