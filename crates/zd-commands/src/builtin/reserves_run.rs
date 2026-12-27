//! `reserves.run`: a reserves dataflow run over blocks (decisions 0070 and 0072, workstream 2b). A column a case, strip
//! and block, each block's horizon (and bench) a unit with its fields' values, run through the dataflow's steps in order
//! across the cores; what the steps write is a results table a case. A block that can't run (a horizon not in the stack,
//! a setting no parameter row gives) is left out with why; the rest go on.
//!
//! The steps are named and registered here, so a new one slots in by name (decision 0072, point 9), in Spry's order:
//! `small_volumes` (units under a minimum volume set aside and written, decision 0073), `initialise` (the stack order,
//! benches top down; thickness and area checked; underburden below the last coal; quality limits and defaults),
//! `in_situ` (each horizon's benches written as they are, before anything is joined) and `join_benches` (each horizon's
//! benches joined with their in situ shares, as working sections start in Spry). Each step reads its parameters for each
//! unit from the parameter tables by the attributes of the block it came from, and what it changed is counted and said. The engineering steps (working sections to clean coal) come in 0070's workstreams
//! 3 and 4.
//!
//! This file holds the command, its parameters, the types every part shares and the run's outcome. The work is in the
//! modules beside it, by job (decision 0127): `prepare` (what a run reads first), `column` (one column through the
//! steps), `steps` (the built-in steps), `table` (the results table), `rerun` (a table run again), `preview` (a column
//! run again to be looked at), `words` (how a run says things) and `at_step`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use zd_core::{
    AttrValue, Attributes, Body, Change, Dataflow, DataflowStep, FieldSource, Object, ObjectId, ObjectKind, ParamValue, ParameterTable, Table, TableColumn, attribute_ci,
    attribute_word,
};
use zd_reserves::{FieldRule, Became, BecameKind, Bench, Column, ColumnKey, FieldKind, Fields, Labels, Origin, Unit, UnitId};

use super::blocks::horizon_order;
use super::formulas;
use zd_script::Problem;
use super::measure::plan_area;

mod at_step;
mod column;
mod prepare;
mod preview;
mod rerun;
mod steps;
mod table;
mod words;
use column::*;
pub(crate) use prepare::*;
pub use preview::*;
pub use rerun::*;
use steps::*;
use table::*;
pub(crate) use words::*;
pub use at_step::{Balance, CaseAtStep, ColumnDid, FlowGroup, FlowStep, SaidTotal, StepTime, StepTotals, Totals};
use super::in_parallel_watched;
use crate::{Code, Command, CommandError, CommandSpec, Field, FieldType, Inputs, Note, Outcome, Severity};

/// The case a block belongs to when it carries none: the workflow's own steps (decision 0066).
const BASE: &str = "Base";

/// How far a column's volume out may be from its volume in, relative, before the run says so: rounding, no more.
const BALANCE_TOLERANCE: f64 = 1e-9;

/// Blocks named in a note before the rest are counted.
const NAMED: usize = 5;

/// What a step does to a column, given its settings. Registered by name; a dataflow lists names.
type StepFn = fn(&mut ColumnRun<'_>, &DataflowStep) -> Result<(), String>;

/// A step as a run makes it: a built-in step, or a dataflow's own formula compiled once (decision 0077).
pub(crate) enum StepRun {
    BuiltIn(StepFn),
    Formula(Arc<zd_script::Formula>),
    /// An allocation step's script, compiled once (Waste allocation plan, decision 4).
    Allocation(Arc<zd_script::Allocation>),
}

/// The origin an added unit carries in place of a block: ground outside the model, the underburden (decision 0073).
pub const OUT_OF_MODEL: &str = "out of model";

/// The underburden's thickness where no parameter row gives one (m), as Spry's (decision 0073, point 4).
pub const UNDERBURDEN_THICKNESS: f64 = 10.0;

/// The built-in steps a dataflow can name, in Spry's order, with what each does. Small volumes, loss, dilution and the ROM
/// ash cut-off are starter Move steps now (decision 0115, 5c-1), in `STARTER_ORDER`.
pub const STEPS: [(&str, &str); 6] = [
    (
        "initialise",
        "puts the column in the seam model's stack order, a horizon's benches top down; checks thickness and area against max_thickness and max_area; adds underburden below the last coal where there's no waste; gives qualities their limits and defaults",
    ),
    (
        "in_situ",
        "works each unit's in situ density by Preston-Sanders from its RD, air-dried and in situ moisture, and its ROM density, then writes each horizon's benches as they are, before anything is joined",
    ),
    ("join_benches", "joins each horizon's benches into one unit with their in situ shares, so later writes put pieces back by share"),
    (
        "working_sections",
        "sets aside coal its discarded mark says (the starter's discard formula), forms working sections top down by min_parting, ws_strip_ratio and min_coal_thickness, splits them by ws_split, labels partings and thin coal, and writes each section",
    ),
    ("rom", "nothing built in: the stage the ROM formulas follow (the starter's rom_qualities: moistures, Mad alignment, negative qualities, ROM densities)"),
    (
        "final",
        "writes ROM coal and waste on the leaves they end on, benches back by their in situ shares, and Scheduled beside them; clean coal, at its section's average where clean_coal_average is yes; the underburden taken as out-of-model volume, less model waste below the last coal, which isn't mined; each section's quality on its coal where aggregate_sections is yes",
    ),
];

/// Every step of the starter dataflow, in Spry's order: the built-in steps and, where the four the starter Move steps
/// replaced stood, their names, replaced as the starter is made.
const STARTER_ORDER: [&str; 10] = ["small_volumes", "initialise", "in_situ", "join_benches", "working_sections", "rom_loss", "rom_dilution", "rom_ash_cutoff", "rom", "final"];

fn step_fn(name: &str) -> Option<StepFn> {
    match name {
        "initialise" => Some(initialise),
        "in_situ" => Some(in_situ),
        "join_benches" => Some(join_benches),
        "working_sections" => Some(working_sections),
        "rom" => Some(rom),
        "final" => Some(final_step),
        _ => None,
    }
}

pub struct RunReserves;

fn default_name() -> String {
    "{dataflow} {case}".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunReservesParams {
    pub dataflow: ObjectId,
    /// The block solids: each carries `strip`, `block`, `horizon`, `material` and `seam`, and `bench` with `bench_floor`
    /// where it was benched; `case` where a workflow case made it. None with `input`.
    #[serde(default)]
    pub blocks: Vec<ObjectId>,
    /// The seam model whose stack orders each column; or give `stack`.
    #[serde(default)]
    pub model: Option<ObjectId>,
    /// The horizons top down, as the seam cut names them, where no seam model is given.
    #[serde(default)]
    pub stack: Vec<String>,
    /// Layer for the results tables.
    pub layer: String,
    /// The step's own parameter rows, read before the dataflow's tables: a case changes a setting here.
    #[serde(default)]
    pub parameters: Option<ParameterTable>,
    /// Each table's name: `{dataflow}` and `{case}` filled in.
    #[serde(default = "default_name")]
    pub name: String,
    /// Run again into this reserves table, revised in place (decision 0085): the blocks of its case under `only` run, their
    /// rows replaced, every other row kept. None makes a table a case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<ObjectId>,
    /// With `table`: the start of the column paths run again, the dataflow's levels above the seam: none for every block,
    /// `[pit, strip]` a strip, `[pit, strip, block]` a block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
    /// With `table`: the run that wrote the table before, so a block not run again is read against its own run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<zd_core::RunId>,
    /// The add-on dataflows to run with it, in order (Table setup plan, decision 2); none given, the dataflow's own list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_ons: Option<Vec<ObjectId>>,
    /// Where a field comes from for this run, by name, in place of the dataflow's (Table setup plan, decision 3).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, FieldSource>,
    /// The parameter tables it reads, in order, in place of the dataflow's (Table setup plan, decision 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<ObjectId>>,
    /// A table read in place of the blocks, a row a piece, its columns named by the mapping (Tables and scripts plan,
    /// decision 12): its volumes are imported, not of record, and the run says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<zd_core::TableInput>,
    /// Its row steps (decision 0115, 5c-2): the row dataflows run on the table's rows after `final`, each on its range,
    /// in order, in this run: one Run, one out of date. Always written, so a run's record says it ran its row steps (none,
    /// or these), where one made before them says nothing.
    #[serde(default)]
    pub row_dataflows: Vec<zd_core::RowDataflow>,
}

/// What a step writes (decision 0074): a piece of a unit on a leaf of the reserves table, under a folder. The leaf is
/// the values of the dataflow's levels below the column (seam and bench by default), from the block the piece came from;
/// the folder a path such as `Insitu\Coal`, its last part the material from the seam stack. Texts are words for columns
/// of their own, such as the working section's name.
#[derive(Debug, Clone)]
struct Piece {
    folder: String,
    /// The unit it was written from, or onto where a step shares material out (ROM's dilution on its plies).
    unit: UnitId,
    leaf: Vec<String>,
    values: Vec<f64>,
    texts: Vec<(String, String)>,
}

/// A column in work: the column, its horizons' names by stack place, the attributes of each input unit's block (what
/// parameter rows are matched by), the parameter tables, what its steps have written, and what they've said.
pub struct ColumnRun<'a> {
    pub column: Column,
    horizons: Vec<String>,
    attributes: Vec<Attributes>,
    tables: &'a [Arc<ParameterTable>],
    /// Each of `tables` in words (decision 0115).
    table_words: &'a [String],
    dataflow: &'a Dataflow,
    /// The ranges its steps' filters name (0113).
    ranges: &'a RunRanges,
    rows: Vec<Piece>,
    /// The attributes of the levels below the column, top down: what a piece's leaf is read from.
    lower: &'a [String],
    /// The attributes of the levels above the seam, top down, which make the column: what its own parameters are read by.
    upper: &'a [String],
    said: Said,
    /// Volume added from outside the model (the underburden), kept out of the column's balance to its blocks.
    added_volume: f64,
    /// The largest plan area of the column's blocks.
    block_area: f64,
    /// The parameters read, unit by unit, while a column is opened as a notebook (decision 0081); none in a run.
    reads: Option<std::cell::RefCell<Vec<ParamRead>>>,
    /// A built-in step's arithmetic, unit by unit, while a column is opened as a notebook (decision 0082); none in a run.
    workings: Option<std::cell::RefCell<Vec<Working>>>,
    /// What moved between coal and waste, for the table's balance (decision 0086).
    moves: Vec<Piece>,
    /// The moves its steps made with `move` (decision 0115), each with its node, where it went, its step, line and the
    /// parameter rows read: kept on the table.
    step_moves: Vec<zd_core::TableMove>,
    /// The blocks either side of it along the strip as measured (decision 0115), for a Move step to read.
    neighbours: Option<&'a Neighbours>,
    finalised: bool,
    /// What formulas placed onto other leaves of the column (Waste allocation plan, decision 5), written by `final` where
    /// the leaf has something scheduled on it.
    placed: Vec<Placement>,
    /// The parameter columns looked up since it was last taken, while a case is kept at a step (Reserves case plan,
    /// decision 9): what a step reads, so an edit reruns from the first step that reads it. None in a run.
    asked: Option<std::cell::RefCell<std::collections::BTreeSet<String>>>,
}

/// A schedule field's value placed onto a leaf of the column (`unit.place_onto`, Waste allocation plan, decision 5): the
/// unit that placed it, the field, the leaf (the levels below the column, as a piece's) and the value, a joined unit's
/// shared by its benches' in situ shares.
#[derive(Debug, Clone)]
struct Placement {
    unit: UnitId,
    field: usize,
    leaf: Vec<String>,
    value: f64,
}

/// A line of a built-in step's arithmetic for a unit, as the notebook shows it (decision 0082): what was worked out or
/// tested, the numbers that went in with their names and units, what it came to, and what followed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Working {
    /// The unit it's for, by its id as the step found it.
    pub unit: UnitId,
    /// What was worked out or tested: `roof dilution`, `parting`, `ROM ash`.
    pub what: String,
    /// The numbers that went in: `roof_dilution 0.05 m × area 9,570.5 m²`, or a test, `thickness 0.4 m ≤ min_parting 1 m`.
    pub sum: String,
    /// What it came to, in `measure`; none for a test.
    pub value: Option<f64>,
    pub measure: &'static str,
    /// What followed: `a break`, `joins the section`, `sent into section 1 waste A`.
    pub then: Option<String>,
}

/// A working line before it's put on its units: what, the numbers, the value and its measure, and what followed.
struct Line {
    what: String,
    sum: String,
    value: Option<f64>,
    measure: &'static str,
    then: Option<String>,
}

impl Line {
    /// A sum that came to a value in `measure`.
    fn sum(what: &str, sum: String, value: f64, measure: &'static str) -> Self {
        Line { what: what.into(), sum, value: Some(value), measure, then: None }
    }

    /// A test, and what followed from it.
    fn test(what: &str, sum: String, then: impl Into<String>) -> Self {
        Line { what: what.into(), sum, value: None, measure: "", then: Some(then.into()) }
    }

    /// What a step did, said with its numbers, no more.
    fn note(what: &str, sum: String) -> Self {
        Line { what: what.into(), sum, value: None, measure: "", then: None }
    }

    fn then(mut self, then: impl Into<String>) -> Self {
        self.then = Some(then.into());
        self
    }
}

/// What a column's steps changed, counted by what and how much, and the blocks out of range by check.
#[derive(Debug, Default, Clone)]
struct Said {
    counts: BTreeMap<String, (usize, f64)>,
    named: BTreeMap<String, Vec<String>>,
}

impl Said {
    fn count(&mut self, what: String, volume: f64) {
        let c = self.counts.entry(what).or_default();
        c.0 += 1;
        c.1 += volume;
    }

    fn name(&mut self, check: &str, block: &str) {
        let n = self.named.entry(check.to_string()).or_default();
        if !n.iter().any(|b| b == block) {
            n.push(block.to_string());
        }
    }

    /// What was said after `before`, in the run's own words: a count with its volume, or a check with the blocks it names.
    fn since(&self, before: &Said) -> Vec<String> {
        let mut lines = Vec::new();
        for (what, (n, v)) in &self.counts {
            let (n0, v0) = before.counts.get(what).copied().unwrap_or_default();
            if *n > n0 {
                let n = n - n0;
                lines.push(format!("{n} unit{} {what}, {:.1} m3", plural(n), v - v0));
            }
        }
        for (check, blocks) in &self.named {
            let had = before.named.get(check).map_or(0, Vec::len);
            if blocks.len() > had {
                lines.push(format!("{check}: {}", blocks[had..].join(", ")));
            }
        }
        lines
    }
}

/// A parameter a step read for a unit, as the notebook shows it (decision 0081): the column, what it found, and the table
/// (its place in the list read) and row that gave it; none of those where no row gives it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParamRead {
    pub unit: UnitId,
    pub column: String,
    pub value: Option<f64>,
    pub text: Option<String>,
    pub table: Option<usize>,
    pub row: Option<usize>,
}

impl ColumnRun<'_> {
    /// A parameter for the unit at `at`, matched by the attributes of the block it came from (its top bench's, once
    /// joined, as Spry's).
    fn parameter(&self, at: usize, column: &str) -> Option<f64> {
        self.lookup(at, column).and_then(|v| match v {
            ParamValue::Number(n) => Some(n),
            ParamValue::Text(t) => t.trim().parse().ok(),
        })
    }

    /// A parameter as words, for a setting such as `ws_split` or a yes or no.
    fn parameter_word(&self, at: usize, column: &str) -> Option<String> {
        self.lookup(at, column).map(|v| match v {
            ParamValue::Number(n) => n.to_string(),
            ParamValue::Text(t) => t.trim().to_string(),
        })
    }

    /// Every parameter a step reads comes through here, so the notebook can say where each came from.
    fn lookup(&self, at: usize, column: &str) -> Option<ParamValue> {
        let refs: Vec<&ParameterTable> = self.tables.iter().map(|t| t.as_ref()).collect();
        let found = ParameterTable::lookup_in(&refs, &self.attributes[self.column.units()[at].origin as usize], column);
        self.note_read(self.column.units()[at].id, column, found.as_ref());
        self.note_asked(column);
        found.map(|f| f.value.clone())
    }

    /// Notes a parameter column looked up, while a case is kept at a step: by name, once.
    fn note_asked(&self, column: &str) {
        if let Some(asked) = &self.asked {
            let mut asked = asked.borrow_mut();
            if !asked.contains(column) {
                asked.insert(column.to_string());
            }
        }
    }

    /// A parameter an allocation step read by the column's own attributes (its levels above the seam), traced in the
    /// notebook as a unit's are, on the unit given (the column's top one).
    fn lookup_for_column(&self, unit: Option<UnitId>, attributes: &Attributes, column: &str) {
        self.note_asked(column);
        let Some(unit) = unit else { return };
        let refs: Vec<&ParameterTable> = self.tables.iter().map(|t| t.as_ref()).collect();
        let found = ParameterTable::lookup_in(&refs, attributes, column);
        self.note_read(unit, column, found.as_ref());
    }

    /// Notes a parameter read, when the column is opened as a notebook: what it found, and the table and row.
    fn note_read(&self, unit: UnitId, column: &str, found: Option<&zd_core::Found<'_>>) {
        if let Some(reads) = &self.reads {
            let (value, text) = match found.as_ref().map(|f| f.value) {
                Some(ParamValue::Number(n)) => (Some(*n), None),
                Some(ParamValue::Text(t)) => (t.trim().parse().ok(), Some(t.trim().to_string())),
                None => (None, None),
            };
            let read = ParamRead { unit, column: column.to_string(), value, text, table: found.map(|f| f.table), row: found.map(|f| f.row) };
            let mut reads = reads.borrow_mut();
            if !reads.contains(&read) {
                reads.push(read);
            }
        }
    }

    /// Writes a working line on each of these units, when the column is opened as a notebook; in a run nothing is made.
    fn work(&self, units: &[UnitId], line: impl FnOnce() -> Line) {
        let Some(workings) = &self.workings else { return };
        let line = line();
        let mut workings = workings.borrow_mut();
        for &unit in units {
            workings.push(Working { unit, what: line.what.clone(), sum: line.sum.clone(), value: line.value, measure: line.measure, then: line.then.clone() });
        }
    }

    /// The ids of units by their places now.
    fn ids(&self, at: &[usize]) -> Vec<UnitId> {
        at.iter().map(|&i| self.column.units()[i].id).collect()
    }

    /// A unit's words in a working: its horizon and material, and bench (`A coal`, `OB waste, bench 2`).
    fn words_of(&self, at: usize) -> String {
        let u = &self.column.units()[at];
        format!("{} {}{}", self.horizons[u.stack as usize], u.in_situ.material, u.bench.as_ref().map_or(String::new(), |b| format!(", bench {}", b.label)))
    }

    fn name_of(&self, at: usize) -> String {
        self.column.origins()[self.column.units()[at].origin as usize].name.clone()
    }

    fn is_out_of_model(&self, u: &Unit) -> bool {
        self.column.origins()[u.origin as usize].object == OUT_OF_MODEL
    }
}

/// A block left out, and why.
struct Stopped {
    why: String,
}

struct Ran {
    /// What moved between coal and waste, and in from or out of the model, a piece a unit on its own leaves (decision
    /// 0086): `to_waste`, `to_coal`, `from_outside`, `not_mined` as the folder. Made by `final`.
    moves: Vec<Piece>,
    /// Whether `final` ran, so ROM and Scheduled were written and the balance can be read.
    finalised: bool,
    /// Schedule fields placed onto other leaves (Waste allocation plan, decision 5), each where `final` found its leaf.
    placed: Vec<Placement>,
    key: ColumnKey,
    rows: Vec<Piece>,
    said: Said,
    /// Inputs' volume less the column's balance at the end: what no step should change.
    imbalance: f64,
    input_volume: f64,
    /// The moves its steps made (decision 0115).
    step_moves: Vec<zd_core::TableMove>,
    /// Where its material ended, by destination, in BCM (decision 0115): what the table's balance is read from.
    ends: BTreeMap<String, f64>,
}

/// The blocks before and after a column along its strip, as measured (decision 0115).
pub(crate) type Neighbours = (Option<zd_script::NeighbourBlock>, Option<zd_script::NeighbourBlock>);

/// What a dataflow run reads, settled once before the columns run.
/// A table's ranges as a run reads them (decision 0113): what its steps' filters may name, with the levels and defaults
/// a picked node is read by.
#[derive(Debug, Clone, Default)]
pub(crate) struct RunRanges {
    ranges: Vec<zd_core::Range>,
    levels: Vec<String>,
    defaults: Vec<(String, String)>,
}

impl RunRanges {
    pub(crate) fn view(&self) -> zd_core::Ranges<'_> {
        zd_core::Ranges { ranges: &self.ranges, levels: self.levels.clone(), defaults: self.defaults.clone() }
    }
}

pub(crate) struct Prepared {
    name: String,
    /// The ranges its steps' filters name (0113): the table it runs into, else the table that owns its dataflow.
    ranges: RunRanges,
    /// The worked examples of a dataflow being edited that don't hold, said: it runs anyway (decision 0081).
    failing: Vec<String>,
    dataflow: Arc<Dataflow>,
    fields: Arc<Fields>,
    tables: Vec<Arc<ParameterTable>>,
    /// Each of `tables` in words, `Loss settings r3`, for a move's parameter rows (decision 0115).
    table_words: Vec<String>,
    /// Each column's neighbours along its strip as measured (decision 0115), made where a Move step may read them.
    neighbours: HashMap<ColumnKey, Neighbours>,
    horizons: Vec<String>,
    steps: Vec<(String, StepRun, DataflowStep)>,
    /// Its table script steps, run on each table the run makes once its columns are done (decision 11 of 0099).
    table_steps: Vec<(String, Arc<zd_script::TableScript>)>,
    /// What the dataflow's formulas may use.
    declared: zd_script::Declared,
    /// The attributes of the levels above the seam, which make a column, and of those below it, which make a leaf.
    upper: Vec<String>,
    lower: Vec<String>,
    /// Blocks by case and their values of the upper levels.
    columns: BTreeMap<ColumnKey, Vec<Arc<Object>>>,
    /// Blocks missing a level that has no default, by name, with the level.
    unplaced: Vec<(String, String)>,
    /// What the run read, for the table's audit (decision 0086): the dataflow and its parameter tables at their revisions.
    audit_dataflow: String,
    /// The add-ons run with the dataflow, each `name rN`, for the audit (Table setup plan, decision 2).
    audit_add_ons: Vec<String>,
    /// Which add-on each of the run's steps came from, by step name; a step of the main dataflow has none.
    step_from: BTreeMap<String, ObjectId>,
    audit_tables: String,
    /// The pieces read from a table (Tables and scripts plan, decision 12), by their ids: the volume from its column, and
    /// the thickness or plan area where mapped. Empty where the run reads block solids.
    imported: HashMap<ObjectId, ImportedPiece>,
    /// The table read and its revision, for the run's words and the audit: none for block solids.
    imported_from: Option<String>,
}

/// A row of a table read as a block piece: its volume, and its thickness or plan area where the mapping gives them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportedPiece {
    volume: f64,
    thickness: Option<f64>,
    area: Option<f64>,
}

/// A table's rows as pieces, each piece's volume and thickness or area by its id, and the table's name and revision.
pub(crate) type TablePieces = (Vec<Arc<Object>>, HashMap<ObjectId, ImportedPiece>, String);

impl Command for RunReserves {
    type Params = RunReservesParams;
    const NAME: &'static str = "reserves.run";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Run a reserves dataflow over blocks: a column a pit, strip and block (the dataflow's levels above the seam), its steps in order, a reserves table a case",
            inputs: vec![
                Field::object("dataflow", ObjectKind::Dataflow, "The dataflow"),
                Field::new("blocks", FieldType::Objects, "The block solids"),
                Field::object("model", ObjectKind::SeamModel, "The seam model whose stack orders each column"),
            ],
            params: vec![
                Field::new("stack", FieldType::Texts, "The horizons top down, where no seam model is given"),
                Field::new("layer", FieldType::Text, "Layer for the results tables"),
                Field::new("parameters", FieldType::Text, "The step's own parameter rows, read first"),
                Field::new("name", FieldType::Text, "Each table's name; {dataflow} {case} by default"),
                Field::object("table", ObjectKind::Table, "Run again into this reserves table, revised in place"),
                Field::new("only", FieldType::Texts, "With table: the column paths' start run again (a block, a strip); none for all"),
            ],
            outputs: vec![Field::object("tables", ObjectKind::Table, "A results table a case")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let started = Instant::now();
        // The Objects table's calculated columns (Table setup plan, decision 9) taken as attributes the blocks haven't.
        let calculated = crate::objects_own::blocks_with_calculated(inputs.project(), &p.blocks);
        let own = if calculated.is_empty() { None } else { crate::objects_own::objects_own(inputs.project()).map(|o| inputs.object(o.id)).transpose()? };
        let mut prepared = prepare(&|id| match calculated.get(&id) {
            Some(o) => {
                inputs.object(id)?;
                Ok(o.clone())
            }
            None => inputs.object(id).cloned(),
        }, p)?;
        if let Some(o) = own {
            let was = std::mem::take(&mut prepared.audit_tables);
            prepared.audit_tables = [was, format!("{} r{} (calculated columns)", o.name, o.revision)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
        }
        // Run again into a table (decision 0085): only its case's blocks under `only`.
        let into = match p.table {
            Some(id) => {
                let object = inputs.object(id)?.clone();
                let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }) };
                // A table with its own layer (Table model, point 4) reads its own solids alone, never the design's.
                if let Some(own) = t.own_layer()
                    && let Some(off) = p.blocks.iter().filter_map(|&b| inputs.object(b).ok()).find(|o| o.layer != own)
                {
                    return Err(CommandError::Invalid(format!("{} isn't one of {}'s own solids: a table reads only the solids on its own layer, so take it in first", off.name, object.name)));
                }
                let case = crate::reserves_view::case_of(&object.attributes);
                prepared.columns.retain(|k, _| k.case == case && k.path.starts_with(&p.only));
                if prepared.columns.is_empty() {
                    let under = if p.only.is_empty() { String::new() } else { format!(" under {}", p.only.join(" › ")) };
                    return Err(CommandError::Invalid(format!("no blocks of case {case}{under} to run again into {}", object.name)));
                }
                Some(object)
            }
            None => None,
        };
        let keys: Vec<(&ColumnKey, &Vec<Arc<Object>>)> = prepared.columns.iter().collect();
        let done = in_parallel_watched(inputs, "blocks", &keys, |(key, blocks)| run_column(&prepared, key, blocks, None))?;
        let (mut ran, mut stopped) = (Vec::new(), Vec::new());
        for d in done {
            match d {
                Ok(r) => ran.push(r),
                Err(s) => stopped.push(s),
            }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let when = if p.table.is_some() { format!("{}, run again", utc_words(now)) } else { utc_words(now) };
        // What fills each table it makes (Table setup plan, decision 1): kept with the table, so Run again runs it.
        let objects: Vec<&Arc<Object>> = inputs.objects().collect();
        let setup = zd_core::TableSetup { dataflow: p.dataflow, add_ons: p.add_ons.clone(), tables: p.tables.clone(), blocks: zd_core::BlockPick::of_blocks(objects.iter().copied(), &p.blocks), model: p.model, stack: p.stack.clone(), parameters: p.parameters.clone(), sources: p.sources.clone(), input: p.input.clone(), row_dataflows: p.row_dataflows.clone(), own_layer: None, taken_from: None };
        let mut out = outcome(&prepared, p, ran, stopped, started, &when, &setup);
        // Read from a table (decision 12 of 0099): its volumes are imported, not of record, and the run says so.
        if let Some(from) = &prepared.imported_from {
            out.notes.push(crate::Note::warning(crate::Code::ImportedVolumes, format!("volumes imported from {from}, not measured from solids: they're not the volumes of record")));
        }
        if let Some(object) = into {
            into_table(&mut out, inputs.project(), &object, &prepared, p)?;
        }
        // The table script steps, on the whole table each time: one run again is worked on every row (decision 11).
        // `table("Objects")` in a table step reads the Objects table, worked out only where a step names it (0103, 10).
        let mut by_name = super::table_script::tables_by_name(inputs.project());
        if prepared.dataflow.steps.iter().filter(|s| s.table.is_some()).filter_map(|s| s.script()).any(crate::objects_own::reads_objects) {
            by_name.push((crate::objects_own::OBJECTS_OWN.to_string(), Arc::new(crate::objects_own::objects_rows(inputs.project()))));
        }
        super::table_script::run_table_steps(&mut out, &prepared.table_steps, &prepared.tables, &by_name, &prepared.declared.lookups);
        // The row steps after final (decision 0115, 5c-2): each row dataflow on the table's rows in its range, in order.
        if !p.row_dataflows.is_empty() {
            super::row_dataflows::run_row_steps(&mut out, inputs, p.dataflow, &p.row_dataflows, &by_name)?;
        }
        Ok(out)
    }
}

/// A column's units, after each step when asked: the preview, and the notebook's cells (decision 0081).
#[derive(Debug, Clone, Serialize)]
pub struct StepView {
    pub step: String,
    /// The add-on dataflow it came from (Table setup plan, decision 2), where it isn't the main dataflow's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataflow: Option<ObjectId>,
    pub units: Vec<UnitView>,
    /// What the step said of this column, in the run's words (none for the column as input).
    pub said: Vec<String>,
    pub kind: StepKind,
    /// What a built-in step does, in words; empty for a formula and the column as input.
    pub rule: String,
    /// A formula step's filter, in the bench rules' words (`material`: `coal`); none, every unit.
    pub when: BTreeMap<String, String>,
    /// A formula step's script.
    pub source: Option<String>,
    /// The units a formula step's filter took, by id, as the column stood before it; every unit for a built-in step.
    pub fits: Vec<UnitId>,
    /// The parameters a built-in step read, unit by unit, in the order read (a formula's are in its trace).
    pub reads: Vec<ParamRead>,
    /// A built-in step's arithmetic, unit by unit, in the order worked (decision 0082); none for a formula, whose lines
    /// are in its trace, or a step that writes none yet.
    pub workings: Vec<Working>,
    /// What the step wrote to the reserves table for this column, a folder each, in the order written (decision 0084);
    /// the column as input writes Imported.
    pub writes: Vec<StepWrite>,
    /// The fields of the units the step reads (decision 0084), for the Dataflow view to light in Before and After: a
    /// built-in step's as declared beside it, a formula's read off its source. None for the column as input.
    pub fields_read: Vec<String>,
    /// The moves the step made in this column (decision 0115, 5d), in the order made: what the Recipe lists under a Move
    /// step. None for a step that moves nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<zd_core::TableMove>,
    /// Where the column's material stands after the step, BCM by destination in words (`ground`, `loss (roof)`), the
    /// underburden apart (`underburden: ground`): the step before's and this one's are the block before and after.
    pub ends: BTreeMap<String, f64>,
}

/// What a step wrote to one folder of the reserves table for a column (decision 0084): the units its pieces were written
/// from (or onto, where a step shares material out over plies), and the volume written, its pieces added up.
#[derive(Debug, Clone, Serialize)]
pub struct StepWrite {
    /// `Insitu\Coal`, `Loss\Roof`: the folder the pieces went under, without the field.
    pub folder: String,
    pub units: Vec<UnitId>,
    pub volume: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Input,
    BuiltIn,
    Formula,
    /// An allocation step (Waste allocation plan, decision 4): its script on the whole column.
    Allocation,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitView {
    /// Its id in the column, kept through every step: a unit a step splits off or joins is a new id, and one it joins or
    /// takes away is gone after it. Before and after a step are matched by it.
    pub id: UnitId,
    pub horizon: String,
    pub material: String,
    pub seam: String,
    pub bench: Option<String>,
    /// For a joined unit, its benches and their shares.
    pub joined: Vec<(String, f64)>,
    pub became: Option<String>,
    /// Its working section, once formed: its number, coal or waste, and its name.
    pub section: Option<String>,
    /// Where it goes in ROM, once a step has sent it somewhere: the section's number, coal or waste, and its name.
    pub rom: Option<String>,
    /// Each field's value by name.
    pub values: BTreeMap<String, f64>,
    /// Its words by word field (Waste allocation plan, decision 2).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
}

/// A line of a traced formula: its number, its text and the values it gave its names.
#[derive(Debug, Clone, Serialize)]
pub struct TraceLineView {
    pub line: usize,
    pub text: String,
    pub values: Vec<(String, String)>,
}

/// A formula step traced on one solid's unit (decision 0077, 7d): the unit as the formula found it, whether its filter
/// takes it, the lines that ran with their values, what it read and set, what it printed, and where it stopped.
#[derive(Debug, Clone, Serialize)]
pub struct FormulaTraceView {
    pub block: String,
    pub unit: String,
    pub fits: bool,
    pub before: Vec<(String, Option<f64>)>,
    pub lines: Vec<TraceLineView>,
    pub reads: Vec<(String, String)>,
    pub sets: Vec<(String, String)>,
    pub said: Vec<String>,
    pub stopped: Option<super::formulas::FormulaProblem>,
}

/// A reserves table's block column, step by step (decision 0075, 5b, Open its column): the column the node sits in, run
/// through its dataflow again with the settings of the run that made the table, every unit after each step.
#[derive(Debug, Clone, Serialize)]
pub struct ColumnSteps {
    /// The column's words, its levels above the seam (`Pit`, `3`, `B1`).
    pub column: Vec<String>,
    pub case: String,
    pub dataflow: String,
    /// The saved dataflow's id: where its formulas are edited.
    pub dataflow_id: ObjectId,
    /// The dataflow's fields in its order, each with its unit and kind.
    pub fields: Vec<ColumnField>,
    /// The parameter tables read, in order, by name: what a read's `table` counts in.
    pub tables: Vec<String>,
    /// Each of those tables' ids, where it's an object of the project: where a setting read is edited (decision 0082,
    /// point 7). None for the run's own rows and a table since deleted.
    pub table_ids: Vec<Option<ObjectId>>,
    /// The column's block solids by name, as the run read them: what the column as input is made of (decision 0084).
    pub blocks: Vec<String>,
    /// The seam model whose stack orders the column, by name; none where the run gave its own stack of horizons.
    pub model: Option<String>,
    /// How many horizons the stack holds, the model's or the run's own.
    pub horizons: usize,
    /// Whether the column was run on anything given as edited, not as saved (decisions 0081, point 7, and 0082).
    pub edited: bool,
    /// What it was run on as edited, by name: the dataflow, and the parameter tables it reads (decision 0082, point 5).
    pub unsaved: Vec<String>,
    /// The edited dataflow's worked examples that don't hold, each with its step and test: run anyway, said here.
    pub failing: Vec<String>,
    pub steps: Vec<StepView>,
    /// What the table was made from that has changed since, by name: the column is run on them as they are now, so it
    /// may not be the table's.
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColumnField {
    pub name: String,
    pub unit: &'static str,
    pub kind: FieldKind,
    /// How it adds up over a group of units (the Reserves case tab's units table adds its groups so, decision 12).
    pub rule: FieldRule,
}

/// What a column is run on that isn't saved (decision 0082, points 4 and 5): the dataflow as edited, and parameter tables
/// as edited, each standing in for the saved one with its id. Nothing is kept: the run reads them, the project doesn't.
#[derive(Debug, Clone, Default)]
pub struct Unsaved {
    pub dataflow: Option<Arc<Dataflow>>,
    pub tables: Vec<(ObjectId, Arc<ParameterTable>)>,
}

impl Unsaved {
    /// Only the dataflow as edited.
    pub fn flow(dataflow: Arc<Dataflow>) -> Self {
        Self { dataflow: Some(dataflow), tables: Vec::new() }
    }

    /// The project's objects, an edited parameter table in place of its saved one; each edited table checked first.
    pub(crate) fn reader<'a>(&'a self, project: &'a zd_core::Project) -> Result<impl Fn(ObjectId) -> Result<Arc<Object>, CommandError> + 'a, CommandError> {
        for (id, table) in &self.tables {
            let name = project.object(*id).map_or_else(|| "a parameter table".to_string(), |o| o.name.clone());
            table.check().map_err(|e| CommandError::Invalid(format!("{name} as edited: {e}")))?;
        }
        Ok(move |id: ObjectId| {
            let object = project.object(id).cloned().ok_or(CommandError::MissingObject(id))?;
            Ok(match self.tables.iter().find(|(t, _)| *t == id) {
                Some((_, table)) if matches!(object.body, Body::ParameterTable(_)) => {
                    let mut edited = (*object).clone();
                    edited.body = Body::ParameterTable(table.clone());
                    Arc::new(edited)
                }
                _ => object,
            })
        })
    }
}

/// Every block of a reserves table's case at one step (Tables and scripts plan, decision 10): what the Dataflow tab shows
/// for one block, for all of them at once, as a table to group and add up.
#[derive(Debug, Clone, Serialize)]
pub struct StepUnits {
    /// The step the units are after: `as input` for none.
    pub step: String,
    /// The levels above the seam, which make a column: the table's first columns.
    pub upper: Vec<String>,
    /// Block columns run to the step.
    pub columns: usize,
    /// Columns that stopped before the step, each with why: their units aren't in the table.
    pub stopped: Vec<String>,
    /// A row a unit: its column's words, its name, its labels, then each field with its unit and how it adds up.
    #[serde(skip)]
    pub table: Table,
}

/// One working section or run of waste between them, top down: its number, whether it's coal, its name and its units.
#[derive(Debug, Clone)]
struct Section {
    id: u32,
    coal: bool,
    name: String,
    units: Vec<UnitId>,
}

/// A leaf's pieces by the folder they were written to.
type Folders = BTreeMap<String, Vec<Vec<f64>>>;

/// What a reserves table was made from that has changed since (decision 4 of 0099): its blocks revised since the run
/// that last wrote the table read them (an attribute typed in the grid, a block cut again), anything else it read by
/// name (its dataflow, a parameter table, the seam model), and how many of its inputs are gone. Nothing runs again by
/// itself (rule 4): the Tables tab says so, with Run again (0085).
#[derive(Debug, Clone, Default, Serialize)]
pub struct ChangedSince {
    pub blocks: usize,
    pub others: Vec<String>,
    pub gone: usize,
    /// Row dataflows put on its steps since, by name, which haven't run.
    pub not_run: Vec<String>,
}

impl ChangedSince {
    pub fn is_empty(&self) -> bool {
        self.blocks == 0 && self.others.is_empty() && self.gone == 0 && self.not_run.is_empty()
    }
}

/// One thing a table's run read that has changed or gone since: a block or anything else, by name, or one gone.
pub(crate) enum ReadSince {
    Block(String),
    Other(String),
    Gone,
}

fn outcome(prepared: &Prepared, p: &RunReservesParams, ran: Vec<Ran>, stopped: Vec<Stopped>, started: Instant, when: &str, setup: &zd_core::TableSetup) -> Outcome {
    let mut cases: BTreeMap<&str, Vec<&Ran>> = BTreeMap::new();
    for r in &ran {
        cases.entry(r.key.case.as_str()).or_default().push(r);
    }
    let mut changes = Vec::new();
    let mut messages = Vec::new();
    // Blocks stopped and solids no level placed, whose volume is in none of the run's tables.
    let mut short = Vec::new();
    if !stopped.is_empty() {
        let all = ran.len() + stopped.len();
        short.push(format!("{} of {all} block{} left out", stopped.len(), plural(all)));
    }
    if !prepared.unplaced.is_empty() {
        let n = prepared.unplaced.len();
        short.push(format!("{n} solid{} not placed on the levels", plural(n)));
    }
    let left_out = short.join("; ");
    let mut tonnes_said = Vec::new();
    for (case, of) in &cases {
        let (mut table, said) = table_of(prepared, of, when, &left_out);
        table.set_setup(setup.clone());
        // Its levels are the dataflow's, each with its default word (decision 0129, workstream 3): written, not guessed.
        table.start_levels(prepared.dataflow.table_levels());
        zd_core::table_model::settle_written(&mut table);
        let rows = table.rows();
        let name = p.name.replace("{dataflow}", &prepared.name).replace("{case}", case);
        tonnes_said.extend(said.into_iter().map(|words| if cases.len() > 1 { format!("{name}: {words}") } else { words }));
        changes.push(Change::Create { name: name.clone(), layer: p.layer.clone(), attributes: Attributes::new(), body: Body::Table(Arc::new(table)) });
        messages.push(format!("{name}: {} block{}, {rows} lea{}", of.len(), plural(of.len()), if rows == 1 { "f" } else { "ves" }));
    }
    let steps: Vec<&str> = prepared.steps.iter().map(|(n, _, _)| n.as_str()).collect();
    let mut head = format!(
        "{} of {} block{} ran through {}",
        ran.len(),
        ran.len() + stopped.len(),
        plural(ran.len() + stopped.len()),
        if steps.is_empty() { "no steps".to_string() } else { steps.join(", ") }
    );
    // Plus 0.0 so no columns says 0.0, never -0.0.
    let volume: f64 = ran.iter().map(|r| r.input_volume).sum::<f64>() + 0.0;
    let worst = ran.iter().map(|r| (r.imbalance / r.input_volume.max(1.0)).abs()).fold(0.0, f64::max);
    head.push_str(&format!("; {volume:.1} m3 in, every column balanced to {worst:.1e} of its volume; {:.0} ms", started.elapsed().as_secs_f64() * 1000.0));
    // The balance after every run (decision 0077): what came out of each column is what went in, to rounding.
    let unbalanced: Vec<String> = ran
        .iter()
        .filter(|r| (r.imbalance / r.input_volume.max(1.0)).abs() > BALANCE_TOLERANCE)
        .map(|r| format!("{} ({:+.3} m3)", r.key.words(), r.imbalance))
        .collect();
    messages.insert(0, head);
    let mut outcome = Outcome::new(changes);
    for m in messages {
        outcome = outcome.message(m);
    }
    let mut counts: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    let mut named: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for r in &ran {
        for (what, (n, v)) in &r.said.counts {
            let c = counts.entry(what.as_str()).or_default();
            c.0 += n;
            c.1 += v;
        }
        for (check, blocks) in &r.said.named {
            named.entry(check.as_str()).or_default().extend(blocks.iter().map(String::as_str));
        }
    }
    for words in tonnes_said {
        outcome.notes.push(Note::warning(Code::ReservesNoTonnes, words));
    }
    if !unbalanced.is_empty() {
        let n = unbalanced.len();
        let mut words: Vec<String> = unbalanced.iter().take(NAMED).cloned().collect();
        if n > NAMED {
            words.push(format!("and {} more", n - NAMED));
        }
        outcome.notes.push(Note::warning(Code::ReservesUnbalanced, format!("{n} column{} didn't keep its volume: {}", plural(n), words.join(", "))));
    }
    for (what, (n, v)) in counts {
        let code = if what.starts_with("printed by ") {
            Code::ReservesFormulaSaid
        } else if what.contains("small volume") {
            Code::ReservesSmallVolume
        } else if what.contains("underburden") {
            Code::ReservesUnderburden
        } else {
            Code::ReservesDefaulted
        };
        outcome.notes.push(Note::new(Severity::Info, Some(code), format!("{n} unit{} {what}, {v:.1} m3", plural(n))));
    }
    for (check, blocks) in named {
        let mut words: Vec<String> = blocks.iter().take(NAMED).map(|b| b.to_string()).collect();
        if blocks.len() > NAMED {
            words.push(format!("and {} more", blocks.len() - NAMED));
        }
        let what = if check.starts_with("ROM section") || check.starts_with("short of") { "" } else { " block" };
        let n = blocks.len();
        let label = if what.is_empty() { format!("{n} {check}") } else { format!("{n}{what}{} {check}", plural(n)) };
        outcome.notes.push(Note::warning(Code::ReservesOutOfRange, format!("{label}: {}", words.join(", "))));
    }
    if !stopped.is_empty() {
        let mut words: Vec<String> = stopped.iter().take(NAMED).map(|s| s.why.clone()).collect();
        if stopped.len() > NAMED {
            words.push(format!("and {} more", stopped.len() - NAMED));
        }
        outcome.notes.push(Note::warning(Code::ReservesBlockStopped, format!("{} block{} left out: {}", stopped.len(), plural(stopped.len()), words.join("; "))));
    }
    if !prepared.unplaced.is_empty() {
        let n = prepared.unplaced.len();
        let mut levels: Vec<&str> = prepared.unplaced.iter().map(|(_, l)| l.as_str()).collect();
        levels.sort();
        levels.dedup();
        let named: Vec<&str> = prepared.unplaced.iter().take(NAMED).map(|(b, _)| b.as_str()).collect();
        outcome.notes.push(Note::warning(Code::ReservesBlockStopped, format!("{n} solid{} with no {} and no default for it left out: {}", plural(n), levels.join(" or "), named.join(", "))));
    }
    // A field read from blocks that some have no value for, said once with how many.
    for (i, f) in prepared.dataflow.fields.iter().enumerate() {
        if !matches!(f.source, FieldSource::Attribute { .. } | FieldSource::Parameter { .. }) {
            continue;
        }
        let missing = ran.iter().flat_map(|r| r.rows.iter()).filter(|piece| piece.folder.starts_with("Insitu\\") && piece.values[i].is_nan()).count();
        if missing > 0 {
            outcome.notes.push(Note::new(Severity::Info, Some(Code::ReservesValueMissing), format!("{missing} in situ piece{} with no {}: no block attribute or parameter row gave it", plural(missing), f.field.name)));
        }
    }
    outcome
}

/// A starter dataflow and parameter table from a seam model (decision 0073, point 9), so a dataflow is never built field
/// by field: volume, thickness and plan area from each block; the density and every other grid of the working section
/// from the interrogation, qualities by tonnes; every step built, in order; and a parameter table with every column
/// those steps read, a waste and a coal row to fill in, and a default row holding the underburden's 10 m.
pub fn dataflow_starter(model: &zd_core::SeamModel) -> (ParameterTable, Dataflow) {
    use zd_core::{DataflowField, ParameterRow, ValueColumn};
    use zd_reserves::Field as EngineField;
    let density = model.density.clone();
    let mut qualities: Vec<String> = Vec::new();
    for h in model.working_section() {
        for code in h.grids.keys() {
            if *code != density && !qualities.contains(code) {
                qualities.push(code.clone());
            }
        }
    }
    let field = |name: &str, kind, add_up, source| DataflowField { field: EngineField::new(name, kind, add_up), source };
    // Geometry as solid.measure wrote it onto the blocks (decision 0074): the dataflow reads the data table.
    let measured = |name: &str| FieldSource::Attribute { attribute: name.to_string() };
    let mut fields = vec![
        field("volume", FieldKind::Volume, FieldRule::AddsUp, measured("volume")),
        // True thickness: what the seam rules and loss and dilution thicknesses are about (Tim, 15 November 2026).
        field("thickness", FieldKind::Thickness, FieldRule::stacked(), measured("true_thickness")),
        field("area", FieldKind::Area, FieldRule::footprint(), measured("plan_area")),
        field("length", FieldKind::Length, FieldRule::block_own(), measured("length")),
        // The rest of a block's geometry as solid.measure wrote it (decision 0086): its width and dip, a column's largest
        // (a seam's benches share one dip), and its centroid, by volume.
        field("width", FieldKind::Length, FieldRule::block_by_area(), measured("width")),
        field("dip", FieldKind::Other, FieldRule::block_by_area(), measured("dip")),
        field("centroid_x", FieldKind::Other, FieldRule::by_volume(), measured("centroid_x")),
        field("centroid_y", FieldKind::Other, FieldRule::by_volume(), measured("centroid_y")),
        field("centroid_z", FieldKind::Other, FieldRule::by_volume(), measured("centroid_z")),
        field(&density, FieldKind::Density, FieldRule::by_volume(), FieldSource::Attribute { attribute: density.clone() }),
    ];
    for q in &qualities {
        if ["mad", "mis", "mrom"].contains(&q.as_str()) {
            continue;
        }
        fields.push(field(q, FieldKind::Quality, FieldRule::by_tonnes(&density), FieldSource::Attribute { attribute: q.clone() }));
    }
    // Moistures (%): air dried and in situ from a grid where the model has one, else a parameter row; ROM from a row. The
    // densities on the in situ and ROM bases the in situ step works, each moisture averaged by the tonnes on its basis.
    fields.push(field("mad", FieldKind::Moisture, FieldRule::by_tonnes(&density), FieldSource::Attribute { attribute: "mad".into() }));
    fields.push(field("rd_is", FieldKind::Density, FieldRule::by_volume(), FieldSource::Worked));
    fields.push(field("rd_rom", FieldKind::Density, FieldRule::by_volume(), FieldSource::Worked));
    fields.push(field("mis", FieldKind::Moisture, FieldRule::by_tonnes("rd_is"), FieldSource::Attribute { attribute: "mis".into() }));
    fields.push(field("mrom", FieldKind::Moisture, FieldRule::by_tonnes("rd_rom"), FieldSource::Parameter { column: "mrom".into() }));
    // Working sections read the ash under the model's own code.
    let ash = ["ash", "as", "ash_ad", "asad"].into_iter().find(|a| qualities.iter().any(|q| q == a));
    let steps = STARTER_ORDER
        .iter()
        .map(|name| {
            let mut step = DataflowStep::on(name);
            if let (true, Some(ash)) = (["working_sections", "rom_ash_cutoff"].contains(name), ash) {
                step.settings.insert("ash".into(), ash.into());
            }
            step
        })
        .collect();
    let mut columns = vec![
        ValueColumn::number("min_volume", "m3"),
        ValueColumn::number("max_thickness", "m"),
        ValueColumn::number("max_area", "m2"),
        ValueColumn::number("underburden_thickness", "m"),
        ValueColumn::number("mad", "%"),
        ValueColumn::number("mis", "%"),
        ValueColumn::number("mrom", "%"),
        ValueColumn::number("min_parting", "m"),
        ValueColumn::number("ws_strip_ratio", ""),
        ValueColumn::number("min_coal_thickness", "m"),
        ValueColumn::number("insitu_ash_cutoff", "%"),
        ValueColumn::text("discard"),
        ValueColumn::text("ws_split"),
        ValueColumn::number("roof_loss", "m"),
        ValueColumn::number("floor_loss", "m"),
        ValueColumn::number("edge_loss", "m"),
        ValueColumn::number("other_loss", "%"),
        ValueColumn::text("loss_between_coal"),
        ValueColumn::number("roof_dilution", "m"),
        ValueColumn::number("floor_dilution", "m"),
        ValueColumn::number("edge_dilution", "m"),
        ValueColumn::number("other_dilution", "%"),
        ValueColumn::number("rom_ash_cutoff", "%"),
        ValueColumn::text("align_dilution_mad"),
        ValueColumn::text("aggregate_sections"),
        ValueColumn::text("clean_coal_average"),
    ];
    let moistures = ["mad".to_string(), "mis".to_string(), "mrom".to_string()];
    let qualities: Vec<String> = qualities.into_iter().filter(|q| !moistures.contains(q)).collect();
    let geometry = ["thickness".to_string(), "area".to_string(), "length".to_string()];
    for q in geometry.iter().chain(std::iter::once(&density)).chain(&qualities).chain(&moistures) {
        let unit = match q.as_str() {
            "thickness" | "length" => "m",
            "area" => "m2",
            _ if *q == density => "t/m3",
            _ if moistures.contains(q) => "%",
            _ => "",
        };
        for end in ["min", "max", "default"] {
            columns.push(ValueColumn::number(&format!("{q}_{end}"), unit));
        }
    }
    let row = |material: &str| ParameterRow { when: [("material".to_string(), material.to_string())].into(), values: BTreeMap::new() };
    let default = ParameterRow { when: BTreeMap::new(), values: [("underburden_thickness".to_string(), ParamValue::Number(UNDERBURDEN_THICKNESS))].into() };
    let table = ParameterTable { filters: vec!["material".into(), "seam".into()], columns, rows: vec![row("waste"), row("coal"), default] };
    let mut dataflow = Dataflow { levels: zd_core::default_levels(), fields, steps, ..Dataflow::default() };
    super::with_starter_formulas(&mut dataflow);
    // Small volumes, loss, dilution and the ROM ash cut-off as starter Move steps a site reads and edits (0115).
    zd_core::starter_steps::with_starter_steps(&mut dataflow);
    (table, dataflow)
}

impl crate::Session {
    /// Saves a starter parameter table and a dataflow reading it (decision 0073, point 9), from a seam model: two runs,
    /// `parameters.save` then `dataflow.save`, each logged and undone like any. Gives back the table's and the dataflow's
    /// ids. The dataflow is named `name` and its settings `<name> assumptions`; where either name is taken (another
    /// table's starter), both take the first number free, `Reserves 2` and `Reserves 2 assumptions`.
    pub fn dataflow_starter(&mut self, model: ObjectId, name: &str) -> Result<(ObjectId, ObjectId), CommandError> {
        let taken = |n: &str| self.project().objects().any(|o| o.name.eq_ignore_ascii_case(n));
        let base = name.trim();
        let mut name = base.to_string();
        let mut k = 2;
        while taken(&name) || taken(&format!("{name} assumptions")) {
            name = format!("{base} {k}");
            k += 1;
        }
        let name = name.as_str();
        let object = self.project().object(model).cloned().ok_or(CommandError::MissingObject(model))?;
        let Body::SeamModel(m) = &object.body else {
            return Err(CommandError::WrongKind { id: model, expected: ObjectKind::SeamModel, found: object.kind() });
        };
        let (table, mut dataflow) = dataflow_starter(m);
        let made = |record: crate::RunRecord| record.outputs.iter().find(|o| o.change == zd_core::ChangeKind::Created).map(|o| o.id).ok_or_else(|| CommandError::Invalid("nothing was made".into()));
        let table_record = self.run("parameters.save", serde_json::json!({ "name": format!("{name} assumptions"), "content": table }))?;
        let table_id = made(table_record)?;
        dataflow.parameters = vec![table_id];
        let flow = made(self.run("dataflow.save", serde_json::json!({ "name": name, "content": dataflow }))?)?;
        Ok((table_id, flow))
    }
}
