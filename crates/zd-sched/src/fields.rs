//! A scenario's reporting fields (decision 0130, S4): fields of the scheduled table each task carries in proportion to
//! what it dug, by the process named, beyond what each process did and the strip ratio. A task that digs 30 % of a
//! block's coal carries 30 % of its coal tonnes. A period's value is made by the field's own rule: tonnes and BCM added,
//! a quality weighted by its weight (tonnes, as the table names it), a ratio's sums divided, never an average of
//! averages. Worked out when shown, from the table as it is: nothing is written on the output.

use zd_core::{ColumnValues, FieldRule, Table};

/// The reporting fields table's columns: the field, the process that carries it, and a name to show it by.
pub const COLUMNS: [&str; 3] = ["field", "process", "as"];

/// A row of the reporting fields table.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportField {
    pub field: String,
    pub process: String,
    /// The name it's shown by: the field's own where none is given.
    pub shown: String,
}

/// The reporting fields table read: a row a field, blank rows skipped. Refused where a row names no process or two rows
/// would be shown by the same name.
pub fn from_table(table: &Table) -> Result<Vec<ReportField>, String> {
    let field = crate::inputs::words_or_empty(table, "field");
    let process = crate::inputs::words_or_empty(table, "process");
    let shown = crate::inputs::words_or_empty(table, "as");
    let mut rows: Vec<ReportField> = Vec::new();
    for r in 0..table.rows() {
        let f = field[r].trim();
        if f.is_empty() {
            continue;
        }
        let p = process[r].trim();
        if p.is_empty() {
            return Err(format!("reporting fields row {}: {f} names no process to carry it (the process whose digging it goes with)", r + 1));
        }
        let s = match shown[r].trim() {
            "" => f,
            s => s,
        };
        if rows.iter().any(|x| x.shown.eq_ignore_ascii_case(s)) {
            return Err(format!("reporting fields row {}: {s} is shown twice: give one another name under as", r + 1));
        }
        rows.push(ReportField { field: f.into(), process: p.into(), shown: s.into() });
    }
    Ok(rows)
}

/// How a period's value is made from what its tasks carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    /// The one part added: tonnes, BCM, metres.
    Adds,
    /// The first part over the second: a quality's weight times its value over its weight, a ratio's `of` over its `per`.
    Divided,
}

/// A reporting field as its tasks carry it: the parts each task carries (`parts[part][task]`), how a period's value is
/// made from them, and each task's own value as the output's lines show it (none on a task that doesn't carry it).
#[derive(Debug, Clone, PartialEq)]
pub struct Carried {
    pub how: Carry,
    pub parts: Vec<Vec<f64>>,
    pub each: Vec<Option<f64>>,
}

/// What each task carries of a field. `row` is each task's row of the table (none where its leaf isn't found), `share`
/// the part of that row's quantity the task dug (0 for a task of another process). `values` are the field's own, each
/// row's. Refused for a rule a period can't be made by from parts: a field the same for all of a node, worked out by its
/// formula from its inputs, or a block's own measure.
pub fn carry(table: &Table, field: &str, rule: &FieldRule, values: &[Option<f64>], row: &[Option<usize>], share: &[f64]) -> Result<Carried, String> {
    let numbers = |name: &str| -> Option<&Vec<Option<f64>>> {
        match &table.column(table.beside(field, name)?)?.values {
            ColumnValues::Number(v) => Some(v),
            ColumnValues::Text(_) => None,
        }
    };
    let at = |v: &[Option<f64>], t: usize| row[t].and_then(|r| v.get(r).copied().flatten());
    let carrying = |t: usize| share[t] > 0.0 && row[t].is_some();
    let tasks = share.len();
    match rule {
        FieldRule::AddsUp => {
            let part: Vec<f64> = (0..tasks).map(|t| at(values, t).unwrap_or(0.0) * share[t]).collect();
            let each = (0..tasks).map(|t| carrying(t).then(|| part[t])).collect();
            Ok(Carried { how: Carry::Adds, parts: vec![part], each })
        }
        FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => {
            let weight = numbers(&w.field).ok_or_else(|| format!("{field} is weighted by {}, which the table hasn't", w.field))?;
            let times = match &w.times {
                Some(t) => Some(numbers(t).ok_or_else(|| format!("{field} is weighted by {} × {t}, and the table hasn't {t}", w.field))?),
                None => None,
            };
            let mut weighted = vec![0.0; tasks];
            let mut weights = vec![0.0; tasks];
            for t in 0..tasks {
                let w = at(weight, t).zip(times.map_or(Some(1.0), |f| at(f, t))).map(|(a, b)| a * b);
                if let (Some(x), Some(w)) = (at(values, t), w) {
                    weighted[t] = w * x * share[t];
                    weights[t] = w * share[t];
                }
            }
            let each = (0..tasks).map(|t| if carrying(t) { at(values, t) } else { None }).collect();
            Ok(Carried { how: Carry::Divided, parts: vec![weighted, weights], each })
        }
        FieldRule::Ratio { of, per } => {
            let top = numbers(of).ok_or_else(|| format!("{field} is {of} per {per}, and the table hasn't {of}"))?;
            let bottom = numbers(per).ok_or_else(|| format!("{field} is {of} per {per}, and the table hasn't {per}"))?;
            let tops: Vec<f64> = (0..tasks).map(|t| at(top, t).unwrap_or(0.0) * share[t]).collect();
            let bottoms: Vec<f64> = (0..tasks).map(|t| at(bottom, t).unwrap_or(0.0) * share[t]).collect();
            let each = (0..tasks).map(|t| if carrying(t) && bottoms[t] != 0.0 { Some(tops[t] / bottoms[t]) } else { None }).collect();
            Ok(Carried { how: Carry::Divided, parts: vec![tops, bottoms], each })
        }
        FieldRule::Same(_) => Err(format!("{field} is the same for all of a node, so a part of one carries none of it: report what it applies to")),
        FieldRule::FromInputs => Err(format!("{field} is worked out by its formula from its inputs: report its inputs, each carried by its process")),
        FieldRule::ByBlock(_) => Err(format!("{field} is a block's own measure (a thickness, an area, a length, a width or a dip): a part of a block carries none of it")),
    }
}

/// A field's value in each period from its parts cut into the periods (`parts[part][period]`): the one added, or the
/// first over the second; none where nothing was carried.
pub fn period_values(how: Carry, parts: &[Vec<f64>]) -> Vec<Option<f64>> {
    let periods = parts.first().map_or(0, Vec::len);
    (0..periods)
        .map(|k| match how {
            Carry::Adds => Some(parts[0][k]),
            Carry::Divided => (parts[1][k] != 0.0).then(|| parts[0][k] / parts[1][k]),
        })
        .collect()
}

/// A field's value over the whole schedule: every task's parts added, then made as a period's is.
pub fn whole_value(c: &Carried) -> Option<f64> {
    let sums: Vec<Vec<f64>> = c.parts.iter().map(|p| vec![p.iter().sum()]).collect();
    period_values(c.how, &sums).pop().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::{TableColumn, WeightBy};

    /// Two blocks: 1,000 and 3,000 t of coal at 10 % and 20 % ash, 5,000 and 9,000 BCM of waste, product 800 and 2,100 t.
    fn blocks() -> Table {
        let n = |name: &str, unit: &str, v: [f64; 2]| TableColumn::number(name, unit, v.iter().map(|x| Some(*x)).collect());
        crate::inputs::tests::table(vec![
            TableColumn::text("Block", vec![Some("B1".into()), Some("B2".into())]),
            n("coal_t", "t", [1_000.0, 3_000.0]),
            n("ash", "%", [10.0, 20.0]),
            n("waste_bcm", "bcm", [5_000.0, 9_000.0]),
            n("product_t", "t", [800.0, 2_100.0]),
        ])
    }

    /// Four tasks: half of B1's coal, all of B2's, the other half of B1's, then a waste task carrying none of it.
    fn tasks() -> (Vec<Option<usize>>, Vec<f64>) {
        (vec![Some(0), Some(1), Some(0), Some(1)], vec![0.5, 1.0, 0.5, 0.0])
    }

    #[test]
    fn tonnes_are_carried_in_proportion_and_added() {
        let t = blocks();
        let (row, share) = tasks();
        let ColumnValues::Number(v) = &t.column("coal_t").unwrap().values else { unreachable!() };
        let c = carry(&t, "coal_t", &FieldRule::AddsUp, v, &row, &share).unwrap();
        assert_eq!(c.parts, vec![vec![500.0, 3_000.0, 500.0, 0.0]]);
        assert_eq!(c.each, vec![Some(500.0), Some(3_000.0), Some(500.0), None]);
        assert_eq!(whole_value(&c), Some(4_000.0));
        // The first two tasks in one period, the third in the next: 3,500 t and 500 t.
        assert_eq!(period_values(c.how, &[vec![3_500.0, 500.0]]), vec![Some(3_500.0), Some(500.0)]);
    }

    #[test]
    fn a_quality_is_weighted_by_the_tonnes_carried_never_averaged() {
        let t = blocks();
        let (row, share) = tasks();
        let ColumnValues::Number(v) = &t.column("ash").unwrap().values else { unreachable!() };
        let rule = FieldRule::WeightedBy(WeightBy::field("coal_t"));
        let c = carry(&t, "ash", &rule, v, &row, &share).unwrap();
        assert_eq!(c.each, vec![Some(10.0), Some(20.0), Some(10.0), None]);
        // (1,000 × 10 + 3,000 × 20) / 4,000 = 17.5 %, not the 15 % an average of the blocks gives.
        assert!((whole_value(&c).unwrap() - 17.5).abs() < 1e-12);
        // The first period, 500 t at 10 % and 3,000 t at 20 %: 66,000 / 3,500 = 18.857 %.
        let first = (500.0 * 10.0 + 3_000.0 * 20.0) / 3_500.0;
        let cut: Vec<Vec<f64>> = vec![vec![c.parts[0][0] + c.parts[0][1], c.parts[0][2]], vec![c.parts[1][0] + c.parts[1][1], c.parts[1][2]]];
        let got = period_values(c.how, &cut);
        assert!((got[0].unwrap() - first).abs() < 1e-12 && (got[1].unwrap() - 10.0).abs() < 1e-12, "{got:?}");
    }

    #[test]
    fn a_ratio_is_worked_out_again_from_its_carried_sums() {
        let t = blocks();
        let (row, share) = tasks();
        let rule = FieldRule::Ratio { of: "product_t".into(), per: "coal_t".into() };
        let c = carry(&t, "yield", &rule, &[None, None], &row, &share).unwrap();
        assert_eq!(c.each, vec![Some(0.8), Some(0.7), Some(0.8), None]);
        // 2,900 / 4,000 = 0.725, not 0.75, the blocks' yields averaged.
        assert!((whole_value(&c).unwrap() - 0.725).abs() < 1e-12);
    }

    #[test]
    fn a_rule_no_part_of_a_block_carries_is_said() {
        let t = blocks();
        let (row, share) = tasks();
        let e = carry(&t, "strip_ratio", &FieldRule::FromInputs, &[None, None], &row, &share).unwrap_err();
        assert!(e.contains("report its inputs"), "{e}");
        let e = carry(&t, "ash", &FieldRule::WeightedBy(WeightBy::field("rom_t")), &[None, None], &row, &share).unwrap_err();
        assert_eq!(e, "ash is weighted by rom_t, which the table hasn't");
    }

    #[test]
    fn the_reporting_fields_table_is_read_and_its_mistakes_said() {
        let table = |rows: Vec<[&str; 3]>| {
            let col = |k: usize| rows.iter().map(|r| Some(r[k].to_string())).collect();
            crate::inputs::tests::table(vec![TableColumn::text("field", col(0)), TableColumn::text("process", col(1)), TableColumn::text("as", col(2))])
        };
        let read = from_table(&table(vec![["ash", "Coal dig", ""], ["", "", ""], ["product_t", "Coal dig", "Product"]])).unwrap();
        assert_eq!(read.iter().map(|f| f.shown.as_str()).collect::<Vec<_>>(), ["ash", "Product"]);
        assert_eq!(from_table(&table(vec![["ash", "", ""]])).unwrap_err(), "reporting fields row 1: ash names no process to carry it (the process whose digging it goes with)");
        let e = from_table(&table(vec![["ash", "Coal dig", "Ash"], ["ash_ad", "Coal dig", "ash"]])).unwrap_err();
        assert!(e.starts_with("reporting fields row 2: ash is shown twice"), "{e}");
    }
}
