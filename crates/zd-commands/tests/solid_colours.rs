//! What solids are coloured by and what their legends say (decision 0140), against answers worked out by hand. Volumes and
//! tonnes are held to a thousandth.
//!
//! Three boxes on the layer `Blocks`: coal B1 of 1,000 BCM at 9 % ash, coal B2 of 3,000 BCM at 13 % and waste of 5,000 BCM
//! on B2's own row, with none. The table has them as strip 1, 1,400 t and 4,200 t.

use serde_json::json;
use zd_commands::builtin::{LegendKind, LegendRow, LegendView, NO_WORD, NamesAsked, SolidColours, Values, colour_choices, solid_values};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Module, Outcome, Registry, Session};
use zd_core::{AttrValue, Attributes, Body, Change, ColourBy, ColourLook, ColourRule, DateStep, FieldLegend, HiddenRow, LayerId, Material, NO_VALUE, ObjectId, ReadAs, RowKey, RunField, Solid, TriMesh, word_colour};

/// A box `length` m long, 10 m by 10 m, at an easting.
fn boxed(east: f64, length: f64) -> TriMesh {
    let v = |k: usize| [east + if k & 1 > 0 { length } else { 0.0 }, if k & 2 > 0 { 10.0 } else { 0.0 }, if k & 4 > 0 { 10.0 } else { 0.0 }];
    TriMesh::new((0..8).map(v).collect(), vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
}

/// `test.solids`: solids made through a run, as any object is: name, layer, length, then attributes as `strip=1, seam=U`.
struct MakeSolids;

impl Command for MakeSolids {
    type Params = Vec<(String, String, f64, String)>;
    const NAME: &'static str = "test.solids";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "Boxes with attributes, for these tests.", inputs: vec![], params: vec![], outputs: vec![] }
    }

    fn run(&self, _: &Inputs<'_>, made: &Self::Params) -> Result<Outcome, CommandError> {
        let changes = made.iter().enumerate().map(|(k, (name, layer, length, said))| {
            let mut attributes = Attributes::default();
            for (k, v) in said.split(", ").filter_map(|w| w.split_once('=')) {
                attributes.insert(k.into(), v.parse().map_or_else(|_| AttrValue::Text(v.into()), AttrValue::Number));
            }
            Change::Create { name: name.clone(), layer: layer.clone(), attributes, body: Body::Solid(Solid::new(boxed(1_000.0 * k as f64, *length)).unwrap()) }
        });
        Ok(Outcome::new(changes.collect()))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(Module::Design, MakeSolids);
    Session::new(registry)
}

fn solids(s: &mut Session, made: &[(&str, &str, f64, &str)]) {
    s.run("test.solids", json!(made)).unwrap();
}

fn named(s: &Session, name: &str) -> ObjectId {
    s.project().objects().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).id
}

fn layer(s: &Session, name: &str) -> LayerId {
    s.project().layers().iter().find(|l| l.name == name).unwrap().id
}

fn import(s: &mut Session, name: &str, csv: &str) -> ObjectId {
    s.run("table.import", json!({ "name": name, "csv": csv })).unwrap().outputs[0].id
}

fn levels(s: &mut Session, table: ObjectId, levels: &[&str]) {
    let levels: Vec<_> = levels.iter().map(|l| json!({ "name": l })).collect();
    s.run("table.levels", json!({ "table": table, "levels": levels })).unwrap();
}

fn rows(s: &mut Session, table: ObjectId, columns: &[&str], rows: &[&[&str]]) {
    let rows: Vec<Vec<&str>> = rows.iter().map(|r| (0..columns.len()).map(|k| r.get(k).copied().unwrap_or_default()).collect()).collect();
    s.run("table.set_rows", json!({ "table": table, "columns": columns, "rows": rows })).unwrap();
}

fn attribute(name: &str) -> ColourBy {
    ColourBy::Solid { name: name.into() }
}

fn field(table: ObjectId, column: &str) -> ColourBy {
    ColourBy::Field { table, column: column.into(), block: false }
}

fn all(by: ColourBy) -> Vec<ColourRule> {
    vec![ColourRule { on: None, material: None, by: Some(by) }]
}

fn legend<'a>(c: &'a SolidColours, field: &str) -> &'a LegendView {
    c.legends.iter().find(|l| l.field.eq_ignore_ascii_case(field)).unwrap_or_else(|| panic!("no legend {field} in {:?}", c.legends))
}

/// A legend's rows with solids on them: its label, solids and BCM to the nearest thousandth.
fn counted(l: &LegendView) -> Vec<(String, usize, f64)> {
    l.rows.iter().filter(|r| r.solids > 0).map(|r| (r.label.clone(), r.solids, (r.bcm * 1e3).round() / 1e3)).collect()
}

fn row(label: &str, solids: usize, bcm: f64) -> (String, usize, f64) {
    (label.to_string(), solids, bcm)
}

/// The row a solid is on.
fn on<'a>(s: &Session, c: &'a SolidColours, name: &str) -> &'a LegendRow {
    let k = c.ids.iter().position(|id| *id == named(s, name)).unwrap();
    &c.legends[c.legend[k] as usize].rows[c.row[k] as usize]
}

/// Each named solid's word, or number to a thousandth, or date, as text; blank for none.
fn read(s: &Session, by: &ColourBy, names: &[&str]) -> Vec<String> {
    let (ids, v) = solid_values(s.setups(), s.project(), by).unwrap_or_else(|e| panic!("{by:?}: {e}"));
    names
        .iter()
        .map(|n| {
            let k = ids.iter().position(|id| *id == named(s, n)).unwrap();
            match &v.values {
                Values::Words { words, at, .. } => if at[k] == NO_WORD { String::new() } else { words[at[k] as usize].clone() },
                Values::Numbers(x) => if x[k].is_finite() { format!("{}", (x[k] * 1e3).round() / 1e3) } else { String::new() },
                Values::Days(d) => d[k].map(|d| d.to_string()).unwrap_or_default(),
            }
        })
        .collect()
}

fn blocks() -> Session {
    let mut s = session();
    solids(&mut s, &[("B1 coal", "Blocks", 10.0, "strip=S1, block=B1, material=coal, ash=9"), ("B2 coal", "Blocks", 30.0, "strip=S1, block=B2, material=coal, ash=13"), ("B2 waste", "Blocks", 50.0, "strip=S1, block=B2, material=waste")]);
    s
}

#[test]
fn ash_cut_at_ten_is_a_solid_each_side_and_what_has_none_is_counted() {
    let mut s = blocks();
    let c = s.solid_colours();
    assert_eq!((c.legends.len(), c.legends[0].kind), (1, LegendKind::Own), "nothing set, every solid is its layer's colour");
    assert_eq!(counted(&c.legends[0]), [row("Coal", 2, 4_000.0), row("Waste", 1, 5_000.0)]);
    assert!(c.legends[0].rows.iter().all(|r| r.colour.is_none()));

    s.set_colouring(all(attribute("ash"))).unwrap();
    s.set_legend(FieldLegend { cuts: vec![10.0], ..FieldLegend::new("ash") }).unwrap();
    let c = s.solid_colours();
    assert_eq!(counted(legend(&c, "ash")), [row("Under 10", 1, 1_000.0), row("10 and over", 1, 3_000.0), row("No value", 1, 5_000.0)]);
    assert!((c.legends[0].rows.iter().map(|r| r.bcm).sum::<f64>() - 9_000.0).abs() < 1e-3, "every BCM on the layer is on a row");

    // Cut at 13, B2 is on the cut-off: the band above.
    s.set_legend(FieldLegend { cuts: vec![13.0], ..FieldLegend::new("ash") }).unwrap();
    let c = s.solid_colours();
    assert_eq!((on(&s, &c, "B1 coal").key.clone(), on(&s, &c, "B2 coal").key.clone()), (RowKey::Under, RowKey::From(13.0)));

    // Two whole ashes read as names until a planner says they're numbers or types cut-offs.
    s.set_legend(FieldLegend::new("ash")).unwrap();
    assert_eq!(s.solid_colours().legends[0].kind, LegendKind::Words);
    s.set_legend(FieldLegend { read_as: Some(ReadAs::Numbers), ..FieldLegend::new("ash") }).unwrap();
    let c = s.solid_colours();
    assert_eq!((c.legends[0].typed, c.legends[0].cuts.as_slice()), (false, &[9.5, 10.0, 10.5, 11.0, 11.5, 12.0, 12.5, 13.0][..]));
}

#[test]
fn a_tables_field_is_on_its_own_coal_with_its_tonnes() {
    let mut s = blocks();
    // Two rows, a block's coal and waste on one: coal tonnes and ash on the coal only, its waste BCM on the waste only.
    let t = import(&mut s, "Reserves", "Strip,Block,ROM\\Coal\\tonnes (t),ROM\\Coal\\ash (%),ROM\\Waste\\volume (m3)\nS1,b1,1400,9.2,0\nS1,B2,4200,13.1,5000\n");
    levels(&mut s, t, &["Strip", "Block"]);
    s.set_legend(FieldLegend { cuts: vec![10.0], ..FieldLegend::new("Ash") }).unwrap();
    s.set_colouring(all(field(t, "ROM\\Coal\\ash"))).unwrap();
    let c = s.solid_colours();
    let l = legend(&c, "ash");
    assert_eq!(counted(l), [row("Under 10", 1, 1_000.0), row("10 and over", 1, 3_000.0), row("No value", 1, 5_000.0)]);
    assert_eq!((l.unit.as_str(), l.rows.iter().map(|r| r.tonnes).collect::<Vec<_>>()), ("%", vec![Some(1_400.0), Some(4_200.0), None]));
    assert_eq!(read(&s, &field(t, "rom\\waste\\VOLUME"), &["B1 coal", "B2 coal", "B2 waste"]), ["", "", "5000"], "a column's case aside");
    assert_eq!(read(&s, &field(t, "Block"), &["B1 coal", "B2 coal", "B2 waste"]), ["b1", "B2", "B2"], "a level is on everything on its row");

    // A calculated column reads as any other.
    let twice = "def formula(row):\n    row.Twice = row[\"ROM\\\\Waste\\\\volume\"] * 2\n";
    s.run("table.calculate", json!({ "table": t, "column": { "name": "Twice", "script": twice, "rule": { "by": "sum" } } })).unwrap();
    assert_eq!(read(&s, &field(t, "Twice"), &["B1 coal", "B2 waste"]), ["0", "10000"]);
    // A table since deleted says so, and leaves every solid counted.
    s.run("object.delete", json!({ "object": t })).unwrap();
    let c = s.solid_colours();
    assert_eq!((counted(&c.legends[0]), c.said.len()), (vec![row("No value", 3, 9_000.0)], 1));
    assert!(c.said[0].contains("isn't in the project now"), "{:?}", c.said);
    s.undo();
    assert_eq!(counted(legend(&s.solid_colours(), "ash")).len(), 3, "undone, it's coloured as it was");
}

#[test]
fn a_block_adds_its_seams_up_by_their_rule() {
    let mut s = session();
    solids(&mut s, &[("U", "Blocks", 10.0, "strip=S1, block=B1, seam=U"), ("L", "Blocks", 10.0, "strip=S1, block=B1, seam=L"), ("Other", "Blocks", 10.0, "strip=S1, block=B2, seam=U")]);
    let t = import(&mut s, "Reserves", "Strip,Block,Seam,coal (t),waste (m3)\nS1,B1,U,1000,6000\nS1,B1,L,3000,2000\nS1,B2,U,500,100\n");
    levels(&mut s, t, &["Strip", "Block", "Seam"]);
    let by = |column: &str, block| ColourBy::Field { table: t, column: column.into(), block };
    assert_eq!(read(&s, &by("coal", false), &["U", "L", "Other"]), ["1000", "3000", "500"]);
    assert_eq!(read(&s, &by("coal", true), &["U", "L", "Other"]), ["4000", "4000", "500"]);

    // The legend says whether it's added up, and nothing where there's no adding up to do: a word, or what's on the solid.
    for (colour, said) in [(by("coal", false), Some(false)), (by("coal", true), Some(true)), (by("Seam", false), None), (attribute("seam"), None)] {
        s.set_colouring(all(colour.clone())).unwrap();
        assert_eq!(s.solid_colours().legends[0].by_block, said, "{colour:?}");
    }
    s.set_colouring(Vec::new()).unwrap();
    assert_eq!(s.solid_colours().legends[0].by_block, None, "their layers' colours");
}

/// Whose row a solid is on (decisions 0075, 0129): B10's coal is U on two benches, 1,000 and 3,000 m³, and L, 2,000 m³.
#[test]
fn a_solid_is_on_its_own_cases_row_by_the_levels_words() {
    let mut s = session();
    solids(
        &mut s,
        &[
            ("U low", "Blocks", 10.0, "strip=S1, block=B10, Horizon=U, bench=RL100"),
            ("U high", "Blocks", 10.0, "strip=S1, block=B10, Horizon=U, bench=RL110"),
            ("L", "Blocks", 10.0, "strip=S1, block=B10, Horizon=L, bench=RL90"),
            ("Another case", "Blocks", 10.0, "strip=S1, block=B10, Horizon=U, bench=RL100, case=Pit shell"),
            ("No such block", "Blocks", 10.0, "strip=S1, block=B99, Horizon=U, bench=RL100"),
        ],
    );
    let names = ["U low", "U high", "L", "Another case", "No such block"];
    let csv = "Pit,Strip,Block,Horizon,Bench,ROM\\Coal\\volume (m3)\nWest,S1,B10,U,RL100,1000\nWest,S1,B10,U,RL110,3000\nWest,S1,B10,L,RL90,2000\n";
    let t = import(&mut s, "Reserves", csv);
    let set = |s: &mut Session, pit: serde_json::Value| {
        let mut levels = vec![pit];
        levels.extend(["Strip", "Block", "Horizon", "Bench"].map(|l| json!({ "name": l })));
        s.run("table.levels", json!({ "table": t, "levels": levels })).unwrap();
    };
    // No solid names a pit: each is in the level's default word, and with none, on no row.
    set(&mut s, json!({ "name": "Pit", "default": "West" }));
    let volume = |block: bool| ColourBy::Field { table: t, column: "ROM\\Coal\\volume".into(), block };
    assert_eq!(read(&s, &volume(false), &names), ["1000", "3000", "2000", "", ""]);
    // The level named Horizon is the seam, so a block is the levels above it: 6,000 m³ on each of its solids.
    assert_eq!(read(&s, &volume(true), &names), ["6000", "6000", "6000", "", ""]);
    set(&mut s, json!({ "name": "Pit", "default": "" }));
    assert_eq!(read(&s, &volume(false), &names), ["", "", "", "", ""]);
}

#[test]
fn the_nearest_rule_colours_a_solid_and_one_legend_does_for_a_field() {
    let mut s = session();
    solids(&mut s, &[
        ("A", "Pit", 10.0, "strip=1, material=coal, ash=9.5"),
        ("B", "Pit\\Strips", 10.0, "strip=2, material=waste"),
        ("C", "Pit\\Strips", 10.0, "strip=10, material=coal, ash=12.5"),
        ("D", "Pitted", 10.0, "strip=3, material=coal, ash=20.5"),
    ]);
    let (pit, strips) = (layer(&s, "Pit"), layer(&s, "Pit\\Strips"));
    let rule = |on, material, by: Option<&str>| ColourRule { on, material, by: by.map(attribute) };
    s.set_colouring(vec![rule(Some(pit), None, Some("strip")), rule(Some(pit), Some(Material::Coal), Some("ash")), rule(Some(strips), None, None)]).unwrap();
    let c = s.solid_colours();
    let shown = |c: &SolidColours, n: &str| on(&s, c, n).label.clone();
    assert_eq!(c.legends.iter().map(|l| l.field.as_str()).collect::<Vec<_>>(), ["ash", ""], "strip has nothing left to colour");
    assert_eq!((shown(&c, "B"), shown(&c, "C"), shown(&c, "D")), ("Waste".into(), "Coal".into(), "Coal".into()), "the deeper layer has its own colour; Pitted isn't under Pit");

    s.set_colouring(vec![rule(Some(pit), Some(Material::Coal), Some("ash")), rule(Some(strips), Some(Material::Waste), Some("strip")), rule(None, None, Some("ASH"))]).unwrap();
    let c = s.solid_colours();
    assert_eq!(c.legends.iter().map(|l| l.field.to_lowercase()).collect::<Vec<_>>(), ["ash", "strip"], "ash named two ways is one legend over all of them");
    assert_eq!(c.legends[0].cuts, [10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0]);

    s.set_colouring(all(attribute("strip"))).unwrap();
    let c = s.solid_colours();
    assert_eq!(counted(&c.legends[0]).iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "10"], "strips in their order, 10 after 3");
    assert!(s.set_colouring(vec![rule(Some(pit), None, None), rule(Some(pit), None, Some("ash"))]).unwrap_err().contains("two things at once"));
}

#[test]
fn a_word_keeps_its_colour_and_a_recoloured_seam_is_saved() {
    let mut s = session();
    solids(&mut s, &[("1", "Blocks", 10.0, "seam=M"), ("2", "Blocks", 10.0, "seam=U")]);
    s.set_colouring(all(attribute("seam"))).unwrap();
    let c = s.solid_colours();
    assert_eq!((on(&s, &c, "1").colour, on(&s, &c, "2").colour), (Some(word_colour(0)), Some(word_colour(1))));
    // L comes ahead of both in order, and takes the next colour, not theirs.
    solids(&mut s, &[("3", "Blocks", 10.0, "seam=L")]);
    let c = s.solid_colours();
    assert_eq!(c.legends[0].rows.iter().map(|r| r.colour).collect::<Vec<_>>()[..3], [Some(word_colour(2)), Some(word_colour(0)), Some(word_colour(1))]);

    let mut seams = s.project().display().colours.legend("seam").unwrap().clone();
    seams.words.insert("M".into(), [1, 2, 3]);
    s.set_legend(seams).unwrap();
    s.set_hidden_rows(vec![HiddenRow { field: "seam".into(), row: RowKey::Word("u".into()) }]);
    let look = ColourLook { name: "Seams".into(), rules: all(attribute("seam")), hidden: s.project().display().colours.hidden.clone() };
    s.set_colour_looks(vec![look]).unwrap();
    let steps = s.undo_steps();
    let file = std::env::temp_dir().join(format!("zd-colours-{}.zdp", std::process::id()));
    s.save(&file).unwrap();
    let mut again = Session::open(&file).unwrap();
    let c = again.solid_colours();
    assert_eq!((on(&again, &c, "1").colour, on(&again, &c, "3").colour), (Some([1, 2, 3]), Some(word_colour(2))));
    assert!(again.project().is_concealed(named(&again, "2")) && !again.project().is_concealed(named(&again, "1")), "the row hidden is hidden as it opens");
    assert_eq!(again.project().display().colours, s.project().display().colours);
    assert_eq!(s.undo_steps(), steps, "colouring is no change to undo");
    drop(again);
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn names_are_the_colour_their_solids_are_whichever_is_asked_for_first() {
    let ask = |field: &str, words: &[&str]| NamesAsked { field: field.into(), words: words.iter().map(|w| w.to_string()).collect() };
    let made = [("1", "Blocks", 10.0, "strip=S1, ash=9"), ("2", "Blocks", 10.0, "strip=S2, ash=11"), ("3", "Blocks", 10.0, "strip=S10, ash=12")];
    let mut s = session();
    solids(&mut s, &made);
    s.set_colouring(all(attribute("strip"))).unwrap();

    // The Gantt first, in its own order, a strip twice, one in other letters and a blank; then the solids.
    let gantt = s.name_colours(&[ask("Strip", &["S10", "S1", "", "s10"]), ask("Digger", &["EX2", "EX1"]), ask("strip", &["S2", "S1"])]);
    assert_eq!(gantt[0], [word_colour(0), word_colour(1), NO_VALUE, word_colour(0)]);
    assert_eq!(gantt[1], [word_colour(0), word_colour(1)], "each field starts from the first colour, in the order it's listed");
    assert_eq!(gantt[2], [word_colour(2), word_colour(1)], "asked for again beside it, S1 is what it was");
    let c = s.solid_colours();
    assert_eq!(["1", "2", "3"].map(|n| on(&s, &c, n).colour), [Some(word_colour(1)), Some(word_colour(2)), Some(word_colour(0))]);

    // The solids first, then the names: the same colours.
    let mut other = session();
    solids(&mut other, &made);
    other.set_colouring(all(attribute("strip"))).unwrap();
    let c = other.solid_colours();
    let solids_first = ["1", "2", "3"].map(|n| on(&other, &c, n).colour.unwrap());
    assert_eq!(other.name_colours(&[ask("strip", &["S1", "S2", "S10", "S11"])])[0], [solids_first[0], solids_first[1], solids_first[2], word_colour(3)]);

    // One recoloured on the legend is that colour everywhere, and still is in the file opened again.
    let mut strips = s.project().display().colours.legend("strip").unwrap().clone();
    strips.words.insert("S1".into(), [1, 2, 3]);
    s.set_legend(strips).unwrap();
    let steps = s.undo_steps();
    assert_eq!(s.name_colours(&[ask("Strip", &["S1", "S10"])])[0], [[1, 2, 3], word_colour(0)]);
    assert_eq!(s.undo_steps(), steps, "a name given its colour is no change to undo");
    let file = std::env::temp_dir().join(format!("zd-names-{}.zdp", std::process::id()));
    s.save(&file).unwrap();
    let mut again = Session::open(&file).unwrap();
    assert_eq!(again.name_colours(&[ask("strip", &["S1", "S10"]), ask("Digger", &["EX1"])]), [vec![[1, 2, 3], word_colour(0)], vec![word_colour(1)]]);
    std::fs::remove_file(&file).unwrap();

    // Where the field is cut into bands a name has its band's colour, as the solid with that ash does.
    s.set_colouring(all(attribute("ash"))).unwrap();
    s.set_legend(FieldLegend { cuts: vec![10.0], ..FieldLegend::new("ash") }).unwrap();
    let c = s.solid_colours();
    let solid = ["1", "2", "3"].map(|n| on(&s, &c, n).colour.unwrap());
    assert_eq!(s.name_colours(&[ask("ash", &["9", "11", "12"])])[0], solid);
    assert!(solid[0] != solid[1] && solid[1] == solid[2]);
}

#[test]
fn a_hidden_row_leaves_its_solids_out_and_still_counts_them() {
    let mut s = blocks();
    let (coal, waste) = (named(&s, "B1 coal"), named(&s, "B2 waste"));
    let own = |word: &str| HiddenRow { field: String::new(), row: RowKey::Word(word.into()) };
    s.set_colouring(vec![ColourRule { on: None, material: Some(Material::Coal), by: Some(attribute("ash")) }]).unwrap();
    s.set_legend(FieldLegend { cuts: vec![10.0], ..FieldLegend::new("ash") }).unwrap();
    s.set_hidden_rows(vec![own("Waste"), HiddenRow { field: "ash".into(), row: RowKey::Under }]);
    assert!(s.project().is_concealed(waste) && s.project().is_concealed(coal));
    let c = s.solid_colours();
    assert_eq!(counted(legend(&c, "")), [row("Waste", 1, 5_000.0)]);
    assert!(legend(&c, "").rows[0].hidden);

    // A look has what's hidden with it; the legend is the project's.
    let look = |name: &str, s: &Session| ColourLook { name: name.into(), rules: s.project().display().colours.rules.clone(), hidden: s.project().display().colours.hidden.clone() };
    s.set_colour_looks(vec![look("Ash on the coal", &s)]).unwrap();
    s.set_hidden_rows(vec![]);
    s.set_colouring(vec![]).unwrap();
    assert!(!s.project().is_concealed(waste));
    // The same colours and hidden rows as with it put on, for a report's pictures, and nothing on show changes.
    let of = zd_commands::builtin::colours_of_look(s.setups(), s.project(), "ash on the COAL").unwrap();
    let kept = (of.ids.clone(), of.legend.clone(), of.row.clone(), of.legends.iter().map(|l| l.rows.iter().map(|r| (r.colour, r.hidden)).collect::<Vec<_>>()).collect::<Vec<_>>());
    assert_eq!(kept, (c.ids.clone(), c.legend.clone(), c.row.clone(), c.legends.iter().map(|l| l.rows.iter().map(|r| (r.colour, r.hidden)).collect()).collect()));
    assert!(!s.project().is_concealed(waste) && s.project().display().colours.rules.is_empty());
    assert!(zd_commands::builtin::colours_of_look(s.setups(), s.project(), "Nothing").is_err());
    assert!(s.show_colour_look("ash on THE coal").unwrap() && s.project().is_concealed(waste));
    assert!(s.show_colour_look("Nothing").unwrap_err().contains("no look is named Nothing"));
    assert!(s.set_colour_looks(vec![look("A", &s), look("a", &s)]).unwrap_err().contains("two looks are named a"));

    // B1's ash worked over 10, it's on the row that's shown; undone, it's left out again.
    s.run("object.set_attributes", json!({ "cells": [{ "object": coal, "attribute": "ash", "value": 11.0 }] })).unwrap();
    assert!(!s.project().is_concealed(coal));
    s.undo();
    assert!(s.project().is_concealed(coal));
    // What's hidden by hand or on a layer turned off isn't on show, so isn't counted.
    s.set_objects_visible(&[waste], false);
    assert!(counted(legend(&s.solid_colours(), "")).is_empty());
}

#[test]
fn dates_are_banded_by_the_shortest_that_fits() {
    let mut s = session();
    solids(&mut s, &[("1", "Blocks", 10.0, "due=2027-01-15"), ("2", "Blocks", 10.0, "due=2027-03-31"), ("3", "Blocks", 10.0, "due=2027-05-01"), ("4", "Blocks", 10.0, "")]);
    s.set_colouring(all(attribute("due"))).unwrap();
    let c = s.solid_colours();
    assert_eq!((c.legends[0].kind, c.legends[0].dates), (LegendKind::Dates, Some(DateStep::Month)));
    assert_eq!(c.legends[0].rows.iter().map(|r| (r.label.as_str(), r.solids)).collect::<Vec<_>>(), [("2027-01", 1), ("2027-02", 0), ("2027-03", 1), ("2027-04", 0), ("2027-05", 1), ("No value", 1)]);
    for (step, first, solids) in [(DateStep::Quarter, "2027 Q1", 2), (DateStep::HalfYear, "2027 H1", 3), (DateStep::Year, "2027", 3)] {
        s.set_legend(FieldLegend { dates: Some(step), ..FieldLegend::new("due") }).unwrap();
        assert_eq!(counted(&s.solid_colours().legends[0])[0], row(first, solids, 1_000.0 * solids as f64));
    }
}

const WASTE: &str = "Scheduled\\Waste\\volume";

/// The mine of `schedule_dumps.rs` with its solids: pit strips S1 to S3 of 100,000, 60,000 and 40,000 BCM dug by EX1 at 1,000 BCM/h
/// from 1 January 2027, S1's first 80,000 BCM into dump S1 L1 by 80 h, the rest of it and S2 into S1 L2 by 160 h, S3 half filling S2 L1 by
/// 200 h.
fn dug() -> (Session, ObjectId) {
    let mut s = session();
    let t = import(&mut s, "Reserves", &format!("Strip,Block,{WASTE} (m3)\nS1,B1,100000\nS2,B1,60000\nS3,B1,40000\n"));
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", "Strip,Lift,room (m3)\nS1,L1,100000\nS1,L2,100000\nS2,L1,100000\n");
    levels(&mut s, d, &["Strip", "Lift"]);
    let processes = import(&mut s, "Processes", &format!("process,field,order,digs\nWaste dig,{WASTE},1,yes\n"));
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.make_part", json!({ "schedule": id, "part": "releases" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    let (tips, releases) = (named(&s, "Base where waste goes"), named(&s, "Base dump releases"));
    rows(&mut s, tips, &["process", "where", "dumps", "from", "to", "pick", "swell", "note"], &[&["Waste dig"]]);
    rows(&mut s, releases, &["dump", "after", "process", "after dump", "lag", "from", "ramp", "up", "note"], &[&["strip: S2", "strip: same"]]);
    solids(&mut s, &[
        ("P1", "Pit", 10.0, "strip=S1, block=B1"),
        ("P2", "Pit", 10.0, "strip=S2, block=B1"),
        ("P3", "Pit", 10.0, "strip=S3, block=B1"),
        ("D1", "Dump", 10.0, "strip=S1, lift=L1"),
        ("D2", "Dump", 10.0, "strip=S1, lift=L2"),
        ("D3", "Dump", 10.0, "strip=S2, lift=L1"),
        ("Loose", "Pit", 10.0, "strip=S9, block=B1"),
    ]);
    (s, id)
}

const EVERY: [&str; 7] = ["P1", "P2", "P3", "D1", "D2", "D3", "Loose"];

#[test]
fn a_run_says_of_the_pit_and_the_dump_what_it_did_with_them() {
    let (mut s, id) = dug();
    let by = |what, level: &str| ColourBy::Run { schedule: id, what, level: level.into(), date: String::new() };
    assert!(solid_values(s.setups(), s.project(), &by(RunField::Digger, "")).unwrap_err().contains("Base hasn't been run"));
    s.run("schedule.run", json!({ "schedule": id })).unwrap();

    assert_eq!(read(&s, &by(RunField::Digger, ""), &EVERY), ["EX1", "EX1", "EX1", "EX1", "EX1", "EX1", ""]);
    // The run's units and processes by name, as the Gantt and the play ask for them.
    let units = s.name_colours(&[NamesAsked { field: "Digger".into(), words: vec!["LD1".into(), "EX1".into()] }]);
    s.set_colouring(all(by(RunField::Digger, ""))).unwrap();
    let c = s.solid_colours();
    assert_eq!((on(&s, &c, "P1").colour, units[0][1]), (Some(word_colour(1)), word_colour(1)), "EX1 is what the play had it, second of two");
    assert_eq!(read(&s, &by(RunField::DateDug, ""), &EVERY), ["2027-01-05", "2027-01-07", "2027-01-09", "2027-01-04", "2027-01-07", "2027-01-09", ""], "at 100, 160, 200, 80, 160 and 200 h");
    assert_eq!(read(&s, &by(RunField::DateStarted, ""), &EVERY), ["2027-01-01", "2027-01-05", "2027-01-07", "2027-01-01", "2027-01-04", "2027-01-07", ""]);
    assert_eq!(read(&s, &by(RunField::Process, ""), &EVERY[..1]), ["Waste dig"]);
    assert_eq!(read(&s, &by(RunField::State, ""), &EVERY), ["Dug", "Dug", "Dug", "Full", "Full", "Part full", ""]);
    assert_eq!(read(&s, &by(RunField::WentTo, ""), &EVERY), ["S1 › L1", "S1 › L2", "S2 › L1", "S1 › L1", "S1 › L2", "S2 › L1", ""], "strip 1 by where most of it went");
    assert_eq!(read(&s, &by(RunField::WentTo, "lift"), &EVERY), ["L1", "L2", "L1", "L1", "L2", "L1", ""]);
    assert_eq!(read(&s, &by(RunField::CameFrom, "Strip"), &EVERY), ["S1", "S2", "S3", "S1", "S2", "S3", ""], "lift 2 took 25,000 of S1 and 75,000 of S2");
    assert_eq!(read(&s, &by(RunField::Rate, ""), &EVERY[..1]), ["1000"]);
    assert_eq!(read(&s, &by(RunField::RateShare, ""), &EVERY[..1]), ["100"]);
    assert_eq!(read(&s, &by(RunField::TipWait, ""), &EVERY[..1]), ["0"]);
    assert!(solid_values(s.setups(), s.project(), &by(RunField::WentTo, "Bench")).unwrap_err().contains("no level Bench"));
    assert!(solid_values(s.setups(), s.project(), &by(RunField::CostBcm, "")).unwrap_err().contains("no costs with a rate"));

    // The dump by the pit's strips is on the strips' own legend, in the colours the pit has them.
    s.set_colouring(all(by(RunField::CameFrom, "Strip"))).unwrap();
    let c = s.solid_colours();
    assert_eq!((c.legends[0].field.as_str(), on(&s, &c, "P2").colour), ("Strip", on(&s, &c, "D2").colour));
    assert!(c.said.is_empty(), "{:?}", c.said);

    // A slower digger since: the run is old, and says so.
    let rates = named(&s, "Rates");
    rows(&mut s, rates, &["unit", "process", "rate"], &[&["EX1", "Waste dig", "500"]]);
    let c = s.solid_colours();
    assert!(c.said.len() == 1 && c.said[0].starts_with("Base's run is old: Rates has changed since"), "{:?}", c.said);
}

#[test]
fn what_had_nowhere_to_tip_is_told_from_what_just_wasnt_dug() {
    let (mut s, id) = dug();
    // No room past strip 1's two lifts: S3 is free to dig with nowhere to go.
    let d = named(&s, "Spoil");
    rows(&mut s, d, &["Strip", "Lift", "room"], &[&["S1", "L1", "100000"], &["S1", "L2", "50000"], &["S2", "L1", "0"]]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let state = ColourBy::Run { schedule: id, what: RunField::State, level: String::new(), date: String::new() };
    let got = read(&s, &state, &EVERY[..3]);
    assert_eq!(got, ["Dug", "Nowhere to tip", "Nowhere to tip"], "150,000 m³ takes S1's 125,000 and 25,000 of S2's");
    s.set_colouring(all(state)).unwrap();
    let c = s.solid_colours();
    assert_eq!(on(&s, &c, "P3").colour, Some([0xd9, 0x36, 0x3e]));
    assert!(s.project().display().colours.legend("State").is_none(), "its colours are the app's until a planner picks one");
}

/// A pit cut in strips and blocks finds every lift of the dump blocks of the same names: a dump solid is still the dump's.
#[test]
fn a_dump_solid_is_the_dumps_where_the_pit_has_its_strips_and_blocks_too() {
    let mut s = session();
    let t = import(&mut s, "Reserves", "Strip,Block,waste (bcm)\nS1,B1,90000\nS2,B1,90000\n");
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", "Strip,Block,Lift,room (m3)\nS1,B1,L1,112500\nS1,B1,L2,225000\n");
    levels(&mut s, d, &["Strip", "Block", "Lift"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,waste,1,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Waste dig,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d } })).unwrap();
    let tips = named(&s, "Base where waste goes");
    rows(&mut s, tips, &["process", "where", "dumps", "from", "to", "pick", "swell", "note"], &[&["Waste dig"]]);
    solids(&mut s, &[("P1", "Pit", 10.0, "strip=S1, block=B1"), ("P2", "Pit", 10.0, "strip=S2, block=B1"), ("D1", "Dump", 10.0, "strip=S1, block=B1, lift=L1"), ("D2", "Dump", 10.0, "strip=S1, block=B1, lift=L2")]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let got = |what, level: &str| read(&s, &ColourBy::Run { schedule: id, what, level: level.into(), date: String::new() }, &["P1", "P2", "D1", "D2"]);
    assert_eq!(got(RunField::State, ""), ["Dug", "Dug", "Full", "Part full"], "each strip's 90,000 BCM is 112,500 m³");
    assert_eq!(got(RunField::CameFrom, "Strip"), ["S1", "S2", "S1", "S2"]);
}

/// The mine of `schedule_costs.rs`, its costs worked out there by hand: each strip's 90,000 BCM takes 135,000 $ of digging, 92,000
/// of hauling, 67,500 of blasting and 22,500 on the dump, 317,000 in all; its 10,000 t takes 7,500 $ of hauling and 8,000 of loading.
#[test]
fn trucks_and_costs_are_on_the_coal_or_the_waste_they_moved() {
    let mut s = session();
    let t = import(&mut s, "Reserves", "Strip,Block,waste (bcm),coal (t)\nS1,B1,90000,10000\nS2,B1,90000,10000\n");
    levels(&mut s, t, &["Strip", "Block"]);
    let d = import(&mut s, "Spoil", "Strip,room (m3)\nS1,300000\nS2,300000\n");
    levels(&mut s, d, &["Strip"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs,truck load\nPrestrip,waste,1,yes,waste\nCoal,coal,2,yes,coal\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n");
    let equipment = import(&mut s, "Equipment", "unit,class,calendar\nEX1,Digger,Site\nLD1,Loader,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-29,24\n");
    let trucks = import(&mut s, "Trucks", "fleet,from,trucks,calendar,waste,coal\n793F,,20,,90,200\n");
    let cycles = import(&mut s, "Cycles", "process,minutes\nPrestrip,12\nCoal,30\n");
    let costs = import(&mut s, "Costs", "cost,per,who,process,where,rate,part\nHaul waste,truck hour,,Prestrip,,460,haul\nHaul coal,truck hour,,Coal,,300,haul\nDigger,unit hour,Digger,,,1500,load\nLoader,unit hour,Loader,,,400,load\nBlast,BCM,,,,0.75,other\nDozers,m³ tipped,,,,0.2,dump\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.make_part", json!({ "schedule": id, "part": "tips" })).unwrap();
    s.run("schedule.set", json!({ "schedule": id, "parts": { "dumps": d, "trucks": trucks, "cycles": cycles, "costs": costs } })).unwrap();
    let tips = named(&s, "Base where waste goes");
    rows(&mut s, tips, &["process", "where", "dumps", "from", "to", "pick", "swell", "note"], &[&["Prestrip", "strip: S1", "strip: S1", "", "", "", "1.25"], &["Prestrip", "strip: S2", "strip: S2", "", "", "", "1.25"]]);
    solids(&mut s, &[("W1", "Pit", 10.0, "strip=S1, block=B1, material=waste"), ("C1", "Pit", 10.0, "strip=S1, block=B1, material=coal"), ("Tip", "Dump", 10.0, "strip=S2")]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let got = |what| read(&s, &ColourBy::Run { schedule: id, what, level: String::new(), date: String::new() }, &["W1", "C1", "Tip"]);
    assert_eq!(got(RunField::CostBcm)[..2], ["3.522", ""]);
    assert_eq!(got(RunField::CostTonne)[..2], ["", "1.55"]);
    assert_eq!(got(RunField::Digger)[..2], ["EX1", "LD1"]);
    assert_eq!(got(RunField::CycleTime)[..2], ["12", "30"]);
    assert_eq!(got(RunField::TrucksWanted)[..2], ["2.222", "1.25"]);
    assert_eq!(got(RunField::TruckFleet)[..2], ["793F", "793F"]);
    assert_eq!(got(RunField::TruckWait)[..2], ["0", "0"]);
    // Dug out by hour 90 of a run from 29 January: 1 February, in the finest of the months, quarters and years it's reported by.
    assert_eq!(got(RunField::DateDug)[0], "2027-02-01");
    assert_eq!(got(RunField::Period)[0], "2027-02");
}

/// Strip 1's block 1 has 30,000 BCM and 5,000 t in each of two seams, its block 2 40,000 BCM and 10,000 t, and strip 2's block
/// 20,000 BCM and no coal. EX1 digs waste at 1,000 BCM/h, a seam along the strip at a time: seam U of block 1 to 30 h and of block 2 to
/// 70 h, seam L to 100 h, strip 2 to 120 h. LD1 digs coal at 500 t/h behind it: 30 to 40 h, 70 to 90 h, 100 to 110 h.
fn coal_under_waste(hours: &str) -> (Session, ObjectId) {
    let mut s = session();
    let t = import(&mut s, "Reserves", "Strip,Block,Seam,waste (bcm),coal (t)\nS1,B1,U,30000,5000\nS1,B1,L,30000,5000\nS1,B2,U,40000,10000\nS2,B1,U,20000,\n");
    levels(&mut s, t, &["Strip", "Block", "Seam"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\nCoal,coal,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", &format!("calendar,from,hours\n{hours}"));
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    solids(&mut s, &[
        ("1U waste", "Pit", 10.0, "strip=S1, block=B1, seam=U, material=waste"),
        ("1L coal", "Pit", 10.0, "strip=S1, block=B1, seam=L, material=coal"),
        ("2U coal", "Pit", 10.0, "strip=S1, block=B2, seam=U, material=coal"),
        ("3U waste", "Pit", 10.0, "strip=S2, block=B1, seam=U, material=waste"),
        ("Loose", "Pit", 10.0, "strip=S9, block=B1, seam=U, material=waste"),
    ]);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    (s, id)
}

/// 70 blocks of 31,000 BCM at 1,000 BCM/h and an hour a day from 1 January 2027: one each 31 days, so 70 months have one. That's
/// more than can be told apart, so it goes by quarter: the first done 1 February at 0:00, the last on day 2,170, 10 December 2032.
#[test]
fn reporting_periods_too_many_to_tell_apart_go_by_the_next_coarser() {
    let mut s = session();
    let names: Vec<String> = (1..=70).map(|n| format!("B{n:02}")).collect();
    let t = import(&mut s, "Reserves", &format!("Strip,Block,waste (bcm)\n{}", names.iter().map(|n| format!("S1,{n},31000\n")).collect::<String>()));
    levels(&mut s, t, &["Strip", "Block"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,1\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    let attributes: Vec<String> = names.iter().map(|n| format!("strip=S1, block={n}")).collect();
    let made: Vec<_> = names.iter().zip(&attributes).map(|(n, a)| (n.as_str(), "Pit", 10.0, a.as_str())).collect();
    solids(&mut s, &made);
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let by = ColourBy::Run { schedule: id, what: RunField::Period, level: String::new(), date: String::new() };
    assert_eq!(read(&s, &by, &["B01", "B70"]), ["2027 Q1", "2032 Q4"]);
    assert_eq!(solid_values(s.setups(), s.project(), &by).unwrap().1.said, ["Base is dug over more than 60 months, so it's coloured by quarter"]);
}

const IN_BLOCKS: [&str; 5] = ["1U waste", "1L coal", "2U coal", "3U waste", "Loose"];

fn left_at(schedule: ObjectId, date: &str) -> ColourBy {
    ColourBy::Run { schedule, what: RunField::RatioLeft, level: String::new(), date: date.into() }
}

/// Each block's waste left over its coal left, to a thousandth. Infinity reads blank here: the legend has it, below.
#[test]
fn the_strip_ratio_left_at_a_date_is_of_what_isnt_dug_yet() {
    let (s, id) = coal_under_waste("Site,2027-01-01,24\n");
    let dug = ColourBy::Run { schedule: id, what: RunField::DateDug, level: String::new(), date: String::new() };
    assert_eq!(read(&s, &dug, &IN_BLOCKS), ["2027-01-02", "2027-01-05", "2027-01-04", "2027-01-05", ""], "at 30, 110, 90 and 120 h");
    let at = |date: &str| read(&s, &left_at(id, date), &IN_BLOCKS);
    assert_eq!(at(""), ["6", "6", "4", "", ""], "before anything is dug: 60,000 over 10,000, and 40,000 over 10,000");
    assert_eq!(at("2027-01-02"), ["6", "6", "2.2", "", ""], "at 48 h: seam L's 30,000 over 5,000 in block 1, 22,000 over 10,000 in block 2");
    assert_eq!(at("2027-01-03"), ["5.6", "5.6", "0", "", ""], "at 72 h: 28,000 over 5,000, and no waste over block 2's last 9,000 t");
    assert_eq!(at("2027-01-05 12:00"), ["0", "0", "", "", ""], "at 108 h: 1,000 t of block 1 left, and block 2 dug out");
    assert_eq!(at("2027-01-09"), ["", "", "", "", ""], "past the end, all dug");
    let refused = |date: &str| solid_values(s.setups(), s.project(), &left_at(id, date)).unwrap_err();
    assert!(refused("March").contains("isn't a date like 2027-03-31"));
    assert!(refused("2026-12-01").contains("before the schedule starts, 2027-01-01"));
}

/// Six operating hours on the first day and 24 after: seam U's waste, 30 operating hours, has a fifth dug by midnight, not the half its 48
/// clock hours would say.
#[test]
fn a_task_under_way_counts_by_its_diggers_hours() {
    let (s, id) = coal_under_waste("Site,2027-01-01,6\nSite,2027-01-02,24\n");
    assert_eq!(read(&s, &left_at(id, "2027-01-01"), &IN_BLOCKS[..1]), ["5.4"], "54,000 BCM over 10,000 t");
}

#[test]
fn waste_with_no_coal_left_is_a_row_of_its_own() {
    let (mut s, id) = coal_under_waste("Site,2027-01-01,24\n");
    s.set_colouring(all(left_at(id, "2027-01-02"))).unwrap();
    s.set_legend(FieldLegend { cuts: vec![3.0], ..FieldLegend::new("Strip ratio left") }).unwrap();
    let c = s.solid_colours();
    let l = legend(&c, "Strip ratio left");
    let said = |l: &LegendView| -> Vec<(String, usize)> { l.rows.iter().map(|r| (r.label.clone(), r.solids)).collect() };
    let want = [("Under 3", 1), ("3 and over", 2), ("No coal left", 1), ("No value", 1)].map(|(w, n)| (w.to_string(), n));
    assert_eq!((l.kind, l.unit.as_str(), said(l)), (LegendKind::Numbers, "bcm/t", want.to_vec()));
    assert_eq!(on(&s, &c, "3U waste").key, RowKey::Word("No coal left".into()));
    let chart = l.chart.clone().unwrap();
    assert_eq!((chart.low, chart.high), (2.2, 6.0), "the chart is of the numbers");

    // Its row is coloured and hidden as any other is.
    s.set_legend(FieldLegend { cuts: vec![3.0], words: [("No coal left".to_string(), [1, 2, 3])].into(), ..FieldLegend::new("Strip ratio left") }).unwrap();
    s.set_hidden_rows(vec![HiddenRow { field: "Strip ratio left".into(), row: RowKey::Word("No coal left".into()) }]);
    let c = s.solid_colours();
    assert_eq!((on(&s, &c, "3U waste").colour, on(&s, &c, "3U waste").hidden), (Some([1, 2, 3]), true));
    s.set_hidden_rows(vec![]);
    s.set_legend(FieldLegend { read_as: Some(ReadAs::Words), ..FieldLegend::new("Strip ratio left") }).unwrap();
    let c = s.solid_colours();
    assert_eq!(on(&s, &c, "3U waste").label, "No coal left", "a colour each");

    // With coal left everywhere there's waste there's no such row, and a date that isn't one is said on the same legend.
    s.set_legend(FieldLegend::new("Strip ratio left")).unwrap();
    s.set_colouring(all(left_at(id, "2027-01-09"))).unwrap();
    assert!(!legend(&s.solid_colours(), "Strip ratio left").rows.iter().any(|r| r.label == "No coal left"));
    s.set_colouring(all(left_at(id, "soon"))).unwrap();
    let c = s.solid_colours();
    assert!(c.said[0].contains("isn't a date") && legend(&c, "Strip ratio left").rows.len() == 1);
}

/// A table whose last level is the block: each row is one, and neither a ratio nor a field added up by block is the whole strip's.
#[test]
fn a_table_of_blocks_has_a_ratio_a_block() {
    let mut s = session();
    let t = import(&mut s, "Reserves", "Strip,Block,waste (bcm),coal (t)\nS1,B1,60000,10000\nS1,B2,40000,10000\n");
    levels(&mut s, t, &["Strip", "Block"]);
    solids(&mut s, &[("B1", "Pit", 10.0, "strip=S1, block=B1"), ("B2", "Pit", 10.0, "strip=S1, block=B2")]);
    let processes = import(&mut s, "Processes", "process,field,order,digs\nPrestrip,waste,1,yes\nCoal,coal,2,yes\n");
    let rates = import(&mut s, "Rates", "unit,process,rate\nEX1,Prestrip,1000\nLD1,Coal,500\n");
    let equipment = import(&mut s, "Equipment", "unit,calendar\nEX1,Site\nLD1,Site\n");
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    assert_eq!(read(&s, &left_at(id, ""), &["B1", "B2"]), ["6", "4"]);
    assert_eq!(read(&s, &ColourBy::Field { table: t, column: "waste".into(), block: true }, &["B1", "B2"]), ["60000", "40000"]);
}

/// Volumes are kept between asks, and never past a solid that changes, comes or goes, or an undo of it.
#[test]
fn a_kept_volume_goes_when_a_solid_changes() {
    let mut s = blocks();
    let total = |s: &mut Session| s.solid_colours().legends.iter().flat_map(|l| &l.rows).map(|r| r.bcm).sum::<f64>();
    let is = |got: f64, want: f64| assert!((got - want).abs() < 1e-3, "{got} BCM, not {want}");
    is(total(&mut s), 9_000.0);
    is(total(&mut s), 9_000.0);
    solids(&mut s, &[("New", "Blocks", 20.0, "strip=S1, block=B3, material=coal")]);
    is(total(&mut s), 11_000.0);
    let gone = named(&s, "B2 waste");
    s.run("object.delete", json!({ "object": gone })).unwrap();
    is(total(&mut s), 6_000.0);
    s.undo().unwrap();
    is(total(&mut s), 11_000.0);
}

/// Timing, run by hand in release: the large made-up mine's 140,220 solids coloured by each kind of thing.
#[test]
#[ignore = "timing"]
fn time_a_recolour_of_a_large_mine() {
    use std::time::Instant;
    let mut s = session();
    let (strips, blocks, seams) = (285, 41, 12);
    let mut csv = String::from("Strip,Block,Seam,ash (%),waste (bcm),coal (t)\n");
    let mut made: Vec<(String, String, f64, String)> = Vec::new();
    for strip in 1..=strips {
        for b in 1..=blocks {
            for seam in 1..=seams {
                // Coal under every sixth seam, for a strip ratio.
                let coal = if seam % 6 == 0 { "9000" } else { "" };
                csv.push_str(&format!("S{strip},B{b},M{seam},{}.5,5000,{coal}\n", 5 + (strip * 7 + b * 3 + seam) % 30));
                made.push((format!("S{strip}_B{b}_M{seam}"), "Blocks".into(), 10.0, format!("strip=S{strip}, block=B{b}, seam=M{seam}, material=waste, ash={}.5", 5 + (strip + b) % 30)));
            }
        }
    }
    s.run("test.solids", json!(made)).unwrap();
    let t = import(&mut s, "Reserves", &csv);
    levels(&mut s, t, &["Strip", "Block", "Seam"]);
    let processes = import(&mut s, "Processes", "process,field,order,digs\nWaste dig,waste,1,yes\nCoal,coal,2,yes\n");
    let units: Vec<String> = (1..=8).map(|u| format!("EX{u}")).collect();
    let rates = import(&mut s, "Rates", &format!("unit,process,rate\n{}", units.iter().map(|u| format!("{u},Waste dig,2000\n{u},Coal,2000\n")).collect::<String>()));
    let equipment = import(&mut s, "Equipment", &format!("unit,calendar\n{}", units.iter().map(|u| format!("{u},Site\n")).collect::<String>()));
    let calendars = import(&mut s, "Calendars", "calendar,from,hours\nSite,2027-01-01,24\n");
    s.run("schedule.new", json!({ "name": "Base", "table": t, "processes": processes, "rates": rates, "equipment": equipment, "calendars": calendars })).unwrap();
    let id = named(&s, "Base");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    println!("{} solids", made.len());
    let run = |what| ColourBy::Run { schedule: id, what, level: String::new(), date: String::new() };
    for (said, by) in [("seam on the solid", attribute("seam")), ("ash on the solid", attribute("ash")), ("ash in the table", field(t, "ash")), ("waste by block", ColourBy::Field { table: t, column: "waste".into(), block: true }), ("digger", run(RunField::Digger)), ("date dug", run(RunField::DateDug)), ("state", run(RunField::State)), ("period", run(RunField::Period)), ("strip ratio left", left_at(id, "2027-03-31"))] {
        s.set_colouring(all(by)).unwrap();
        for turn in ["first", "again"] {
            let at = Instant::now();
            let c = s.solid_colours();
            println!("{said}, {turn}: {} ms, {} rows, {:?}", at.elapsed().as_millis(), c.legends[0].rows.len(), c.said);
        }
    }
    s.set_hidden_rows(vec![HiddenRow { field: "Reporting period".into(), row: RowKey::Word("2027-01".into()) }]);
    let at = Instant::now();
    s.set_colouring(all(run(RunField::Period))).unwrap();
    println!("set with a row hidden: {} ms, {} hidden", at.elapsed().as_millis(), s.project().off_legend().len());
}

/// The chart of B1's 1,000 BCM at 9 %, B2's 3,000 at 13 %: the first bar and the last, in BCM; and in tonnes where a table has them.
#[test]
fn a_legend_says_its_spread_and_which_line_its_for() {
    let mut s = blocks();
    let on = Some(layer(&s, "Blocks"));
    s.set_colouring(vec![ColourRule { on: None, material: None, by: Some(attribute("strip")) }, ColourRule { on, material: Some(Material::Coal), by: Some(attribute("ash")) }]).unwrap();
    // Two whole numbers are names till they're cut.
    s.set_legend(FieldLegend { cuts: vec![10.0], ..FieldLegend::new("ash") }).unwrap();
    let c = s.solid_colours();
    assert_eq!((legend(&c, "strip").rules.as_slice(), legend(&c, "ash").rules.as_slice()), (&[0][..], &[1][..]));
    assert!(legend(&c, "strip").chart.is_none(), "names have no spread");
    let chart = legend(&c, "ash").chart.clone().unwrap();
    assert_eq!((chart.low, chart.high, chart.tonnes), (9.0, 13.0, false));
    let filled: Vec<(usize, f64)> = chart.bars.iter().enumerate().filter(|(_, x)| **x > 0.0).map(|(k, x)| (k, (x * 1e3).round() / 1e3)).collect();
    assert_eq!(filled, [(0, 1_000.0), (chart.bars.len() - 1, 3_000.0)]);

    let t = import(&mut s, "Reserves", "Strip,Block,coal\\ash (%),coal\\tonnes (t)\nS1,B1,9,1400\nS1,B2,13,4200\n");
    levels(&mut s, t, &["Strip", "Block"]);
    s.set_colouring(all(field(t, "coal\\ash"))).unwrap();
    let chart = legend(&s.solid_colours(), "ash").chart.clone().unwrap();
    assert!(chart.tonnes && (chart.bars[0] - 1_400.0).abs() < 1e-3 && (chart.bars.iter().sum::<f64>() - 5_600.0).abs() < 1e-3);
}

/// Everything there is to colour by is read back for the solids it says it's for, and says what it holds.
#[test]
fn what_can_be_coloured_by_is_listed_by_where_its_from() {
    let mut s = blocks();
    assert!(colour_choices(s.setups(), session().project()).groups.is_empty(), "no solids, nothing to colour");
    let t = import(&mut s, "Reserves", "Strip,Block,ash (%),empty (t)\nS1,B1,9,\nS1,B2,13.25,\n");
    levels(&mut s, t, &["Strip", "Block"]);
    import(&mut s, "Rosters", "crew,people\nA,12\n");
    let c = colour_choices(s.setups(), s.project());
    assert!(c.coal_and_waste);
    let said = |title: &str| -> Vec<(String, String)> { c.groups.iter().find(|g| g.title == title).unwrap_or_else(|| panic!("no {title}")).choices.iter().map(|c| (c.label.clone(), c.note.clone())).collect() };
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(said("On the solids"), [pair("material", "2 names"), pair("strip", "1 name"), pair("block", "2 names"), pair("ash", "9 to 13"), pair("Volume", "BCM"), pair("Lowest RL", "m"), pair("Highest RL", "m")]);
    assert_eq!(said("Reserves"), [pair("Strip", "1 name"), pair("Block", "2 names"), pair("ash", "9 to 13.25 %")], "an empty field isn't listed");
    assert_eq!(c.groups.len(), 2, "a table with none of the solids' levels isn't either");
}

/// A scenario lists what its last run kept: a dump's levels where it tipped, no trucks where it had none.
#[test]
fn a_scenario_lists_what_its_last_run_kept() {
    let (mut s, id) = dug();
    let has = |s: &Session| -> Vec<String> { colour_choices(s.setups(), s.project()).groups.into_iter().filter(|g| g.title == "Base, scenario").flat_map(|g| g.choices).map(|c| c.label).collect() };
    assert!(has(&s).is_empty(), "not run, nothing to say");
    s.run("schedule.run", json!({ "schedule": id })).unwrap();
    let after = has(&s);
    for label in ["Digger", "Date dug", "State", "Dump it went to", "Dump lift it went to", "Strip the waste came from"] {
        assert!(after.iter().any(|l| l == label), "no {label} in {after:?}");
    }
    assert!(!after.iter().any(|l| l.contains("Truck") || l.contains("Cost") || l.contains("ratio")), "it has no trucks, costs or coal: {after:?}");
    let (s, _) = coal_under_waste("Site,2027-01-01,24\n");
    assert!(has(&s).iter().any(|l| l == "Strip ratio left at a date"), "{:?}", has(&s));
    for c in colour_choices(s.setups(), s.project()).groups.into_iter().flat_map(|g| g.choices) {
        assert!(solid_values(s.setups(), s.project(), &c.by).is_ok(), "{} can't be read", c.label);
    }
}
