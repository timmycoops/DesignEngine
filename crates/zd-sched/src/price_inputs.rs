//! The blender's Prices table read (decision 0135, "Product pricing plan" PC1): what each product sells for from a date, net
//! of rail, port and royalties, a tonne.
//!
//! A row a product and a start date: `product`, `from` (`2027-01-30`; none given, from the start), `price` ($ a tonne), and
//! how that moves with a quality: `quality`, `base` and `off per 1`, the $ a tonne off for each unit over the base and on
//! for each under it (under 0 for a quality worth more the higher it is, like energy). A further quality goes on a further
//! row of the same product and date, and the price on any one of them. A price holds until the product's next one.

use chrono::NaiveDate;
use zd_core::Table;

use crate::blend_inputs::number;
use crate::inputs::{date, words_or_empty};

pub const PRICE_COLUMNS: [&str; 7] = ["product", "from", "price#", "quality", "base#", "off per 1#", "note"];

/// How a price moves with a quality.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveRow {
    pub quality: String,
    pub base: f64,
    /// $ a tonne off for each unit over the base.
    pub off: f64,
}

/// A product's price from a date on.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceRow {
    pub product: String,
    /// Its first row, from 1.
    pub row: usize,
    /// None, from the start.
    pub from: Option<NaiveDate>,
    pub tonne: f64,
    pub moves: Vec<MoveRow>,
}

/// The Prices table read, each product's in the order of their dates; empty rows passed over, and none where it has no other.
pub fn prices_from_table(table: &Table) -> Result<Vec<PriceRow>, String> {
    let [names, dates, qualities] = ["product", "from", "quality"].map(|c| words_or_empty(table, c));
    let mut out: Vec<(PriceRow, Option<f64>)> = Vec::new();
    for r in 0..table.rows() {
        let at = format!("prices row {}", r + 1);
        let get = |name: &str| number(table, name, r, &at);
        let (price, base, off) = (get("price")?, get("base")?, get("off per 1")?);
        let (name, day, quality) = (&names[r], &dates[r], &qualities[r]);
        if name.is_empty() {
            if day.is_empty() && quality.is_empty() && [price, base, off].iter().all(Option::is_none) {
                continue;
            }
            return Err(format!("{at}: say which product it's a price of"));
        }
        let from = Some(day).filter(|d| !d.is_empty()).map(|d| date(d, &at)).transpose()?;
        let k = out.iter().position(|(p, _)| p.product.eq_ignore_ascii_case(name) && p.from == from).unwrap_or_else(|| {
            out.push((PriceRow { product: name.clone(), row: r + 1, from, tonne: 0.0, moves: Vec::new() }, None));
            out.len() - 1
        });
        let (p, held) = &mut out[k];
        match (price, *held) {
            (Some(x), _) if x < 0.0 => return Err(format!("{at}: {name}'s price is {x}: $ a tonne, 0 or more")),
            (Some(x), Some(h)) if x != h => return Err(format!("{at}: {name}'s price is {x}, and {h} on a row above for the same date")),
            (Some(x), _) => *held = Some(x),
            _ => {}
        }
        match (quality.as_str(), base, off) {
            ("", None, None) => {}
            ("", ..) => return Err(format!("{at}: say which quality {name}'s price moves with")),
            (q, Some(base), Some(off)) => {
                if p.moves.iter().any(|m| m.quality.eq_ignore_ascii_case(q)) {
                    return Err(format!("{at}: how {name}'s price moves with {q} is on a row above"));
                }
                p.moves.push(MoveRow { quality: q.into(), base, off });
            }
            (q, ..) => return Err(format!("{at}: how {name}'s price moves with {q} needs a base and what comes off per 1")),
        }
    }
    let mut out = out
        .into_iter()
        .map(|(p, price)| match price {
            Some(tonne) => Ok(PriceRow { tonne, ..p }),
            None => Err(format!("prices row {}: {} has no price", p.row, p.product)),
        })
        .collect::<Result<Vec<_>, String>>()?;
    out.sort_by_key(|p| p.from);
    Ok(out)
}

/// A product's price in force on a day; none before its first.
pub fn price_on<'a>(prices: &'a [PriceRow], product: &str, day: NaiveDate) -> Option<&'a PriceRow> {
    prices.iter().rfind(|p| p.product.eq_ignore_ascii_case(product) && p.from.is_none_or(|f| f <= day))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::TableColumn;

    fn read(rows: &[&[&str]]) -> Result<Vec<PriceRow>, String> {
        let cell = |r: &[&str], c: usize| r.get(c).map(|w| w.to_string()).filter(|w| !w.is_empty());
        let columns = PRICE_COLUMNS.iter().enumerate().map(|(c, n)| match n.strip_suffix('#') {
            Some(n) => TableColumn::number(n, "", rows.iter().map(|r| cell(r, c).map(|w| w.parse().unwrap())).collect()),
            None => TableColumn::text(n, rows.iter().map(|r| cell(r, c)).collect()),
        });
        prices_from_table(&Table { columns: columns.collect(), ..Table::default() })
    }

    fn day(w: &str) -> NaiveDate {
        w.parse().unwrap()
    }

    #[test]
    fn a_price_holds_until_the_next() {
        let p = read(&[&["Thermal", "2028-01-01", "150"], &[], &["thermal", "", "120", "ash", "18", "1.5"], &["Thermal", "", "", "energy", "5500", "-0.02"], &["Coking", "2027-07-01", "200"]]).unwrap();
        let on = |name: &str, d: &str| price_on(&p, name, day(d)).map(|p| p.tonne);
        assert_eq!((on("Thermal", "2027-01-01"), on("THERMAL", "2027-12-31"), on("Thermal", "2028-01-01")), (Some(120.0), Some(120.0), Some(150.0)));
        assert_eq!((on("Coking", "2027-06-30"), on("Coking", "2030-01-01"), on("Other", "2030-01-01")), (None, Some(200.0), None));
        let first = price_on(&p, "Thermal", day("2027-01-01")).unwrap();
        assert_eq!(first.moves, [MoveRow { quality: "ash".into(), base: 18.0, off: 1.5 }, MoveRow { quality: "energy".into(), base: 5_500.0, off: -0.02 }]);
        assert!(read(&[&[]]).unwrap().is_empty());
    }

    #[test]
    fn a_price_row_that_does_not_read_is_refused_by_its_row() {
        let refused = |rows: &[&[&str]]| read(rows).unwrap_err();
        assert_eq!(refused(&[&["", "", "120"]]), "prices row 1: say which product it's a price of");
        assert_eq!(refused(&[&["A", "July", "120"]]), "prices row 1: \"July\" isn't a date like 2027-01-30");
        assert_eq!(refused(&[&["A", "", "120"], &["a", "", "130"]]), "prices row 2: a's price is 130, and 120 on a row above for the same date");
        assert_eq!(refused(&[&["A", "", "-5"]]), "prices row 1: A's price is -5: $ a tonne, 0 or more");
        assert_eq!(refused(&[&["A", "", "", "ash", "18", "1.5"]]), "prices row 1: A has no price");
        assert_eq!(refused(&[&["A", "", "120", "ash", "18"]]), "prices row 1: how A's price moves with ash needs a base and what comes off per 1");
        assert_eq!(refused(&[&["A", "", "120", "", "18"]]), "prices row 1: say which quality A's price moves with");
        assert_eq!(refused(&[&["A", "", "120", "ash", "18", "1.5"], &["A", "", "", "Ash", "10", "1"]]), "prices row 2: how A's price moves with Ash is on a row above");
    }
}
