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
