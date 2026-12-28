//! A cell that names a column and moves what it gives (decision 0137): `Dig rate × 1.1`, `Area settings › lag_days + 2`.
//! A case moves a rate, a cycle time or a parameter's column by a per cent or an amount this way where the cell names one,
//! so the change is written in the cell, a trace shows it, and a scenario with it typed in digs the same to the last digit.

use zd_core::{Table, TableColumn};

/// What a cell does to each value of the column it names: times this, then plus that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub times: f64,
    pub plus: f64,
}

impl Move {
    pub const NONE: Move = Move { times: 1.0, plus: 0.0 };

    pub fn is_none(&self) -> bool {
        *self == Move::NONE
    }

    /// A value moved, [`settled`]; as it is where the cell doesn't move it.
    pub fn of(&self, x: f64) -> f64 {
        if self.is_none() { x } else { settled(x * self.times + self.plus) }
    }
}

/// A number to twelve significant figures, so 1,000 raised by 10 % is the 1,100 a planner would type and not
/// 1,100.0000000000002.
pub fn settled(x: f64) -> f64 {
    if x.is_finite() { format!("{x:.11e}").parse().unwrap_or(x) } else { x }
}

/// A cell read as a column's name and how it's moved: `Dig rate × 1.1` (or `* 1.1`), `Dig rate + 5`, `Dig rate - 5`, one
/// after another as given. None where nothing moves it.
pub fn moved(cell: &str) -> Option<(&str, Move)> {
    let mut left = cell.trim();
    let mut steps = Vec::new();
    while let Some((name, op, x)) = last_step(left) {
        steps.push((op, x));
        left = name;
    }
    let of = steps.iter().rev().fold(Move::NONE, |m, &(op, x)| match op {
        '×' => Move { times: m.times * x, plus: m.plus * x },
        _ => Move { plus: m.plus + x, ..m },
    });
    (!steps.is_empty()).then_some((left, of))
}

/// The last ` × 1.1` of a cell, with a space each side of the sign: what's before it, the sign, and the number.
fn last_step(cell: &str) -> Option<(&str, char, f64)> {
    let (rest, number) = cell.trim_end().rsplit_once(char::is_whitespace)?;
    let (name, sign) = rest.trim_end().rsplit_once(char::is_whitespace)?;
    let x = number.parse::<f64>().ok().filter(|x| x.is_finite() && number.starts_with(|c: char| c.is_ascii_digit() || c == '.'))?;
    let name = name.trim_end();
    let (op, x) = match sign {
        "×" | "*" => ('×', x),
        "+" => ('+', x),
        "-" | "−" => ('+', -x),
        _ => return None,
    };
    (!name.is_empty()).then_some((name, op, x))
}

/// The column of a table a cell names, and how it moves it: one by that very name first, as a name may end in a number.
pub fn column_moved<'a>(table: &'a Table, cell: &str) -> Option<(&'a TableColumn, Move)> {
    let find = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
    find(cell).map(|c| (c, Move::NONE)).or_else(|| moved(cell).and_then(|(name, m)| find(name).map(|c| (c, m))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_moves_the_column_it_names() {
        let of = |cell: &str| moved(cell).map(|(n, m)| (n.to_string(), m.of(1000.0)));
        assert_eq!(of("Dig rate × 1.1"), Some(("Dig rate".into(), 1100.0)), "exactly what's typed");
        assert_eq!(of("Dig rate * 0.9"), Some(("Dig rate".into(), 900.0)));
        assert_eq!(of("Area settings › lag_days + 2"), Some(("Area settings › lag_days".into(), 1002.0)));
        assert_eq!(of("rate - 50 × 2"), Some(("rate".into(), 1900.0)), "in the order given");
        assert_eq!(of("rate × 2 − 50"), Some(("rate".into(), 1950.0)));
        for plain in ["Dig rate", "Pass 2", "a-5", "× 1.1", "rate × fast", "rate × -1", "rate × inf", ""] {
            assert_eq!(of(plain), None, "{plain}");
        }
    }

    #[test]
    fn a_column_by_that_very_name_comes_first() {
        let t = Table { columns: vec![TableColumn::number("rate", "", vec![Some(1.0)]), TableColumn::number("Rate × 2", "", vec![Some(5.0)])], ..Table::default() };
        assert_eq!(column_moved(&t, "rate × 2").map(|(c, m)| (c.name.as_str(), m)), Some(("Rate × 2", Move::NONE)));
        assert_eq!(column_moved(&t, "RATE × 3").map(|(c, m)| (c.name.as_str(), m.of(1.0))), Some(("rate", 3.0)));
        assert!(column_moved(&t, "speed × 3").is_none());
    }
}
