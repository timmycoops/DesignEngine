//! A table's checks worked out (Build a table plan, workstream 4, decision 0117): whether each passes, what it found in a
//! planner's words, and a failed check's rows and their solids. Worked out whenever shown, so always current; nothing
//! here changes anything.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use zd_core::{Body, CheckAgainst, CheckKind, Object, ObjectId, Project, Table, TableCheck};

use crate::table_chart::{MarkRows, field_total, rows_listed};

/// How far a block's ends may be from its in situ volume and still balance: a millionth of it.
pub const BALANCE_TOLERANCE: f64 = 1e-6;

/// What a check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckOutcome {
    Passes,
    Fails,
    /// It can't be worked out: the other table gone, a field gone, nothing run yet. Said why.
    CantTell,
}

/// A check worked out.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    /// The check as kept, its words naming ranges by name (this table's, and the other table's for its filter).
    pub check: TableCheck,
    pub outcome: CheckOutcome,
    /// What it found, in a planner's words.
    pub said: String,
    /// The rows behind it: those that fit (no rows), those added up (a total), those of blocks that don't balance.
    pub rows: usize,
    /// A total's: this table's, what it's held against, and the field's unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ours: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theirs: Option<f64>,
    pub unit: String,
}

fn table_in(project: &Project, id: ObjectId) -> Option<(&Object, &Table)> {
    let o = project.object(id)?;
    match &o.body {
        Body::Table(t) => Some((o, t)),
        _ => None,
    }
}

/// The table a total is held against: by its id, else by the name it had (a check added from the library).
pub fn other_table<'a>(project: &'a Project, table: ObjectId, name: &str) -> Option<(&'a Object, &'a Table)> {
    table_in(project, table).or_else(|| {
        project.objects().find_map(|o| match &o.body {
            Body::Table(t) if !name.is_empty() && o.name.eq_ignore_ascii_case(name) => Some((&**o, &**t)),
            _ => None,
        })
    })
}

/// A check as a person reads it: its words naming this table's ranges by name, the other table's by its, and the other
/// table by its name now. What the library keeps, and what Compare compares.
pub fn portable(project: &Project, table: &Table, check: &TableCheck) -> TableCheck {
    let against = check.against.as_ref().map(|a| match a {
        CheckAgainst::Table { table: other, name, field, when } => {
            let found = other_table(project, *other, name);
            CheckAgainst::Table {
                table: *other,
                name: found.map_or_else(|| name.clone(), |(o, _)| o.name.clone()),
                field: field.clone(),
                when: found.map_or_else(|| when.clone(), |(_, t)| zd_core::ranges::to_names(&t.ranges, when)),
            }
        }
        n => n.clone(),
    });
    TableCheck { when: zd_core::ranges::to_names(&table.ranges, &check.when), against, ..check.clone() }
}

/// A library check's other table found in this project by name, its words keeping that table's ranges by id; one not
/// found kept as it was, and said.
pub fn placed_against(project: &Project, against: Option<&CheckAgainst>) -> (Option<CheckAgainst>, Option<String>) {
    match against {
        Some(CheckAgainst::Table { table, name, field, when }) => match other_table(project, *table, name) {
            Some((o, t)) => {
                let when = zd_core::ranges::to_ids(&t.ranges, when).unwrap_or_else(|_| when.clone());
                (Some(CheckAgainst::Table { table: o.id, name: o.name.clone(), field: field.clone(), when }), None)
            }
            None => (against.cloned(), Some(format!("no table {name} in this project, so it can't tell until there is one"))),
        },
        other => (other.cloned(), None),
    }
}

/// A value as a planner reads it: thousands grouped, whole past a thousand, two places past one, three below.
pub fn value_words(v: f64) -> String {
    let a = v.abs();
    let places = if a >= 1000.0 { 0 } else if a >= 1.0 { 2 } else { 3 };
    let s = format!("{a:.places$}");
    let (whole, part) = s.split_once('.').map_or((s.as_str(), ""), |(w, p)| (w, p));
    let mut grouped = String::new();
    for (k, c) in whole.chars().enumerate() {
        if k > 0 && (whole.len() - k).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let part = part.trim_end_matches('0');
    format!("{}{grouped}{}{part}", if v < 0.0 { "-" } else { "" }, if part.is_empty() { "" } else { "." })
}

fn with_unit(v: f64, unit: &str) -> String {
    if unit.is_empty() { value_words(v) } else { format!("{} {unit}", value_words(v)) }
}

/// Filter words in one line, as typed: `seam: U; ash: >40`.
fn words_line(words: &BTreeMap<String, String>) -> String {
    words.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; ")
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", value_words(n as f64), if n == 1 { one } else { many })
}

/// Every check on a table worked out, in its order.
pub fn table_checks(project: &Project, table: ObjectId) -> Result<Vec<CheckResult>, String> {
    let (_, t) = table_in(project, table).ok_or("no such table")?;
    Ok(t.checks.iter().map(|c| work_out(project, t, c).0).collect())
}

/// One check worked out, and the rows behind it.
fn work_out(project: &Project, t: &Table, check: &TableCheck) -> (CheckResult, Vec<usize>) {
    let shown = portable(project, t, check);
    let result = |outcome, said: String, rows: usize| CheckResult { check: shown.clone(), outcome, said, rows, ours: None, theirs: None, unit: String::new() };
    match check.kind {
        CheckKind::NoRows => {
            let rows = zd_core::leaves::rows_fitting(t, &check.when);
            let words = words_line(&shown.when);
            let r = if rows.is_empty() {
                result(CheckOutcome::Passes, format!("no rows fit {words}"), 0)
            } else {
                result(CheckOutcome::Fails, format!("{} fit {words}", plural(rows.len(), "row", "rows")), rows.len())
            };
            (r, rows)
        }
        CheckKind::Total => total(project, t, check, &shown),
        CheckKind::Balances => balances(t, &shown),
    }
}

fn total(project: &Project, t: &Table, check: &TableCheck, shown: &TableCheck) -> (CheckResult, Vec<usize>) {
    let lookup = |id| project.object(id).cloned();
    let field = check.field.clone().unwrap_or_default();
    let rows = zd_core::leaves::rows_fitting(t, &check.when);
    let cant = |said: String, rows: &[usize]| (CheckResult { check: shown.clone(), outcome: CheckOutcome::CantTell, said, rows: rows.len(), ours: None, theirs: None, unit: String::new() }, rows.to_vec());
    let (ours, unit) = match field_total(t, &field, &rows, &lookup) {
        Ok((Some(v), unit)) => (v, unit),
        Ok((None, _)) => return cant(format!("{field} has no value on the {} it reads", plural(rows.len(), "row", "rows")), &rows),
        Err(e) => return cant(e, &rows),
    };
    let (theirs, of) = match &check.against {
        Some(CheckAgainst::Number(n)) => (*n, String::new()),
        Some(CheckAgainst::Table { table, name, field: f, when }) => {
            let Some((o, other)) = other_table(project, *table, name) else { return cant(format!("no table {name} to hold it against"), &rows) };
            let theirs_field = f.clone().unwrap_or_else(|| field.clone());
            let their_rows = zd_core::leaves::rows_fitting(other, when);
            match field_total(other, &theirs_field, &their_rows, &lookup) {
                Ok((Some(v), _)) => (v, if theirs_field == field { format!("{}'s ", o.name) } else { format!("{}'s {theirs_field} ", o.name) }),
                Ok((None, _)) => return cant(format!("{}'s {theirs_field} has no value to hold it against", o.name), &rows),
                Err(e) => return cant(format!("{}: {e}", o.name), &rows),
            }
        }
        None => return cant("it holds the total against nothing".into(), &rows),
    };
    let within = check.within.unwrap_or(zd_core::Tolerance { amount: 0.0, percent: false });
    let off = ours - theirs;
    let percent = if theirs != 0.0 { off / theirs.abs() * 100.0 } else if off == 0.0 { 0.0 } else { f64::INFINITY };
    let allowed = if within.percent { format!("{} %", value_words(within.amount)) } else { with_unit(within.amount, &unit) };
    let passes = within.holds(ours, theirs);
    let head = format!("{field} {} against {of}{}", with_unit(ours, &unit), with_unit(theirs, &unit));
    let said = if off == 0.0 {
        format!("{head}: the same")
    } else {
        let pct = match percent.abs() {
            p if !p.is_finite() => String::new(),
            p if p < 0.001 => " (under 0.001 %)".to_string(),
            p => format!(" ({} %)", value_words(p)),
        };
        format!("{head}: {} {}{pct}, {} {allowed}", with_unit(off.abs(), &unit), if off > 0.0 { "more" } else { "less" }, if passes { "within" } else { "more than" })
    };
    let r = CheckResult { check: shown.clone(), outcome: if passes { CheckOutcome::Passes } else { CheckOutcome::Fails }, said, rows: rows.len(), ours: Some(ours), theirs: Some(theirs), unit };
    (r, rows)
}

/// Whether a field is one a block's in situ volume is read from: in an `Insitu` folder, named `volume`, adding up.
fn is_in_situ_volume(c: &zd_core::TableColumn) -> bool {
    let parts: Vec<&str> = c.name.split('\\').collect();
    parts.len() > 1
        && parts[0].eq_ignore_ascii_case("insitu")
        && parts[parts.len() - 1].eq_ignore_ascii_case("volume")
        && matches!(c.rule, Some(zd_core::FieldRule::AddsUp))
        && matches!(c.values, zd_core::ColumnValues::Number(_))
}

/// The in situ volume fields' values.
fn in_situ_volumes(t: &Table) -> Vec<&[Option<f64>]> {
    t.columns
        .iter()
        .filter(|c| is_in_situ_volume(c))
        .filter_map(|c| match &c.values {
            zd_core::ColumnValues::Number(v) => Some(v.as_slice()),
            zd_core::ColumnValues::Text(_) => None,
        })
        .collect()
}

/// Every block balances: for each block column its last run kept the ends of, what ended where (less what a run adds
/// below the model) against the in situ volume of its rows, to [`BALANCE_TOLERANCE`] of it.
fn balances(t: &Table, shown: &TableCheck) -> (CheckResult, Vec<usize>) {
    let result = |outcome, said: String, rows: usize| CheckResult { check: shown.clone(), outcome, said, rows, ours: None, theirs: None, unit: "m³".into() };
    if t.ends.is_empty() {
        return (result(CheckOutcome::CantTell, "no run has moved material on it yet, so there's nothing to balance".into(), 0), Vec::new());
    }
    let volumes = in_situ_volumes(t);
    if volumes.is_empty() {
        return (result(CheckOutcome::CantTell, "it has no in situ volume (Insitu\\…\\volume) to balance against".into(), 0), Vec::new());
    }
    // Each row's block column, as the run names it: its case, then its levels down as far as the columns go.
    let depth = t.ends.keys().next().map_or(0, |k| k.split(" › ").count().saturating_sub(1));
    let levels = t.level_names();
    let words = |name: &str| match t.column(name).map(|c| &c.values) {
        Some(zd_core::ColumnValues::Text(v)) => Some(v),
        _ => None,
    };
    let case = words("case");
    let level_words: Vec<Option<&Vec<Option<String>>>> = levels.iter().take(depth).map(|l| words(l)).collect();
    let mut by_column: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..t.rows() {
        let mut key = vec![case.and_then(|c| c[i].clone()).filter(|w| !w.is_empty()).unwrap_or_else(|| zd_core::BASE_CASE.to_string())];
        key.extend(level_words.iter().map(|w| w.and_then(|w| w[i].clone()).unwrap_or_default()));
        by_column.entry(key.join(" › ").to_lowercase()).or_default().push(i);
    }
    let mut wrong: Vec<(&str, f64, Vec<usize>)> = Vec::new();
    for (column, ends) in &t.ends {
        let ended: f64 = ends.iter().filter(|(k, _)| !k.starts_with("underburden: ")).map(|(_, v)| v).sum();
        let rows = by_column.get(&column.to_lowercase()).cloned().unwrap_or_default();
        let in_situ: f64 = rows.iter().map(|&i| volumes.iter().filter_map(|v| v[i]).filter(|x| x.is_finite()).sum::<f64>()).sum();
        let off = ended - in_situ;
        if off.abs() > BALANCE_TOLERANCE * in_situ.abs().max(ended.abs()).max(1.0) {
            wrong.push((column.as_str(), off, rows));
        }
    }
    let blocks = t.ends.len();
    if wrong.is_empty() {
        return (result(CheckOutcome::Passes, format!("all {} balance", plural(blocks, "block", "blocks")), 0), Vec::new());
    }
    wrong.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let (worst, off, _) = &wrong[0];
    let rows: Vec<usize> = wrong.iter().flat_map(|w| w.2.iter().copied()).collect();
    let said = format!(
        "{} of {blocks} {} balance, the worst {worst} by {} ({})",
        plural(wrong.len(), "block", "blocks"),
        if wrong.len() == 1 { "doesn't" } else { "don't" },
        with_unit(off.abs(), "m³"),
        if *off > 0.0 { "more ended than was in situ" } else { "less ended than was in situ" }
    );
    (result(CheckOutcome::Fails, said, rows.len()), rows)
}

/// A check's rows, by its name or id: how many, the first `limit` with the check's field where it has one, and their
/// solids.
pub fn check_rows(project: &Project, table: ObjectId, check: &str, limit: usize) -> Result<MarkRows, String> {
    let (object, t) = table_in(project, table).ok_or("no such table")?;
    let item = check.trim();
    let c = ObjectId::parse(item)
        .and_then(|id| t.checks.iter().find(|c| c.id == id))
        .or_else(|| t.checks.iter().find(|c| c.name.eq_ignore_ascii_case(item)))
        .ok_or_else(|| format!("{} has no check {item}", object.name))?;
    let (_, rows) = work_out(project, t, c);
    let mut columns: Vec<String> = c.field.iter().cloned().collect();
    if c.kind == CheckKind::NoRows {
        // The fields its words test, where they're fields of numbers: what put each row in.
        columns.extend(c.when.keys().filter(|k| t.column(k).is_some_and(|col| matches!(col.values, zd_core::ColumnValues::Number(_)))).cloned());
    }
    if c.kind == CheckKind::Balances {
        columns.extend(t.columns.iter().filter(|col| is_in_situ_volume(col)).map(|col| col.name.clone()));
    }
    let mut seen = std::collections::HashSet::new();
    columns.retain(|c| seen.insert(c.clone()));
    rows_listed(project, object, t, &rows, &columns, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_as_a_planner_writes_them() {
        assert_eq!(value_words(12_345_600.4), "12,345,600");
        assert_eq!(value_words(13.6), "13.6");
        assert_eq!(value_words(1.6949), "1.69");
        assert_eq!(value_words(-10.0), "-10");
        assert_eq!(value_words(0.0004), "0");
        assert_eq!(value_words(0.1234), "0.123");
    }
}
