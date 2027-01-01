//! Views and charts on a table (Build a table plan, workstream 3a, decision 0117): saved by name and removed, each the
//! table's next revision and one undo, logged as any run is. Their filter words keep ranges by id (decision 0113).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::ranges;
use zd_core::{Body, ByPeriod, Change, ChartKind, ColumnValues, Object, ObjectId, ObjectKind, Table, TableChart, TableView, ViewSort};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

/// The table with its views, charts or checks changed: nothing a run reads, so a run on it isn't old for it (0159).
fn revise(object: &Object, table: Table) -> Change {
    Change::revise_body(object, Body::Table(Arc::new(table.reading_as(object))))
}

/// Whether the table holds a field of numbers by this name: a column of numbers or a calculated column.
fn holds_numbers(table: &Table, name: &str) -> bool {
    matches!(table.column(name).map(|c| &c.values), Some(ColumnValues::Number(_))) || table.calculated.iter().any(|c| c.name == name && !c.words)
}

/// Whether the table holds a column of words by this name.
fn holds_words(table: &Table, name: &str) -> bool {
    matches!(table.column(name).map(|c| &c.values), Some(ColumnValues::Text(_)))
}

fn holds(table: &Table, name: &str) -> bool {
    holds_numbers(table, name) || holds_words(table, name)
}

/// Whether the grid can show a field of this name: one the table holds, or a formula's.
fn shows(table: &Table, name: &str) -> bool {
    holds(table, name) || table.calculated.iter().any(|c| c.name == name)
}

/// The words checked against the table's ranges and kept with each range by id.
fn kept_words(table: &Table, words: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, CommandError> {
    let words: BTreeMap<String, String> = words.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    ranges::to_ids(&table.ranges, &words).map_err(CommandError::Invalid)
}

/// A name no other of the list has, case aside: refused where one has.
fn free_name<'a>(object: &Object, what: &str, name: &str, mut taken: impl Iterator<Item = (&'a ObjectId, &'a String)>, not: Option<ObjectId>) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::Invalid(format!("a {what} needs a name")));
    }
    if ObjectId::parse(name).is_some() {
        return Err(CommandError::Invalid(format!("{name} reads as an id: give the {what} a name")));
    }
    if taken.any(|(id, n)| Some(*id) != not && n.eq_ignore_ascii_case(name)) {
        return Err(CommandError::Invalid(format!("{} has a {what} {name} already", object.name)));
    }
    Ok(name.to_string())
}

/// One of a list by id, else by name, case aside.
fn find_by<'a, T>(list: &'a [T], item: &str, id: impl Fn(&T) -> ObjectId, name: impl Fn(&T) -> &str) -> Option<&'a T> {
    let item = item.trim();
    ObjectId::parse(item).and_then(|i| list.iter().find(|t| id(t) == i)).or_else(|| list.iter().find(|t| name(t).eq_ignore_ascii_case(item)))
}

/// `table.save_view`: a view made, or one of the table's changed, by name: the Grid's filter, grouping, fields and sort.
pub struct SaveView;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveViewParams {
    pub table: ObjectId,
    /// The view changed, by name or id; none makes a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    pub name: String,
    /// The rows it keeps, in the filter words; `range` names the table's ranges.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<ViewSort>,
    /// The scenario whose last run its rows are split by, and a month, quarter or year at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ByPeriod>,
}

impl Command for SaveView {
    type Params = SaveViewParams;
    const NAME: &'static str = "table.save_view";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Save a view on a table: the Grid's filter or range, grouping, fields shown and sort, kept by name",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("view", FieldType::Text, "The view changed, by name or id; none makes a new one"),
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("when", FieldType::Text, "The rows it keeps, in the filter's words; `range` names the table's ranges"),
                Field::new("group", FieldType::Texts, "Word columns grouped by, outermost first"),
                Field::new("columns", FieldType::Texts, "The fields shown, in order; none for every field"),
                Field::new("sort", FieldType::Text, "The field each group's rows are sorted by, and whether largest first"),
                Field::new("by", FieldType::Text, "The scenario whose last run its rows are split by, and every month, quarter or year"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table with the view")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let was = p.view.as_deref().map(|v| find_by(&table.views, v, |v| v.id, |v| &v.name).ok_or_else(|| CommandError::Invalid(format!("{} has no view {v}", object.name)))).transpose()?;
        let id = was.map_or_else(ObjectId::new, |v| v.id);
        let name = free_name(object, "view", &p.name, table.views.iter().map(|v| (&v.id, &v.name)), Some(id))?;
        for g in &p.group {
            if !holds_words(table, g) {
                return Err(CommandError::Invalid(format!("{} has no column of words {g} to group by", object.name)));
            }
        }
        if let Some(c) = p.columns.iter().find(|c| !shows(table, c)) {
            return Err(CommandError::Invalid(format!("{} has no field {c}", object.name)));
        }
        if let Some(s) = &p.sort
            && !shows(table, &s.column)
        {
            return Err(CommandError::Invalid(format!("{} has no field {} to sort by", object.name, s.column)));
        }
        if let Some(by) = &p.by {
            let o = inputs.object(by.scenario)?;
            if !matches!(o.body, Body::Schedule(_)) {
                return Err(CommandError::WrongKind { id: o.id, expected: ObjectKind::Schedule, found: o.kind() });
            }
        }
        let view = TableView { id, name: name.clone(), when: kept_words(table, &p.when)?, group: p.group.clone(), columns: p.columns.clone(), sort: p.sort.clone(), by: p.by };
        view.check().map_err(CommandError::Invalid)?;
        let mut next = table.clone();
        match next.views.iter_mut().find(|v| v.id == id) {
            Some(v) => *v = view,
            None => next.views.push(view),
        }
        let rows = zd_core::leaves::rows_fitting(&next, &next.views.iter().find(|v| v.id == id).map(|v| v.when.clone()).unwrap_or_default()).len();
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{} view {name} on {}: {rows} row{}", if was.is_some() { "changed" } else { "saved" }, object.name, if rows == 1 { "" } else { "s" })))
    }
}

/// `table.remove_view`: a view taken off the table.
pub struct RemoveView;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveViewParams {
    pub table: ObjectId,
    pub view: String,
}

impl Command for RemoveView {
    type Params = RemoveViewParams;
    const NAME: &'static str = "table.remove_view";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take a view off a table",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("view", FieldType::Text, "The view, by name or id")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the view gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let view = find_by(&table.views, &p.view, |v| v.id, |v| &v.name).ok_or_else(|| CommandError::Invalid(format!("{} has no view {}", object.name, p.view)))?;
        let (id, name) = (view.id, view.name.clone());
        let mut next = table.clone();
        next.views.retain(|v| v.id != id);
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("view {name} taken off {}", object.name)))
    }
}

/// `table.save_chart`: a chart made, or one of the table's changed, by name.
pub struct SaveChart;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveChartParams {
    pub table: ObjectId,
    /// The chart changed, by name or id; none makes a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart: Option<String>,
    pub name: String,
    pub kind: ChartKind,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    pub fields: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<zd_core::ByPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub count_rows: bool,
}

/// Whether a chart fits its table: its fields numbers, `along` and `by` columns it holds, a line along numbers stepped.
fn check_chart_on(object: &Object, table: &Table, chart: &TableChart) -> Result<(), CommandError> {
    chart.check().map_err(CommandError::Invalid)?;
    if let Some(f) = chart.fields.iter().find(|f| !holds_numbers(table, f)) {
        return Err(CommandError::Invalid(format!("{} has no field of numbers {f} to chart", object.name)));
    }
    if let Some(a) = chart.along.as_deref() {
        match chart.kind {
            ChartKind::Bars if !holds_words(table, a) => return Err(CommandError::Invalid(format!("bars go along a level or a column of words: {} has none named {a}", object.name))),
            ChartKind::Line if holds_numbers(table, a) && chart.step.is_none() => return Err(CommandError::Invalid(format!("a line along {a}, a field of numbers, needs the width of a step"))),
            ChartKind::Line if !holds(table, a) => return Err(CommandError::Invalid(format!("{} has no level or field {a} to go along", object.name))),
            _ => {}
        }
    }
    if let Some(b) = chart.by.as_deref()
        && !holds_words(table, b)
    {
        return Err(CommandError::Invalid(format!("{} has no level or column of words {b} to split by", object.name)));
    }
    Ok(())
}

impl Command for SaveChart {
    type Params = SaveChartParams;
    const NAME: &'static str = "table.save_chart";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Save a chart on a table: bars, a line, a scatter or a histogram over a filter or range, each mark added up by the field's own rule",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("chart", FieldType::Text, "The chart changed, by name or id; none makes a new one"),
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("kind", FieldType::Text, "bars, line, scatter or histogram"),
                Field::new("when", FieldType::Text, "The rows it draws, in the filter's words; `range` names the table's ranges"),
                Field::new("fields", FieldType::Texts, "The fields drawn: bars and histogram one, a line one or more, a scatter two (across, then up)"),
                Field::new("along", FieldType::Text, "What bars or a line go along: a level or column of words, or for a line a field of numbers"),
                Field::new("period", FieldType::Text, "Or along when a scenario's last run dug them: `scenario`, its id, and `every`, month, quarter or year"),
                Field::new("step", FieldType::Number { unit: "" }, "The width of a step along a field of numbers, or of a histogram's bin"),
                Field::new("by", FieldType::Text, "What bars are stacked by, or a scatter's points coloured by"),
                Field::new("count_rows", FieldType::Bool, "A histogram counts rows rather than weighing each by the field's own weight"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table with the chart")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let was = p.chart.as_deref().map(|c| find_by(&table.charts, c, |c| c.id, |c| &c.name).ok_or_else(|| CommandError::Invalid(format!("{} has no chart {c}", object.name)))).transpose()?;
        let id = was.map_or_else(ObjectId::new, |c| c.id);
        let name = free_name(object, "chart", &p.name, table.charts.iter().map(|c| (&c.id, &c.name)), Some(id))?;
        let blank = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let chart = TableChart {
            id,
            name: name.clone(),
            kind: p.kind,
            when: kept_words(table, &p.when)?,
            fields: p.fields.iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect(),
            along: blank(&p.along),
            period: p.period,
            step: p.step,
            by: blank(&p.by),
            count_rows: p.count_rows,
        };
        check_chart_on(object, table, &chart)?;
        let mut next = table.clone();
        match next.charts.iter_mut().find(|c| c.id == id) {
            Some(c) => *c = chart,
            None => next.charts.push(chart),
        }
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{} chart {name} ({}) on {}", if was.is_some() { "changed" } else { "saved" }, p.kind.words(), object.name)))
    }
}

/// `table.remove_chart`: a chart taken off the table.
pub struct RemoveChart;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveChartParams {
    pub table: ObjectId,
    pub chart: String,
}

impl Command for RemoveChart {
    type Params = RemoveChartParams;
    const NAME: &'static str = "table.remove_chart";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take a chart off a table",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("chart", FieldType::Text, "The chart, by name or id")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the chart gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let chart = find_by(&table.charts, &p.chart, |c| c.id, |c| &c.name).ok_or_else(|| CommandError::Invalid(format!("{} has no chart {}", object.name, p.chart)))?;
        let (id, name) = (chart.id, chart.name.clone());
        let mut next = table.clone();
        next.charts.retain(|c| c.id != id);
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("chart {name} taken off {}", object.name)))
    }
}

/// What a total is held against, as asked: a number, or another table's total (this field where none is named) over
/// that table's own filter.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgainstParams {
    #[serde(default)]
    pub number: Option<f64>,
    #[serde(default)]
    pub table: Option<ObjectId>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub when: BTreeMap<String, String>,
}

/// `table.save_check`: a check kept on the table, or one of its changed, by name (decision 0117, workstream 4). A check
/// never changes data: it's worked out whenever shown.
pub struct SaveCheck;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveCheckParams {
    pub table: ObjectId,
    /// The check changed, by name or id; none makes a new one.
    #[serde(default)]
    pub check: Option<String>,
    pub name: String,
    pub kind: zd_core::CheckKind,
    #[serde(default)]
    pub when: BTreeMap<String, String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub against: Option<AgainstParams>,
    #[serde(default)]
    pub within: Option<zd_core::Tolerance>,
}

impl Command for SaveCheck {
    type Params = SaveCheckParams;
    const NAME: &'static str = "table.save_check";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Save a check on a table: no rows like these, a total within a tolerance of a number or another table's, or every block balances",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("check", FieldType::Text, "The check changed, by name or id; none makes a new one"),
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("kind", FieldType::Text, "no_rows, total or balances"),
                Field::new("when", FieldType::Text, "The rows it reads, in the filter's words; `range` names the table's ranges"),
                Field::new("field", FieldType::Text, "A total's field"),
                Field::new("against", FieldType::Text, "A total's number ({number}), or another table ({table, field, when})"),
                Field::new("within", FieldType::Text, "A total's tolerance: {amount, percent}; none is exactly"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table with the check")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let was = p.check.as_deref().map(|c| find_by(&table.checks, c, |c| c.id, |c| &c.name).ok_or_else(|| CommandError::Invalid(format!("{} has no check {c}", object.name)))).transpose()?;
        let id = was.map_or_else(ObjectId::new, |c| c.id);
        let name = free_name(object, "check", &p.name, table.checks.iter().map(|c| (&c.id, &c.name)), Some(id))?;
        let total = p.kind == zd_core::CheckKind::Total;
        let field = p.field.as_deref().map(str::trim).filter(|f| total && !f.is_empty()).map(str::to_string);
        let against = match (&p.against, total) {
            (None, _) | (_, false) => None,
            (Some(a), true) => Some(match (a.number, a.table) {
                (Some(n), None) => zd_core::CheckAgainst::Number(n),
                (None, Some(other)) => {
                    let (o, t) = table_of(inputs, other)?;
                    let field = a.field.as_deref().map(str::trim).filter(|f| !f.is_empty()).map(str::to_string);
                    let theirs = field.as_deref().or(field_of(&p.field)).unwrap_or_default();
                    if !theirs.is_empty() && !holds_numbers(t, theirs) {
                        return Err(CommandError::Invalid(format!("{} has no field of numbers {theirs} to hold the total against", o.name)));
                    }
                    zd_core::CheckAgainst::Table { table: other, name: o.name.clone(), field, when: kept_words(t, &a.when)? }
                }
                _ => return Err(CommandError::Invalid("hold a total against a number or another table, one of them".into())),
            }),
        };
        let check = zd_core::TableCheck {
            id,
            name: name.clone(),
            kind: p.kind,
            when: if p.kind == zd_core::CheckKind::Balances { BTreeMap::new() } else { kept_words(table, &p.when)? },
            field,
            against,
            within: p.within.filter(|_| total),
        };
        check.check().map_err(CommandError::Invalid)?;
        if let Some(f) = check.field.as_deref()
            && !holds_numbers(table, f)
        {
            return Err(CommandError::Invalid(format!("{} has no field of numbers {f} to add up", object.name)));
        }
        if let Some(f) = check.field.as_deref()
            && table.column(f).is_some_and(|c| c.rule.is_none())
        {
            return Err(CommandError::Invalid(format!("{f} has no rule to add it up by: give it one on Build's fields first")));
        }
        let mut next = table.clone();
        match next.checks.iter_mut().find(|c| c.id == id) {
            Some(c) => *c = check,
            None => next.checks.push(check),
        }
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("{} check {name} ({}) on {}", if was.is_some() { "changed" } else { "saved" }, p.kind.words(), object.name)))
    }
}

fn field_of(field: &Option<String>) -> Option<&str> {
    field.as_deref().map(str::trim).filter(|f| !f.is_empty())
}

/// `table.remove_check`: a check taken off the table.
pub struct RemoveCheck;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveCheckParams {
    pub table: ObjectId,
    pub check: String,
}

impl Command for RemoveCheck {
    type Params = RemoveCheckParams;
    const NAME: &'static str = "table.remove_check";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take a check off a table",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("check", FieldType::Text, "The check, by name or id")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the check gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let check = find_by(&table.checks, &p.check, |c| c.id, |c| &c.name).ok_or_else(|| CommandError::Invalid(format!("{} has no check {}", object.name, p.check)))?;
        let (id, name) = (check.id, check.name.clone());
        let mut next = table.clone();
        next.checks.retain(|c| c.id != id);
        Ok(Outcome::new(vec![revise(object, next)]).message(format!("check {name} taken off {}", object.name)))
    }
}
