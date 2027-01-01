//! What a calculated column reads beside its own row (the Build Plan's "Table calculations plan", TC1,
//! `docs/decisions/0150-formulas-read-anything.md`): a formula typed as one line written out in full, the scripts it loads
//! and the tables it looks up bound by name as it's saved, and those tables read by id as it's worked out, a looked up
//! table's own calculated columns worked out first.

use std::sync::Arc;

use zd_core::{Body, CalculatedColumn, Object, ObjectId, Project, RowsRead, Table, lookups_in, rows_in, scenarios_in};
use zd_script::{LookedUp, RowsTable, ScheduleRun};

use crate::calc_order::ring_words;
use crate::calc_schedule::Runs;
use crate::row_units;
use crate::table_calc::{ParameterLookup, ReadById};

/// A formula typed as one line, `row.revenue - row.cost`, written out as the function it stands for; none where it's
/// written out already. An `=` before it, as a spreadsheet has, is taken off.
pub fn written_out(name: &str, script: &str) -> Option<String> {
    let typed = script.trim();
    if typed.is_empty() || typed.lines().any(|l| l.starts_with("def ") || l.starts_with("load(")) {
        return None;
    }
    let typed = typed.strip_prefix('=').map_or(typed, str::trim_start);
    let set = row_units::on_the_row(name);
    Some(if typed.contains('\n') {
        // Over several lines it stays one value, held together by its brackets.
        format!("def formula(row, p):\n    {set} = ({typed}\n    )\n")
    } else {
        format!("def formula(row, p):\n    {set} = {typed}\n")
    })
}

/// The one line a formula stands for, where it only sets its column.
pub(crate) fn one_line<'a>(name: &str, script: &'a str) -> Option<&'a str> {
    let set = format!("{} = ", row_units::on_the_row(name));
    let body = script.strip_prefix("def formula(row, p):\n    ")?.strip_prefix(set.as_str())?.trim_end();
    (!body.contains('\n')).then_some(body)
}

/// A calculated column as typed made ready to check, trace or save: written out where it's one line, and the scripts it
/// loads and the tables it looks up bound by their names.
pub fn bound(project: &Project, column: &CalculatedColumn) -> Result<CalculatedColumn, String> {
    let mut c = column.clone();
    if let Some(script) = written_out(&c.name, &c.script) {
        c.script = script;
    }
    c.scripts = crate::builtin::bind_loads(project.objects(), &[c.script.as_str()])?.0;
    (c.lookups, c.lookup_names) = (Vec::new(), Vec::new());
    for name in lookups_in(&c.script) {
        c.lookups.push(table_named(project, &name)?);
        c.lookup_names.push(name);
    }
    for name in scenarios_in(&c.script) {
        c.lookups.push(crate::calc_schedule::scenario_called(project, &name)?);
        c.lookup_names.push(name);
    }
    Ok(c)
}

/// The table a formula looks up by name: a parameter table, else any other of the project.
fn table_named(project: &Project, name: &str) -> Result<ObjectId, String> {
    let (mut parameters, mut tables) = (None, Vec::new());
    for o in project.objects().filter(|o| o.name == name) {
        match &o.body {
            Body::ParameterTable(_) => parameters = parameters.or(Some(o.id)),
            Body::Table(t) if !t.objects => tables.push(o.id),
            _ => {}
        }
    }
    match (parameters, tables.as_slice()) {
        (Some(id), _) => Ok(id),
        (None, [id]) => Ok(*id),
        (None, []) => Err(format!("can't look up {name}: the project has no table of that name")),
        (None, _) => Err(format!("can't look up {name}: the project has {} tables of that name, so rename one", tables.len())),
    }
}

/// What's said of a parameter table a formula matches to its whole row, its own or one it looks up, that has rows for
/// something the row hasn't got (decision 0159): losses by Seam on a table whose seams are its Ply. Those rows fit nothing,
/// so the ones for any seam are read, which looks like an answer.
pub(crate) fn passed_over(table: &Table, calculated: &[CalculatedColumn], column: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Vec<String> {
    let has = |key: &str| key.eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY) || table.columns.iter().map(|c| &c.name).chain(calculated.iter().map(|c| &c.name)).any(|n| n.eq_ignore_ascii_case(key));
    let by_row = zd_core::looked_up_by_row(&crate::calc_order::with_loaded(column, lookup));
    let looked = by_row.iter().filter_map(|(name, given)| column.lookup_names.iter().position(|n| n == name).map(|i| (column.lookups[i], given.as_slice())));
    let mut out: Vec<String> = Vec::new();
    for (id, given) in column.parameters.iter().map(|&id| (id, &[][..])).chain(looked) {
        let Some(object) = lookup.held(id) else { continue };
        let Body::ParameterTable(t) = &object.body else { continue };
        let missing = t.filters.iter().filter(|f| !has(f) && !given.iter().any(|g| g.eq_ignore_ascii_case(f)) && t.rows.iter().any(|r| r.when.keys().any(|k| k.eq_ignore_ascii_case(f))));
        for f in missing {
            let said = format!("{}: {} has rows for a {f} and this table has no {f} column, so they're passed over and only its rows for any {f} are read", column.name, object.name);
            if !out.contains(&said) {
                out.push(said);
            }
        }
    }
    out
}

/// A reader of the project part way through a looked up table: which table's columns are being worked out, and the
/// columns of other tables being worked out round them, so tables that look each other up are refused, not gone round.
struct Within<'a> {
    inner: ParameterLookup<'a>,
    table: ObjectId,
    chain: Vec<(ObjectId, String)>,
}

impl ReadById for Within<'_> {
    fn held(&self, id: ObjectId) -> Option<Arc<Object>> {
        self.inner.held(id)
    }

    fn last_name(&self, id: ObjectId) -> Option<String> {
        self.inner.last_name(id)
    }

    fn run_of(&self, scenario: ObjectId) -> Option<Arc<Object>> {
        self.inner.run_of(scenario)
    }

    fn project(&self) -> Option<&Project> {
        self.inner.project()
    }

    fn within(&self) -> Option<(ObjectId, &[(ObjectId, String)])> {
        Some((self.table, &self.chain))
    }
}

/// Whether a formula names a column of a table it looks up: in quotes, as a key, `cost=`, or of its rows, in an order or a
/// filter.
fn names_looked_up(script: &str, rows: &[RowsRead], column: &str) -> bool {
    row_units::names_in_quotes(script, column)
        || rows.iter().any(|r| (r.either || !r.own()) && r.names(column))
        || script.match_indices(column).any(|(at, w)| {
            let after = script[at + w.len()..].trim_start();
            !script[..at].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.')) && after.starts_with('=') && !after.starts_with("==")
        })
}

/// What a formula looks up, each by the name it has for it: the tables, and the scenarios' last runs.
type Looked = (Vec<(String, LookedUp)>, Vec<(String, Arc<ScheduleRun>)>);

/// The tables a calculated column looks up and the scenarios whose last runs it reads, by id, each by the name its
/// formula has for it, so one renamed since is still read. One since deleted is said; a table's own calculated columns
/// the formula names are worked out.
pub(crate) fn looked_up(table: &Table, column: &CalculatedColumn, runs: &Runs<'_>, lookup: ParameterLookup<'_>) -> Result<Looked, String> {
    let mut out = Vec::with_capacity(column.lookups.len());
    let mut schedules = Vec::new();
    for (i, &id) in column.lookups.iter().enumerate() {
        let kept = column.lookup_names.get(i).filter(|n| !n.is_empty());
        let object = lookup.held(id).ok_or_else(|| match kept {
            Some(n) if !lookups_in(&column.script).contains(n) => format!("it reads the last run of {n}, a scenario since deleted"),
            Some(n) => format!("it looks up {n}, a table since deleted"),
            None => "it looks up a table since deleted".to_string(),
        })?;
        let name = kept.cloned().unwrap_or_else(|| object.name.clone());
        let looked = match &object.body {
            Body::ParameterTable(t) => LookedUp::Parameters(t.clone()),
            Body::Table(t) => {
                let (table, worked) = rows_of(column, id, &object.name, t, lookup)?;
                LookedUp::Rows(Arc::new(RowsTable::new(table, worked)))
            }
            Body::Schedule(_) => {
                schedules.push((name, runs.of(table, id, &object, lookup)?));
                continue;
            }
            _ => return Err(format!("{} isn't a table", object.name)),
        };
        out.push((name, looked));
    }
    Ok((out, schedules))
}

/// A looked up table with the calculated columns the formula names worked out on it, and which those are.
fn rows_of(column: &CalculatedColumn, id: ObjectId, name: &str, t: &Arc<Table>, lookup: ParameterLookup<'_>) -> Result<(Arc<Table>, Vec<String>), String> {
    let rows = rows_in(&column.script);
    let wanted: Vec<&str> = t.calculated.iter().map(|c| c.name.as_str()).filter(|n| t.column(n).is_none() && names_looked_up(&column.script, &rows, n)).collect();
    if wanted.is_empty() {
        return Ok((t.clone(), Vec::new()));
    }
    let mut chain = Vec::new();
    if let Some((table, round)) = lookup.within() {
        chain.extend(round.iter().cloned());
        chain.push((table, column.name.clone()));
        if let Some(from) = chain.iter().position(|(t, c)| *t == id && wanted.contains(&c.as_str())) {
            let ring: Vec<String> = chain[from..].iter().map(|(t, c)| format!("{} › {c}", lookup.held(*t).map_or_else(|| "a table".into(), |o| o.name.clone()))).collect();
            return Err(ring_words(&ring.iter().map(String::as_str).collect::<Vec<_>>()));
        }
    }
    let within = Within { inner: lookup, table: id, chain };
    let (worked, _) = crate::table_calc::with_worked_out(t, &|n| wanted.contains(&n), &within).map_err(|e| format!("it looks up {name}: {e}"))?;
    Ok((worked.map_or_else(|| t.clone(), Arc::new), wanted.iter().map(|n| n.to_string()).collect()))
}
