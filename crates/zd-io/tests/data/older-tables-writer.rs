//! Writes a small synthetic project with tables in the forms the build before the table model wrote (PR #288,
//! commit 2ac2c63): a `setup`, `add_up` on columns, `adds` on calculated columns, no levels. Run once, by that build's
//! own writer, to make the file the migration step of decision 0129 is tested on.

use std::collections::BTreeMap;
use std::sync::Arc;

use zd_core::{Attributes, BlockPick, Body, CalcAddUp, CalculatedColumn, Change, FieldSource, InputMap, LayerId, ObjectId, ParameterTable, Polyline, Project, RunId, Table, TableColumn, TableInput, TableSetup};
use zd_io::{ProjectStore, Snapshot, ZdpStore};
use zd_reserves::AddUp;

fn text(name: &str, words: &[&str]) -> TableColumn {
    TableColumn::text(name, words.iter().map(|w| Some(w.to_string())).collect())
}

fn number(name: &str, unit: &str, add_up: Option<AddUp>, values: &[f64]) -> TableColumn {
    let mut c = TableColumn::number(name, unit, values.iter().map(|v| Some(*v)).collect());
    c.add_up = add_up;
    c
}

fn calculated(name: &str, adds: CalcAddUp) -> CalculatedColumn {
    CalculatedColumn { name: name.into(), unit: String::new(), script: format!("def formula(row):\n    row.{name} = 1\n"), adds, parameters: Vec::new(), scripts: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new() }
}

fn mass(density: &str) -> Option<AddUp> {
    Some(AddUp::Mass { density: density.into() })
}

fn base() -> Table {
    let six = [100.0, 200.0, 300.0, 400.0, 500.0, 600.0];
    let columns = vec![
        text("case", &["Base"; 6]),
        text("pit", &["Pit"; 6]),
        text("strip", &["10", "10", "2", "2", "1", "1"]),
        text("block", &["B1", "B1", "B10", "B10", "B2", "B2"]),
        text("seam", &["U", "L", "U", "L", "M", "U"]),
        text("bench", &["100", "above 100", "90", "below 90", "100", "90"]),
        text("comment", &["a", "b", "c", "d", "e", "f"]).entered(),
        number("Insitu\\Coal\\volume", "m3", Some(AddUp::Sum), &six),
        number("Insitu\\Coal\\tonnes", "t", Some(AddUp::Sum), &[140.0, 280.0, 420.0, 560.0, 700.0, 840.0]),
        number("ROM\\Coal\\tonnes", "t", Some(AddUp::Sum), &[130.0, 260.0, 390.0, 520.0, 650.0, 780.0]),
        number("Insitu\\Coal\\rd", "t/m3", Some(AddUp::Volume), &[1.4; 6]),
        number("Insitu\\Coal\\ash", "%", mass("rd"), &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0]),
        number("Insitu\\Coal\\ash_x", "%", mass("rd_is"), &[11.0; 6]),
        number("Insitu\\Coal\\cv", "MJ/kg", mass("density"), &[25.0; 6]),
        number("Product\\tonnes", "t", Some(AddUp::Sum), &[90.0; 6]),
        number("Insitu\\Coal\\thickness", "m", Some(AddUp::Max), &[2.0, 3.0, 2.5, 3.5, 1.0, 2.0]),
        number("Insitu\\Coal\\cutoff", "%", Some(AddUp::Min), &[35.0; 6]),
        number("Insitu\\strip_ratio", "m3/t", Some(AddUp::Ratio { of: "Waste\\volume".into(), per: "Coal\\tonnes".into() }), &[5.0; 6]),
        number("Imported\\grade", "", None, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
    ];
    let calculated = vec![
        calculated("worked_again", CalcAddUp::FromInputs),
        calculated("summed", CalcAddUp::Sum),
        calculated("largest", CalcAddUp::Max),
        calculated("smallest", CalcAddUp::Min),
        calculated("weighted", CalcAddUp::WeightedBy { column: "Insitu\\Coal\\volume".into() }),
    ];
    let setup = TableSetup {
        dataflow: ObjectId::from_u128(1),
        add_ons: Some(vec![ObjectId::from_u128(2)]),
        tables: Some(vec![ObjectId::from_u128(3)]),
        blocks: BlockPick { layers: vec![LayerId::from_u128(7)], filter: BTreeMap::from([("strip".to_string(), "1-10".to_string())]), ids: Vec::new() },
        model: Some(ObjectId::from_u128(4)),
        stack: vec!["U".into(), "L".into(), "M".into()],
        parameters: Some(ParameterTable::default()),
        sources: BTreeMap::from([("dip".to_string(), FieldSource::Parameter { column: "design_dip".into() })]),
        input: None,
    };
    Table { columns, calculated, setup: Some(setup), objects: false }
}

/// A table filled from another table's rows: its setup reads a table, and picks no blocks.
fn from_a_table() -> Table {
    let setup = TableSetup {
        dataflow: ObjectId::from_u128(1),
        add_ons: None,
        tables: None,
        blocks: BlockPick::default(),
        model: None,
        stack: Vec::new(),
        parameters: None,
        sources: BTreeMap::new(),
        input: Some(TableInput { table: ObjectId::from_u128(9), map: InputMap { volume: "vol".into(), thickness: None, area: None, columns: BTreeMap::from([("seam".to_string(), "Seam_Name".to_string())]), order: None } }),
    };
    Table { columns: vec![text("seam", &["A", "B"]), number("Insitu\\Coal\\volume", "m3", Some(AddUp::Sum), &[10.0, 20.0])], calculated: Vec::new(), setup: Some(setup), objects: false }
}

/// No setup, and two rows of one name.
fn twins() -> Table {
    Table { columns: vec![text("strip", &["1", "1", "2"]), text("block", &["B1", "B1", "B2"]), number("volume", "m3", Some(AddUp::Sum), &[1.0, 2.0, 3.0])], calculated: Vec::new(), setup: None, objects: false }
}

/// Headers and no rows.
fn empty() -> Table {
    Table { columns: vec![text("strip", &[]), number("rd", "t/m3", Some(AddUp::Volume), &[])], calculated: Vec::new(), setup: None, objects: false }
}

/// The Objects table's own: no rows, only calculated columns.
fn objects() -> Table {
    Table { columns: Vec::new(), calculated: vec![calculated("length_km", CalcAddUp::Sum)], setup: None, objects: true }
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder to write into"));
    std::fs::create_dir_all(&out).unwrap();
    let create = |name: &str, body: Body| Change::Create { name: name.into(), layer: "results".into(), attributes: Attributes::new(), body };
    let table = |t: Table| Body::Table(Arc::new(t));
    let mut project = Project::new();
    project
        .apply(
            RunId::new(),
            vec![
                create("toe", Body::String(Polyline { vertices: vec![[650_000.125, 7_450_000.875, 212.5], [650_033.5, 7_450_001.0, 213.0]], closed: false })),
                create("Base", table(base())),
                create("From a table", table(from_a_table())),
                create("Twins", table(twins())),
                create("Empty", table(empty())),
                create("Objects", table(objects())),
            ],
        )
        .unwrap();
    let file = out.join("older-tables.zdp");
    let _ = std::fs::remove_file(&file);
    ZdpStore::create(&file).save(&Snapshot::of(&project), "[]", true).unwrap();
    let folder = out.join("older-tables.zdproj");
    let _ = std::fs::remove_dir_all(&folder);
    ProjectStore::create(&folder).unwrap().save(&project, "[]").unwrap();
    println!("wrote {} and {}", file.display(), folder.display());
}
