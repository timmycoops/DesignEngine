//! Any number of a schedule's setup by formula (the Build Plan's "Table calculations plan", TC5,
//! `docs/decisions/0155-any-number-by-formula.md`): a cell that starts with `=`, `=1250 - 0.8 * (row.waste / 1000 - 420)`,
//! is a formula as a table's calculated columns are, and may look up any table and read any scenario's last run.
//!
//! A rate and a cycle time are for a block, so theirs are worked out on each block of the scheduled table their row's `where`
//! keeps, `row` the block. Any other cell is worked out on its own row of its own table, and reads that row's others.

use std::collections::BTreeSet;

use serde::Serialize;
use zd_core::leaves::rows_fitting;
use zd_core::{Body, CalculatedColumn, ColumnValues, FieldRule, ObjectId, Project, Table, TableColumn, formula_reads};
use zd_sched::Params;

use crate::row_units;
use crate::table_calc::{IN_A_CELL, ParameterLookup, bound, in_a_cell as worked_in_a_cell};

/// The columns whose numbers are for a block of the scheduled table, by the setup's part.
pub(crate) const FOR_BLOCKS: [(&str, &str); 2] = [("rates", "rate"), ("cycles", "minutes")];

/// A cell's formula, where it has one: what's after its `=`.
pub(crate) fn formula_in(cell: &str) -> Option<&str> {
    cell.trim().strip_prefix('=').map(str::trim).filter(|f| !f.is_empty())
}

/// A cell's formula ready to work out: written out, and what it looks up and loads found by name.
fn ready(cell: &str, project: Option<&Project>) -> Result<CalculatedColumn, String> {
    let c = CalculatedColumn {
        name: IN_A_CELL.into(),
        unit: String::new(),
        script: cell.trim().to_string(),
        words: false,
        rule: FieldRule::FromInputs,
        parameters: Vec::new(),
        scripts: Vec::new(),
        lookups: Vec::new(),
        lookup_names: Vec::new(),
        measure: false,
    };
    bound(project.ok_or("there's no project to read")?, &c).map_err(|e| in_a_cells_words(&e, cell))
}

/// Why a formula can't be worked out, as it reads for a cell: its table's fields, and no line for one written as one.
fn in_a_cells_words(e: &str, cell: &str) -> String {
    let said = e.replace("of this dataflow", "of the table");
    if cell.trim().lines().count() > 2 { said } else { said.replace("line 2: ", "") }
}

/// [`worked_in_a_cell`], what it stopped on in a cell's words.
fn in_a_cell(t: &Table, c: &CalculatedColumn, rows: &[usize], label: Option<&dyn Fn(usize) -> String>, lookup: ParameterLookup<'_>) -> Result<(ColumnValues, Option<String>), String> {
    worked_in_a_cell(t, c, rows, label, lookup).map(|(v, s)| (v, s.map(|s| in_a_cells_words(&s, &c.script)))).map_err(|e| in_a_cells_words(&e, &c.script))
}

/// A formula for each block, by the cell it's typed in, which names the column it makes on the scheduled table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ForBlocks {
    cell: String,
    formula: CalculatedColumn,
    /// The `where` of each row it's in, and the first of them in words, `rates row 2`.
    places: BTreeSet<String>,
    said: String,
}

/// The formulas for a block among a setup's tables, `(part, its table worked out)`.
pub(crate) fn for_blocks<'a>(tables: impl Fn(&str) -> Option<&'a Table>, lookup: ParameterLookup<'_>) -> Result<Vec<ForBlocks>, String> {
    let mut out: Vec<ForBlocks> = Vec::new();
    for (part, column) in FOR_BLOCKS {
        let Some(t) = tables(part) else { continue };
        let named = |n: &str| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(n));
        let Some(ColumnValues::Text(cells)) = named(column).map(|c| &c.values) else { continue };
        for (r, cell) in cells.iter().enumerate().filter_map(|(r, w)| Some((r, w.as_deref()?.trim())).filter(|(_, w)| formula_in(w).is_some())) {
            let place = match named("where").map(|c| &c.values) {
                Some(ColumnValues::Text(w)) => w[r].as_deref().unwrap_or_default().trim().to_string(),
                _ => String::new(),
            };
            match out.iter_mut().find(|f| f.cell == cell) {
                Some(f) => _ = f.places.insert(place),
                None => {
                    let said = format!("{part} row {}", r + 1);
                    let formula = ready(cell, lookup.project()).map_err(|e| format!("{said}: {column}: {e}"))?;
                    out.push(ForBlocks { cell: cell.to_string(), formula, places: [place].into(), said: format!("{said}: {column}") });
                }
            }
        }
    }
    Ok(out)
}

impl ForBlocks {
    fn rows(&self, table: &Table) -> Vec<usize> {
        kept_by(table, &self.places)
    }

    /// Its values, a block each, none where it isn't for it or gives nothing, and what it stopped on first. Words, or below
    /// zero, is refused.
    pub(crate) fn values(&self, table: &Table, lookup: ParameterLookup<'_>) -> Result<(Vec<Option<f64>>, Option<String>), String> {
        let rows = self.rows(table);
        let (values, stopped) = in_a_cell(table, &self.formula, &rows, None, lookup).map_err(|e| format!("{}: {e}", self.said))?;
        let ColumnValues::Number(v) = values else { return Err(format!("{}: its formula gives words, not a number", self.said)) };
        let below = v.iter().flatten().filter(|x| **x < 0.0).count();
        if below > 0 {
            return Err(format!("{}: its formula gives less than zero on {below} row{} of the table", self.said, if below == 1 { "" } else { "s" }));
        }
        Ok((v, stopped))
    }
}

/// The blocks any of some places keep; every one where a place goes by what the table hasn't, a grouping the schedule makes.
fn kept_by(table: &Table, places: &BTreeSet<String>) -> Vec<usize> {
    let has = |k: &str| k.eq_ignore_ascii_case("range") || table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
    let mut on = BTreeSet::new();
    for place in places {
        match zd_core::filter_from_words(place) {
            Ok(when) if !when.is_empty() && when.keys().all(|k| has(k)) => on.extend(rows_fitting(table, &when)),
            _ => return (0..table.rows()).collect(),
        }
    }
    on.into_iter().collect()
}

/// The scheduled table with a column for each formula for a block, and what each stopped on first.
pub(crate) fn on_blocks(table: &mut Table, formulas: &[ForBlocks], lookup: ParameterLookup<'_>) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    let mut made = Vec::new();
    for f in formulas {
        let (v, stopped) = f.values(table, lookup)?;
        said.extend(stopped.map(|s| format!("{}: no value on {s}", f.said)));
        made.push(TableColumn::number(&f.cell, "", v));
    }
    table.columns.extend(made);
    Ok(said)
}

/// A setup table with the formulas typed in its cells worked out, each on its own row, those for a block left; none where it
/// has none. Ones that read each other go round in a ring and are refused, as is one that gives nothing.
pub(crate) fn on_its_rows(table: &Table, part: &str, lookup: ParameterLookup<'_>) -> Result<Option<Table>, String> {
    let blocks = |c: &TableColumn| FOR_BLOCKS.iter().any(|(p, name)| *p == part && c.name.eq_ignore_ascii_case(name));
    let mut left: Vec<(usize, usize, CalculatedColumn)> = Vec::new();
    for (k, c) in table.columns.iter().enumerate().filter(|(_, c)| !blocks(c)) {
        let ColumnValues::Text(cells) = &c.values else { continue };
        for (r, cell) in cells.iter().enumerate() {
            if let Some(cell) = cell.as_deref().filter(|w| formula_in(w).is_some()) {
                left.push((r, k, ready(cell, lookup.project()).map_err(|e| format!("{part} row {}: {}: {e}", r + 1, c.name))?));
            }
        }
    }
    if left.is_empty() {
        return Ok(None);
    }
    let mut out = table.clone();
    for k in left.iter().map(|l| l.1).collect::<BTreeSet<_>>() {
        let ColumnValues::Text(cells) = &mut out.columns[k].values else { continue };
        cells.iter_mut().filter(|w| w.as_deref().is_some_and(|w| formula_in(w).is_some())).for_each(|w| *w = None);
        as_numbers(&mut out.columns[k]);
    }
    // What a formula reads of its row: the columns it names, and what the calculated ones among them read in turn.
    let reads = |script: &str, k: usize| {
        let (mut seen, mut look) = (BTreeSet::new(), vec![script.to_string()]);
        while let Some(s) = look.pop() {
            if named_in(&s, &table.columns[k].name) {
                return true;
            }
            look.extend(table.calculated.iter().filter(|c| named_in(&s, &c.name) && seen.insert(c.name.clone())).map(|c| c.script.clone()));
        }
        false
    };
    while !left.is_empty() {
        // One that reads other rows waits for every formula in the columns it names.
        let waits = |(r, k, f): &(usize, usize, CalculatedColumn)| {
            let others = !zd_core::rows_in(&f.script).is_empty();
            left.iter().any(|(r2, k2, _)| (r2 != r || k2 != k) && (others || r2 == r) && reads(&f.script, *k2)) || reads(&f.script, *k)
        };
        let (now, later): (Vec<_>, Vec<_>) = left.iter().cloned().partition(|f| !waits(f));
        if now.is_empty() {
            let (r, k, _) = &left[0];
            return Err(format!("{part} row {}: {}: its formula reads itself, or one that reads it, so there's nothing to start from", r + 1, table.columns[*k].name));
        }
        for (r, k, f) in now {
            let said = || format!("{part} row {}: {}", r + 1, table.columns[k].name);
            let (values, stopped) = in_a_cell(&out, &f, &[r], Some(&|r| format!("row {}", r + 1)), lookup).map_err(|e| format!("{}: {e}", said()))?;
            let gave = match &values {
                ColumnValues::Number(v) => v[r].map(|x| x.to_string()),
                ColumnValues::Text(v) => v[r].clone(),
            };
            let Some(gave) = gave else { return Err(format!("{}: its formula gives nothing{}", said(), stopped.map_or_else(String::new, |s| format!(": {s}")))) };
            put(&mut out.columns[k], r, &gave);
        }
        left = later;
    }
    Ok(Some(out))
}

/// Whether a formula names a column, by dot, in quotes or as its text is built.
fn named_in(script: &str, column: &str) -> bool {
    zd_script::names_read(script).iter().any(|n| n == column) || row_units::read_in_quotes(script, column) || row_units::reads_names_worked_out(script) && formula_reads(script, column)
}

/// A column of words that are all numbers read as numbers, so a formula beside them can work on them.
fn as_numbers(c: &mut TableColumn) {
    let ColumnValues::Text(v) = &c.values else { return };
    let read: Option<Vec<Option<f64>>> = v.iter().map(|w| match w.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
        None => Some(None),
        Some(w) => w.parse::<f64>().ok().filter(|x| x.is_finite()).map(Some),
    }).collect();
    if let Some(read) = read {
        c.values = ColumnValues::Number(read);
    }
}

fn put(c: &mut TableColumn, r: usize, gave: &str) {
    if let ColumnValues::Number(v) = &mut c.values {
        match gave.parse::<f64>() {
            Ok(x) => return v[r] = Some(x),
            Err(_) => c.values = ColumnValues::Text(v.iter().map(|x| x.map(|x| x.to_string())).collect()),
        }
    }
    if let ColumnValues::Text(v) = &mut c.values {
        v[r] = Some(gave.to_string());
    }
}

/// A setup table as a page or a cost reads it, its cells' formulas and its calculated columns worked out; refused, named as
/// `part`, where one can't be or stops. A formula for a block is left as it's typed.
pub(crate) fn worked(table: &Table, part: &str, lookup: ParameterLookup<'_>) -> Result<Option<Table>, String> {
    let filled = on_its_rows(table, part, lookup)?;
    let (out, said) = crate::table_calc::with_worked_out(filled.as_ref().unwrap_or(table), &|_| true, lookup).map_err(|e| format!("{part}: {e}"))?;
    if !said.is_empty() {
        return Err(format!("{part}: {}", said.join("; ")));
    }
    Ok(out.or(filled))
}

/// What a table's cells' formulas load and look up, by name as they're typed; one it can't find is left out.
pub(crate) fn reads(project: &Project, table: &Table) -> BTreeSet<ObjectId> {
    let cells: BTreeSet<&str> = table.columns.iter().filter_map(|c| if let ColumnValues::Text(v) = &c.values { Some(v) } else { None }).flatten().flatten().map(String::as_str).filter(|w| formula_in(w).is_some()).collect();
    cells.into_iter().filter_map(|cell| ready(cell, Some(project)).ok()).flat_map(|c| c.scripts.into_iter().chain(c.lookups)).collect()
}

/// What a cell of a setup table gives, before or after it's written.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct NumberView {
    /// Each place it's given for and its value, none where it gives nothing there: the first block of each of the table's first
    /// level for a number for a block, else one, its own row's.
    pub gives: Vec<(String, Option<String>)>,
    /// The level `gives` goes by; empty for one on its own row.
    pub level: String,
    /// Each scenario it reads, and the run it has of it; none where that hasn't been run.
    pub runs: Vec<(String, Option<u32>)>,
    /// Why it can't be worked out.
    pub refused: Option<String>,
}

/// How many places a number for a block is shown on.
const SHOWN: usize = 12;

/// A cell to try: in `column` of `part`'s row `row` (from 0), its row's `place` read for a number for a block.
pub(crate) struct Tried<'a> {
    pub part: &'a str,
    pub column: &'a str,
    pub row: usize,
    pub place: &'a str,
    pub cell: &'a str,
}

/// What a cell would give: on its row's place for a number for a block, else on its row of the part's own table, put there.
pub(crate) fn tried(project: &Project, scheduled: &Table, own: &Table, &Tried { part, column, row, place, cell }: &Tried<'_>) -> NumberView {
    let mut out = NumberView::default();
    let formula = formula_in(cell).is_some();
    if let Some(c) = formula.then(|| ready(cell, Some(project)).ok()).flatten() {
        let run = |name: &str| project.objects().find(|o| o.name == name && matches!(o.body, Body::Schedule(_))).and_then(|o| crate::builtin::output_of(project, &o.name)).map(|(o, _)| o.revision);
        out.runs = zd_core::scenarios_in(&c.script).into_iter().map(|n| (n.clone(), run(&n))).collect();
    }
    let for_a_block = FOR_BLOCKS.iter().any(|(p, c)| *p == part && c.eq_ignore_ascii_case(column));
    let gave = if for_a_block { on_first_blocks(project, scheduled, place, cell, &mut out.level) } else { on_row(project, own, part, column, row, cell) };
    match gave {
        Ok(gives) => out.gives = gives,
        Err(e) => out.refused = Some(e),
    }
    out
}

fn on_row(project: &Project, own: &Table, part: &str, column: &str, row: usize, cell: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut t = own.clone();
    let c = t.columns.iter_mut().find(|c| c.name.eq_ignore_ascii_case(column)).filter(|c| row < c.values.len()).ok_or_else(|| format!("no {column} on row {}", row + 1))?;
    c.values = ColumnValues::Text((0..c.values.len()).map(|r| if r == row { Some(cell.trim().to_string()) } else { Some(words_at(&c.values, r)).filter(|w| !w.is_empty()) }).collect());
    let name = c.name.clone();
    let worked = on_its_rows(&t, part, project)?.unwrap_or(t);
    let gives = words_at(&worked.column(&name).ok_or("it's gone")?.values, row);
    Ok(vec![(String::new(), Some(gives).filter(|w| !w.is_empty()))])
}

/// A number for a block on the first block its row keeps of each of the table's first level.
fn on_first_blocks(project: &Project, t: &Table, place: &str, cell: &str, level: &mut String) -> Result<Vec<(String, Option<String>)>, String> {
    let levels = zd_core::leaves::levels(t);
    let columns: Vec<&TableColumn> = levels.iter().filter_map(|l| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(l))).collect();
    let kept = kept_by(t, &[place.to_string()].into());
    // The first level with more than one there: every strip of the one pit, not the pit.
    let many = |c: &&&TableColumn| kept.iter().any(|&r| !words_at(&c.values, r).eq_ignore_ascii_case(&words_at(&c.values, kept[0])));
    let first = *columns.iter().find(many).or(columns.first()).ok_or("the table scheduled has no levels")?;
    *level = first.name.clone();
    let mut rows: Vec<(String, usize)> = Vec::new();
    let mut seen = BTreeSet::new();
    for r in kept {
        if rows.len() == SHOWN {
            break;
        }
        let w = words_at(&first.values, r);
        if seen.insert(w.to_lowercase()) {
            rows.push((w, r));
        }
    }
    let on: Vec<usize> = rows.iter().map(|r| r.1).collect();
    let at: Box<dyn Fn(usize) -> Option<String>> = if formula_in(cell).is_some() {
        let (values, stopped) = in_a_cell(t, &ready(cell, Some(project))?, &on, None, project)?;
        let ColumnValues::Number(v) = values else { return Err("its formula gives words, not a number".into()) };
        if on.iter().any(|&r| v[r].is_some_and(|x| x < 0.0)) {
            return Err("its formula gives less than zero".into());
        }
        if let Some(s) = stopped.filter(|_| on.iter().all(|&r| v[r].is_none())) {
            return Err(s);
        }
        Box::new(move |r| v[r].map(|x| x.to_string()))
    } else if let Ok(x) = cell.trim().parse::<f64>() {
        Box::new(move |_| Some(x.to_string()))
    } else if let Some(p) = zd_sched::ParamRef::read(cell) {
        let tables = project.objects().filter_map(|o| if let Body::ParameterTable(t) = &o.body { Some((o.name.clone(), t.clone())) } else { None }).collect();
        let read = Params::new(tables).read(t, &p)?;
        let gives: Vec<(usize, Option<String>)> = on.iter().map(|&r| (r, read.number(r, String::new).ok().map(|x| x.0.to_string()))).collect();
        Box::new(move |r| gives.iter().find(|g| g.0 == r).and_then(|g| g.1.clone()))
    } else {
        let names = |n: &str| n.eq_ignore_ascii_case(cell.trim()) || zd_sched::moved::moved(cell).is_some_and(|(c, _)| c.eq_ignore_ascii_case(n));
        // A field of the table, a calculated one worked out on those blocks only.
        let worked = crate::table_calc::with_worked_out(t, &|n| names(n), project)?.0;
        let v = zd_sched::moved::column_moved(worked.as_ref().unwrap_or(t), cell).ok_or_else(|| format!("{} isn't a number, a field of the table, a parameter's column or a formula after =", cell.trim()))?;
        let ColumnValues::Number(x) = &v.0.values else { return Err(format!("{} holds words, not numbers", v.0.name)) };
        let gives: Vec<(usize, Option<String>)> = on.iter().map(|&r| (r, x[r].map(|x| v.1.of(x).to_string()))).collect();
        Box::new(move |r| gives.iter().find(|g| g.0 == r).and_then(|g| g.1.clone()))
    };
    Ok(rows.into_iter().map(|(w, r)| (w, at(r))).collect())
}

fn words_at(v: &ColumnValues, r: usize) -> String {
    match v {
        ColumnValues::Number(x) => x[r].map(|x| x.to_string()).unwrap_or_default(),
        ColumnValues::Text(w) => w[r].clone().unwrap_or_default(),
    }
}
