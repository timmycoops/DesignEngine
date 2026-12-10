//! A table's own lists (decision 0117, the Build Plan's "Build a table plan", workstream 1): its inputs, where its nodes
//! come from, and its steps, what Run does to them, in order. A table may have neither: an empty table is a table.
//!
//! Before 0117 a table held one `setup`, a reserves run's settings. It is read into the lists here, its blocks an input and
//! its dataflow and row dataflows steps, and [`Table::setup`] still gives it back from them for whatever reads a reserves
//! table's settings as one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::table::{BlockPick, RowDataflow, TableInput, TableSetup, TakenFrom};
use crate::{FieldRule, FieldSource, LayerId, ObjectId, ParameterTable, Table};

/// Where a table's nodes come from (decision 0117, decision 6). Each node keeps where it came from; only nodes from
/// solids are volumes of record (engine rule 9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TableIn {
    /// Solids taken in (decision 0110): copied or moved onto the table's own layer and picked there.
    Solids(SolidsIn),
    /// The rows of another table of the project, read as the pieces through a mapping (decision 0099, workstream 9).
    Table(TableInput),
    /// A CSV file read in (decision 0099, workstream 9): its rows are the table's Source columns.
    Csv(CsvIn),
    /// Nodes typed in, kept by their key (decision 0117, decision 6).
    ByHand,
}

/// The column that says which input each row came from (decision 0117, decision 6), where rows come from inputs.
pub const INPUT_COLUMN: &str = "input";

impl TableIn {
    /// The words its rows carry in the `input` column: `solids`, the CSV's name, `by hand`, `table`.
    pub fn label(&self) -> String {
        match self {
            TableIn::Solids(_) => "solids".into(),
            TableIn::Table(_) => "table".into(),
            TableIn::Csv(c) if !c.name.is_empty() => c.name.clone(),
            TableIn::Csv(c) => std::path::Path::new(&c.file).file_stem().map_or_else(|| "csv".to_string(), |s| s.to_string_lossy().to_string()),
            TableIn::ByHand => "by hand".into(),
        }
    }

    /// Which of its columns fills each level whose name it doesn't share (decision 0118): level, column. Other levels
    /// are filled by the column of their name, case ignored.
    pub fn level_picks(&self) -> Option<&BTreeMap<String, String>> {
        match self {
            TableIn::Solids(s) => Some(&s.levels),
            TableIn::Csv(c) => Some(&c.levels),
            _ => None,
        }
    }

    /// Its picks to change, where it takes them (solids and a CSV).
    pub fn level_picks_mut(&mut self) -> Option<&mut BTreeMap<String, String>> {
        match self {
            TableIn::Solids(s) => Some(&mut s.levels),
            TableIn::Csv(c) => Some(&mut c.levels),
            _ => None,
        }
    }

    /// The kind in a planner's words.
    pub fn kind_words(&self) -> &'static str {
        match self {
            TableIn::Solids(_) => "solids",
            TableIn::Table(_) => "another table",
            TableIn::Csv(_) => "a CSV",
            TableIn::ByHand => "rows by hand",
        }
    }
}

/// Solids taken into a table (decision 0110): the pick, the table's own layer it reads alone, and where they came from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolidsIn {
    pub blocks: BlockPick,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_layer: Option<LayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_from: Option<TakenFrom>,
    /// Which of its attributes fills each level whose name it doesn't share (decision 0118): level, attribute.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, String>,
}

/// A CSV read into a table: the file, when, and the columns it gave.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CsvIn {
    /// The file read; empty where the text was given rather than a file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// What its rows say in the `input` column: the file's name unless given, unique on the table.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// When it was read, as the run log writes times (milliseconds since 1970, UTC).
    #[serde(default)]
    pub read_unix_ms: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// Which of its columns fills each level whose name it doesn't share (decision 0118): level, column. An input read
    /// through a mapping (decision 0124) has none: its mapping says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, String>,
    /// How it was read (decision 0124): what each of its columns became, kept so Refresh reads it the same way. None for
    /// an input read before 0124, which fills its levels by name and by its picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<CsvMapping>,
}

/// How a CSV is read into a table (decision 0124): what each of its columns becomes, the levels top down, and a word for
/// a level the file has no column for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CsvMapping {
    /// A column of the file each, by its name (its header without the unit in brackets).
    #[serde(default)]
    pub columns: Vec<CsvColumnAs>,
    /// The levels the file fills, top down. Into a table with levels, theirs keep their order and a new one goes after
    /// the one above it here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<String>,
    /// Level, the one word every row of the file gets for it (`Pit A`), where no column fills it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
}

/// One of a CSV's columns, and what it becomes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CsvColumnAs {
    pub column: String,
    #[serde(flatten)]
    pub becomes: ColumnAs,
}

/// What a CSV's column becomes (decision 0124, decision 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "as", rename_all = "snake_case")]
pub enum ColumnAs {
    /// A level of the table: its words are the level's positions.
    Level { level: String },
    /// A field: its name (its folders in it, `Imported\Coal\volume`), unit and how it adds up; words where `words` or
    /// where any filled cell isn't a number.
    Field {
        name: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        unit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<FieldRule>,
        #[serde(default, skip_serializing_if = "is_false")]
        words: bool,
    },
    /// The row's name: read into `name`, each node's name and what entered values are kept by.
    RowName,
    /// Not read, not stored.
    LeaveOut,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// What Run does to a table, a step at a time in order (decision 0117, decision 7). None are needed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunStep {
    /// Seam grids sampled into each of the table's solids (`solid.interrogate`, decision 0061).
    Interrogate(InterrogateStep),
    /// The reserves dataflow: the rows made from the pieces. At most one.
    Reserves(ReservesStep),
    /// A dataflow on the table's rows (Reserves case plan, decision 2), after the reserves dataflow.
    Rows(RowDataflow),
    /// A table script putting its columns on the table (decision 0099, decision 7).
    Script(ScriptStep),
}

impl RunStep {
    /// The kind in a planner's words, for what a refusal or a note says.
    pub fn kind_words(&self) -> &'static str {
        match self {
            RunStep::Interrogate(_) => "Interrogate",
            RunStep::Reserves(_) => "the reserves dataflow",
            RunStep::Rows(_) => "a row dataflow",
            RunStep::Script(_) => "a script",
        }
    }
}

/// Interrogate as a step: the seam model, and what `solid.interrogate` reads beside it, its defaults where not given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterrogateStep {
    pub model: ObjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam_attribute: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weights: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
}

/// The reserves dataflow as a step (Table setup plan, decisions 1 to 4): the dataflow, its add-ons and settings tables,
/// where its fields come from, the seam model or stack that orders each column, and the table's own parameter rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReservesStep {
    pub dataflow: ObjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_ons: Option<Vec<ObjectId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<ObjectId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<ParameterTable>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, FieldSource>,
}

/// A table script as a step: the script, and the parameter tables `p` reads, first first. Its columns go on the table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptStep {
    pub script: ObjectId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<ObjectId>,
}

/// The inputs and steps a setup saved before 0117 makes (decision 12): its blocks or the table it reads an input, its
/// dataflow a reserves step, its row dataflows steps after it, in their order.
pub fn lists_of(setup: &TableSetup) -> (Vec<TableIn>, Vec<RunStep>) {
    let mut inputs = Vec::new();
    let solids = SolidsIn { blocks: setup.blocks.clone(), own_layer: setup.own_layer, taken_from: setup.taken_from.clone(), levels: BTreeMap::new() };
    if setup.input.is_none() || solids != SolidsIn::default() {
        inputs.push(TableIn::Solids(solids));
    }
    if let Some(input) = &setup.input {
        inputs.push(TableIn::Table(input.clone()));
    }
    let mut steps = vec![RunStep::Reserves(ReservesStep {
        dataflow: setup.dataflow,
        add_ons: setup.add_ons.clone(),
        tables: setup.tables.clone(),
        model: setup.model,
        stack: setup.stack.clone(),
        parameters: setup.parameters.clone(),
        sources: setup.sources.clone(),
    })];
    steps.extend(setup.row_dataflows.iter().cloned().map(RunStep::Rows));
    (inputs, steps)
}

impl Table {
    /// Its reserves dataflow step, if it has one.
    pub fn reserves_step(&self) -> Option<&ReservesStep> {
        self.steps.iter().find_map(|s| match s {
            RunStep::Reserves(r) => Some(r),
            _ => None,
        })
    }

    /// Its reserves dataflow step, to change in place.
    pub fn reserves_step_mut(&mut self) -> Option<&mut ReservesStep> {
        self.steps.iter_mut().find_map(|s| match s {
            RunStep::Reserves(r) => Some(r),
            _ => None,
        })
    }

    /// Its solids input, to change in place.
    pub fn solids_in_mut(&mut self) -> Option<&mut SolidsIn> {
        self.inputs.iter_mut().find_map(|i| match i {
            TableIn::Solids(s) => Some(s),
            _ => None,
        })
    }

    /// Its solids input, if it took solids in.
    pub fn solids_in(&self) -> Option<&SolidsIn> {
        self.inputs.iter().find_map(|i| match i {
            TableIn::Solids(s) => Some(s),
            _ => None,
        })
    }

    /// The layer of its own its solids are on (decision 0110), if it has one.
    pub fn own_layer(&self) -> Option<LayerId> {
        self.solids_in().and_then(|s| s.own_layer)
    }

    /// Whether a reserves run fills it: it has a reserves dataflow step.
    pub fn has_setup(&self) -> bool {
        self.reserves_step().is_some()
    }

    /// Its reserves dataflow, its pieces and its row dataflows as one setup (Table setup plan, decision 1), as a reserves
    /// run reads them: none without a reserves dataflow step. The row dataflows are the row steps after it, in order.
    pub fn setup(&self) -> Option<TableSetup> {
        let at = self.steps.iter().position(|s| matches!(s, RunStep::Reserves(_)))?;
        let RunStep::Reserves(r) = &self.steps[at] else { return None };
        let solids = self.solids_in();
        let input = self.inputs.iter().find_map(|i| match i {
            TableIn::Table(t) => Some(t.clone()),
            _ => None,
        });
        let row_dataflows = self.steps[at + 1..]
            .iter()
            .filter_map(|s| match s {
                RunStep::Rows(row) => Some(row.clone()),
                _ => None,
            })
            .collect();
        Some(TableSetup {
            dataflow: r.dataflow,
            add_ons: r.add_ons.clone(),
            tables: r.tables.clone(),
            blocks: solids.map(|s| s.blocks.clone()).unwrap_or_default(),
            own_layer: solids.and_then(|s| s.own_layer),
            taken_from: solids.and_then(|s| s.taken_from.clone()),
            model: r.model,
            stack: r.stack.clone(),
            parameters: r.parameters.clone(),
            sources: r.sources.clone(),
            input,
            row_dataflows,
        })
    }

    /// Puts a setup into the lists (Table setup plan, decision 1): its blocks or table the solids or table input, its
    /// dataflow the reserves step and its row dataflows the row steps after it. A CSV input, Interrogate and script
    /// steps are kept where they were; the reserves step goes where it was, else after the last Interrogate.
    pub fn set_setup(&mut self, setup: TableSetup) {
        let (mut inputs, steps) = lists_of(&setup);
        // A setup says nothing of which attribute fills a level: the solids input keeps its picks.
        if let (Some(picks), Some(TableIn::Solids(s))) = (self.solids_in().map(|s| s.levels.clone()), inputs.first_mut()) {
            s.levels = picks;
        }
        let mut kept_in: Vec<TableIn> = self.inputs.drain(..).filter(|i| matches!(i, TableIn::Csv(_))).collect();
        let mut next_in = inputs;
        next_in.append(&mut kept_in);
        self.inputs = next_in;
        let at = self.steps.iter().position(|s| matches!(s, RunStep::Reserves(_) | RunStep::Rows(_)));
        let at = at.unwrap_or_else(|| self.steps.iter().rposition(|s| matches!(s, RunStep::Interrogate(_))).map_or(0, |i| i + 1));
        let before = self.steps[..at].iter().filter(|s| !matches!(s, RunStep::Reserves(_) | RunStep::Rows(_))).count();
        self.steps.retain(|s| !matches!(s, RunStep::Reserves(_) | RunStep::Rows(_)));
        let tail = self.steps.split_off(before);
        self.steps.extend(steps);
        self.steps.extend(tail);
    }
}

/// A table as saved: its lists, or before decision 0117 a setup, read into them.
#[derive(Deserialize)]
pub(crate) struct TableWire {
    columns: Vec<crate::TableColumn>,
    #[serde(default)]
    calculated: Vec<crate::CalculatedColumn>,
    #[serde(default)]
    setup: Option<TableSetup>,
    #[serde(default)]
    inputs: Vec<TableIn>,
    #[serde(default)]
    steps: Vec<RunStep>,
    #[serde(default)]
    levels: Vec<crate::TableLevel>,
    #[serde(default)]
    fraction_sets: Vec<crate::FractionSet>,
    #[serde(default)]
    objects: bool,
    #[serde(default)]
    ranges: Vec<crate::Range>,
    #[serde(default)]
    views: Vec<crate::TableView>,
    #[serde(default)]
    charts: Vec<crate::TableChart>,
    #[serde(default)]
    checks: Vec<crate::TableCheck>,
    #[serde(default)]
    moves: Vec<crate::TableMove>,
    #[serde(default)]
    ends: BTreeMap<String, BTreeMap<String, f64>>,
}

impl From<TableWire> for Table {
    fn from(w: TableWire) -> Table {
        let mut table = Table {
            columns: w.columns,
            calculated: w.calculated,
            inputs: w.inputs,
            steps: w.steps,
            levels: w.levels,
            fraction_sets: w.fraction_sets,
            objects: w.objects,
            ranges: w.ranges,
            views: w.views,
            charts: w.charts,
            checks: w.checks,
            moves: w.moves,
            ends: w.ends,
        };
        if let Some(setup) = w.setup
            && table.inputs.is_empty()
            && table.steps.is_empty()
        {
            table.set_setup(setup);
        }
        table
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(rows: usize) -> TableSetup {
        let row = |n: u8| RowDataflow { dataflow: ObjectId::from_u128(100 + n as u128), tables: None, range: BTreeMap::new() };
        TableSetup {
            dataflow: ObjectId::from_u128(1),
            add_ons: Some(vec![ObjectId::from_u128(2)]),
            tables: None,
            blocks: BlockPick { layers: vec![LayerId::from_u128(7)], ..BlockPick::default() },
            own_layer: Some(LayerId::from_u128(7)),
            taken_from: Some(TakenFrom { layers: vec![LayerId::from_u128(3)], filter: BTreeMap::new(), moved: false }),
            model: Some(ObjectId::from_u128(4)),
            stack: Vec::new(),
            parameters: None,
            sources: BTreeMap::new(),
            input: None,
            row_dataflows: (0..rows as u8).map(row).collect(),
        }
    }

    #[test]
    fn a_setup_saved_before_reads_into_the_lists_and_back_the_same() {
        let old = setup(2);
        let json = serde_json::json!({ "columns": [], "setup": old });
        let table: Table = serde_json::from_value(json).unwrap();
        assert_eq!(table.inputs.len(), 1);
        assert!(matches!(&table.inputs[0], TableIn::Solids(s) if s.own_layer == Some(LayerId::from_u128(7))));
        let kinds: Vec<&str> = table.steps.iter().map(RunStep::kind_words).collect();
        assert_eq!(kinds, ["the reserves dataflow", "a row dataflow", "a row dataflow"]);
        assert_eq!(table.setup(), Some(old));
        // Saved again, it's the lists, and no setup.
        let saved = serde_json::to_value(&table).unwrap();
        assert!(saved.get("setup").is_none(), "{saved}");
        assert_eq!(serde_json::from_value::<Table>(saved).unwrap(), table);
    }

    #[test]
    fn an_empty_table_has_no_setup() {
        let table = Table::default();
        assert_eq!(table.setup(), None);
        assert!(!table.has_setup());
        assert_eq!(serde_json::from_value::<Table>(serde_json::json!({ "columns": [] })).unwrap(), table);
    }

    #[test]
    fn a_setup_put_in_keeps_the_other_steps_where_they_were() {
        let interrogate = RunStep::Interrogate(InterrogateStep { model: ObjectId::from_u128(4), seam_attribute: None, variables: Vec::new(), weights: BTreeMap::new(), prefix: String::new() });
        let script = RunStep::Script(ScriptStep { script: ObjectId::from_u128(9), parameters: Vec::new() });
        let csv = TableIn::Csv(CsvIn { file: "extra.csv".into(), name: String::new(), read_unix_ms: 1, columns: vec!["a".into()], levels: BTreeMap::new(), mapping: None });
        let mut table = Table { inputs: vec![csv.clone()], steps: vec![interrogate.clone(), script.clone()], ..Table::default() };
        // No reserves step yet: it goes after Interrogate, before the script.
        table.set_setup(setup(1));
        let kinds: Vec<&str> = table.steps.iter().map(RunStep::kind_words).collect();
        assert_eq!(kinds, ["Interrogate", "the reserves dataflow", "a row dataflow", "a script"]);
        assert_eq!(table.inputs.len(), 2);
        assert_eq!(table.inputs[1], csv);
        // Put in again with no row dataflows: the old ones go, the rest stay.
        table.set_setup(setup(0));
        let kinds: Vec<&str> = table.steps.iter().map(RunStep::kind_words).collect();
        assert_eq!(kinds, ["Interrogate", "the reserves dataflow", "a script"]);
        assert_eq!(table.setup(), Some(setup(0)));
    }
}
