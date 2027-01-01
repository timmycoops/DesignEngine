//! A chart worked out (Build a table plan, workstream 3a, decision 0117): its marks from the table's rows the filter
//! keeps, every bar, step and bin added up by the field's own rule as the Grid adds a group (a quality weighted by its
//! tonnes, never an average of averages), each mark with the filter words that pick its rows and how many rows it holds.
//! A scatter shows a point a row, up to [`MOST_POINTS`], then an even sample, and says so.

use std::collections::BTreeMap;

use serde::Serialize;
use zd_core::leaves::{levels, rows_fitting};
use zd_core::{ByPeriod, ChartKind, ColumnValues, FieldRule, Table, TableChart};

use crate::reserves_view::{add_up_column, children_of, geometry_weight};
use crate::table_calc::{On, ParameterLookup, Worked};
use crate::table_periods::{Parts, Periods, needed};

/// The most points a scatter shows; past it an even sample, said on the chart.
pub const MOST_POINTS: usize = 50_000;

/// The most bins or steps a chart makes: a narrower step is refused, saying so.
pub const MOST_BINS: usize = 2_000;

/// How many bins a histogram takes when no width is given.
pub const USUAL_BINS: usize = 20;

/// A chart worked out, for the app to draw.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChartView {
    pub name: String,
    pub kind: String,
    /// The rows the chart's filter keeps.
    pub rows: usize,
    /// What the marks are along: the level or field across, or for a histogram the field binned.
    pub across: String,
    /// The marks' places along: words, step or bin starts in words (`120–130`).
    pub categories: Vec<String>,
    /// For a line along numbers or a histogram, each category's start and end.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<(f64, f64)>,
    /// A series a field (a line), a word of `by` (stacked bars), or one.
    pub series: Vec<ChartSeries>,
    /// A scatter's points.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<ChartPoint>,
    /// A scatter's words of `by`, in order, the colours' legend.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<String>,
    /// The field its series, or a scatter's points, are the words of, as its legend is named (decision 0140); none where they're
    /// not told apart by one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// A scatter's rows with both values, of which `points` shows an even sample past [`MOST_POINTS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<usize>,
    /// What the chart says about itself: a sample, rows counted for want of a weight, rows with no value.
    pub said: Vec<String>,
}

/// A series of marks.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChartSeries {
    pub name: String,
    pub unit: String,
    /// Whether its values add up (tonnes, BCM), so bars of it stack; a quality's sit side by side.
    pub adds_up: bool,
    pub marks: Vec<ChartMark>,
}

/// A bar, a step of a line or a bin: its value by the field's rule, the rows under it, and the words that pick them.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChartMark {
    pub value: Option<f64>,
    pub rows: usize,
    /// The chart's filter with this mark's own words: a range kept by id, as every filter is.
    pub words: BTreeMap<String, String>,
}

/// A scatter's point: a row's two values, its word of `by`, and its row.
#[derive(Clone, Debug, Serialize)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<usize>,
    pub row: usize,
}

/// A field of numbers as a chart reads it: each row's value, a group's by its own rule, its unit and rule.
struct Values<'a> {
    name: String,
    unit: String,
    rule: Option<FieldRule>,
    leaf: Vec<Option<f64>>,
    worked: Option<Worked<'a>>,
}

impl Values<'_> {
    fn group(&self, table: &Table, rows: &[usize]) -> Option<f64> {
        match &self.worked {
            Some(worked) => worked.group_number(&self.name, rows),
            None => add_up_column(table, &self.name, rows),
        }
    }

    fn adds_up(&self) -> bool {
        matches!(self.rule, Some(FieldRule::AddsUp))
    }
}

/// A field's values over the rows kept: a stored column's, or a calculated column worked out on them.
fn values_of<'a>(table: &'a Table, name: &str, rows: &[usize], lookup: ParameterLookup<'_>, said: &mut Vec<String>) -> Result<Values<'a>, String> {
    if let Some(c) = table.column(name) {
        let ColumnValues::Number(v) = &c.values else { return Err(format!("{name} holds words: chart a field of numbers")) };
        return Ok(Values { name: c.name.clone(), unit: c.unit.clone(), rule: c.rule.clone(), leaf: v.clone(), worked: None });
    }
    let c = table.calculated.iter().find(|c| c.name == name).ok_or_else(|| format!("the table has no field {name}"))?;
    if c.words {
        return Err(format!("{name} holds words: chart a field of numbers"));
    }
    let worked = Worked::out(table, &|n| n == name, rows, &|r| format!("row {}", r + 1), lookup);
    if let Some(why) = worked.why_not(name) {
        return Err(format!("{name}: {why}"));
    }
    said.extend(worked.said.iter().map(|s| format!("{}: no value on {} row{}", s.column, s.stopped, if s.stopped == 1 { "" } else { "s" })));
    let leaf = match worked.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v.clone(),
        _ => vec![None; table.rows()],
    };
    Ok(Values { name: c.name.clone(), unit: c.unit.clone(), rule: Some(c.rule.clone()), leaf, worked: Some(worked) })
}

/// A column of words, each row's word (none as empty).
fn words_of(table: &Table, name: &str) -> Result<Vec<String>, String> {
    match table.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => Ok(v.iter().map(|w| w.clone().unwrap_or_default()).collect()),
        Some(ColumnValues::Number(_)) => Err(format!("{name} holds numbers: give a level or a column of words")),
        None => Err(format!("the table has no column {name}")),
    }
}

/// Each row's weight for a histogram (question 1 of the plan): a weighted field's weight (its field, times the other
/// where it has one), a ratio's `per`, a geometry's area; none where the field has no weight of its own.
fn weights_of(table: &Table, values: &Values<'_>) -> Option<Vec<Option<f64>>> {
    let numbers = |name: &str| -> Option<&Vec<Option<f64>>> {
        let beside = Table::named_beside(&values.name, name);
        let column = table.column(&beside).or_else(|| values.worked.as_ref()?.column(&beside))?;
        match &column.values {
            ColumnValues::Number(v) => Some(v),
            ColumnValues::Text(_) => None,
        }
    };
    match &values.rule {
        Some(FieldRule::WeightedBy(w)) | Some(FieldRule::Approximate(w)) => {
            let first = numbers(&w.field)?;
            match w.times.as_deref() {
                None => Some(first.clone()),
                Some(t) => {
                    let second = numbers(t)?;
                    Some(first.iter().zip(second).map(|(a, b)| a.zip(*b).map(|(a, b)| a * b)).collect())
                }
            }
        }
        Some(FieldRule::Ratio { per, .. }) => numbers(per).cloned(),
        None => geometry_weight(table, &values.name).and_then(numbers).cloned(),
        _ => None,
    }
}

/// The chart's filter with a mark's own words added.
fn words_with(base: &BTreeMap<String, String>, more: &[(&str, String)]) -> BTreeMap<String, String> {
    let mut words = base.clone();
    for (k, v) in more {
        words.insert((*k).to_string(), v.clone());
    }
    words
}

/// A number in a few figures, for a bin's words.
fn figure(x: f64) -> String {
    let r = (x * 1e6).round() / 1e6;
    if r.fract() == 0.0 && r.abs() < 1e15 { format!("{}", r as i64) } else { format!("{r}") }
}

/// A bin or step in words for its label (`1.3773–1.3820`): its ends to two figures of its width, so neighbours read
/// apart; the words that pick its rows keep [`figure`]'s.
fn bin_label((a, b): (f64, f64)) -> String {
    let width = (b - a).abs();
    let places = if width > 0.0 && width.is_finite() { (1 - width.log10().floor() as i32).clamp(0, 6) as usize } else { 6 };
    let end = |x: f64| {
        let s = format!("{x:.places$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    format!("{}–{}", end(a), end(b))
}

/// Bins over the values: of `step` from a whole step below the least, else [`USUAL_BINS`] even ones from the least to
/// the most. Each `[start, end)`, the last closed. Refused past [`MOST_BINS`].
fn bins(least: f64, most: f64, step: Option<f64>) -> Result<Vec<(f64, f64)>, String> {
    let (start, width, count) = match step {
        Some(w) => {
            let start = (least / w).floor() * w;
            let count = (((most - start) / w).floor() as usize + 1).max(1);
            (start, w, count)
        }
        None if most > least => (least, (most - least) / USUAL_BINS as f64, USUAL_BINS),
        None => (least, 1.0, 1),
    };
    if count > MOST_BINS {
        return Err(format!("a step of {} makes {count} bins: widen it (at most {MOST_BINS})", figure(width)));
    }
    let mut edges: Vec<(f64, f64)> = (0..count).map(|i| (start + i as f64 * width, start + (i + 1) as f64 * width)).collect();
    // The last even bin ends at the most exactly: added up in steps, its end can fall a rounding short of it.
    if step.is_none()
        && let Some(last) = edges.last_mut()
    {
        last.1 = last.1.max(most);
    }
    Ok(edges)
}

/// Which bin a value falls in: `[start, end)`, the last closed at its end, as [`bins`] made them.
fn bin_of(edges: &[(f64, f64)], x: f64) -> Option<usize> {
    let (first, last) = (edges.first()?.0, edges.last()?.1);
    if x < first || x > last {
        return None;
    }
    let width = edges[0].1 - edges[0].0;
    Some((((x - first) / width).floor() as usize).min(edges.len() - 1))
}

/// A chart worked out on its table. The table's calculated columns are worked out as the Grid does, their parameter
/// tables found by `lookup`.
pub fn table_chart(table: &Table, chart: &TableChart, lookup: ParameterLookup<'_>) -> Result<ChartView, String> {
    table.check()?;
    chart.check()?;
    let rows = rows_fitting(table, &chart.when);
    let mut out = ChartView { name: chart.name.clone(), kind: chart.kind.words().into(), rows: rows.len(), ..Default::default() };
    if let Some(by) = chart.period {
        along_periods(table, chart, by, &rows, lookup, &mut out)?;
        return Ok(out);
    }
    match chart.kind {
        ChartKind::Bars => bars(table, chart, &rows, lookup, &mut out)?,
        ChartKind::Line => line(table, chart, &rows, lookup, &mut out)?,
        ChartKind::Scatter => scatter(table, chart, &rows, lookup, &mut out)?,
        ChartKind::Histogram => histogram(table, chart, &rows, lookup, &mut out)?,
    }
    Ok(out)
}

/// What a chart's words of `by` with none are called on it.
pub const NO_WORDS: &str = "(none)";

impl ChartView {
    /// Its words of `by`, in the order they're drawn, a blank for none: what its colours are asked for by.
    pub fn told_apart(&self) -> Vec<String> {
        if self.kind == "scatter" { self.colours.clone() } else { self.series.iter().map(|s| if s.name == NO_WORDS { String::new() } else { s.name.clone() }).collect() }
    }
}

/// The field a column's legend is named by: the last part of its name.
fn legend_field(column: &str) -> Option<String> {
    column.rsplit('\\').next().map(|f| f.trim().to_string())
}

/// Bars: the field along a level or words, a bar a word in the level's own order, stacked by a second one's words.
fn bars(table: &Table, chart: &TableChart, rows: &[usize], lookup: ParameterLookup<'_>, out: &mut ChartView) -> Result<(), String> {
    let along = chart.along.as_deref().ok_or("bars go along a level or a column of words")?;
    let field = values_of(table, &chart.fields[0], rows, lookup, &mut out.said)?;
    let words = words_of(table, along)?;
    let groups = children_of(Some(table), along, &words, rows);
    out.across = along.into();
    out.categories = groups.iter().map(|(w, _)| if w.is_empty() { "(none)".into() } else { w.clone() }).collect();
    let mark = |under: &[usize], more: &[(&str, String)]| ChartMark { value: field.group(table, under), rows: under.len(), words: words_with(&chart.when, more) };
    match chart.by.as_deref() {
        None => {
            let marks = groups.iter().map(|(w, under)| mark(under, &[(along, w.clone())])).collect();
            out.series.push(ChartSeries { name: field.name.clone(), unit: field.unit.clone(), adds_up: field.adds_up(), marks });
        }
        Some(by) => {
            out.by = legend_field(by);
            let by_words = words_of(table, by)?;
            for (b, _) in children_of(Some(table), by, &by_words, rows) {
                let marks = groups
                    .iter()
                    .map(|(w, under)| {
                        let under: Vec<usize> = under.iter().copied().filter(|&i| by_words[i] == b).collect();
                        mark(&under, &[(along, w.clone()), (by, b.clone())])
                    })
                    .collect();
                let name = if b.is_empty() { NO_WORDS.to_string() } else { b };
                out.series.push(ChartSeries { name, unit: field.unit.clone(), adds_up: field.adds_up(), marks });
            }
        }
    }
    Ok(())
}

/// A place along a line: its words shown, its rows, and the words that pick them.
type Place<'a> = (String, Vec<usize>, Vec<(&'a str, String)>);

/// A line: each field along a level in its own order, or along a field of numbers in steps of a width.
fn line(table: &Table, chart: &TableChart, rows: &[usize], lookup: ParameterLookup<'_>, out: &mut ChartView) -> Result<(), String> {
    let along = chart.along.as_deref().ok_or("a line goes along a level or a field")?;
    let fields: Vec<Values<'_>> = chart.fields.iter().map(|f| values_of(table, f, rows, lookup, &mut out.said)).collect::<Result<_, _>>()?;
    out.across = along.into();
    // The places along: each with its rows and its words.
    let places: Vec<Place<'_>> = match table.column(along).map(|c| &c.values) {
        Some(ColumnValues::Text(_)) => {
            let words = words_of(table, along)?;
            children_of(Some(table), along, &words, rows).into_iter().map(|(w, under)| (if w.is_empty() { "(none)".into() } else { w.clone() }, under, vec![(along, w)])).collect()
        }
        _ => {
            let step = chart.step.ok_or_else(|| format!("a line along {along}, a field of numbers, needs the width of a step"))?;
            let x = values_of(table, along, rows, lookup, &mut out.said)?;
            let held: Vec<(usize, f64)> = rows.iter().filter_map(|&i| x.leaf[i].filter(|v| v.is_finite()).map(|v| (i, v))).collect();
            let missing = rows.len() - held.len();
            if missing > 0 {
                out.said.push(format!("{missing} row{} with no {along} left out", if missing == 1 { "" } else { "s" }));
            }
            let Some(least) = held.iter().map(|h| h.1).reduce(f64::min) else { return Ok(()) };
            let most = held.iter().map(|h| h.1).fold(least, f64::max);
            let edges = bins(least, most, Some(step))?;
            let mut under = vec![Vec::new(); edges.len()];
            for (i, v) in held {
                if let Some(b) = bin_of(&edges, v) {
                    under[b].push(i);
                }
            }
            out.edges = edges.clone();
            edges.iter().zip(under).map(|(&(a, b), u)| (bin_label((a, b)), u, vec![(along, format!("{}-{}", figure(a), figure(b)))])).collect()
        }
    };
    out.categories = places.iter().map(|p| p.0.clone()).collect();
    for f in &fields {
        let marks = places.iter().map(|(_, under, more)| ChartMark { value: f.group(table, under), rows: under.len(), words: words_with(&chart.when, more) }).collect();
        out.series.push(ChartSeries { name: f.name.clone(), unit: f.unit.clone(), adds_up: f.adds_up(), marks });
    }
    Ok(())
}

/// A chart's rows as a run dug them: its fields worked on the whole, the parts, and each period's parts in order.
struct Dug<'a> {
    whole: Worked<'a>,
    periods: Periods<'a>,
    parts: Parts,
    under: Vec<(String, Vec<usize>)>,
}

fn dug_for<'a>(table: &'a Table, chart: &TableChart, by: ByPeriod, rows: &[usize], lookup: ParameterLookup<'_>) -> Result<Dug<'a>, String> {
    let fields = |n: &str| chart.fields.iter().any(|f| f == n);
    let whole = Worked::totals(table, &fields, rows, lookup);
    let periods = Periods::of(table, by, lookup)?;
    let parts = periods.parts(rows, &needed(table, &whole, &|n| fields(n) || chart.by.as_deref() == Some(n)), whole.reads_a_run());
    let under = periods.each(&parts);
    Ok(Dug { whole, periods, parts, under })
}

/// Bars or a line along the months, quarters or years the rows were dug in (decision 0156), each worked on the totals of what
/// was dug in it, as the Grid's groups by month are. What the run never dug is left out, and said.
fn along_periods(table: &Table, chart: &TableChart, by: ByPeriod, rows: &[usize], lookup: ParameterLookup<'_>, out: &mut ChartView) -> Result<(), String> {
    let Dug { whole, periods, parts, under } = dug_for(table, chart, by, rows, lookup)?;
    let fields = |n: &str| chart.fields.iter().any(|f| f == n);
    let all: Vec<usize> = (0..parts.of.len()).collect();
    let worked = Worked::on_parts(&parts, &fields, On::totals_of(&all), &|i| format!("row {}", parts.of[i] + 1), lookup, &whole);
    // What a field is, and its value over some of the parts.
    let of = |name: &str| -> Result<(String, String, bool), String> {
        if let Some(c) = table.column(name) {
            return match c.values {
                ColumnValues::Number(_) => Ok((c.name.clone(), c.unit.clone(), c.rule == Some(FieldRule::AddsUp))),
                ColumnValues::Text(_) => Err(format!("{name} holds words: chart a field of numbers")),
            };
        }
        let c = table.calculated.iter().find(|c| c.name == name).ok_or_else(|| format!("the table has no field {name}"))?;
        if c.words {
            return Err(format!("{name} holds words: chart a field of numbers"));
        }
        worked.why_not(name).map_or_else(|| Ok((c.name.clone(), c.unit.clone(), c.rule == FieldRule::AddsUp)), |why| Err(format!("{name}: {why}")))
    };
    let value = |name: &str, on: &[usize]| if table.column(name).is_some() { add_up_column(&parts.table, name, on) } else { worked.group_number(name, on) };
    out.across = periods.column.clone();
    out.categories = under.iter().map(|(w, _)| w.clone()).collect();
    let dug: Vec<usize> = under.iter().flat_map(|(_, u)| u.iter().copied()).collect();
    match chart.by.as_deref().filter(|_| chart.kind == ChartKind::Bars) {
        None => {
            for f in &chart.fields {
                let (name, unit, adds_up) = of(f)?;
                let marks = under.iter().map(|(_, on)| ChartMark { value: value(f, on), rows: on.len(), words: chart.when.clone() }).collect();
                out.series.push(ChartSeries { name, unit, adds_up, marks });
            }
        }
        Some(by) => {
            let (field, (_, unit, adds_up)) = (&chart.fields[0], of(&chart.fields[0])?);
            out.by = legend_field(by);
            let words = words_of(&parts.table, by)?;
            for (b, _) in children_of(Some(&parts.table), by, &words, &dug) {
                let marks = under.iter().map(|(_, on)| {
                    let on: Vec<usize> = on.iter().copied().filter(|&i| words[i] == b).collect();
                    ChartMark { value: value(field, &on), rows: on.len(), words: words_with(&chart.when, &[(by, b.clone())]) }
                });
                let marks = marks.collect();
                out.series.push(ChartSeries { name: if b.is_empty() { NO_WORDS.to_string() } else { b }, unit: unit.clone(), adds_up, marks });
            }
        }
    }
    let left = parts.period.iter().filter(|p| **p == zd_script::NOT_DUG).count();
    if left > 0 {
        out.said.push(format!("{} row{} not all dug, what's left of {} left out", group_digits(left), if left == 1 { "" } else { "s" }, if left == 1 { "it" } else { "them" }));
    }
    out.said.extend(worked.notes());
    out.said.extend(periods.notes(&parts, &fields, &[]));
    Ok(())
}

/// A scatter: a point a row with both values, an even sample past [`MOST_POINTS`], coloured by a level's words.
fn scatter(table: &Table, chart: &TableChart, rows: &[usize], lookup: ParameterLookup<'_>, out: &mut ChartView) -> Result<(), String> {
    let x = values_of(table, &chart.fields[0], rows, lookup, &mut out.said)?;
    let y = values_of(table, &chart.fields[1], rows, lookup, &mut out.said)?;
    out.across = x.name.clone();
    out.series = vec![
        ChartSeries { name: x.name.clone(), unit: x.unit.clone(), adds_up: x.adds_up(), marks: Vec::new() },
        ChartSeries { name: y.name.clone(), unit: y.unit.clone(), adds_up: y.adds_up(), marks: Vec::new() },
    ];
    let by = chart.by.as_deref().map(|b| words_of(table, b)).transpose()?;
    if let (Some(b), Some(words)) = (chart.by.as_deref(), &by) {
        out.by = legend_field(b);
        out.colours = children_of(Some(table), b, words, rows).into_iter().map(|(w, _)| w).collect();
    }
    let held: Vec<usize> = rows.iter().copied().filter(|&i| x.leaf[i].is_some_and(f64::is_finite) && y.leaf[i].is_some_and(f64::is_finite)).collect();
    let missing = rows.len() - held.len();
    if missing > 0 {
        out.said.push(format!("{missing} row{} without both values left out", if missing == 1 { "" } else { "s" }));
    }
    let shown: Vec<usize> = if held.len() > MOST_POINTS { (0..MOST_POINTS).map(|k| held[k * held.len() / MOST_POINTS]).collect() } else { held.clone() };
    if shown.len() < held.len() {
        out.said.push(format!("{} of {} rows shown, an even sample", group_digits(shown.len()), group_digits(held.len())));
    }
    out.of = Some(held.len());
    out.points = shown
        .into_iter()
        .map(|i| ChartPoint {
            x: x.leaf[i].unwrap_or_default(),
            y: y.leaf[i].unwrap_or_default(),
            by: by.as_ref().and_then(|w| out.colours.iter().position(|c| *c == w[i])),
            row: i,
        })
        .collect();
    Ok(())
}

/// A count in thousands: 140,000.
fn group_digits(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A histogram: the field in bins, each its rows' weight by the field's own rule (so the bins add up to the total), or
/// rows counted where asked or where the field has no weight of its own.
fn histogram(table: &Table, chart: &TableChart, rows: &[usize], lookup: ParameterLookup<'_>, out: &mut ChartView) -> Result<(), String> {
    let field = values_of(table, &chart.fields[0], rows, lookup, &mut out.said)?;
    out.across = field.name.clone();
    let weights = if chart.count_rows { None } else { weights_of(table, &field) };
    let weight_name = match &field.rule {
        Some(FieldRule::WeightedBy(w)) | Some(FieldRule::Approximate(w)) => match &w.times {
            Some(t) => format!("{} × {t}", w.field),
            None => w.field.clone(),
        },
        Some(FieldRule::Ratio { per, .. }) => per.clone(),
        _ => "area".into(),
    };
    if weights.is_none() && !chart.count_rows {
        out.said.push(format!("rows counted: {} has no weight of its own", field.name));
    }
    let held: Vec<(usize, f64)> = rows.iter().filter_map(|&i| field.leaf[i].filter(|v| v.is_finite()).map(|v| (i, v))).collect();
    let missing = rows.len() - held.len();
    if missing > 0 {
        out.said.push(format!("{missing} row{} with no {} left out", if missing == 1 { "" } else { "s" }, field.name));
    }
    let (series_name, unit) = match &weights {
        Some(_) => (weight_name, table.beside(&field.name, weight_name_first(&field)).and_then(|n| table.column(n)).map(|c| c.unit.clone()).unwrap_or_default()),
        None => ("rows".to_string(), String::new()),
    };
    let Some(least) = held.iter().map(|h| h.1).reduce(f64::min) else {
        out.series.push(ChartSeries { name: series_name, unit, adds_up: true, marks: Vec::new() });
        return Ok(());
    };
    let most = held.iter().map(|h| h.1).fold(least, f64::max);
    let edges = bins(least, most, chart.step)?;
    let mut sums = vec![0.0; edges.len()];
    let mut counts = vec![0usize; edges.len()];
    let mut unweighed = 0;
    for &(i, v) in &held {
        let Some(b) = bin_of(&edges, v) else { continue };
        let w = match &weights {
            Some(ws) => match ws[i] {
                Some(w) if w.is_finite() => w,
                _ => {
                    unweighed += 1;
                    continue;
                }
            },
            None => 1.0,
        };
        sums[b] += w;
        counts[b] += 1;
    }
    if unweighed > 0 {
        out.said.push(format!("{unweighed} row{} with no weight left out", if unweighed == 1 { "" } else { "s" }));
    }
    out.categories = edges.iter().map(|&e| bin_label(e)).collect();
    let marks = edges
        .iter()
        .zip(sums.iter().zip(&counts))
        .map(|(&(a, b), (&s, &n))| ChartMark { value: Some(s), rows: n, words: words_with(&chart.when, &[(field.name.as_str(), format!("{}-{}", figure(a), figure(b)))]) })
        .collect();
    out.edges = edges;
    out.series.push(ChartSeries { name: series_name, unit, adds_up: true, marks });
    Ok(())
}

/// The first column a field's weight is made of, for its unit: a quality weighted by tonnes is in t.
fn weight_name_first<'v>(field: &'v Values<'_>) -> &'v str {
    match &field.rule {
        Some(FieldRule::WeightedBy(w)) | Some(FieldRule::Approximate(w)) => &w.field,
        Some(FieldRule::Ratio { per, .. }) => per,
        _ => "area",
    }
}

/// The rows under one mark, exactly as the chart counted them (a bin's rows `[start, end)`, which its words, inclusive,
/// can't say): for clicking through to the rows and their solids.
pub fn chart_mark_rows(table: &Table, chart: &TableChart, series: usize, mark: usize, lookup: ParameterLookup<'_>) -> Result<Vec<usize>, String> {
    let rows = rows_fitting(table, &chart.when);
    let mut said = Vec::new();
    if let Some(by) = chart.period {
        let Dug { parts, under, .. } = dug_for(table, chart, by, &rows, lookup)?;
        let (_, on) = under.get(mark).ok_or("no such period")?;
        let split = chart.by.as_deref().filter(|_| chart.kind == ChartKind::Bars).map(|by| words_of(&parts.table, by).map(|w| (by, w))).transpose()?;
        let Some((by, words)) = split else { return Ok(on.iter().map(|&i| parts.of[i] as usize).collect()) };
        let dug: Vec<usize> = under.iter().flat_map(|(_, u)| u.iter().copied()).collect();
        let (b, _) = children_of(Some(&parts.table), by, &words, &dug).into_iter().nth(series).ok_or("no such series")?;
        return Ok(on.iter().filter(|&&i| words[i] == b).map(|&i| parts.of[i] as usize).collect());
    }
    match chart.kind {
        ChartKind::Scatter => Err("a scatter's points are rows: take the point's row".into()),
        ChartKind::Bars => {
            let along = chart.along.as_deref().ok_or("bars go along a level")?;
            let words = words_of(table, along)?;
            let groups = children_of(Some(table), along, &words, &rows);
            let (_, under) = groups.get(mark).ok_or("no such bar")?;
            match chart.by.as_deref() {
                None => Ok(under.clone()),
                Some(by) => {
                    let by_words = words_of(table, by)?;
                    let (b, _) = children_of(Some(table), by, &by_words, &rows).into_iter().nth(series).ok_or("no such series")?;
                    Ok(under.iter().copied().filter(|&i| by_words[i] == b).collect())
                }
            }
        }
        ChartKind::Line => {
            let along = chart.along.as_deref().ok_or("a line goes along a level or a field")?;
            if let Some(ColumnValues::Text(_)) = table.column(along).map(|c| &c.values) {
                let words = words_of(table, along)?;
                return children_of(Some(table), along, &words, &rows).into_iter().nth(mark).map(|g| g.1).ok_or_else(|| "no such step".into());
            }
            let x = values_of(table, along, &rows, lookup, &mut said)?;
            in_bin(&rows, &x.leaf, chart.step, mark)
        }
        ChartKind::Histogram => {
            let field = values_of(table, &chart.fields[0], &rows, lookup, &mut said)?;
            in_bin(&rows, &field.leaf, chart.step, mark)
        }
    }
}

fn in_bin(rows: &[usize], values: &[Option<f64>], step: Option<f64>, mark: usize) -> Result<Vec<usize>, String> {
    let held: Vec<(usize, f64)> = rows.iter().filter_map(|&i| values[i].filter(|v| v.is_finite()).map(|v| (i, v))).collect();
    let Some(least) = held.iter().map(|h| h.1).reduce(f64::min) else { return Ok(Vec::new()) };
    let most = held.iter().map(|h| h.1).fold(least, f64::max);
    let edges = bins(least, most, step)?;
    Ok(held.into_iter().filter(|&(_, v)| bin_of(&edges, v) == Some(mark)).map(|(i, _)| i).collect())
}

/// One of a table's saved charts worked out, by its name or id, the project's parameter tables found for its calculated
/// columns.
pub fn saved_chart(project: &zd_core::Project, table: zd_core::ObjectId, chart: &str) -> Result<ChartView, String> {
    let (t, c) = saved(project, table, chart)?;
    table_chart(t, c, project)
}

/// A table and one of its saved charts, by name or id.
pub fn saved<'a>(project: &'a zd_core::Project, table: zd_core::ObjectId, chart: &str) -> Result<(&'a Table, &'a TableChart), String> {
    let o = project.object(table).ok_or("no such table")?;
    let zd_core::Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let item = chart.trim();
    let c = zd_core::ObjectId::parse(item)
        .and_then(|id| t.charts.iter().find(|c| c.id == id))
        .or_else(|| t.charts.iter().find(|c| c.name.eq_ignore_ascii_case(item)))
        .ok_or_else(|| format!("{} has no chart {item}", o.name))?;
    Ok((t, c))
}

/// What the Analyse tab shows of a table (workstream 3b): its views and charts, their words naming ranges by name as a
/// person reads them; the columns of words a chart may go along or split by, its levels first; the fields of numbers it
/// may chart, each with its rule in words; and its ranges by name.
#[derive(Clone, Debug, Serialize)]
pub struct AnalyseLists {
    pub views: Vec<zd_core::TableView>,
    pub charts: Vec<TableChart>,
    pub words: Vec<String>,
    pub fields: Vec<ChartField>,
    pub ranges: Vec<String>,
}

/// A field a chart may draw.
#[derive(Clone, Debug, Serialize)]
pub struct ChartField {
    pub name: String,
    pub unit: String,
    /// Its rule in a planner's words: `adds up`, `weighted by tonnes`.
    pub rule: String,
    pub adds_up: bool,
    pub calculated: bool,
}

/// A table's lists for Analyse.
pub fn analyse_lists(table: &Table) -> AnalyseLists {
    let names = |w: &BTreeMap<String, String>| zd_core::ranges::to_names(&table.ranges, w);
    let mut fields: Vec<ChartField> = table
        .columns
        .iter()
        .filter(|c| matches!(c.values, ColumnValues::Number(_)))
        .map(|c| ChartField {
            name: c.name.clone(),
            unit: c.unit.clone(),
            rule: c.rule.as_ref().map_or_else(|| geometry_weight(table, &c.name).map_or("no rule".to_string(), |_| "weighted by area".to_string()), FieldRule::words),
            adds_up: matches!(c.rule, Some(FieldRule::AddsUp)),
            calculated: false,
        })
        .collect();
    fields.extend(table.calculated.iter().map(|c| ChartField { name: c.name.clone(), unit: c.unit.clone(), rule: c.rule.words(), adds_up: matches!(c.rule, FieldRule::AddsUp), calculated: true }));
    AnalyseLists {
        views: table.views.iter().map(|v| zd_core::TableView { when: names(&v.when), ..v.clone() }).collect(),
        charts: table.charts.iter().map(|c| TableChart { when: names(&c.when), ..c.clone() }).collect(),
        words: chart_words_columns(table),
        fields,
        ranges: table.ranges.iter().map(|r| r.name.clone()).collect(),
    }
}

/// The rows under a mark, for the grid under a chart: how many, the first `limit` with their words and the chart's
/// fields, and every solid on their leaves, for Select its solids.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MarkRows {
    pub count: usize,
    pub columns: Vec<String>,
    pub rows: Vec<MarkRow>,
    pub solids: Vec<zd_core::ObjectId>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarkRow {
    pub row: usize,
    pub label: String,
    pub values: Vec<Option<f64>>,
}

/// A field's total over rows by its own rule (a weighted field weighted, never an average of averages), and its unit: what
/// a check holds against a tolerance (workstream 4).
pub fn field_total(table: &Table, field: &str, rows: &[usize], lookup: ParameterLookup<'_>) -> Result<(Option<f64>, String), String> {
    let mut said = Vec::new();
    let values = values_of(table, field, rows, lookup, &mut said)?;
    if values.rule.is_none() {
        return Err(format!("{field} has no rule to add it up by: give it one on Build's fields"));
    }
    Ok((values.group(table, rows), values.unit.clone()))
}

/// A mark's rows on a table of the project: a bar, step or bin by its series and place, or a scatter's point by its row.
pub fn mark_rows(project: &zd_core::Project, table: zd_core::ObjectId, chart: &TableChart, series: usize, mark: usize, limit: usize) -> Result<MarkRows, String> {
    let object = project.object(table).ok_or("no such table")?;
    let zd_core::Body::Table(t) = &object.body else { return Err(format!("{} isn't a table", object.name)) };
    let rows = match chart.kind {
        ChartKind::Scatter if mark < t.rows() => vec![mark],
        ChartKind::Scatter => return Err("no such row".into()),
        _ => chart_mark_rows(t, chart, series, mark, project)?,
    };
    rows_listed(project, object, t, &rows, &chart.fields, limit)
}

/// Rows of a table listed for a grid under a chart or a check: how many, the first `limit` with their name or level
/// words and `columns`' values, and every solid of the table's case on their leaves (Select its solids).
pub fn rows_listed(project: &zd_core::Project, object: &zd_core::Object, t: &Table, rows: &[usize], columns: &[String], limit: usize) -> Result<MarkRows, String> {
    let mut said = Vec::new();
    let fields: Vec<Values<'_>> = columns.iter().map(|f| values_of(t, f, rows, project, &mut said)).collect::<Result<_, _>>()?;
    let level_names = levels(t);
    // A leaf as the solids find it (zd_core::leaves): a level of numbers gives no word.
    let level_words: Vec<Option<Vec<String>>> = level_names.iter().map(|l| words_of(t, l).ok()).collect();
    let name = words_of(t, "name").ok();
    let leaf = |i: usize| -> Vec<String> { level_words.iter().map(|w| w.as_ref().map(|w| w[i].clone()).unwrap_or_default()).collect() };
    let label = |i: usize| match name.as_ref().map(|n| n[i].clone()).filter(|n| !n.is_empty()) {
        Some(n) => n,
        None => {
            let w: Vec<String> = leaf(i).into_iter().filter(|w| !w.is_empty()).collect();
            if w.is_empty() { format!("row {}", i + 1) } else { w.join(" ") }
        }
    };
    let shown = rows.iter().take(limit).map(|&i| MarkRow { row: i, label: label(i), values: fields.iter().map(|f| f.leaf[i]).collect() }).collect();
    // Their solids: every solid of the table's case on one of their leaves.
    let leaves = zd_core::leaves::TableLeaves::new(t, &object.attributes, &BTreeMap::new());
    let wanted: std::collections::HashSet<Vec<String>> = rows.iter().map(|&i| leaf(i)).collect();
    let solids = if level_names.is_empty() {
        Vec::new()
    } else {
        project.objects().filter(|o| matches!(o.body, zd_core::Body::Solid(_))).filter(|o| leaves.leaf(&o.attributes).is_some_and(|l| wanted.contains(&l))).map(|o| o.id).collect()
    };
    Ok(MarkRows { count: rows.len(), columns: columns.to_vec(), rows: shown, solids })
}

/// The levels a chart may go along or be split by first: the table's own, then its other columns of words.
pub fn chart_words_columns(table: &Table) -> Vec<String> {
    let mut out = levels(table);
    for c in &table.columns {
        if matches!(c.values, ColumnValues::Text(_)) && !out.contains(&c.name) {
            out.push(c.name.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bin_reads_to_two_figures_of_its_width() {
        assert_eq!(bin_label((1.377289, 1.382003)), "1.3773–1.382");
        assert_eq!(bin_label((120.0, 130.0)), "120–130");
        assert_eq!(bin_label((0.0, 2.5)), "0–2.5");
        assert_eq!(bin_label((1500.0, 2250.0)), "1500–2250");
    }

    #[test]
    fn bins_cover_the_values_and_the_last_is_closed() {
        let e = bins(12.0, 30.0, Some(5.0)).unwrap();
        assert_eq!(e.first().unwrap().0, 10.0);
        assert_eq!(e.last().unwrap().1, 35.0);
        assert_eq!(bin_of(&e, 15.0), Some(1), "15 starts the second bin, [15, 20)");
        assert_eq!(bin_of(&e, 30.0), Some(4));
        let even = bins(0.0, 10.0, None).unwrap();
        assert_eq!(even.len(), USUAL_BINS);
        assert_eq!(bin_of(&even, 10.0), Some(USUAL_BINS - 1), "the most falls in the last bin, closed at its end");
        assert_eq!(bins(4.0, 4.0, None).unwrap().len(), 1);
        // Twenty steps of a width that doesn't add back exactly: the most still falls in the last bin.
        let (least, most) = (699.4687438598913, 1516.8176028939363);
        assert!(least + USUAL_BINS as f64 * ((most - least) / USUAL_BINS as f64) < most, "the case rounds short");
        let odd = bins(least, most, None).unwrap();
        assert_eq!(bin_of(&odd, most), Some(USUAL_BINS - 1));
        assert_eq!(bin_of(&odd, least), Some(0));
        assert!(bins(0.0, 1e6, Some(1.0)).is_err(), "a million bins refused");
    }

    #[test]
    fn counts_read_in_thousands() {
        assert_eq!(group_digits(140_000), "140,000");
        assert_eq!(group_digits(50_000), "50,000");
        assert_eq!(group_digits(999), "999");
    }
}
