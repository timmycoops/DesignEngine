//! The fields and levels a template names, found and spelled as another table has them (the Build Plan's "Table calculations
//! plan", TC7, `docs/decisions/0158-templates-hold-everything.md`): in its formulas and their rules, its ranges, views, charts and
//! checks, and every cell of a scenario that goes by a column of the scheduled table.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use zd_core::{CalculatedColumn, ColumnValues, FieldRule, Respell, Table, TableChart, TableCheck, TableView, respelled};
use zd_sched::ParamRef;
use zd_sched::paths::directed;

use super::schedule_named::part_key;
use super::schedule_names::{GROUPING_NAMED_IN, Naming};
use crate::setup_numbers::{FOR_BLOCKS, formula_in};

/// The names a template has for a table's columns, and what each becomes.
pub(super) struct Names<'a> {
    /// The columns and levels a cell may name: a cell's words are looked through for these.
    pub known: &'a [String],
    pub to: Respell<'a>,
}

/// How a cell names columns of the scheduled table, beyond how it names a grouping.
#[derive(Clone, Copy)]
enum How {
    As(Naming<'static>),
    /// A comma list, each a name or one over another, and a way round: `waste / coal_t down, strip`.
    Ratios,
    /// `lowest ash` or `highest ash`.
    Pick,
    /// What each part is set to, `ash: rom_ash`.
    Values,
    /// A groups row's value, which its `how` says how to read.
    GroupValue,
}

/// Where else a scenario names a column, and where it names one in a way a grouping can't be.
const FIELDS_NAMED_IN: [(&str, &str, How); 17] = [
    ("processes", "field", How::As(Naming::Whole)),
    ("rates", "rate", How::As(Naming::Whole)),
    ("cycles", "minutes", How::As(Naming::Whole)),
    ("paths", "order", How::Ratios),
    ("paths", "groups by", How::Ratios),
    ("paths", "pick", How::Pick),
    ("sorts", "by", How::Ratios),
    ("fields", "field", How::As(Naming::Whole)),
    ("groups", "value", How::GroupValue),
    ("feed", "tonnes", How::As(Naming::Whole)),
    ("feed", "stone", How::As(Naming::Whole)),
    ("feed", "clean", How::As(Naming::Whole)),
    ("feed", "raw", How::Values),
    ("costs", "where", How::As(Naming::Filter)),
    ("washability", "where", How::As(Naming::Filter)),
    ("dependencies", "until", How::As(Naming::Whole)),
    ("dependencies", "lag", How::As(Naming::Whole)),
];

fn how_named(part: &str, column: &str) -> Option<How> {
    let is = |p: &str, c: &str| p == part && c.eq_ignore_ascii_case(column);
    FIELDS_NAMED_IN.iter().find(|(p, c, _)| is(p, c)).map(|(.., how)| *how).or_else(|| GROUPING_NAMED_IN.iter().find(|(p, c, _)| is(p, c)).map(|(.., how)| How::As(*how)))
}

impl Names<'_> {
    fn column(&self, name: &str) -> Option<String> {
        (self.to.column)(name)
    }

    /// Words with every known name in them spelled as `how` finds it. Each is marked first and named after, so two columns
    /// may take each other's names.
    fn each_known(&self, words: &str, how: &dyn Fn(&str, &str, &str) -> Option<String>) -> Option<String> {
        let mut out = words.to_string();
        let mut marked = Vec::new();
        for (i, old) in self.known.iter().enumerate() {
            let mark = format!("\u{E000}{i}\u{E001}");
            let Some(next) = how(&out, old, &mark) else { continue };
            let Some(new) = self.column(old) else { continue };
            out = next;
            marked.push((mark, new));
        }
        let any = !marked.is_empty();
        for (mark, new) in marked {
            out = out.replace(&mark, &new);
        }
        any.then_some(out)
    }

    fn by_how(&self, how: How, cell: &str, ways: &str) -> Option<String> {
        match how {
            How::As(naming) => self.each_known(cell, &|w, old, new| naming.renamed(w, old, new)),
            How::Ratios => self.each_known(cell, &ratios_renamed),
            How::Pick => {
                let (which, field) = cell.trim().split_once(' ')?;
                matches!(which.to_ascii_lowercase().as_str(), "lowest" | "highest").then_some(())?;
                Some(format!("{which} {}", self.column(field.trim())?))
            }
            How::Values => self.each_known(cell, &|w, old, new| {
                let mut any = false;
                let out: Vec<String> = w
                    .split(';')
                    .map(|part| match part.split_once(':') {
                        Some((k, v)) if v.trim().eq_ignore_ascii_case(old) => {
                            any = true;
                            format!("{k}: {new}")
                        }
                        _ => part.to_string(),
                    })
                    .collect();
                any.then(|| out.join(";"))
            }),
            How::GroupValue => match ways.trim().to_ascii_lowercase().as_str() {
                "range" | "length" => self.by_how(How::As(Naming::Filter), cell, ""),
                "field" => self.by_how(How::As(Naming::Whole), cell, ""),
                _ => None,
            },
        }
    }

    /// A cell of a scenario's `part`: a formula after its `=`, a parameter's column, or what its column names. `ways` is its
    /// row's `how`.
    fn cell(&self, part: &str, column: &str, cell: &str, ways: &str) -> Option<String> {
        if formula_in(cell).is_some() {
            // Only a number for a block is worked out on the scheduled table's rows; any other, on its own row.
            let on_blocks = FOR_BLOCKS.iter().any(|(p, c)| *p == part && c.eq_ignore_ascii_case(column));
            let own = |_: &str| None;
            return respelled(cell, &if on_blocks { Respell { ..self.to } } else { Respell { column: &own, beside: &|_| Vec::new(), ..self.to } });
        }
        let named = how_named(part, column).and_then(|how| self.by_how(how, cell, ways));
        let now = named.as_deref().unwrap_or(cell);
        // `Area settings › n`, alone or after a field: `Length: Area settings › length`.
        let (before, read) = match now.split_once(':') {
            Some((k, v)) if ParamRef::read(v).is_some() => (Some(k), v),
            _ => (None, now),
        };
        let moved = ParamRef::read(read).and_then(|p| Some(ParamRef { table: (self.to.table)(&p.table)?, column: p.column }.words()));
        match moved {
            Some(w) => Some(before.map_or_else(|| w.clone(), |k| format!("{k}: {w}"))),
            None => named,
        }
    }

    /// Every cell of one of a scenario's tables, and a column of its own that's headed by one of the table's.
    pub(super) fn part(&self, part: &str, t: &mut Table) {
        let words = |t: &Table, name: &str| -> Vec<String> {
            match t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)).map(|c| &c.values) {
                Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
                _ => vec![String::new(); t.rows()],
            }
        };
        let (ways, parts, columns) = (words(t, "how"), words(t, "part"), words(t, "column"));
        let tries = matches!(part, "levers" | "cases");
        for c in &mut t.columns {
            let name = c.name.clone();
            if let ColumnValues::Text(v) = &mut c.values {
                for (r, cell) in v.iter_mut().enumerate() {
                    let Some(was) = cell.as_deref().filter(|w| !w.trim().is_empty()) else { continue };
                    // What a case or a lever puts in a cell is read as that cell is; its part may be a parameter table.
                    let new = if tries && ["to", "low", "high"].iter().any(|n| name.eq_ignore_ascii_case(n)) {
                        self.cell(part_key(&parts[r]).unwrap_or(""), &columns[r], was, "").or_else(|| (self.to.table)(was.trim()))
                    } else if tries && name.eq_ignore_ascii_case("part") {
                        (self.to.table)(was.trim())
                    } else {
                        self.cell(part, &name, was, &ways[r])
                    };
                    if new.is_some() {
                        *cell = new;
                    }
                }
            }
            if part == "washability"
                && !["where", "density", "mass"].iter().any(|n| name.eq_ignore_ascii_case(n))
                && matches!(c.values, ColumnValues::Text(_))
                && let Some(new) = self.column(&name)
            {
                c.name = new;
            }
        }
        for c in &mut t.calculated {
            let own = |_: &str| None;
            if let Some(s) = respelled(&c.script, &Respell { column: &own, beside: &|_| Vec::new(), ..self.to }) {
                c.script = s;
            }
        }
    }

    /// A formula, the rule it adds up by, and the names it has for what it looks up.
    pub(super) fn formula(&self, c: &mut CalculatedColumn) {
        if let Some(s) = respelled(&c.script, &self.to) {
            c.script = s;
        }
        let name = |n: &mut String| {
            if let Some(new) = self.column(n) {
                *n = new;
            }
        };
        match &mut c.rule {
            FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => {
                name(&mut w.field);
                w.times.iter_mut().for_each(name);
            }
            FieldRule::Ratio { of, per } => {
                name(of);
                name(per);
            }
            _ => {}
        }
        for n in &mut c.lookup_names {
            if let Some(new) = (self.to.table)(n).or_else(|| (self.to.scenario)(n)) {
                *n = new;
            }
        }
    }

    /// Filter words by their key.
    pub(super) fn keys(&self, when: &mut BTreeMap<String, String>) {
        *when = std::mem::take(when).into_iter().map(|(k, v)| (self.column(&k).unwrap_or(k), v)).collect();
    }

    fn all<'n>(&self, names: impl Iterator<Item = &'n mut String>) {
        for n in names {
            if let Some(new) = self.column(n) {
                *n = new;
            }
        }
    }

    /// The columns a view shows, groups and sorts by; its words are its rows'.
    pub(super) fn view(&self, v: &mut TableView) {
        self.all(v.group.iter_mut().chain(&mut v.columns).chain(v.sort.iter_mut().map(|s| &mut s.column)));
    }

    pub(super) fn chart(&self, c: &mut TableChart) {
        self.all(c.fields.iter_mut().chain(&mut c.along).chain(&mut c.by));
    }

    pub(super) fn check(&self, c: &mut TableCheck) {
        self.all(c.field.iter_mut());
    }
}

/// A comma list, each item a name or one over another with a way round, with `old` named `new`.
fn ratios_renamed(words: &str, old: &str, new: &str) -> Option<String> {
    let mut any = false;
    let out: Vec<String> = words
        .split(',')
        .map(|item| {
            let (body, _) = directed(item);
            let start = item.len() - item.trim_start().len();
            let way = &item[start + body.len()..];
            let named = if body.eq_ignore_ascii_case(old) {
                Some(new.to_string())
            } else if body.split('/').any(|n| n.trim().eq_ignore_ascii_case(old)) {
                Some(body.split('/').map(|n| if n.trim().eq_ignore_ascii_case(old) { new.to_string() } else { n.trim().to_string() }).collect::<Vec<_>>().join(" / "))
            } else {
                None
            };
            any |= named.is_some();
            named.map_or_else(|| item.to_string(), |n| format!("{}{n}{way}", &item[..start]))
        })
        .collect();
    any.then(|| out.join(","))
}

/// The columns of `known` that `read` goes through a [`Names`] naming, as `known` has them.
pub(super) fn named_in(known: &[String], read: impl FnOnce(&Names<'_>)) -> BTreeSet<String> {
    let seen = RefCell::new(BTreeSet::new());
    let column = |n: &str| {
        if let Some(k) = known.iter().find(|k| k.as_str() == n).or_else(|| known.iter().find(|k| k.eq_ignore_ascii_case(n))) {
            seen.borrow_mut().insert(k.clone());
        }
        None
    };
    read(&Names { known, to: Respell { column: &column, table: &|_| None, scenario: &|_| None, key: &|_, _| None, beside: &|_| Vec::new() } });
    seen.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells of a scenario, each as another table's columns have it: coal is `Coal t` there, strip `Panel`, and waste and ash
    /// have taken each other's names.
    #[test]
    fn a_scenario_s_cells_are_spelled_as_another_table_has_its_columns() {
        let known: Vec<String> = ["coal", "waste", "ash", "strip", "pit"].map(String::from).to_vec();
        let column = |n: &str| [("coal", "Coal t"), ("strip", "Panel"), ("waste", "ash"), ("ash", "waste")].iter().find(|(a, _)| a.eq_ignore_ascii_case(n)).map(|(_, b)| b.to_string());
        let table = |n: &str| (n == "Area settings").then(|| "Area settings 2".to_string());
        let names = Names { known: &known, to: Respell { column: &column, table: &table, scenario: &|_| None, key: &|_, _| None, beside: &|_| Vec::new() } };
        for (part, col, cell, ways, now) in [
            ("processes", "field", "coal", "", Some("Coal t")),
            ("processes", "process", "coal", "", None),
            ("rates", "rate", "coal", "", Some("Coal t")),
            ("rates", "rate", "1200", "", None),
            ("rates", "rate", "=900 - row.coal / 10", "", Some(r#"=900 - row["Coal t"] / 10"#)),
            ("rates", "rate", "Area settings › rate", "", Some("Area settings 2 › rate")),
            ("rates", "where", "strip: 1-5; pit: North", "", Some("Panel: 1-5; pit: North")),
            ("paths", "order", "strip, ash up", "", Some("Panel, waste up")),
            ("paths", "groups by", "waste / coal down", "", Some("ash / Coal t down")),
            ("paths", "pick", "lowest ash", "", Some("lowest waste")),
            ("paths", "pick", "nearest", "", None),
            ("paths", "group", "pit / strip", "", Some("pit / Panel")),
            ("sorts", "by", "waste / coal down, strip", "", Some("ash / Coal t down, Panel")),
            ("groups", "value", "strip: 1-12", "range", Some("Panel: 1-12")),
            ("groups", "value", "strip", "inside", None),
            ("groups", "value", "Coal: Area settings › length", "length", Some("Coal t: Area settings 2 › length")),
            ("feed", "raw", "ash: ash; cv: cv", "", Some("ash: waste; cv: cv")),
            // A cost isn't for a block: its formula reads its own row.
            ("costs", "rate", "=row.coal * 2", "", None),
            ("costs", "where", "strip: 1", "", Some("Panel: 1")),
        ] {
            assert_eq!(names.cell(part, col, cell, ways).as_deref(), now, "{part} {col}: {cell}");
        }
    }

    #[test]
    fn a_case_s_new_value_is_read_as_the_cell_it_goes_in() {
        let known = ["strip".to_string()];
        let column = |n: &str| (n == "strip").then(|| "Panel".to_string());
        let names = Names { known: &known, to: Respell { column: &column, table: &|_| None, scenario: &|_| None, key: &|_, _| None, beside: &|_| Vec::new() } };
        let mut t = Table {
            columns: [("part", "Rates"), ("column", "where"), ("how", "to"), ("to", "strip: 4-9")].map(|(n, v)| zd_core::TableColumn::text(n, vec![Some(v.into())])).to_vec(),
            ..Table::default()
        };
        names.part("cases", &mut t);
        assert_eq!(t.columns[3].values, ColumnValues::Text(vec![Some("Panel: 4-9".into())]));
        assert_eq!(named_in(&known, |n| n.part("cases", &mut t.clone())).len(), 0, "it goes by Panel now");
    }
}
