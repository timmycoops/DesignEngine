//! Views and charts kept on a table (Build a table plan, workstream 3, decision 0117). A view is what the Grid shows,
//! kept by name: its filter or range, its grouping, the fields shown and the sort. A chart is bars, a line, a scatter or
//! a histogram over a filter or range, each mark added up by the field's own rule in the engine. Both keep their filter
//! words with ranges named by id, as anywhere words are kept (decision 0113), so a renamed range follows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ObjectId;

/// A view kept on a table: the Grid's filter, grouping, fields and sort, by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableView {
    pub id: ObjectId,
    pub name: String,
    /// The rows it keeps, in the filter words (decision 0088), ranges by id; none for every row.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    /// Word columns grouped by, outermost first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<String>,
    /// The fields shown, in order; none for every field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// The field each group's rows are sorted by; the groups' own order without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<ViewSort>,
    /// Its rows split by when a scenario's last run dug them, over the groups (decision 0153); none for as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ByPeriod>,
}

/// A table's rows split by when they were dug (decision 0153): by a scenario's last run, a month, quarter or year at a
/// time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByPeriod {
    /// The scenario, by id.
    pub scenario: ObjectId,
    pub every: Every,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Every {
    Month,
    Quarter,
    Year,
}

/// A view's sort: a field, and whether largest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewSort {
    pub column: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}

/// What a chart draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    /// A field along a level or words column, a bar a word, stacked by a second words column where `by` is set.
    Bars,
    /// One or more fields along a level in its own order, or along a number field in steps of `step`.
    Line,
    /// One field against another, a point a row, coloured by a level where `by` is set.
    Scatter,
    /// One field in bins of `step`, each bin its rows' weight by the field's own rule, or rows counted.
    Histogram,
}

impl ChartKind {
    pub fn words(self) -> &'static str {
        match self {
            ChartKind::Bars => "bars",
            ChartKind::Line => "line",
            ChartKind::Scatter => "scatter",
            ChartKind::Histogram => "histogram",
        }
    }
}

/// A chart kept on a table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableChart {
    pub id: ObjectId,
    pub name: String,
    pub kind: ChartKind,
    /// The rows it draws, in the filter words, ranges by id; none for every row.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    /// The fields drawn: bars and histogram one, a line one or more, a scatter two (across, then up).
    pub fields: Vec<String>,
    /// What bars and a line go along: a level or words column, or for a line a number field. None for a scatter or a
    /// histogram.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<String>,
    /// Or along the months, quarters or years a scenario's last run dug its rows in (decision 0156), in place of `along`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<ByPeriod>,
    /// The width of a step along a number field (a line) or of a bin (a histogram); a histogram without one takes 20
    /// even bins over the values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// What bars are stacked by, or a scatter's points coloured by: a level or words column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// A histogram counts rows rather than weighing each by the field's own weight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub count_rows: bool,
}

impl TableChart {
    /// Whether it holds together on its own: the fields its kind needs, `along` where it needs one, a step above 0.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a chart needs a name".into());
        }
        let need = |n: usize, what: &str| -> Result<(), String> {
            if self.fields.len() == n { Ok(()) } else { Err(format!("{} takes {what}", self.kind.words())) }
        };
        match self.kind {
            ChartKind::Bars | ChartKind::Histogram => need(1, "one field")?,
            ChartKind::Scatter => need(2, "two fields, across then up")?,
            ChartKind::Line if self.fields.is_empty() => return Err("a line takes one field or more".into()),
            ChartKind::Line => {}
        }
        if self.period.is_some() {
            return match self.kind {
                ChartKind::Scatter | ChartKind::Histogram => Err(format!("a {} isn't drawn by when its rows were dug: bars and a line are", self.kind.words())),
                _ if self.along.is_some() || self.step.is_some() => Err("a chart goes along when its rows were dug or along a field, not both".into()),
                _ => Ok(()),
            };
        }
        if matches!(self.kind, ChartKind::Bars | ChartKind::Line) && self.along.as_deref().is_none_or(|a| a.trim().is_empty()) {
            return Err(format!("{} go along a level or a field: say which", self.kind.words()));
        }
        if let Some(s) = self.step
            && !(s.is_finite() && s > 0.0)
        {
            return Err(format!("a step of {s} won't do: give a width above 0"));
        }
        Ok(())
    }
}

impl TableView {
    /// Whether it holds together on its own: a name.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a view needs a name".into());
        }
        Ok(())
    }
}

/// What a check tests (Build a table plan, workstream 4, decision 0117).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// No rows like these: passes when no row fits `when` ("coal with ash over 40").
    NoRows,
    /// A field's total over the rows `when` keeps, against a number or another table's total, within a tolerance.
    Total,
    /// Every block balances: what ended where adds back to its in situ volume.
    Balances,
}

impl CheckKind {
    pub fn words(self) -> &'static str {
        match self {
            CheckKind::NoRows => "no rows like these",
            CheckKind::Total => "a total within a tolerance",
            CheckKind::Balances => "every block balances",
        }
    }
}

/// What a total is held against: a number, or a field's total on another table (this one's own field where none is
/// named) over that table's own filter, its ranges by id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckAgainst {
    Number(f64),
    Table {
        table: ObjectId,
        /// The other table's name when the check was saved: found by it where the id isn't in the project (a check
        /// added from the library).
        #[serde(default)]
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        when: BTreeMap<String, String>,
    },
}

/// How far a total may be from what it's held against: an amount in the field's unit, or a percent of that.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tolerance {
    pub amount: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub percent: bool,
}

impl Tolerance {
    /// Whether `ours` is within it of `theirs`: a percent of `theirs` (of `ours` where `theirs` is 0).
    pub fn holds(&self, ours: f64, theirs: f64) -> bool {
        let off = (ours - theirs).abs();
        let allowed = if self.percent { self.amount / 100.0 * if theirs != 0.0 { theirs.abs() } else { ours.abs() } } else { self.amount };
        // A hair of rounding over the allowance is within it: totals added in another order differ in the last bits.
        off <= allowed + 1e-9 * theirs.abs().max(ours.abs()).max(1.0)
    }
}

/// A check kept on a table (workstream 4): a named test worked out whenever it's shown. It never changes data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableCheck {
    pub id: ObjectId,
    pub name: String,
    pub kind: CheckKind,
    /// The rows it reads, in the filter words, ranges by id: for no rows, the rows that shouldn't be; for a total, the
    /// rows added up; none for every row.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    /// A total's field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<CheckAgainst>,
    /// A total's tolerance; none is exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<Tolerance>,
}

impl TableCheck {
    /// Whether it holds together on its own: a name, and what its kind needs.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a check needs a name".into());
        }
        match self.kind {
            CheckKind::NoRows if self.when.values().all(|w| w.trim().is_empty()) => Err("no rows like these needs the words that pick them, such as ash: >40".into()),
            CheckKind::Total if self.field.as_deref().is_none_or(|f| f.trim().is_empty()) => Err("a total needs a field".into()),
            CheckKind::Total if self.against.is_none() => Err("a total needs a number or another table to hold it against".into()),
            CheckKind::Total => match (self.against.as_ref(), self.within) {
                (Some(CheckAgainst::Number(n)), _) if !n.is_finite() => Err(format!("{n} won't do as a total to hold against")),
                (_, Some(t)) if !(t.amount.is_finite() && t.amount >= 0.0) => Err(format!("a tolerance of {} won't do: give 0 or more", t.amount)),
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }
}
