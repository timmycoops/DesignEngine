//! A table of results (decision 0072): what a dataflow run makes, a table a case, kept in the project as Parquet. Each
//! column is numbers or words with its unit; an empty cell is a value that isn't there, never a zero. The workflow's HTML
//! report reads these, so a metric a step adds reaches the report as a new column.

use serde::{Deserialize, Serialize};
use crate::table_model::{Basis, FieldRule, FractionSet, TableLevel};

/// A column's values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "values", rename_all = "snake_case")]
pub enum ColumnValues {
    Number(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
}

impl ColumnValues {
    pub fn len(&self) -> usize {
        match self {
            ColumnValues::Number(v) => v.len(),
            ColumnValues::Text(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What made a column (Tables and scripts plan, decision 2): a run, which replaces it when it runs again; or a person,
/// typed or imported, kept by each row's key when the run runs again (`docs/decisions/0099-tables-and-scripts.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnKind {
    #[default]
    Written,
    Entered,
    /// From the table's input (Table model, decision 8): a solid's volume and attributes, a CSV's column, an interrogated
    /// quality. Kept as a run writes it.
    Source,
    /// Worked out from the row when shown (decision 6): a table's grid says a calculated column is one. A column of
    /// values is never calculated; its script is a [`CalculatedColumn`].
    Calculated,
}

impl ColumnKind {
    /// Made by a run: written by a step, or from its input (Source). A run replaces it; a person never types over it.
    pub fn is_written(&self) -> bool {
        matches!(self, ColumnKind::Written | ColumnKind::Source)
    }

    /// Written by a step: the kind a column has unless it says otherwise.
    pub fn is_plain_written(&self) -> bool {
        *self == ColumnKind::Written
    }
}

/// One column: its name, its unit, how it splits and adds, its basis, what made it, and its values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableColumn {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// How the field splits and adds (Table model, decision 3), so a report totals a new metric right without knowing
    /// it; none for a label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<FieldRule>,
    /// The basis a tonnage or quality is on (decision 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// Written by a run, or entered by a person. Named `made` in JSON: `kind` is the values' own tag (numbers or words).
    #[serde(rename = "made", default, skip_serializing_if = "ColumnKind::is_plain_written")]
    pub kind: ColumnKind,
    #[serde(flatten)]
    pub values: ColumnValues,
}

impl TableColumn {
    /// A written column of either kind of values.
    pub fn new(name: &str, unit: &str, values: ColumnValues) -> Self {
        TableColumn { name: name.to_string(), unit: unit.to_string(), rule: None, basis: None, kind: ColumnKind::Written, values }
    }

    pub fn number(name: &str, unit: &str, values: Vec<Option<f64>>) -> Self {
        TableColumn { name: name.to_string(), unit: unit.to_string(), rule: None, basis: None, kind: ColumnKind::Written, values: ColumnValues::Number(values) }
    }

    /// A number column that adds up by a rule (a field's rule, or the column engine's, converted).
    pub fn adding(name: &str, unit: &str, rule: impl Into<FieldRule>, values: Vec<Option<f64>>) -> Self {
        TableColumn { name: name.to_string(), unit: unit.to_string(), rule: Some(rule.into()), basis: None, kind: ColumnKind::Written, values: ColumnValues::Number(values) }
    }

    pub fn text(name: &str, values: Vec<Option<String>>) -> Self {
        TableColumn { name: name.to_string(), unit: String::new(), rule: None, basis: None, kind: ColumnKind::Written, values: ColumnValues::Text(values) }
    }

    /// The column on a basis.
    pub fn on(mut self, basis: Basis) -> Self {
        self.basis = Some(basis);
        self
    }

    /// The column marked as entered by a person (decision 2 of 0099).
    pub fn entered(mut self) -> Self {
        self.kind = ColumnKind::Entered;
        self
    }
}

/// A column's name, unit and kind without its values: what the project file's objects table holds, the values going in
/// a Parquet entry of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnHeader {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Words rather than numbers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<FieldRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    #[serde(default, skip_serializing_if = "ColumnKind::is_plain_written")]
    pub kind: ColumnKind,
}

/// A column worked out from each row by a script, when it's shown, never kept as numbers (decision 6): a formula that
/// sets the column on the row, `def formula(row, p): row.strip_ratio = …`, reading the row's columns, its words, the
/// table's other calculated columns, and the tables it names (Table calculations plan, TC1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalculatedColumn {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub script: String,
    /// Whether it gives words (a stage, a date) rather than a number (Table calculations plan, TC1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words: bool,
    /// How it adds up over a group of rows (Table model, decision 3): worked out again from the group's inputs (a
    /// ratio), added up, the largest or smallest, or weighted.
    pub rule: FieldRule,
    /// The parameter tables `p` reads, in order: a row's value is the first row of them that fits its words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<crate::ObjectId>,
    /// The project's scripts its formula loads, bound by name when it's put on the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<crate::ObjectId>,
    /// The tables its formula looks up by name, parameter tables (Schedule quantities plan, decision 1) and any other
    /// (Table calculations plan, TC1), bound when it's put on; the scenarios whose last runs it reads too (TC3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lookups: Vec<crate::ObjectId>,
    /// The name each of `lookups` is looked up by (Table setup plan, decision 4), so a renamed table is still read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lookup_names: Vec<String>,
    /// Whether it's one of the table's measures (Table calculations plan, TC6, decision 0156): a number written once and
    /// read everywhere the table's results are, always worked on totals, so its rule is from its inputs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub measure: bool,
}

impl CalculatedColumn {
    /// Whether its formula reads a table: a parameter table bound to it, or one it looks up by name.
    pub fn reads_parameters(&self, id: crate::ObjectId) -> bool {
        self.parameters.contains(&id) || self.lookups.contains(&id)
    }
}

/// Which blocks a reserves table is run on (the Build Plan's "Table setup plan", decision 1): every solid on these layers
/// that fits the filter, in the bench rules' words, so a block added to a layer is taken up; or, where a run took only
/// some of a layer's solids, exactly these.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockPick {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<crate::LayerId>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub filter: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<crate::ObjectId>,
}

impl BlockPick {
    /// The project's solids it picks, in the project's order: exactly its ids that are still there, or every solid on its
    /// layers that fits its filter.
    pub fn resolve<'a>(&self, objects: impl IntoIterator<Item = &'a std::sync::Arc<crate::Object>>) -> Vec<crate::ObjectId> {
        self.resolve_in(objects, &crate::Ranges::none())
    }

    /// As [`BlockPick::resolve`], its filter naming the table's ranges (decision 0113): the Input by a range.
    pub fn resolve_in<'a>(&self, objects: impl IntoIterator<Item = &'a std::sync::Arc<crate::Object>>, ranges: &crate::Ranges<'_>) -> Vec<crate::ObjectId> {
        let solids = objects.into_iter().filter(|o| matches!(o.body, crate::Body::Solid(_)));
        if !self.ids.is_empty() {
            let there: Vec<crate::ObjectId> = solids.map(|o| o.id).collect();
            return self.ids.iter().copied().filter(|id| there.contains(id)).collect();
        }
        solids.filter(|o| self.layers.contains(&o.layer) && ranges.fits(&self.filter, &o.attributes)).map(|o| o.id).collect()
    }

    /// The pick a run's blocks make: their layers where they're every solid on them, else exactly these.
    pub fn of_blocks<'a>(objects: impl IntoIterator<Item = &'a std::sync::Arc<crate::Object>> + Clone, blocks: &[crate::ObjectId]) -> BlockPick {
        let mut layers: Vec<crate::LayerId> = Vec::new();
        for o in objects.clone().into_iter().filter(|o| blocks.contains(&o.id)) {
            if !layers.contains(&o.layer) {
                layers.push(o.layer);
            }
        }
        let by_layers = BlockPick { layers, ..BlockPick::default() };
        let mut all = by_layers.resolve(objects);
        let mut given = blocks.to_vec();
        all.sort_unstable();
        given.sort_unstable();
        given.dedup();
        if all == given { by_layers } else { BlockPick { ids: blocks.to_vec(), ..BlockPick::default() } }
    }
}

/// A table a reserves run reads in place of block solids (the Build Plan's "Tables and scripts plan", decision 12): a row
/// a block piece, as a solid is, its key and value columns named for the run by the mapping. With no solids behind it,
/// its volumes are imported, not of record (engine rule 9), and the run says so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableInput {
    /// The table of the project read, a row a piece.
    pub table: crate::ObjectId,
    pub map: InputMap,
}

/// Which of a table's columns the run reads as what (decision 12): the volume (always), the thickness or the plan area,
/// and each attribute the dataflow reads (`seam`, `horizon`, `material`, the levels, `rd`, a quality) from a column of
/// another name. A column not mapped is read under its own name. With no seam model or stack, `order` is a column of
/// numbers putting the horizons in order, smallest on top.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputMap {
    pub volume: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// The attribute the run reads, by the table's column it comes from: `seam` from `Seam_Name`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub columns: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
}

/// What fills a reserves table (the Build Plan's "Table setup plan", decision 1): the dataflow, the blocks, the seam model
/// that orders each column or the stack where there's none, and the table's own parameter rows, read first. Its case is
/// the table's own. Run again runs it; every run is still logged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableSetup {
    pub dataflow: crate::ObjectId,
    /// The add-on dataflows run with it, in order (decision 2); none, the dataflow's own list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_ons: Option<Vec<crate::ObjectId>>,
    /// The parameter tables it reads, in order, the case's first (decision 4); none, the dataflow's own list. Its
    /// add-ons' tables are read after them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<crate::ObjectId>>,
    pub blocks: BlockPick,
    /// The table's own layer (Build Plan "Table model", point 4): the solids taken in from the design by `table.take_in`,
    /// copied or moved there, and the only ones it reads. `blocks` picks this layer alone, so cutting the design again
    /// changes nothing in the table; a solid edited, copied or moved on it is the table's own and is read on its next run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_layer: Option<crate::LayerId>,
    /// Where it took its solids in from (decision 0114): the design layers, the words, and whether it moved them. What
    /// Take in again sets beside its own solids; none for a table that never took any in, or one taken in before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_from: Option<TakenFrom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<crate::ObjectId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<crate::ParameterTable>,
    /// Where a field comes from for this table, by the field's name, in place of the dataflow's (decision 3): a design
    /// dip from a parameter column where the dataflow reads the block's measured one.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sources: std::collections::BTreeMap<String, crate::FieldSource>,
    /// A table read in place of the blocks (Tables and scripts plan, decision 12): its rows are the pieces, and `blocks`
    /// picks none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<TableInput>,
    /// The dataflows run on the table's rows after the reserves dataflow, in order (Reserves case plan, decision 2): the
    /// case's list of dataflows is `dataflow` then these. A setup saved before has none, a list of one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_dataflows: Vec<RowDataflow>,
}

/// Where a table took its solids in from (decision 0114, Take in plan decision 1): the design's layers and the words that
/// picked them there (naming the table's range Taken in, 0113), and whether they were moved rather than copied.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakenFrom {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<crate::LayerId>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub filter: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moved: bool,
}

/// A dataflow a case runs on its table's rows (Reserves case plan, decisions 2 to 4): a row dataflow, its own settings
/// tables, and the rows it runs on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowDataflow {
    pub dataflow: crate::ObjectId,
    /// The parameter tables it reads, in order, in place of the dataflow's own list (decision 3); none, its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<crate::ObjectId>>,
    /// The rows it runs on, in the filter syntax on the table's columns (decision 4): `{"strip": "1-6"}`. None: every
    /// row. A row outside it has the dataflow's columns empty, never 0.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub range: std::collections::BTreeMap<String, String>,
}

/// A table: columns of one length, names unique, and the columns worked out from them; its inputs and steps, what fills
/// it (decision 0117). It has one stored form: a file holding an older one is rewritten as it opens (decision 0129).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub columns: Vec<TableColumn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calculated: Vec<CalculatedColumn>,
    /// Where its nodes come from, in order (decision 0117, decision 6): each read when added and again only on Refresh.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<crate::TableIn>,
    /// What Run does, in order (decision 7): none needed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<crate::RunStep>,
    /// Its levels, top down, each with its positions in order (Table model, decision 1). None on a table no run or
    /// import has settled yet; [`Table::level_names`] guesses them then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<TableLevel>,
    /// Its fraction sets (decision 6): washability by density fraction, each fraction's columns in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fraction_sets: Vec<FractionSet>,
    /// The Objects table's own (Table setup plan, decision 9): a table of no rows holding only the calculated columns
    /// the Objects table shows, one a project, kept as any table is so each change is a revision and undone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub objects: bool,
    /// Its ranges (decision 0113): named filters, defined once and used by name in its setup, steps and looks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<crate::Range>,
    /// Its views (decision 0117, workstream 3): what the Grid shows, kept by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<crate::TableView>,
    /// Its charts (decision 0117, workstream 3): bars, lines, scatters and histograms, kept by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<crate::TableChart>,
    /// Its checks (decision 0117, workstream 4): named tests worked out whenever shown, never changing data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<crate::TableCheck>,
    /// The moves its last run's steps made (decision 0115), in the order made: a row a move, saved beside its columns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<TableMove>,
    /// Where each block column's material ended at its last run, by destination in words (`ground`, `loss (roof)`), in
    /// BCM (decision 0115), by the column (its case and levels, `Base › Pit › 3 › B1`): in situ equals their sum. Empty for
    /// a table no run made.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ends: std::collections::BTreeMap<String, std::collections::BTreeMap<String, f64>>,
    /// Where nothing a run reads has changed on it for a while, only new calculated columns put on (decision 0152) or its
    /// views, charts and checks saved (0159): the revision its values have stood since, and the revision this was written as. A run on any between read these same values, so putting a
    /// run's dates on the table it ran on doesn't make that run old. Says nothing on a table at any other revision, or on
    /// a copy, whose id isn't the one here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_added_to: Option<(crate::ObjectId, u32, u32)>,
}

impl Table {
    /// The table as the next revision of `object`, with nothing a run reads of it changed: a run on any revision its values
    /// have stood since is still a run on it as it is.
    pub fn reading_as(mut self, object: &crate::Object) -> Table {
        self.only_added_to = Some((object.id, object.unchanged_since().unwrap_or(object.revision), object.revision + 1));
        self
    }
}

impl crate::Object {
    /// Whether a table's rows, values and the formulas it had are as they were at an earlier revision.
    pub fn reads_as_at(&self, revision: u32) -> bool {
        revision == self.revision || self.unchanged_since().is_some_and(|from| (from..self.revision).contains(&revision))
    }

    /// The revision a table's values have stood since, where nothing a run reads of it has changed since.
    pub fn unchanged_since(&self) -> Option<u32> {
        match &self.body {
            crate::Body::Table(t) => t.only_added_to.filter(|(id, _, now)| *id == self.id && *now == self.revision).map(|(_, from, _)| from),
            _ => None,
        }
    }
}

/// A move a step made (decision 0115, the Steps plan's decision 5): the node it came off, where it went (`dilution
/// (roof) into 2 coal A`) and the node it went into, how much (BCM, and tonnes by its own density where the dataflow
/// has one), and the step, script line and parameter rows that did it (`Loss settings r3 row 2: roof_loss`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableMove {
    /// The block column it was made in, its case and levels: `Base › Pit › 3 › B1`.
    #[serde(default)]
    pub column: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
    pub bcm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tonnes: Option<f64>,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub read: String,
}

/// The column names a table's moves are kept under, as a table of their own beside its columns.
pub const MOVE_COLUMNS: [&str; 9] = ["column", "from", "to", "into", "bcm", "tonnes", "step", "line", "read"];

/// A table's moves as a table of their own, a row a move, to save beside its columns.
pub fn moves_table(moves: &[TableMove]) -> Table {
    let text = |f: &dyn Fn(&TableMove) -> Option<String>| ColumnValues::Text(moves.iter().map(f).collect());
    let number = |f: &dyn Fn(&TableMove) -> Option<f64>| ColumnValues::Number(moves.iter().map(f).collect());
    let values = [
        text(&|m| Some(m.column.clone())),
        text(&|m| Some(m.from.clone())),
        text(&|m| Some(m.to.clone())),
        text(&|m| m.into.clone()),
        number(&|m| Some(m.bcm)),
        number(&|m| m.tonnes),
        text(&|m| Some(m.step.clone())),
        number(&|m| m.line.map(f64::from)),
        text(&|m| Some(m.read.clone()).filter(|r| !r.is_empty())),
    ];
    let columns = MOVE_COLUMNS.iter().zip(values).map(|(name, values)| TableColumn::new(name, "", values)).collect();
    Table { columns, ..Table::default() }
}

/// A table's moves read back from the table they were saved as; a column missing reads as empty.
pub fn moves_of(table: &Table) -> Vec<TableMove> {
    let texts = |name: &str| match table.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => v.clone(),
        _ => vec![None; table.rows()],
    };
    let numbers = |name: &str| match table.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v.clone(),
        _ => vec![None; table.rows()],
    };
    let (column, from, to, into, bcm, tonnes, step, line, read) = (texts("column"), texts("from"), texts("to"), texts("into"), numbers("bcm"), numbers("tonnes"), texts("step"), numbers("line"), texts("read"));
    (0..table.rows())
        .map(|i| TableMove {
            column: column[i].clone().unwrap_or_default(),
            from: from[i].clone().unwrap_or_default(),
            to: to[i].clone().unwrap_or_default(),
            into: into[i].clone(),
            bcm: bcm[i].unwrap_or(f64::NAN),
            tonnes: tonnes[i],
            step: step[i].clone().unwrap_or_default(),
            line: line[i].map(|x| x as u32),
            read: read[i].clone().unwrap_or_default(),
        })
        .collect()
}

impl Table {
    /// Whether the table holds together: names given and unique, every column as long as the first.
    pub fn check(&self) -> Result<(), String> {
        let rows = self.rows();
        for (i, c) in self.columns.iter().enumerate() {
            if c.name.trim().is_empty() {
                return Err(format!("column {} has no name", i + 1));
            }
            if self.columns[..i].iter().any(|d| d.name == c.name) {
                return Err(format!("the column {} is named twice", c.name));
            }
            if c.values.len() != rows {
                return Err(format!("the column {} has {} values for {rows} rows", c.name, c.values.len()));
            }
        }
        for (i, c) in self.calculated.iter().enumerate() {
            if c.name.trim().is_empty() {
                return Err("a calculated column has no name".into());
            }
            if self.column(&c.name).is_some() || self.calculated[..i].iter().any(|d| d.name == c.name) {
                return Err(format!("the column {} is named twice", c.name));
            }
            if c.measure && c.words {
                return Err(format!("{} is a measure, which is a number: its formula gives words", c.name));
            }
            if c.measure && c.rule != FieldRule::FromInputs {
                return Err(format!("{} is a measure, which is worked on the totals: a group of it is from its inputs, never added up or averaged", c.name));
            }
        }
        Ok(())
    }

    /// Its measures, in the order they were put on.
    pub fn measures(&self) -> impl Iterator<Item = &CalculatedColumn> {
        self.calculated.iter().filter(|c| c.measure)
    }

    pub fn rows(&self) -> usize {
        self.columns.first().map_or(0, |c| c.values.len())
    }

    pub fn column(&self, name: &str) -> Option<&TableColumn> {
        self.columns.iter().find(|c| c.name == name)
    }

    /// The columns' names, units and kinds.
    pub fn headers(&self) -> Vec<ColumnHeader> {
        self.columns.iter().map(|c| ColumnHeader { name: c.name.clone(), unit: c.unit.clone(), text: matches!(c.values, ColumnValues::Text(_)), rule: c.rule.clone(), basis: c.basis, kind: c.kind }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_holds_together_or_is_refused() {
        let t = Table {
            columns: vec![
                TableColumn::text("seam", vec![Some("U".into()), Some("L".into())]),
                TableColumn::number("volume", "m3", vec![Some(100.0), None]),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        };
        t.check().unwrap();
        assert_eq!(t.rows(), 2);
        assert_eq!(t.headers()[1], ColumnHeader { name: "volume".into(), unit: "m3".into(), text: false, rule: None, basis: None, kind: ColumnKind::Written });
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Table>(&json).unwrap(), t);
        // An entered column says so beside its values' own kind, and comes back entered.
        let mut entered = t.clone();
        entered.columns.push(TableColumn::text("comment", vec![Some("first".into()), None]).entered());
        let json = serde_json::to_string(&entered).unwrap();
        assert!(json.contains(r#""made":"entered""#), "{json}");
        assert_eq!(serde_json::from_str::<Table>(&json).unwrap(), entered);
        let mut short = t.clone();
        short.columns.push(TableColumn::number("rd", "t/m3", vec![Some(1.5)]));
        assert!(short.check().unwrap_err().contains("1 values for 2 rows"));
    }
}
