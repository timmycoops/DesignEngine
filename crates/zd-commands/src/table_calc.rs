//! Calculated columns (the Build Plan's "Tables and scripts plan", decision 6, `docs/decisions/0099-tables-and-scripts.md`):
//! a column worked out from each row of a table by a formula, as a reserves dataflow's formula steps are (0077), the row
//! handed over as a formula's unit is: `def formula(row, p): row.strip_ratio = row["Insitu\\Waste\\volume"] / …`.
//!
//! A formula reads the row's numbers and words by their columns, the table's other calculated columns, the tables it
//! looks up, and the parameter tables the column names, a row's parameters the first row of them that fits its words and
//! numbers, as a row dataflow's are (`row_units`, decision 0129, workstream 4). It gives a number, or words where the
//! column holds them (a stage, a date). Every reader of a table works its formulas out through [`Worked`], in the order
//! they need (Table calculations plan, TC1, `docs/decisions/0150-formulas-read-anything.md`). It's checked as formulas
//! are, every problem on its line, and traced on a row or a group line by line. A group's value is worked again on the
//! group's own inputs, each added up by its rule (a ratio's way), or worked on each row and then added up (summed, the
//! largest, the smallest, or weighted by a column).

use std::sync::Arc;

use serde::Serialize;
use zd_core::{CalculatedColumn, FieldRule, ColumnValues, ObjectId, ParameterTable, Table, TableColumn};
use zd_script::{ColumnInput, Declared, FieldDecl, Formula, Here, Problem, RowSets, ScriptValue, TableRows, UnitInput};

use crate::builtin::{FormulaTraceView, TraceLineView};
use crate::builtin::FormulaProblem;
use crate::calc_order;
pub use crate::calc_schedule::{ScenarioToRead, scenarios_to_read};
use crate::calc_schedule::Runs;
pub use crate::calc_lookups::{bound, written_out};
use crate::reserves_view::add_up_column;
use crate::row_units;
use crate::table_periods::Parts;

/// The project's objects a calculated column reads, by id: its parameter tables, the scripts it loads and the tables it
/// looks up.
pub type ParameterLookup<'a> = &'a dyn ReadById;

/// Where what a calculated column reads is read from: the project, what a run reads (each recorded as an input), or any
/// function from an id to its object.
pub trait ReadById {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>>;

    /// The name it had last where it's gone, to say which it was (decision 0059).
    fn last_name(&self, _id: ObjectId) -> Option<String> {
        None
    }

    /// The output of a scenario's last run, by the scenario's id (decision 0152); none where it hasn't been run.
    fn run_of(&self, _scenario: ObjectId) -> Option<Arc<zd_core::Object>> {
        None
    }

    /// The project it's all in, for what goes past reading an object: a scenario's setup.
    fn project(&self) -> Option<&zd_core::Project> {
        None
    }

    /// Where a looked up table's own formulas are being worked out: which table, and the columns of other tables being
    /// worked out round it. None on the table a planner asked about.
    fn within(&self) -> Option<(ObjectId, &[(ObjectId, String)])> {
        None
    }
}

impl<F: Fn(ObjectId) -> Option<Arc<zd_core::Object>>> ReadById for F {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self(id)
    }
}

impl ReadById for zd_core::Project {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self.object(id).cloned()
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.last_name(id).map(String::from)
    }

    fn run_of(&self, scenario: ObjectId) -> Option<Arc<zd_core::Object>> {
        let name = &self.object(scenario)?.name;
        crate::builtin::output_of(self, name).and_then(|(o, _)| self.object(o.id)).cloned()
    }

    fn project(&self) -> Option<&zd_core::Project> {
        Some(self)
    }
}

impl ReadById for crate::Inputs<'_> {
    fn held(&self, id: ObjectId) -> Option<Arc<zd_core::Object>> {
        self.object(id).ok().cloned()
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.project().last_name(id).map(String::from)
    }

    fn run_of(&self, scenario: ObjectId) -> Option<Arc<zd_core::Object>> {
        ReadById::run_of(self.project(), scenario).and_then(|o| self.held(o.id))
    }

    fn project(&self) -> Option<&zd_core::Project> {
        Some(crate::Inputs::project(self))
    }
}

/// The names a calculated column's formula is given: every number column of the table and every other calculated column
/// that gives numbers, and the column itself, which it sets; every word column, and the calculated ones that give words,
/// as labels; and its parameter tables' columns.
pub fn declared(table: &Table, calculated: &[CalculatedColumn], column: &CalculatedColumn, parameters: &[Arc<ParameterTable>]) -> Declared {
    let others = || calculated.iter().filter(|c| c.name != column.name && table.column(&c.name).is_none());
    let mut fields: Vec<FieldDecl> = table
        .columns
        .iter()
        .filter(|c| matches!(c.values, ColumnValues::Number(_)))
        .map(|c| FieldDecl::number(&c.name, &c.unit))
        .chain(others().filter(|c| !c.words).map(|c| FieldDecl::number(&c.name, &c.unit)))
        .collect();
    fields.push(if column.words { FieldDecl::text(&column.name) } else { FieldDecl::number(&column.name, &column.unit) });
    let words = table.columns.iter().filter(|c| matches!(c.values, ColumnValues::Text(_))).map(|c| c.name.clone());
    let labels = words.chain(others().filter(|c| c.words).map(|c| c.name.clone())).collect();
    let mut params: Vec<FieldDecl> = Vec::new();
    for t in parameters {
        for c in &t.columns {
            if !params.iter().any(|p| p.name == c.name) {
                params.push(if c.text { FieldDecl::text(&c.name) } else { FieldDecl::number(&c.name, &c.unit) });
            }
        }
    }
    Declared { fields, labels, parameters: params, libraries: Default::default(), lookups: Default::default() }
}

/// Its parameter tables, by the ids it names; one gone is said by the name it had last.
pub fn parameter_tables(column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Result<Vec<Arc<ParameterTable>>, String> {
    column
        .parameters
        .iter()
        .map(|&id| match lookup.held(id).map(|o| o.body.clone()) {
            Some(zd_core::Body::ParameterTable(t)) => Ok(t),
            _ => Err(match lookup.last_name(id) {
                Some(name) => format!("it reads {name}, a parameter table since deleted"),
                None => "it reads a parameter table since deleted".to_string(),
            }),
        })
        .collect()
}

/// A calculated column ready to work out: its formula compiled against the table, its parameter tables, and the columns
/// it reads.
struct Calc<'a> {
    column: &'a CalculatedColumn,
    formula: Formula,
    parameters: Vec<Arc<ParameterTable>>,
    /// The number columns its formula reads, read off its source: only those are handed over, and the word columns.
    numbers: Vec<String>,
    words: Vec<String>,
    /// The other calculated columns it reads, worked out before it.
    worked: Vec<String>,
    /// The columns its parameter tables' rows filter on: what a row is matched on.
    keys: std::collections::HashSet<String>,
    /// Every row of the table, where it reads other rows (`rows(…)`, decision 0151); none of them, only which row it's
    /// on, where it reads a run of the schedule (decision 0152).
    others: Option<Arc<RowSets>>,
}

impl Calc<'_> {
    /// Units handed over with which rows of the table each is.
    fn input(&self, units: Vec<UnitInput>, here: impl Iterator<Item = Here>) -> ColumnInput {
        let rows = self.others.as_ref().map(|sets| TableRows { sets: sets.clone(), here: here.collect() });
        ColumnInput { units, rows, ..Default::default() }
    }

    fn group_input(&self, unit: UnitInput, rows: &[usize]) -> ColumnInput {
        self.input(vec![unit], std::iter::once_with(|| Here::Group(rows.iter().map(|&r| r as u32).collect())))
    }
}

fn joined(problems: &[Problem]) -> String {
    problems.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; ")
}

/// The formula compiled against the table and the calculated columns it reads: every problem with its line, any one
/// refusing it.
fn compile<'a>(table: &Table, calculated: &'a [CalculatedColumn], column: &'a CalculatedColumn, worked: &[usize], runs: &Runs<'_>, lookup: ParameterLookup<'_>) -> Result<Calc<'a>, Vec<Problem>> {
    let said = |e: String| vec![Problem { message: e, line: None, unit: None }];
    let parameters = parameter_tables(column, lookup).map_err(said)?;
    let worked: Vec<String> = worked.iter().map(|&i| calculated[i].name.clone()).collect();
    let mut names = declared(table, calculated, column, &parameters);
    let built_up = row_units::reads_names_worked_out(&column.script);
    if built_up {
        // A calculated column it's not known to read isn't worked out for it: named as it runs, that stops it, said,
        // rather than reading as empty.
        let unknown = |n: &str| table.column(n).is_none() && n != column.name && !worked.iter().any(|w| w == n);
        names.fields.retain(|f| !unknown(&f.name));
        names.labels.retain(|l| !unknown(l));
    }
    names.libraries = crate::builtin::libraries_of(&|id| lookup.held(id), &column.scripts).map_err(said)?;
    let (named, schedules) = crate::calc_lookups::looked_up(table, column, runs, lookup).map_err(said)?;
    let looks_up_ranges = row_units::names_ranges(&named);
    let read = parameters.iter().map(|p| ("its parameters,", p.as_ref()));
    let looked = named.iter().filter_map(|(n, t)| if let zd_script::LookedUp::Parameters(p) = t { Some((n.as_str(), p.as_ref())) } else { None });
    row_units::check_ranges(&table.ranges, read.chain(looked)).map_err(said)?;
    // Where a run is read, the formula is told which row it's on.
    let others = (!schedules.is_empty()).then(|| Arc::new(RowSets::new(Arc::new(Table::default()), Vec::new(), Vec::new(), Vec::new())));
    names.lookups = Arc::new(zd_script::Lookups { own: parameters.clone(), named, schedules });
    let formula = Formula::compile(&column.script, names)?;
    // The columns it names by dot, and those in brackets (`row["ROM ratio"]`), as a row dataflow's formula step reads
    // them. A name read in a way the source scan can't see (built up in a loop): every column, to be safe.
    let dotted = zd_script::names_read(&column.script);
    let read = |c: &&TableColumn| dotted.contains(&c.name) || row_units::names_in_quotes(&column.script, &c.name);
    let of = |number: bool| {
        let all = || table.columns.iter().filter(move |c| matches!(c.values, ColumnValues::Number(_)) == number);
        let named: Vec<String> = all().filter(read).map(|c| c.name.clone()).collect();
        if built_up { all().map(|c| c.name.clone()).collect() } else { named }
    };
    let mut keys = row_units::filter_keys(&parameters);
    if looks_up_ranges {
        keys.insert(zd_core::ranges::RANGE_KEY.into());
    }
    Ok(Calc { column, formula, parameters, numbers: of(true), words: of(false), worked, keys, others })
}

/// What working a column out said: rows the formula stopped on, by the first's row and line, and how many.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CalcSaid {
    pub column: String,
    pub stopped: usize,
    pub first: Option<String>,
}

/// A calculated column worked out: its formula, its value on each row asked for, and what stopped it.
struct WorkedColumn<'a> {
    calc: Calc<'a>,
    values: TableColumn,
    /// The columns its rule totals by, where one of them is worked out itself: a total finds them beside it here.
    weighed: Option<Table>,
    /// Worked out on every row of the table, so other rows can be read.
    every: bool,
}

/// What to work out: these rows, or only what a group of them comes to.
#[derive(Clone, Copy)]
pub(crate) struct On<'r> {
    rows: &'r [usize],
    /// A column nothing else reads, worked from its inputs, isn't worked on each row: only its totals are asked for.
    totals_only: bool,
}

impl<'r> From<&'r [usize]> for On<'r> {
    fn from(rows: &'r [usize]) -> On<'r> {
        On { rows, totals_only: false }
    }
}

impl<'r> On<'r> {
    pub(crate) fn totals_of(rows: &'r [usize]) -> On<'r> {
        On { rows, totals_only: true }
    }
}

/// A table's calculated columns worked out together (Table calculations plan, TC1): those asked for and every one they
/// read, each after what it reads, on the rows asked for. What's read from here is what every view and command shows, so
/// a formula has one value wherever it's read.
pub struct Worked<'a> {
    table: &'a Table,
    columns: Vec<WorkedColumn<'a>>,
    /// Those that can't be worked out, each with why.
    pub refused: Vec<(String, String)>,
    /// Those with rows their formula stopped on, the columns read before those that read them.
    pub said: Vec<CalcSaid>,
    /// What's said of the scenarios whose last runs they read: one not run yet, or run before the table changed.
    pub of_runs: Vec<String>,
    /// What's said of the parameter tables they're matched to by something these rows haven't got.
    pub passed_over: Vec<String>,
    /// The table's rows in its own order, once a formula steps along them.
    order: std::cell::OnceCell<Vec<u32>>,
}

impl<'a> Worked<'a> {
    /// The calculated columns of `table` that `wanted` names, worked out on `rows`; `label` names a row where a formula
    /// stops on it. A name a column of values has is left to that column.
    pub fn out(table: &'a Table, wanted: &dyn Fn(&str) -> bool, rows: &[usize], label: &dyn Fn(usize) -> String, lookup: ParameterLookup<'_>) -> Worked<'a> {
        Self::out_of(table, &table.calculated, wanted, rows.into(), label, lookup, None)
    }

    /// As [`Worked::out`], for what groups of its rows come to and never a row's own value.
    pub(crate) fn totals(table: &'a Table, wanted: &dyn Fn(&str) -> bool, rows: &[usize], lookup: ParameterLookup<'_>) -> Worked<'a> {
        Self::out_of(table, &table.calculated, wanted, On::totals_of(rows), &row_label(table), lookup, None)
    }

    /// As [`Worked::out`] on some of the parts of a table's rows (decision 0153), what they read of other rows read from
    /// `whole`, the table's own.
    pub(crate) fn on_parts(parts: &'a Parts, wanted: &dyn Fn(&str) -> bool, on: On<'_>, label: &dyn Fn(usize) -> String, lookup: ParameterLookup<'_>, whole: &Worked<'_>) -> Worked<'a> {
        Self::out_of(&parts.table, &parts.table.calculated, wanted, on, label, lookup, Some((parts, whole)))
    }

    /// As [`Worked::out`], with the calculated columns given apart from the table: one being edited among its others.
    fn out_of(table: &'a Table, calculated: &'a [CalculatedColumn], wanted: &dyn Fn(&str) -> bool, on: On<'_>, label: &dyn Fn(usize) -> String, lookup: ParameterLookup<'_>, parts: Option<(&Parts, &Worked<'_>)>) -> Worked<'a> {
        let mut order = calc_order::in_order(table, calculated, wanted, lookup);
        let mut out = Worked { table, columns: Vec::with_capacity(order.at.len()), refused: Vec::new(), said: Vec::new(), of_runs: Vec::new(), passed_over: Vec::new(), order: Default::default() };
        let runs = parts.map_or_else(Runs::default, |(p, whole)| Runs::on_parts(p, whole.table));
        // Parts read the whole table's other rows, worked out there.
        let every = if parts.is_some() { vec![false; calculated.len()] } else { order.on_every_row() };
        let all: Vec<usize> = if every.contains(&true) { (0..table.rows()).collect() } else { Vec::new() };
        // A part that's all of its row has the row's own values: only blocks dug over a period's end are worked out again.
        let (own, split): (Vec<usize>, Vec<usize>) = on.rows.iter().partition(|&&i| parts.is_some_and(|(p, _)| p.full[i]));
        for &i in &order.at {
            let c = &calculated[i];
            // Every one that reads it comes after it, and is asked for or read by one that is.
            let total_only = on.totals_only && !every[i] && c.rule == FieldRule::FromInputs && !order.at.iter().any(|&j| order.reads[j].contains(&i));
            let reads = &order.reads[i];
            let why = order.refused[i].clone().or_else(|| reads.iter().chain(&order.through[i]).find_map(|&d| order.refused[d].as_ref().map(|w| format!("it reads {}, which can't be worked out: {w}", calculated[d].name))));
            let made = match why {
                Some(why) => Err(why),
                None => compile(table, calculated, c, reads, &runs, lookup).map_err(|p| joined(&p)),
            };
            match made {
                Ok(mut calc) => {
                    // A part's table holds only the columns it needs: the whole table says it.
                    if parts.is_none() {
                        out.passed_over.extend(crate::calc_lookups::passed_over(table, calculated, c, lookup));
                    }
                    let others = match parts {
                        None => out.other_rows(c, calculated, lookup),
                        Some((p, whole)) => whole.other_rows(c, calculated, lookup).map(|s| s.for_parts(p.of.clone())),
                    };
                    calc.others = others.map(Arc::new).or(calc.others);
                    out.work(calc, if total_only { &[] } else if every[i] { &all } else { &split }, label);
                    if let Some((p, whole)) = parts {
                        out.take_from(whole, &p.of, &own);
                    }
                }
                Err(why) => {
                    out.refused.push((c.name.clone(), why.clone()));
                    order.refused[i] = Some(why);
                }
            }
        }
        out.of_runs = runs.into_said();
        out
    }

    /// The table's rows as a formula reads other rows of them: every one, whatever the screen shows, with the columns it
    /// names and those formulas worked out before it. None where it reads none.
    fn other_rows(&self, c: &CalculatedColumn, calculated: &[CalculatedColumn], lookup: ParameterLookup<'_>) -> Option<RowSets> {
        let read = calc_order::own_rows_read(c, lookup);
        if read.is_empty() {
            return None;
        }
        let any = read.iter().any(|r| r.built);
        let named = |n: &str| read.iter().any(|r| r.names(n));
        let mut columns: Vec<TableColumn> = self.table.columns.iter().filter(|c| any || named(&c.name)).cloned().collect();
        let on_every_row = self.columns.iter().filter(|w| w.every && (any || named(&w.values.name))).map(|w| &w.values);
        let worked: Vec<String> = on_every_row.clone().map(|v| v.name.clone()).collect();
        columns.extend(on_every_row.cloned());
        let left_out = self.table.columns.iter().map(|c| &c.name).chain(calculated.iter().map(|c| &c.name)).filter(|n| columns.iter().all(|c| c.name != **n)).cloned().collect();
        let order = self.order.get_or_init(|| self.table.own_order()).clone();
        Some(RowSets::new(Arc::new(Table { columns, ..Default::default() }), order, worked, left_out))
    }

    /// Works a column out on `rows` (the rest none): a row its formula stops on (a division by an empty coal, words where
    /// a number is) has no value, said, and the rest go on. Rows are run a batch at a time, and only a batch the formula
    /// stops in a row at a time, so many such rows stay quick.
    fn work(&mut self, calc: Calc<'a>, rows: &[usize], label: &dyn Fn(usize) -> String) {
        let column = calc.column;
        let input = calc.input(rows.iter().map(|&r| self.row_unit(&calc, r)).collect(), rows.iter().map(|&r| Here::Row(r as u32)));
        let (sets, stopped) = row_units::run_in_batches(&calc.formula, &input);
        let mut values = if column.words { ColumnValues::Text(vec![None; self.table.rows()]) } else { ColumnValues::Number(vec![None; self.table.rows()]) };
        for s in sets {
            match (&mut values, s.get(&column.name)) {
                (ColumnValues::Number(v), Some(ScriptValue::Number(x))) if x.is_finite() => v[rows[s.unit]] = Some(*x),
                (ColumnValues::Text(v), Some(ScriptValue::Text(w))) if !w.is_empty() => v[rows[s.unit]] = Some(w.clone()),
                _ => {}
            }
        }
        if let Some((u, p)) = stopped.first() {
            // A formula of one line has no line to find.
            let one = crate::calc_lookups::one_line(&column.name, &column.script).is_some();
            let p = &Problem { line: p.line.filter(|_| !one), ..p.clone() };
            self.said.push(CalcSaid { column: column.name.clone(), stopped: stopped.len(), first: Some(row_units::stopped_words(&label(rows[*u]), p)) });
        }
        // With its own rule, for what totals it: a path's pieces by their coal, say.
        let rule = Some(column.rule.clone()).filter(|r| !column.words && *r != FieldRule::FromInputs);
        let values = TableColumn { rule, values, ..TableColumn::number(&column.name, &column.unit, Vec::new()) };
        let weighed = self.weighed(column);
        self.columns.push(WorkedColumn { calc, values, weighed, every: rows.len() == self.table.rows() });
    }

    /// The column just worked out given another's values on `rows`, each the row `of` names there.
    fn take_from(&mut self, whole: &Worked<'_>, of: &[u32], rows: &[usize]) {
        let Some(c) = self.columns.last_mut() else { return };
        match (&mut c.values.values, whole.column(&c.values.name).map(|w| &w.values)) {
            (ColumnValues::Number(v), Some(ColumnValues::Number(w))) => rows.iter().for_each(|&i| v[i] = w[of[i] as usize]),
            (ColumnValues::Text(v), Some(ColumnValues::Text(w))) => rows.iter().for_each(|&i| v[i].clone_from(&w[of[i] as usize])),
            _ => {}
        }
    }

    /// A table of the columns a rule totals by, where one is a calculated column: none where they're all the table's own.
    fn weighed(&self, c: &CalculatedColumn) -> Option<Table> {
        let names: Vec<String> = calc_order::weights_of(&c.rule).iter().map(|w| Table::named_beside(&c.name, w)).collect();
        if names.iter().all(|n| self.table.column(n).is_some()) {
            return None;
        }
        let columns = names.iter().filter_map(|n| self.table.column(n).or_else(|| self.column(n)).cloned()).collect();
        Some(Table { columns, ..Default::default() })
    }

    fn at(&self, name: &str) -> Option<&WorkedColumn<'a>> {
        self.columns.iter().find(|c| c.values.name == name)
    }

    /// A calculated column's values, on the rows asked for; none for one that can't be worked out, or wasn't asked for.
    pub fn column(&self, name: &str) -> Option<&TableColumn> {
        self.at(name).map(|c| &c.values)
    }

    /// Whether a formula worked out reads a column of the table: on its row, to match its parameters, or to total by.
    pub(crate) fn reads(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        self.columns.iter().any(|c| {
            let calc = &c.calc;
            calc.numbers.iter().chain(&calc.words).any(|n| n == name) || calc.keys.contains(&lower) || calc_order::weights_of(&calc.column.rule).iter().any(|w| Table::named_beside(&calc.column.name, w) == name)
        })
    }

    /// Whether a formula worked out names a column as one it reads on its row: handing the whole row to a lookup isn't.
    pub(crate) fn reads_by_name(&self, name: &str) -> bool {
        self.columns.iter().any(|c| {
            let script = &c.calc.column.script;
            zd_script::names_read(script).iter().any(|n| n == name) || row_units::read_in_quotes(script, name)
        })
    }

    /// Whether a formula worked out reads what a scenario did.
    pub(crate) fn reads_a_run(&self) -> bool {
        self.columns.iter().any(|c| !zd_core::scenarios_in(&c.calc.column.script).is_empty())
    }

    /// Why a column can't be worked out.
    pub fn why_not(&self, name: &str) -> Option<&str> {
        self.refused.iter().find(|(n, _)| n == name).map(|(_, why)| why.as_str())
    }

    /// The unit a row is handed over as: the numbers and words it reads, the calculated columns among them, and its
    /// parameters, matched on its words and numbers.
    fn row_unit(&self, calc: &Calc<'_>, row: usize) -> UnitInput {
        let mut fields = row_units::row_fields(self.table, row, &|c| calc.numbers.contains(&c.name) || calc.words.contains(&c.name));
        self.blanks_as_none_of_it(&mut fields);
        for name in &calc.worked {
            let value = match self.column(name).map(|c| &c.values) {
                Some(ColumnValues::Number(v)) => v[row].map(ScriptValue::Number),
                Some(ColumnValues::Text(v)) => v[row].clone().map(ScriptValue::Text),
                None => None,
            };
            fields.push((name.as_str(), value.unwrap_or(ScriptValue::None)));
        }
        row_units::unit_of(fields, &calc.parameters, &row_units::row_attributes(self.table, row, Some(&calc.keys)))
    }

    /// A blank in a column that adds up is none of it: a waste row's coal is 0 t, as its table's own totals take it, so a
    /// block with no coal still has its cost. A blank in any other (an ash, a thickness, a rate) stays blank: what it is
    /// isn't known. So does a formula's own, which stopped there.
    fn blanks_as_none_of_it(&self, fields: &mut [(&str, ScriptValue)]) {
        for (name, value) in fields {
            if *value == ScriptValue::None && self.table.column(name).is_some_and(|c| c.rule == Some(FieldRule::AddsUp) && matches!(c.values, ColumnValues::Number(_))) {
                *value = ScriptValue::Number(0.0);
            }
        }
    }

    /// A group handed over as one unit: each number it reads added up over the group by its rule, each word where every
    /// row has the same, each calculated column its own value on the group, and the parameters for the words and numbers
    /// every row of the group shares.
    fn group_unit(&self, calc: &Calc<'_>, rows: &[usize]) -> UnitInput {
        let mut fields: Vec<(&str, ScriptValue)> = Vec::new();
        for name in &calc.numbers {
            fields.push((name.as_str(), add_up_column(self.table, name, rows).map_or(ScriptValue::None, ScriptValue::Number)));
        }
        for name in &calc.words {
            if let Some(ColumnValues::Text(v)) = self.table.column(name).map(|c| &c.values) {
                fields.push((name.as_str(), same_word(v, rows)));
            }
        }
        self.blanks_as_none_of_it(&mut fields);
        for name in &calc.worked {
            fields.push((name.as_str(), self.group(name, rows)));
        }
        row_units::unit_of(fields, &calc.parameters, &row_units::group_attributes(self.table, rows, Some(&calc.keys)))
    }

    /// A calculated column's value on a group of the rows worked: worked again on the group's own inputs, or its rows'
    /// values added up by its rule; words, where every row has the same.
    pub fn group(&self, name: &str, rows: &[usize]) -> ScriptValue {
        let Some(c) = self.at(name).filter(|_| !rows.is_empty()) else { return ScriptValue::None };
        match (&c.calc.column.rule, &c.values.values) {
            (FieldRule::FromInputs, _) => {
                let input = c.calc.group_input(self.group_unit(&c.calc, rows), rows);
                let ran = c.calc.formula.run(&input, &[0]).ok();
                match ran.as_ref().and_then(|sets| sets.first()).and_then(|s| s.get(name)) {
                    Some(ScriptValue::Number(x)) if x.is_finite() => ScriptValue::Number(*x),
                    Some(ScriptValue::Text(w)) if !w.is_empty() => ScriptValue::Text(w.clone()),
                    _ => ScriptValue::None,
                }
            }
            (FieldRule::Same(zd_core::SameTotal::Nothing), _) => ScriptValue::None,
            (FieldRule::Same(zd_core::SameTotal::Last), ColumnValues::Text(v)) => {
                self.table.last_row(rows).and_then(|r| v[r].clone()).filter(|w| !w.is_empty()).map_or(ScriptValue::None, ScriptValue::Text)
            }
            (_, ColumnValues::Text(v)) => same_word(v, rows),
            (rule, ColumnValues::Number(v)) => zd_core::table_model::total(c.weighed.as_ref().filter(|_| *rule != FieldRule::Same(zd_core::SameTotal::Last)).unwrap_or(self.table), name, rule, v, rows).map_or(ScriptValue::None, ScriptValue::Number),
        }
    }

    /// As [`Worked::group`], the number; none for words.
    pub fn group_number(&self, name: &str, rows: &[usize]) -> Option<f64> {
        match self.group(name, rows) {
            ScriptValue::Number(x) => Some(x),
            _ => None,
        }
    }

    /// What's said where a column has no value, a line each: why it can't be worked out, or the rows its formula stopped
    /// on and the first of them; and the scenarios read that haven't run, or ran before the table changed.
    pub fn notes(&self) -> Vec<String> {
        let stops = self.said.iter().map(|s| format!("{}: no value on {} row{}, {}", s.column, s.stopped, if s.stopped == 1 { "" } else { "s" }, s.first.as_deref().unwrap_or_default()));
        self.refused.iter().map(|(name, why)| format!("{name}: {why}")).chain(stops).chain(self.passed_over.iter().chain(&self.of_runs).cloned()).collect()
    }
}

/// The word every one of these rows has, or none where they differ or have none.
fn same_word(v: &[Option<String>], rows: &[usize]) -> ScriptValue {
    let mut all = rows.iter().map(|&r| v[r].as_deref().unwrap_or(""));
    let first = all.next().unwrap_or("");
    if !first.is_empty() && all.all(|w| w == first) { ScriptValue::Text(first.to_string()) } else { ScriptValue::None }
}

/// A row by its words on the table's levels, or its place where it has none.
fn row_label(table: &Table) -> impl Fn(usize) -> String + '_ {
    let levels = zd_core::leaves::levels(table);
    move |r: usize| {
        let words: Vec<String> = levels
            .iter()
            .filter_map(|l| match table.column(l).map(|c| &c.values) {
                Some(ColumnValues::Text(v)) => v[r].clone().filter(|w| !w.is_empty()),
                _ => None,
            })
            .collect();
        if words.is_empty() { format!("row {}", r + 1) } else { words.join(" › ") }
    }
}

/// The table with the calculated columns `wanted` names worked out on every row and written on a copy as values, for a
/// command that reads a table's columns by name (a schedule's process fields, rate fields and `where`s, decision 0120)
/// to read them as the grid shows them; none where it names none. A name a written column already has is left to that
/// column. One that can't be worked out is refused, naming it; the rows a formula stops on have no value, said with the
/// first, as the grid says them.
pub fn with_worked_out(table: &Table, wanted: &dyn Fn(&str) -> bool, lookup: ParameterLookup<'_>) -> Result<(Option<Table>, Vec<String>), String> {
    let asked = |c: &CalculatedColumn| wanted(&c.name) && table.column(&c.name).is_none();
    if !table.calculated.iter().any(asked) {
        return Ok((None, Vec::new()));
    }
    let rows: Vec<usize> = (0..table.rows()).collect();
    let worked = Worked::out(table, wanted, &rows, &row_label(table), lookup);
    if let Some(c) = table.calculated.iter().find(|c| asked(c) && worked.why_not(&c.name).is_some()) {
        return Err(format!("{}: {}", c.name, worked.why_not(&c.name).unwrap_or_default()));
    }
    let stops = worked.said.iter().map(|s| format!("{}: no value on {} row{}, first {}", s.column, s.stopped, if s.stopped == 1 { "" } else { "s" }, s.first.as_deref().unwrap_or_default()));
    let said = stops.chain(worked.passed_over.iter().cloned()).collect();
    let mut values: Vec<TableColumn> = worked.columns.into_iter().map(|c| c.values).collect();
    let mut out = table.clone();
    // In the table's own order, those it reads only for others left as formulas.
    for c in table.calculated.iter().filter(|c| asked(c)) {
        if let Some(at) = values.iter().position(|v| v.name == c.name) {
            out.columns.push(values.swap_remove(at));
        }
    }
    out.calculated.retain(|k| !asked(k));
    Ok((Some(out), said))
}

/// The name a formula typed in a cell of a schedule's setup is worked out under (decision 0155).
pub(crate) const IN_A_CELL: &str = "this number";

/// A formula typed in a cell worked out on some of a table's rows, the table's other calculated columns read as it reads
/// them: its values, as numbers or else words, and what it stopped on first. `label` names a row.
pub(crate) fn in_a_cell(table: &Table, formula: &CalculatedColumn, rows: &[usize], label: Option<&dyn Fn(usize) -> String>, lookup: ParameterLookup<'_>) -> Result<(ColumnValues, Option<String>), String> {
    let mut all = table.calculated.clone();
    all.push(formula.clone());
    let named = row_label(table);
    let mut first: Option<(ColumnValues, Option<String>)> = None;
    for words in [false, true] {
        all.last_mut().expect("just put there").words = words;
        let worked = Worked::out_of(table, &all, &|n| n == formula.name, rows.into(), label.unwrap_or(&named), lookup, None);
        if let Some(why) = worked.why_not(&formula.name) {
            return Err(why.to_string());
        }
        let values = worked.column(&formula.name).map(|c| c.values.clone()).ok_or("it can't be worked out")?;
        let any = match &values {
            ColumnValues::Number(v) => v.iter().any(Option::is_some),
            ColumnValues::Text(v) => v.iter().any(Option::is_some),
        };
        let stopped = worked.said.iter().find(|s| s.column == formula.name).and_then(|s| s.first.clone());
        if any {
            return Ok((values, stopped));
        }
        first.get_or_insert((values, stopped));
    }
    Ok(first.expect("tried"))
}

/// The table's calculated columns with this one among them, in place of the one of its name.
fn with_column(table: &Table, column: &CalculatedColumn) -> Vec<CalculatedColumn> {
    let mut all: Vec<CalculatedColumn> = table.calculated.iter().filter(|c| c.name != column.name).cloned().collect();
    all.push(column.clone());
    all
}

/// How a cell was worked out (decision 6, and Table calculations plan, decision 6): the formula traced on one row, or on
/// a group's own inputs, as 0077's formulas are. What it found, the lines that ran with their values, what it read, the
/// other formulas' values among it, what it set and printed, and where it stopped. A group whose rows are added up says
/// how. Nothing is kept.
pub fn trace(table: &Table, column: &CalculatedColumn, rows: &[usize], label: &str, lookup: ParameterLookup<'_>) -> Result<FormulaTraceView, String> {
    let all = with_column(table, column);
    let worked = Worked::out_of(table, &all, &|n| n == column.name, rows.into(), &row_label(table), lookup, None);
    traced(&worked, column, rows, label)
}

/// As [`trace`], on the parts of these rows dug in one period (decision 0153), by its name on the grid.
pub fn trace_in(table: &Table, column: &CalculatedColumn, rows: &[usize], label: &str, lookup: ParameterLookup<'_>, by: zd_core::ByPeriod, period: &str) -> Result<FormulaTraceView, String> {
    let all = with_column(table, column);
    let wanted = |n: &str| n == column.name;
    let whole = Worked::out_of(table, &all, &wanted, rows.into(), &row_label(table), lookup, None);
    let periods = crate::table_periods::Periods::of(table, by, lookup)?;
    let mut parts = periods.parts(rows, &crate::table_periods::needed(table, &whole, &wanted), whole.reads_a_run());
    parts.table.calculated = all.clone();
    let Some(ColumnValues::Text(said)) = parts.table.column(&periods.column).map(|c| &c.values) else { return Err("no periods".into()) };
    let on: Vec<usize> = (0..said.len()).filter(|&i| said[i].as_deref() == Some(period)).collect();
    let name = row_label(table);
    let worked = Worked::on_parts(&parts, &wanted, on.as_slice().into(), &|i| name(parts.of[i] as usize), lookup, &whole);
    traced(&worked, column, &on, label)
}

fn traced(worked: &Worked<'_>, column: &CalculatedColumn, rows: &[usize], label: &str) -> Result<FormulaTraceView, String> {
    let Some(c) = worked.at(&column.name) else {
        return Err(worked.why_not(&column.name).map_or_else(|| format!("{} is a column of the table's values", column.name), String::from));
    };
    let show = |v: &ScriptValue| v.to_string();
    let mut view = FormulaTraceView { block: label.to_string(), unit: column.name.clone(), fits: true, before: Vec::new(), lines: Vec::new(), reads: Vec::new(), sets: Vec::new(), said: Vec::new(), stopped: None };
    let input = match rows {
        [] => return Err("no rows to work it out on".into()),
        [row] => c.calc.input(vec![worked.row_unit(&c.calc, *row)], std::iter::once(Here::Row(*row as u32))),
        many if column.rule == FieldRule::FromInputs => c.calc.group_input(worked.group_unit(&c.calc, many), many),
        many => {
            let value = worked.group(&column.name, many);
            let blank = many.iter().filter(|&&r| match &c.values.values {
                ColumnValues::Number(v) => v[r].is_none(),
                ColumnValues::Text(v) => v[r].is_none(),
            }).count();
            let without = if blank == 0 { String::new() } else { format!(", {blank} of them with no value") };
            view.said.push(format!("worked out on each of {} rows{without}, {}", many.len(), rule_words(column)));
            if value != ScriptValue::None {
                view.sets.push((column.name.clone(), show(&value)));
            }
            return Ok(view);
        }
    };
    view.before = input.units[0].fields.iter().filter_map(|(n, v)| match v {
        ScriptValue::Number(x) => Some((n.clone(), Some(*x))),
        ScriptValue::None if c.calc.numbers.contains(n) => Some((n.clone(), None)),
        _ => None,
    }).collect();
    let trace = c.calc.formula.trace(&input, 0);
    view.lines = trace.lines.into_iter().map(|l| TraceLineView { line: l.line, text: l.text, values: l.values }).collect();
    for e in &trace.events {
        // Each thing once, as it's read on a row, not on a dataflow's unit.
        if let zd_script::Event::Read { what, value } = e {
            let read = (what.strip_prefix("unit.").unwrap_or(what).to_string(), show(value));
            if !view.reads.contains(&read) {
                view.reads.push(read);
            }
        }
    }
    view.sets = trace.sets.iter().map(|(k, v)| (k.clone(), show(v))).collect();
    view.said = trace.said;
    view.stopped = trace.stopped.map(|p| FormulaProblem { message: row_units::in_words(&p.message), line: p.line });
    Ok(view)
}

/// How a group's rows give its value, in words.
fn rule_words(column: &CalculatedColumn) -> String {
    match &column.rule {
        FieldRule::Same(zd_core::SameTotal::Nothing) => "and nothing shown for them together".into(),
        FieldRule::Same(zd_core::SameTotal::Last) => "the last row's shown, in the table's own order".into(),
        _ if column.words => "and shown where they're all the same".into(),
        FieldRule::AddsUp => "then added up".into(),
        FieldRule::Same(zd_core::SameTotal::Largest) => "the largest shown".into(),
        FieldRule::Same(zd_core::SameTotal::Smallest) => "the smallest shown".into(),
        FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => format!("then averaged by {}{}", w.field, w.times.as_ref().map_or(String::new(), |t| format!(" × {t}"))),
        _ => "then totalled by its rule".into(),
    }
}

/// What a calculated column's formula may use, for its editor and Copy for AI: the table's numbers with their units,
/// its words, and the parameters with theirs (words marked), the calculated ones of each marked. Names only, never a
/// value.
#[derive(Debug, Clone, Serialize)]
pub struct CalcNames {
    pub fields: Vec<(String, String)>,
    pub labels: Vec<String>,
    pub parameters: Vec<(String, String, bool)>,
    /// Those of `fields` and `labels` that are formulas themselves.
    pub calculated: Vec<String>,
}

/// A calculated column checked: its problems, each on its line, the names it may use, and whether it gives words, from
/// trying it on the first rows; none where it gave nothing there.
#[derive(Debug, Clone, Serialize)]
pub struct CalcCheck {
    pub problems: Vec<FormulaProblem>,
    pub names: CalcNames,
    pub gives_words: Option<bool>,
}

/// The rows a formula is tried on as it's checked, to say whether it gives words or numbers.
const TRIED: usize = 50;

pub fn check(table: &Table, column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> CalcCheck {
    let all = with_column(table, column);
    let parameters = parameter_tables(column, lookup).unwrap_or_default();
    let d = declared(table, &all, column, &parameters);
    let names = CalcNames {
        fields: d.fields.iter().filter(|f| f.name != column.name).map(|f| (f.name.clone(), f.unit.clone())).collect(),
        labels: d.labels.clone(),
        parameters: d.parameters.iter().map(|p| (p.name.clone(), p.unit.clone(), p.kind == zd_script::Kind::Text)).collect(),
        calculated: all.iter().map(|c| c.name.clone()).filter(|n| *n != column.name && table.column(n).is_none()).collect(),
    };
    let at = all.len() - 1;
    let order = calc_order::in_order(table, &all, &|n| n == column.name, lookup);
    let mut problems: Vec<FormulaProblem> = match compile(table, &all, column, &order.reads[at], &Runs::default(), lookup) {
        Ok(_) => Vec::new(),
        Err(p) => p.into_iter().map(|p| FormulaProblem { message: p.message, line: p.line }).collect(),
    };
    let mut say = |message: String| problems.push(FormulaProblem { message, line: None });
    // A ring it closes is its own problem; one it only reads, or a formula it reads that can't be worked out, isn't.
    if let Some(why) = &order.refused[at]
        && !why.starts_with("it reads ")
    {
        say(why.clone());
    }
    let others = all[..at].iter().filter(|c| table.column(&c.name).is_none());
    for c in others.filter(|c| row_units::sets_on_the_row(&column.script, &c.name)) {
        say(format!("the formula sets {}, which has a formula of its own: a formula sets only its own column", row_units::on_the_row(&c.name)));
    }
    if crate::calc_lookups::one_line(&column.name, &column.script).is_some() && (zd_script::names_read(&column.script).contains(&column.name) || row_units::read_in_quotes(&column.script, &column.name)) {
        say(calc_order::ring_words(&[&column.name]));
    }
    problems.extend(columns_not_there(table, &all, column, lookup));
    problems.extend(crate::calc_schedule::processes_not_there(column, lookup).into_iter().map(|(message, line)| FormulaProblem { message, line: Some(line) }));
    if problems.is_empty() && !row_units::sets_on_the_row(&column.script, &column.name) {
        problems.push(FormulaProblem { message: format!("the formula never sets `{0}`, so the column has no value: set it, `{0} = …`", row_units::on_the_row(&column.name)), line: None });
    }
    let gives_words = if problems.is_empty() { tried(table, &all, column, lookup) } else { None };
    match gives_words {
        Some(true) if !column.words => problems.push(FormulaProblem { message: format!("the formula gives words, and {} holds numbers: say it gives words or a date", column.name), line: None }),
        Some(false) if column.words => problems.push(FormulaProblem { message: format!("the formula gives numbers, and {} holds words: say it gives a number", column.name), line: None }),
        _ => {}
    }
    CalcCheck { problems, names, gives_words }
}

/// The columns a formula names of other rows that aren't there, each on its line: of its own table, or of the one it reads.
fn columns_not_there(table: &Table, all: &[CalculatedColumn], column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Vec<FormulaProblem> {
    let names = |t: &Table, calculated: &[CalculatedColumn]| -> Vec<String> { t.columns.iter().map(|c| c.name.clone()).chain(calculated.iter().map(|c| c.name.clone())).collect() };
    let mut out = Vec::new();
    for r in zd_core::rows_in(&column.script).iter().filter(|r| !r.either) {
        let (of, there) = match &r.of {
            None => (String::new(), names(table, all)),
            Some(name) => {
                let at = column.lookup_names.iter().position(|n| n == name).and_then(|i| lookup.held(column.lookups[i]));
                // One that isn't a table is said as it's looked up.
                let Some(zd_core::Body::Table(t)) = at.as_ref().map(|o| &o.body) else { continue };
                (format!(" in {name}"), names(t, &t.calculated))
            }
        };
        for n in r.unknown(&|n| there.iter().any(|t| t.eq_ignore_ascii_case(n))) {
            let message = format!("there's no column {n}{of}{}", zd_script::did_you_mean(n, there.iter().map(String::as_str)));
            out.push(FormulaProblem { message, line: Some(r.line) });
        }
    }
    out
}

/// [`check`] of a column as it's typed in its editor: written out where it's one line, with what it loads and looks up
/// found by name, each problem on the line typed rather than the one it's written out on.
pub fn check_typed(table: &Table, column: &CalculatedColumn, project: &zd_core::Project) -> CalcCheck {
    let down = usize::from(written_out(&column.name, &column.script).is_some());
    let (column, unbound) = match bound(project, column) {
        Ok(c) => (c, None),
        Err(e) => (CalculatedColumn { script: written_out(&column.name, &column.script).unwrap_or_else(|| column.script.clone()), ..column.clone() }, Some(e)),
    };
    let mut checked = check(table, &column, project);
    if let Some(e) = unbound {
        checked.problems.insert(0, FormulaProblem { message: e, line: None });
    }
    for p in &mut checked.problems {
        p.line = p.line.map(|l| l.saturating_sub(down).max(1));
    }
    checked
}

/// Whether a formula gives words, by what it gives on the table's first rows: as the column says, or as it would were it
/// the other. None where it gives nothing either way.
fn tried(table: &Table, all: &[CalculatedColumn], column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Option<bool> {
    let rows: Vec<usize> = (0..table.rows().min(TRIED)).collect();
    let gives = |words: bool| {
        let mut all = all.to_vec();
        all.last_mut()?.words = words;
        let worked = Worked::out_of(table, &all, &|n| n == column.name, rows.as_slice().into(), &|r| format!("row {}", r + 1), lookup, None);
        let any = match &worked.column(&column.name)?.values {
            ColumnValues::Number(v) => v.iter().any(Option::is_some),
            ColumnValues::Text(v) => v.iter().any(Option::is_some),
        };
        any.then_some(words)
    };
    gives(column.words).or_else(|| gives(!column.words))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_grid::{Cell, GridAsk, grid_with};
    use zd_core::TableColumn;
    use zd_core::FieldRule;

    /// Two blocks of strip 1 at 100 m³ of waste over 10 t of coal and 300 over 50, ash 10 and 20; B3 of strip 2 with no
    /// coal at all.
    fn made_up() -> Table {
        let w = |v: &[&str]| v.iter().map(|s| Some(s.to_string())).collect::<Vec<_>>();
        let n = |v: &[f64]| v.iter().map(|&x| Some(x)).collect::<Vec<_>>();
        Table {
            columns: vec![
                TableColumn::text("strip", w(&["1", "1", "2"])),
                TableColumn::text("block", w(&["B1", "B2", "B3"])),
                TableColumn::text("seam", w(&["U", "U", "L"])),
                TableColumn::adding("Insitu\\Waste\\volume", "m3", FieldRule::AddsUp, n(&[100.0, 300.0, 50.0])),
                TableColumn::adding("Insitu\\Coal\\tonnes", "t", FieldRule::AddsUp, n(&[10.0, 50.0, 0.0])),
                TableColumn::number("Insitu\\Coal\\ash", "%", n(&[10.0, 20.0, 15.0])),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        }
        .with_levels_from_words()
    }

    fn calc(name: &str, script: &str, adds: zd_core::FieldRule) -> CalculatedColumn {
        CalculatedColumn { name: name.into(), unit: String::new(), script: script.into(), words: false, rule: adds, parameters: Vec::new(), scripts: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new(), measure: false }
    }

    const RATIO: &str = "def formula(row):\n    row.strip_ratio = row[\"Insitu\\\\Waste\\\\volume\"] / row[\"Insitu\\\\Coal\\\\tonnes\"]\n";

    fn none(_: ObjectId) -> Option<Arc<zd_core::Object>> {
        None
    }

    fn numbers(cells: &[Option<Cell>]) -> Vec<Option<f64>> {
        cells.iter().map(|c| match c {
            Some(Cell::Number(x)) => Some(*x),
            _ => None,
        }).collect()
    }

    /// Strip 1's waste over its coal again, the coal named as the formula runs beside the waste written out: 400 / 60.
    #[test]
    fn a_column_named_as_the_formula_runs_is_read() {
        let mut t = made_up();
        let script = "def formula(row):\n    what = \"tonnes\"\n    row.strip_ratio = row[\"Insitu\\\\Waste\\\\volume\"] / row[\"Insitu\\\\Coal\\\\\" + what]\n";
        t.calculated.push(calc("strip_ratio", script, zd_core::FieldRule::FromInputs));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], columns: vec!["strip_ratio".into()], ..Default::default() }, &none).unwrap();
        let strip = g.rows.iter().find(|r| r.label == "1").expect("strip 1");
        assert_eq!(numbers(&strip.cells)[0], Some(400.0 / 60.0));
    }

    #[test]
    fn a_ratio_adds_up_from_the_group_s_own_inputs_not_its_rows() {
        let mut t = made_up();
        t.calculated.push(calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], open: vec![vec!["1".into()]], columns: vec!["strip_ratio".into()], ..Default::default() }, &none).unwrap();
        let ratios: Vec<(String, Option<f64>)> = g.rows.iter().map(|r| (r.label.clone(), numbers(&r.cells)[0])).collect();
        // Strip 1: 400 / 60 = 6.67, not the average 8 of its blocks' 10 and 6. B3 has no coal: no value, said.
        assert_eq!(ratios[1].0, "1");
        assert!((ratios[1].1.unwrap() - 400.0 / 60.0).abs() < 1e-12, "{ratios:?}");
        assert_eq!((ratios[2].1, ratios[3].1), (Some(10.0), Some(6.0)));
        assert_eq!(ratios[4], ("2".into(), None), "strip 2 has no coal");
        assert!((ratios[0].1.unwrap() - 450.0 / 60.0).abs() < 1e-12, "the total from its own inputs: {:?}", ratios[0]);
        assert_eq!(g.columns[0].kind, zd_core::ColumnKind::Calculated);
        assert_eq!(g.said.len(), 1);
        assert_eq!(g.said[0].split(" (line").next(), Some("strip_ratio: no value on 1 row, 2 B3 L"), "{:?}", g.said);
        assert!(g.said[0].contains("(line 2: "), "{:?}", g.said);
    }

    #[test]
    fn a_test_on_each_row_is_added_up_by_its_rule() {
        let mut t = made_up();
        let low = "def formula(row):\n    ash = row[\"Insitu\\\\Coal\\\\ash\"]\n    row.low_ash = row[\"Insitu\\\\Coal\\\\tonnes\"] if ash < 12 else 0\n";
        t.calculated.push(calc("low_ash", low, zd_core::FieldRule::AddsUp));
        t.calculated.push(calc("ash_by_tonnes", "def formula(row):\n    row.ash_by_tonnes = row[\"Insitu\\\\Coal\\\\ash\"]\n", zd_core::FieldRule::WeightedBy(zd_core::WeightBy::field("Insitu\\Coal\\tonnes"))));
        t.calculated.push(calc("most_ash", "def formula(row):\n    row.most_ash = row[\"Insitu\\\\Coal\\\\ash\"]\n", zd_core::FieldRule::Same(zd_core::SameTotal::Largest)));
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], columns: vec!["low_ash".into(), "ash_by_tonnes".into(), "most_ash".into()], ..Default::default() }, &none).unwrap();
        let strip1 = numbers(&g.rows[1].cells);
        // 10 t under 12 % and 0; ash by tonnes (10 × 10 + 20 × 50) / 60; the largest 20.
        assert_eq!(strip1[0], Some(10.0));
        assert!((strip1[1].unwrap() - 1_100.0 / 60.0).abs() < 1e-12);
        assert_eq!(strip1[2], Some(20.0));
    }

    #[test]
    fn a_row_s_parameters_are_the_first_row_that_fits_its_words() {
        let mut t = made_up();
        let prices = Arc::new(ParameterTable::from_csv("when seam,price ($/t)\nU,80\n,60\n").unwrap());
        let id = ObjectId::new();
        let object = Arc::new(zd_core::Object { id, revision: 1, name: "prices".into(), layer: zd_core::LayerId::new(), provenance: zd_core::RunId::new(), attributes: Default::default(), body: zd_core::Body::ParameterTable(prices) });
        let lookup = |asked: ObjectId| (asked == id).then(|| object.clone());
        let mut value = calc("value", "def formula(row, p):\n    row.value = row[\"Insitu\\\\Coal\\\\tonnes\"] * p.price\n", zd_core::FieldRule::AddsUp);
        value.parameters = vec![id];
        t.calculated.push(value);
        let g = grid_with(&t, &GridAsk { columns: vec!["value".into()], ..Default::default() }, &lookup).unwrap();
        // U at $80: 800 + 4,000; L at the default $60 on no coal: 0.
        assert_eq!(numbers(&g.rows[0].cells)[0], Some(4_800.0));
        assert_eq!(numbers(&g.rows[3].cells)[0], Some(0.0));
    }

    /// A parameter row that filters on a number fits a row by that number, as it fits a unit of a block column
    /// (decision 0129, workstream 4): bench 4's rows lose 0.4 m, the rest 0.1 m. A group worked from its own inputs is
    /// matched on a number only where every one of its rows holds the same: strip 1, benches 3 and 4, takes the 0.1 m
    /// of any bench; strip 2, bench 4 alone, takes 0.4 m; the whole table 0.1 m.
    #[test]
    fn a_row_s_parameters_fit_its_numbers_and_a_group_s_only_what_every_row_shares() {
        let mut t = made_up();
        t.columns.push(TableColumn::number("bench", "", vec![Some(3.0), Some(4.0), Some(4.0)]));
        let losses = Arc::new(ParameterTable::from_csv("when bench,loss (m)\n4,0.4\n,0.1\n").unwrap());
        let id = ObjectId::new();
        let object = Arc::new(zd_core::Object { id, revision: 1, name: "losses".into(), layer: zd_core::LayerId::new(), provenance: zd_core::RunId::new(), attributes: Default::default(), body: zd_core::Body::ParameterTable(losses) });
        let lookup = |asked: ObjectId| (asked == id).then(|| object.clone());
        let mut loss = calc("loss", "def formula(row, p):\n    row.loss = p.loss\n", zd_core::FieldRule::FromInputs);
        loss.parameters = vec![id];
        t.calculated.push(loss);
        let g = grid_with(&t, &GridAsk { group: vec!["strip".into()], open: vec![vec!["1".into()], vec!["2".into()]], columns: vec!["loss".into()], ..Default::default() }, &lookup).unwrap();
        let got: Vec<(String, Option<f64>)> = g.rows.iter().map(|r| (r.label.clone(), numbers(&r.cells)[0])).collect();
        assert_eq!(got.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [Some(0.1), Some(0.1), Some(0.1), Some(0.4), Some(0.4), Some(0.4)], "the table, strip 1, its B1 (bench 3) and B2 (bench 4), strip 2, its B3 (bench 4): {got:?}");
        assert_eq!((got[1].0.as_str(), got[4].0.as_str()), ("1", "2"));
        // And traced on a row, the same row of the table is read.
        assert_eq!(trace(&t, &t.calculated[0], &[1], "1 B2 U", &lookup).unwrap().sets, [("loss".to_string(), "0.4".to_string())]);
    }

    /// A column named with spaces, a folder or a # is set in brackets, its backslashes doubled as a formula writes them:
    /// checked with nothing to say, and worked out, 10 and 50 t at 0.9 wet (decision 0099).
    #[test]
    fn a_column_s_name_may_have_spaces_a_folder_or_a_hash() {
        for (name, set) in [("wet tonnes", r#"row["wet tonnes"]"#), ("wet tonnes", "row['wet tonnes']"), ("Costs\\wet tonnes", r#"row["Costs\\wet tonnes"]"#), ("Truck # t", r#"row["Truck # t"]"#)] {
            let mut t = made_up();
            let c = calc(name, &format!("def formula(row):\n    {set} = row[\"Insitu\\\\Coal\\\\tonnes\"] * 0.9  # wet\n"), zd_core::FieldRule::AddsUp);
            let said: Vec<String> = check(&t, &c, &none).problems.into_iter().map(|p| p.message).collect();
            assert!(said.is_empty(), "{name}: {said:?}");
            t.calculated.push(c);
            let g = grid_with(&t, &GridAsk { columns: vec![name.into()], ..Default::default() }, &none).unwrap();
            assert!((numbers(&g.rows[0].cells)[0].unwrap() - 54.0).abs() < 1e-12, "{name}: {:?}", g.rows[0]);
        }
        // Never set, it's told how to: in brackets. A test of it (`==`), or its name in a comment, doesn't set it.
        for script in ["def formula(row):\n    x = 1\n", "def formula(row):\n    x = 1 if row[\"wet tonnes\"] == 1 else 0\n", "def formula(row):\n    x = 1  # row[\"wet tonnes\"] = 1\n"] {
            let said = check(&made_up(), &calc("wet tonnes", script, zd_core::FieldRule::AddsUp), &none).problems;
            assert_eq!(said.len(), 1, "{script}");
            assert_eq!(said[0].message, r#"the formula never sets `row["wet tonnes"]`, so the column has no value: set it, `row["wet tonnes"] = …`"#);
        }
    }

    /// A formula that names one column by dot and another in brackets is given both: 100 t at 0.9 wet and 200 at 0.8 are
    /// 90 and 160, and 250 worked row by row and added up.
    #[test]
    fn a_formula_is_given_the_columns_it_names_in_brackets_beside_those_by_dot() {
        for bracketed in ["row[\"wet share\"]", "row['wet share']", "row[ \"wet share\" ]"] {
            let mut t = Table {
                columns: vec![
                    TableColumn::text("block", vec![Some("B1".into()), Some("B2".into())]),
                    TableColumn::adding("tonnes", "t", FieldRule::AddsUp, vec![Some(100.0), Some(200.0)]),
                    TableColumn::number("wet share", "", vec![Some(0.9), Some(0.8)]),
                ],
                ..Default::default()
            }
            .with_levels_from_words();
            t.calculated.push(calc("wet", &format!("def formula(row):\n    row.wet = row.tonnes * {bracketed}\n"), zd_core::FieldRule::AddsUp));
            let g = grid_with(&t, &GridAsk { columns: vec!["wet".into()], ..Default::default() }, &none).unwrap();
            assert!(g.said.is_empty(), "{:?}", g.said);
            let got: Vec<f64> = g.rows.iter().map(|r| numbers(&r.cells)[0].unwrap()).collect();
            for (a, b) in got.iter().zip([250.0, 90.0, 160.0]) {
                assert!((a - b).abs() < 1e-12, "{got:?}");
            }
        }
    }

    #[test]
    fn a_formula_is_checked_and_traced_as_the_dataflow_s_are() {
        let t = made_up();
        let wrong = calc("strip_ratio", "def formula(row):\n    row.strip_ratio = row.Insitu_volume\n", zd_core::FieldRule::FromInputs);
        let checked = check(&t, &wrong, &none);
        assert_eq!(checked.problems.len(), 1);
        assert_eq!(checked.problems[0].line, Some(2));
        let never = calc("strip_ratio", "def formula(row):\n    x = 1\n", zd_core::FieldRule::FromInputs);
        assert!(check(&t, &never, &none).problems[0].message.contains("never sets `row.strip_ratio`"));
        assert!(check(&t, &calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs), &none).problems.is_empty());
        assert!(checked.names.fields.iter().any(|(n, u)| n == "Insitu\\Coal\\tonnes" && u == "t"));
        assert_eq!(checked.names.labels, ["strip", "block", "seam"]);

        let ratio = calc("strip_ratio", RATIO, zd_core::FieldRule::FromInputs);
        let traced = trace(&t, &ratio, &[1], "1 B2 U", &none).unwrap();
        assert_eq!(traced.sets, [("strip_ratio".to_string(), "6".to_string())]);
        assert_eq!(traced.lines.iter().map(|l| l.line).collect::<Vec<_>>(), [2]);
        assert!(traced.stopped.is_none());
        let stopped = trace(&t, &ratio, &[2], "2 B3 L", &none).unwrap();
        assert!(stopped.stopped.is_some_and(|p| p.line == Some(2)), "division by zero on B3");
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use zd_core::TableColumn;

    /// Across batches: 600 rows, every third with no coal. Those 200 stop, said once with the first; the other 400 each
    /// have their own waste over coal, rows before and after a stop alike.
    #[test]
    fn rows_a_formula_stops_on_leave_the_rest_their_values() {
        let n = 600;
        let rows: Vec<usize> = (0..n).collect();
        let mut t = Table {
            columns: vec![
                TableColumn::text("block", rows.iter().map(|r| Some(format!("B{r}"))).collect()),
                TableColumn::number("waste", "m3", rows.iter().map(|&r| Some(r as f64 + 1.0)).collect()),
                TableColumn::number("coal", "m3", rows.iter().map(|&r| if r % 3 == 2 { None } else { Some(2.0) }).collect()),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        };
        let c = CalculatedColumn { name: "ratio".into(), unit: String::new(), script: "def formula(row):\n    row.ratio = row.waste / row.coal\n".into(), words: false, rule: zd_core::FieldRule::AddsUp, parameters: Vec::new(), scripts: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new(), measure: false };
        let none = |_: ObjectId| -> Option<Arc<zd_core::Object>> { None };
        t.calculated.push(c);
        let worked = Worked::out(&t, &|_| true, &rows, &|r| format!("B{r}"), &none);
        let said = &worked.said[0];
        let Some(ColumnValues::Number(values)) = worked.column("ratio").map(|c| &c.values) else { panic!("numbers") };
        assert_eq!(said.stopped, 200);
        assert!(said.first.as_deref().unwrap_or("").starts_with("B2 (line 2: "), "{:?}", said.first);
        for r in rows {
            let want = if r % 3 == 2 { None } else { Some((r as f64 + 1.0) / 2.0) };
            assert_eq!(values[r], want, "row {r}");
        }
    }
}
