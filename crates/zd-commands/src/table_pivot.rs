//! The pivot table (decision 0121, workstream 1): one field of a table, a level down the page and a level across, over
//! the leaves under a node, with a total for every row, every column and the whole. Tim, 7 December 2026: "Pivot tables
//! are really under the analyse option."
//!
//! Every cell and every total is the field added up over its own leaves by the field's own rule (sum, weighted by its
//! weight, a ratio worked out again from its sums), never from the cells beside it: tonnes in a row's total are the sum
//! of its cells, but a quality's total is weighted over the row's leaves, and is not the sum or the mean of its cells.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use zd_core::{ColumnValues, FieldRule, Table};

use crate::reserves_view::{add_up_column, children_of, levels, rows_fitting};
use crate::table_calc::{self, ParameterLookup};

/// What to pivot: the node whose leaves go in (empty for every leaf), the level down the page, the level across, the
/// field, and the filter (decision 0088) the leaves must fit.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PivotAsk {
    #[serde(default)]
    pub node: Vec<String>,
    pub down: String,
    pub across: String,
    pub field: String,
    #[serde(default)]
    pub when: BTreeMap<String, String>,
}

/// A pivot: the words down and across in the levels' own order, a value where a row and a column meet (none where no
/// leaf meets or none has a value), each row's total, each column's total and the whole.
#[derive(Clone, Debug, Serialize)]
pub struct Pivot {
    pub field: String,
    pub unit: String,
    /// The field adds up, so a total is the sum of its cells; a quality or a ratio is worked out again on the total's
    /// own leaves.
    pub adds_up: bool,
    pub node: Vec<String>,
    pub down: String,
    pub across: String,
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    /// `cells[row][column]`.
    pub cells: Vec<Vec<Option<f64>>>,
    /// The leaves where each row and column meet, `leaves_in[row][column]`.
    pub leaves_in: Vec<Vec<usize>>,
    pub row_totals: Vec<Option<f64>>,
    pub column_totals: Vec<Option<f64>>,
    pub total: Option<f64>,
    /// The leaves the pivot is over: those under the node that fit the filter.
    pub leaves: usize,
    /// What a calculated field couldn't work out, said.
    pub said: Vec<String>,
}

/// [`pivot_with`] for a table with no calculated field asked for.
pub fn pivot(table: &Table, ask: &PivotAsk) -> Result<Pivot, String> {
    pivot_with(table, ask, &|_| None)
}

/// A table's pivot, its calculated columns' parameter tables found by `lookup`.
pub fn pivot_with(table: &Table, ask: &PivotAsk, lookup: ParameterLookup<'_>) -> Result<Pivot, String> {
    let levels = levels(table);
    let level_at = |name: &str, what: &str| -> Result<usize, String> {
        levels
            .iter()
            .position(|l| l == name)
            .ok_or_else(|| format!("{name} isn't a level of the table to put {what}: its levels are {}", levels.join(", ")))
    };
    let (down, across) = (level_at(&ask.down, "down the page")?, level_at(&ask.across, "across")?);
    if down == across {
        return Err(format!("{} is both down the page and across: pick two levels", ask.down));
    }
    if ask.node.len() > levels.len() {
        return Err(format!("the table has {} levels, not {}", levels.len(), ask.node.len()));
    }
    let words = level_words(table, &levels);
    let under: Vec<usize> = rows_fitting(table, &ask.when)
        .into_iter()
        .filter(|&i| ask.node.iter().enumerate().all(|(d, w)| words[d][i] == *w))
        .collect();
    let value = FieldValue::of(table, &ask.field, &under, lookup)?;
    let rows = children_of(Some(table), &levels[down], &words[down], &under);
    let columns = children_of(Some(table), &levels[across], &words[across], &under);
    let column_of: BTreeMap<&str, usize> = columns.iter().enumerate().map(|(k, (w, _))| (w.as_str(), k)).collect();
    let mut meets: Vec<Vec<Vec<usize>>> = vec![vec![Vec::new(); columns.len()]; rows.len()];
    for (r, (_, leaves)) in rows.iter().enumerate() {
        for &i in leaves {
            meets[r][column_of[words[across][i].as_str()]].push(i);
        }
    }
    let cells = meets.iter().map(|row| row.iter().map(|leaves| value.over(table, leaves)).collect()).collect();
    let leaves_in = meets.iter().map(|row| row.iter().map(Vec::len).collect()).collect();
    let word = |w: &String| if w.is_empty() { "(none)".to_string() } else { w.clone() };
    Ok(Pivot {
        field: ask.field.clone(),
        unit: value.unit.clone(),
        adds_up: value.adds_up(),
        node: ask.node.clone(),
        down: ask.down.clone(),
        across: ask.across.clone(),
        row_totals: rows.iter().map(|(_, l)| value.over(table, l)).collect(),
        column_totals: columns.iter().map(|(_, l)| value.over(table, l)).collect(),
        total: value.over(table, &under),
        rows: rows.iter().map(|(w, _)| word(w)).collect(),
        columns: columns.iter().map(|(w, _)| word(w)).collect(),
        cells,
        leaves_in,
        leaves: under.len(),
        said: value.said,
    })
}

/// The field a pivot shows: a column of the table added up by its rule, or a calculated column worked out on the leaves
/// and added up by its own.
struct FieldValue<'a> {
    unit: String,
    rule: Option<FieldRule>,
    calc: Option<(table_calc::Calc<'a>, Vec<Option<f64>>)>,
    name: String,
    said: Vec<String>,
}

impl<'a> FieldValue<'a> {
    fn of(table: &'a Table, field: &str, under: &[usize], lookup: ParameterLookup<'_>) -> Result<Self, String> {
        if let Some(column) = table.column(field) {
            if let ColumnValues::Text(_) = column.values {
                return Err(format!("{field} holds words: pick a field of numbers to pivot"));
            }
            if column.rule.is_none() && !under.is_empty() && add_up_column(table, field, under).is_none() {
                return Err(format!("{field} has no rule to add up by: set one in Fields"));
            }
            return Ok(FieldValue { unit: column.unit.clone(), rule: column.rule.clone(), calc: None, name: field.into(), said: Vec::new() });
        }
        let Some(c) = table.calculated.iter().find(|c| c.name == field) else { return Err(format!("the table has no field {field}")) };
        let calc = table_calc::compile(table, c, lookup).map_err(|p| format!("{field}: {}", p.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; ")))?;
        let label = |r: usize| format!("row {}", r + 1);
        let (values, stops) = table_calc::leaf_values(table, &calc, under, &label);
        let mut said = Vec::new();
        if stops.stopped > 0 {
            said.push(format!("{field}: no value on {} row{}, {}", stops.stopped, if stops.stopped == 1 { "" } else { "s" }, stops.first.unwrap_or_default()));
        }
        Ok(FieldValue { unit: c.unit.clone(), rule: Some(c.rule.clone()), calc: Some((calc, values)), name: field.into(), said })
    }

    fn adds_up(&self) -> bool {
        matches!(self.rule, Some(FieldRule::AddsUp)) || (self.rule.is_none() && self.calc.is_none())
    }

    /// The field over some leaves; none where there are none.
    fn over(&self, table: &Table, leaves: &[usize]) -> Option<f64> {
        if leaves.is_empty() {
            return None;
        }
        match &self.calc {
            Some((calc, values)) => table_calc::group_value(table, calc, leaves, values),
            None => add_up_column(table, &self.name, leaves),
        }
    }
}

/// Each level's word on each leaf, "" where it has none.
fn level_words(table: &Table, levels: &[String]) -> Vec<Vec<String>> {
    levels
        .iter()
        .map(|l| match table.column(l).map(|c| &c.values) {
            Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
            _ => vec![String::new(); table.rows()],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::TableColumn;
    use zd_core::FieldRule;

    /// Two strips, three blocks, two seams: volumes and RDs chosen so every cell and total is known by hand (the Grid's
    /// own made-up table).
    fn made_up() -> Table {
        let w = |v: &[&str]| v.iter().map(|s| Some(s.to_string())).collect::<Vec<_>>();
        let n = |v: &[f64]| v.iter().map(|&x| Some(x)).collect::<Vec<_>>();
        Table {
            columns: vec![
                TableColumn::text("strip", w(&["1", "1", "1", "2"])),
                TableColumn::text("block", w(&["B1", "B1", "B10", "B2"])),
                TableColumn::text("seam", w(&["U", "L", "U", "U"])),
                TableColumn::adding("Insitu\\Coal\\volume", "m3", FieldRule::AddsUp, n(&[100.0, 300.0, 200.0, 400.0])),
                TableColumn::adding("Insitu\\Coal\\rd", "t/m3", FieldRule::by_volume(), n(&[1.4, 1.6, 1.5, 1.3])),
                TableColumn::adding("Insitu\\Coal\\ash", "%", FieldRule::by_tonnes("rd"), n(&[10.0, 20.0, 15.0, 12.0])),
            ],
            calculated: Vec::new(),
            objects: false,
            ..Default::default()
        }
        .with_levels_from_words()
    }

    fn ask(down: &str, across: &str, field: &str) -> PivotAsk {
        PivotAsk { down: down.into(), across: across.into(), field: field.into(), ..Default::default() }
    }

    const TOL: f64 = 1e-9;

    #[test]
    fn seam_by_strip_volumes_add_up_to_every_edge() {
        let p = pivot(&made_up(), &ask("seam", "strip", "Insitu\\Coal\\volume")).unwrap();
        assert_eq!(p.rows, ["U", "L"]);
        assert_eq!(p.columns, ["1", "2"]);
        // U in strip 1 is B1 U and B10 U: 100 + 200 m³; L in strip 2 has no leaf.
        assert_eq!(p.cells, [[Some(300.0), Some(400.0)], [Some(300.0), None]]);
        assert_eq!(p.leaves_in, [[2, 1], [1, 0]]);
        assert_eq!(p.row_totals, [Some(700.0), Some(300.0)]);
        assert_eq!(p.column_totals, [Some(600.0), Some(400.0)]);
        assert_eq!(p.total, Some(1_000.0));
        assert!(p.adds_up);
        assert_eq!((p.leaves, p.unit.as_str()), (4, "m3"));
    }

    #[test]
    fn a_quality_s_totals_are_weighted_over_their_own_leaves_not_the_cells_summed() {
        let p = pivot(&made_up(), &ask("seam", "strip", "Insitu\\Coal\\ash")).unwrap();
        assert!(!p.adds_up);
        // Tonnes 140, 480, 300, 520; ash × t 1,400, 9,600, 4,500, 6,240.
        let u1 = p.cells[0][0].unwrap();
        assert!((u1 - 5_900.0 / 440.0).abs() < TOL, "{u1}");
        let u = p.row_totals[0].unwrap();
        assert!((u - 12_140.0 / 960.0).abs() < TOL, "{u}");
        let all = p.total.unwrap();
        assert!((all - 21_740.0 / 1_440.0).abs() < TOL, "{all}");
        // Neither the sum (25.41) nor the plain mean (12.705) of the row's cells: 12.646, weighted by each cell's tonnes.
        let (a, b) = (p.cells[0][0].unwrap(), p.cells[0][1].unwrap());
        assert!((u - (a + b)).abs() > 1.0 && (u - (a + b) / 2.0).abs() > 0.05);
    }

    #[test]
    fn a_node_and_a_filter_narrow_the_leaves() {
        let mut a = ask("seam", "block", "Insitu\\Coal\\volume");
        a.node = vec!["1".into()];
        let p = pivot(&made_up(), &a).unwrap();
        assert_eq!(p.columns, ["B1", "B10"]);
        assert_eq!(p.total, Some(600.0));
        a.when.insert("seam".into(), "U".into());
        let p = pivot(&made_up(), &a).unwrap();
        assert_eq!((p.rows.len(), p.total, p.leaves), (1, Some(300.0), 2));
    }

    #[test]
    fn levels_and_fields_that_can_t_pivot_are_refused_by_name() {
        let t = made_up();
        assert!(pivot(&t, &ask("seam", "seam", "Insitu\\Coal\\volume")).unwrap_err().contains("both"));
        assert!(pivot(&t, &ask("bench", "strip", "Insitu\\Coal\\volume")).unwrap_err().contains("bench isn't a level"));
        assert!(pivot(&t, &ask("seam", "strip", "block")).unwrap_err().contains("words"));
        assert!(pivot(&t, &ask("seam", "strip", "Insitu\\Coal\\tonnes")).unwrap_err().contains("no field"));
    }
}
