//! Other rows in a formula (the Build Plan's "Table calculations plan", TC2, `docs/decisions/0151-other-rows.md`):
//! `rows(…)` picks rows of the formula's own table or of another, and what follows it says what of them,
//! `rows(by="margin down", upto=True).total("margin")`.
//!
//! Rows are picked by what a planner can see: the same strip (`within=`), a filter in the tables' own words (`where=`),
//! an order (`by=`, or the table's own) and a place in it (`upto=`, `last=`, `next=`). Never by distance. A table's rows
//! are arranged once for each way they're asked for, and each column read of them is added up in a tree, so a running
//! total on every row of a large mine costs a few steps a row, not the whole table.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, RwLock};

use allocative::Allocative;
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, NoSerialize, StarlarkValue, Value, ValueLike};
use starlark::{StarlarkPagablePanic, starlark_simple_value};
use starlark_derive::{starlark_module, starlark_value};
use zd_core::table_model::natural;
use zd_core::{AttrValue, ColumnValues, FieldRule, Table, filter_from_words, filter_words, list_fits, order_named};

use crate::handles::{Event, Log, note, to_starlark};
use crate::looked_rows::cell;
use crate::lookups::{LookedUp, lookups_of};
use crate::{ScriptValue, check};

/// The rows of a table as a formula reads other rows of it.
pub struct RowSets {
    /// The columns formulas read, which may be none of them: how many rows there are is `order`'s to say.
    table: Arc<Table>,
    /// Every row, in the table's own order.
    order: Vec<u32>,
    /// Of its columns, those formulas gave: a blank in one is where its formula stopped, never 0.
    worked: Vec<String>,
    /// The table's other columns, whose values aren't here: the source didn't say they're read.
    not_here: Vec<String>,
    /// Where the formula is worked out on parts of these rows, the row each part is of.
    parts_of: Option<Arc<Vec<u32>>>,
    kept: RwLock<Kept>,
}

/// What's been arranged so far, and how much.
#[derive(Default)]
struct Kept {
    arranged: HashMap<String, Arc<Arranged>>,
    groups: HashMap<Vec<usize>, Arc<Groups>>,
    held: usize,
    read: usize,
}

/// What's held of arrangements before they're dropped and made again, in numbers of 4 bytes: 200 MB.
const HELD: usize = 50_000_000;
/// The rows read arranging a table before a formula is stopped: a filter of its own on every row of a large mine would
/// read the whole mine for each. 700 different filters on 140,000 rows, more on fewer.
const READ: usize = if cfg!(test) { 2_000_000 } else { 100_000_000 };

/// The row, or the rows of a group, a formula is being worked out on.
#[derive(Debug, Clone)]
pub enum Here {
    Row(u32),
    Group(Arc<[u32]>),
}

/// The table a column of rows is from, for its formula's `rows(…)`, and which of them each unit is.
#[derive(Debug, Clone)]
pub struct TableRows {
    pub sets: Arc<RowSets>,
    pub here: Vec<Here>,
}

/// Each row's group, the rows with the same words in some columns; no group where one of them is blank.
struct Groups {
    of: Vec<u32>,
    at: HashMap<Vec<String>, u32>,
}

const NO_GROUP: u32 = u32::MAX;
/// Marks a row that's picked itself, on its place among those that are.
const PICKED: u32 = 1 << 31;

/// A table's rows picked and put in order: a group after another, each row's place among them kept.
struct Arranged {
    groups: Arc<Groups>,
    rows: Vec<u32>,
    /// Where each group starts and ends in `rows`.
    spans: Vec<(u32, u32)>,
    /// For each of the table's rows, how many of `rows` come before it, with [`PICKED`] where it's one itself.
    place: Vec<u32>,
    trees: RwLock<Vec<(Reading, Arc<Tree>)>>,
}

/// What's read of a column over some rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    Sum(usize),
    Weighted(usize, usize),
    Ends(usize),
}

/// Two numbers a row, put together over any run of rows in a few steps: added up, or the largest of each. Added up over
/// each run itself, never as the difference of two running totals, so nothing is exactly 0.
struct Tree {
    nodes: Vec<[f64; 2]>,
    adds: bool,
    /// The words the numbers stand for, in order, where the column holds words.
    words: Option<Arc<Vec<String>>>,
}

impl Tree {
    fn new(leaves: Vec<[f64; 2]>, adds: bool, words: Option<Arc<Vec<String>>>) -> Self {
        let n = leaves.len();
        let mut nodes = vec![[0.0; 2]; n];
        nodes.extend(leaves);
        let mut tree = Tree { nodes, adds, words };
        for i in (1..n).rev() {
            tree.nodes[i] = tree.both(tree.nodes[2 * i], tree.nodes[2 * i + 1]);
        }
        tree
    }

    fn both(&self, a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
        if self.adds { [a[0] + b[0], a[1] + b[1]] } else { [a[0].max(b[0]), a[1].max(b[1])] }
    }

    fn over(&self, from: usize, to: usize) -> [f64; 2] {
        let n = self.nodes.len() / 2;
        let (mut l, mut r) = (from + n, to + n);
        let mut out = if self.adds { [0.0; 2] } else { [f64::NEG_INFINITY; 2] };
        while l < r {
            if l & 1 == 1 {
                out = self.both(out, self.nodes[l]);
                l += 1;
            }
            if r & 1 == 1 {
                r -= 1;
                out = self.both(out, self.nodes[r]);
            }
            l >>= 1;
            r >>= 1;
        }
        out
    }
}

impl fmt::Debug for RowSets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowSets").field("rows", &self.order.len()).finish()
    }
}

impl RowSets {
    /// `order` is every row in the table's own order; `worked` those of its columns formulas gave, and `not_here` the
    /// table's other columns, left out.
    pub fn new(table: Arc<Table>, order: Vec<u32>, worked: Vec<String>, not_here: Vec<String>) -> Self {
        RowSets { table, order, worked, not_here, parts_of: None, kept: RwLock::default() }
    }

    /// For a formula worked out on parts of these rows (decision 0153): a part reads the other rows whole, from where its
    /// own row is.
    pub fn for_parts(self, of: Arc<Vec<u32>>) -> Self {
        RowSets { parts_of: Some(of), ..self }
    }

    /// The table's own row, or rows, a formula is on.
    fn whole(&self, here: &Here) -> Here {
        match (&self.parts_of, here) {
            (None, h) => h.clone(),
            (Some(of), Here::Row(r)) => Here::Row(of[*r as usize]),
            (Some(of), Here::Group(rows)) => {
                let mut rows: Vec<u32> = rows.iter().map(|&r| of[r as usize]).collect();
                rows.sort_unstable();
                rows.dedup();
                Here::Group(rows.into())
            }
        }
    }

    /// A column by its name, its case aside, or why it can't be read.
    fn at(&self, name: &str) -> Result<usize, String> {
        let columns = &self.table.columns;
        let found = columns.iter().position(|c| c.name == name).or_else(|| columns.iter().position(|c| c.name.eq_ignore_ascii_case(name)));
        found.ok_or_else(|| {
            if self.not_here.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                format!("the formula didn't say it reads {name} of other rows: name it in quotes, rows(…).total(\"{name}\"), not built up as it runs")
            } else {
                format!("the rows have no column {name}{}", check::did_you_mean(name, columns.iter().map(|c| c.name.as_str()).chain(self.not_here.iter().map(String::as_str))))
            }
        })
    }

    /// A row's number as the formula on that row reads it: a blank in a column that adds up is none of it.
    fn number(&self, column: usize, row: usize) -> Option<f64> {
        let c = &self.table.columns[column];
        match &c.values {
            ColumnValues::Number(v) => v[row].or_else(|| (c.rule == Some(FieldRule::AddsUp) && !self.worked.contains(&c.name)).then_some(0.0)),
            ColumnValues::Text(_) => None,
        }
    }

    fn value(&self, column: usize, row: usize) -> ScriptValue {
        match &self.table.columns[column].values {
            ColumnValues::Number(_) => self.number(column, row).map_or(ScriptValue::None, ScriptValue::Number),
            ColumnValues::Text(v) => v[row].clone().filter(|w| !w.is_empty()).map_or(ScriptValue::None, ScriptValue::Text),
        }
    }

    /// A column as numbers that go in its order, NaN where it's blank: words by their places among its words, 2 before 10.
    fn ranked(&self, column: usize) -> (Vec<f64>, Option<Arc<Vec<String>>>) {
        match &self.table.columns[column].values {
            ColumnValues::Number(v) => ((0..v.len()).map(|r| self.number(column, r).map_or(f64::NAN, |x| x + 0.0)).collect(), None),
            ColumnValues::Text(v) => {
                let word = |r: usize| v[r].as_deref().filter(|w| !w.is_empty());
                let mut words: Vec<&str> = (0..v.len()).filter_map(word).collect::<std::collections::HashSet<_>>().into_iter().collect();
                words.sort_by(|a, b| natural(a, b).then_with(|| a.cmp(b)));
                let at: HashMap<&str, usize> = words.iter().enumerate().map(|(i, w)| (*w, i)).collect();
                ((0..v.len()).map(|r| word(r).map_or(f64::NAN, |w| at[w] as f64)).collect(), Some(Arc::new(words.iter().map(|w| w.to_string()).collect())))
            }
        }
    }

    /// Which rows a filter keeps.
    fn kept_by(&self, when: &BTreeMap<String, String>) -> Result<Vec<bool>, String> {
        let mut keep = vec![true; self.order.len()];
        for (name, list) in when {
            match &self.table.columns[self.at(name)?].values {
                ColumnValues::Number(v) => v.iter().zip(&mut keep).filter(|(_, k)| **k).for_each(|(x, k)| *k = list_fits(list, x.map(AttrValue::Number).as_ref())),
                ColumnValues::Text(v) => {
                    // Each word tried once: a column has few.
                    let mut tried: HashMap<&str, bool> = HashMap::new();
                    for (w, k) in v.iter().zip(&mut keep) {
                        let w = w.as_deref().unwrap_or("");
                        *k &= *tried.entry(w).or_insert_with(|| list_fits(list, (!w.is_empty()).then(|| AttrValue::Text(w.to_string())).as_ref()));
                    }
                }
            }
        }
        Ok(keep)
    }

    fn groups(&self, kept: &mut Kept, within: &[usize]) -> Arc<Groups> {
        if let Some(g) = kept.groups.get(within) {
            return g.clone();
        }
        let n = self.order.len();
        let mut groups = Groups { of: vec![0; n], at: HashMap::new() };
        if within.is_empty() {
            groups.at.insert(Vec::new(), 0);
        } else {
            for r in 0..n {
                let words: Option<Vec<String>> = within.iter().map(|&c| cell(&self.table.columns[c].values, r)).collect();
                groups.of[r] = words.map_or(NO_GROUP, |w| {
                    let next = groups.at.len() as u32;
                    *groups.at.entry(w).or_insert(next)
                });
            }
        }
        let groups = Arc::new(groups);
        kept.groups.insert(within.to_vec(), groups.clone());
        groups
    }

    /// The rows a filter keeps, a group of `within` after another, each in the order asked for; made the first time it's
    /// asked for.
    fn arranged(&self, within: &[usize], filter: &str, by: &str) -> Result<Arc<Arranged>, String> {
        let key = format!("{within:?}\u{1}{filter}\u{1}{by}");
        if let Some(a) = self.kept.read().expect("rows kept").arranged.get(&key) {
            return Ok(a.clone());
        }
        // Made with the lock held: rows are worked on every core, and each would make its own otherwise.
        let mut kept = self.kept.write().expect("rows kept");
        if let Some(a) = kept.arranged.get(&key) {
            return Ok(a.clone());
        }
        let n = self.order.len();
        if kept.read + n > READ.max(n) {
            return Err(format!("stopped after {} different ways of picking rows: where= differs on nearly every row, and each reads the whole table. Pick rows with the same words with within=", kept.arranged.len().max(READ / n.max(1))));
        }
        let keep = self.kept_by(&filter_from_words(filter)?)?;
        let mut order = self.order.clone();
        if !by.trim().is_empty() {
            let (column, down) = match self.at(by.trim()) {
                Ok(c) => (c, false),
                Err(whole) => match order_named(by) {
                    (name, Some(down)) => (self.at(name)?, down),
                    (_, None) => return Err(whole),
                },
            };
            let (at, _) = self.ranked(column);
            // Equal ones stay in the table's own order, and blanks go last, either way.
            order.sort_by(|&a, &b| {
                let (x, y) = (at[a as usize], at[b as usize]);
                match (x.is_nan(), y.is_nan()) {
                    (false, false) => if down { y.total_cmp(&x) } else { x.total_cmp(&y) },
                    (a, b) => if a == b { Ordering::Equal } else { a.cmp(&b) },
                }
            });
        }
        let groups = self.groups(&mut kept, within);
        let mut spans = vec![(0u32, 0u32); groups.at.len()];
        for &r in &order {
            if let Some(s) = spans.get_mut(groups.of[r as usize] as usize) {
                s.1 += u32::from(keep[r as usize]);
            }
        }
        let mut from = 0;
        for s in &mut spans {
            (s.0, s.1, from) = (from, from, from + s.1);
        }
        let (mut rows, mut place) = (vec![0u32; from as usize], vec![0u32; n]);
        for &r in &order {
            let row = r as usize;
            let Some(s) = spans.get_mut(groups.of[row] as usize) else { continue };
            place[row] = s.1;
            if keep[row] {
                rows[s.1 as usize] = r;
                place[row] |= PICKED;
                s.1 += 1;
            }
        }
        // Its places, its rows, and a tree of a column or two over them.
        let size = n + 9 * rows.len();
        if kept.held + size > HELD {
            kept.arranged.clear();
            kept.held = 0;
        }
        kept.held += size;
        kept.read += n;
        let made = Arc::new(Arranged { groups, rows, spans, place, trees: RwLock::default() });
        kept.arranged.insert(key, made.clone());
        Ok(made)
    }
}

impl Arranged {
    fn tree(&self, sets: &RowSets, reading: Reading) -> Arc<Tree> {
        let held = |trees: &[(Reading, Arc<Tree>)]| trees.iter().find(|(r, _)| *r == reading).map(|(_, t)| t.clone());
        if let Some(t) = held(&self.trees.read().expect("trees")) {
            return t;
        }
        let mut trees = self.trees.write().expect("trees");
        if let Some(t) = held(&trees) {
            return t;
        }
        let over = |leaf: &dyn Fn(usize) -> [f64; 2]| self.rows.iter().map(|&r| leaf(r as usize)).collect::<Vec<_>>();
        let tree = match reading {
            Reading::Sum(c) => Tree::new(over(&|r| sets.number(c, r).map_or([0.0; 2], |x| [x, 1.0])), true, None),
            Reading::Weighted(c, w) => Tree::new(over(&|r| sets.number(c, r).zip(sets.number(w, r)).map_or([0.0; 2], |(x, w)| [w * x, w])), true, None),
            Reading::Ends(c) => {
                let (at, words) = sets.ranked(c);
                Tree::new(over(&|r| if at[r].is_nan() { [f64::NEG_INFINITY; 2] } else { [at[r], -at[r]] }), false, words)
            }
        };
        let tree = Arc::new(tree);
        trees.push((reading, tree.clone()));
        tree
    }
}

/// Some rows picked by `rows(…)`: a run of them in order.
#[derive(ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct Picked {
    #[allocative(skip)]
    sets: Arc<RowSets>,
    #[allocative(skip)]
    arranged: Arc<Arranged>,
    from: usize,
    to: usize,
    /// This row's place among them, none where it isn't one; an error where there's no one row to have a place.
    #[allocative(skip)]
    place: Result<Option<usize>, &'static str>,
    /// How they were picked, in words, kept only where it's shown.
    words: String,
    #[allocative(skip)]
    log: Option<Log>,
}
starlark_simple_value!(Picked);

impl fmt::Debug for Picked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for Picked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.to - self.from;
        write!(f, "{n} row{}", if n == 1 { "" } else { "s" })
    }
}

#[starlark_value(type = "rows")]
impl<'v> StarlarkValue<'v> for Picked {
    fn get_methods() -> Option<&'static starlark::environment::Methods> {
        starlark::methods_static!(PICKED_METHODS = picked_methods);
        Some(PICKED_METHODS.methods())
    }
}

impl Picked {
    fn column(&self, name: &str) -> anyhow::Result<usize> {
        self.sets.at(name).map_err(anyhow::Error::msg)
    }

    fn numbers(&self, name: &str, what: &str) -> anyhow::Result<usize> {
        let c = self.column(name)?;
        if matches!(self.sets.table.columns[c].values, ColumnValues::Text(_)) {
            anyhow::bail!("{name} holds words, and {what} reads numbers: most, least, first and last read words");
        }
        Ok(c)
    }

    /// What was read, shown where the formula is traced.
    fn give<'v>(&self, what: &str, value: ScriptValue, heap: Heap<'v>) -> Value<'v> {
        if self.log.is_some() {
            note(&self.log, Event::Read { what: format!("{} ({self}): {what}", self.words), value: value.clone() });
        }
        to_starlark(&value, heap)
    }

    fn total(&self, name: &str) -> anyhow::Result<f64> {
        let c = self.numbers(name, "total")?;
        Ok(self.arranged.tree(&self.sets, Reading::Sum(c)).over(self.from, self.to)[0])
    }

    fn average(&self, name: &str, by: Option<&str>) -> anyhow::Result<Option<f64>> {
        let c = self.numbers(name, "average")?;
        let reading = match by {
            None => Reading::Sum(c),
            Some(by) => Reading::Weighted(c, self.numbers(by, "a weight")?),
        };
        let [sum, all] = self.arranged.tree(&self.sets, reading).over(self.from, self.to);
        Ok((all != 0.0).then_some(sum / all))
    }

    /// The most of a column over these rows, or the least.
    fn end(&self, name: &str, most: bool) -> anyhow::Result<ScriptValue> {
        let tree = self.arranged.tree(&self.sets, Reading::Ends(self.column(name)?));
        let [high, low] = tree.over(self.from, self.to);
        let x = if most { high } else { -low };
        Ok(match &tree.words {
            _ if !x.is_finite() => ScriptValue::None,
            Some(w) => ScriptValue::Text(w[x as usize].clone()),
            None => ScriptValue::Number(x),
        })
    }

    fn of_row(&self, name: &str, last: bool) -> anyhow::Result<ScriptValue> {
        let c = self.column(name)?;
        let at = if last { self.to.checked_sub(1) } else { Some(self.from) };
        Ok(at.filter(|_| self.from < self.to).map_or(ScriptValue::None, |i| self.sets.value(c, self.arranged.rows[i] as usize)))
    }
}

/// What's read of the rows picked. Of no rows at all, a total and a count are 0 and the rest are None.
#[starlark_module]
fn picked_methods(builder: &mut MethodsBuilder) {
    /// A column added up, a blank adding nothing.
    fn total<'v>(this: &Picked, #[starlark(require = pos)] column: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let x = this.total(column)?;
        Ok(this.give(&format!("total {column}"), ScriptValue::Number(x), heap))
    }

    /// A column averaged, by another's numbers where `by=` names one, rows blank in either left out.
    fn average<'v>(this: &Picked, #[starlark(require = pos)] column: &str, #[starlark(require = named, default = NoneOr::None)] by: NoneOr<&str>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let by = by.into_option();
        let x = this.average(column, by)?;
        let weight = by.map_or(String::new(), |w| format!(" by {w}"));
        Ok(this.give(&format!("average {column}{weight}"), x.map_or(ScriptValue::None, ScriptValue::Number), heap))
    }

    /// The largest number, or the last word in order: a date, the latest.
    fn most<'v>(this: &Picked, #[starlark(require = pos)] column: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let x = this.end(column, true)?;
        Ok(this.give(&format!("most {column}"), x, heap))
    }

    /// The smallest number, or the first word in order: a date, the earliest.
    fn least<'v>(this: &Picked, #[starlark(require = pos)] column: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let x = this.end(column, false)?;
        Ok(this.give(&format!("least {column}"), x, heap))
    }

    /// A column on the first of them.
    fn first<'v>(this: &Picked, #[starlark(require = pos)] column: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let x = this.of_row(column, false)?;
        Ok(this.give(&format!("first {column}"), x, heap))
    }

    /// A column on the last of them.
    fn last<'v>(this: &Picked, #[starlark(require = pos)] column: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let x = this.of_row(column, true)?;
        Ok(this.give(&format!("last {column}"), x, heap))
    }

    /// How many there are.
    fn count<'v>(this: &Picked, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(this.give("count", ScriptValue::Number((this.to - this.from) as f64), heap))
    }

    /// This row's place among them in their order, from 1; None where it isn't one of them.
    fn place<'v>(this: &Picked, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let at = this.place.map_err(anyhow::Error::msg)?;
        Ok(this.give("this row's place", at.map_or(ScriptValue::None, |p| ScriptValue::Number(p as f64)), heap))
    }
}

/// A count of rows, a whole number not below 0: a parameter's comes as 4.0.
fn how_many(what: &str, v: NoneOr<Value<'_>>) -> anyhow::Result<Option<usize>> {
    let NoneOr::Other(v) = v else { return Ok(None) };
    let x = v.unpack_i32().map(f64::from).or_else(|| v.downcast_ref::<starlark::values::float::StarlarkFloat>().map(|x| x.0));
    match x {
        Some(x) if x >= 0.0 && x.fract() == 0.0 && x < 1e9 => Ok(Some(x as usize)),
        _ => anyhow::bail!("{what}= is how many rows, a whole number, not {}", v.to_repr()),
    }
}

const ONE_ROW: &str = "upto, last, next and place are from one row, and this is a group of them: say what the column shows on a group (the last row, added up, or nothing)";

/// Asked for by `rows(…)`, read from what was typed.
struct Asked<'a> {
    of: Option<&'a str>,
    within: Vec<String>,
    filter: &'a str,
    by: &'a str,
    upto: bool,
    last: Option<usize>,
    next: Option<usize>,
}

impl Asked<'_> {
    /// How they were picked, as the trace says it: `strip 1, ash <18, by margin down, up to this row`.
    fn words(&self, within: &[String]) -> String {
        let mut words: Vec<String> = self.of.iter().map(|n| format!("of {n}")).collect();
        words.extend(self.within.iter().zip(within).map(|(l, w)| format!("{l} {w}")));
        if let Ok(when) = filter_from_words(self.filter)
            && !when.is_empty()
        {
            words.push(filter_words(&when));
        }
        if !self.by.is_empty() {
            words.push(format!("by {}", self.by));
        }
        match (self.upto, self.last, self.next) {
            (true, _, None) => words.push("up to this row".into()),
            (true, _, Some(n)) => words.push(format!("up to this row and the next {n}")),
            (false, Some(k), None) => words.push(format!("the last {k}")),
            (false, Some(k), Some(n)) => words.push(format!("the last {k} and the next {n}")),
            (false, None, Some(n)) => words.push(format!("the next {n}")),
            (false, None, None) => {}
        }
        if words.is_empty() { "every row".into() } else { format!("rows {}", words.join(", ")) }
    }

    /// The rows asked for, from where the formula is.
    fn pick(&self, own: &Arc<RowSets>, here: &Here, lookups: &crate::Lookups, log: Option<Log>) -> Result<Picked, String> {
        let here = &own.whole(here);
        let stepped = self.upto || self.last.is_some() || self.next.is_some();
        if self.upto && self.last.is_some() {
            return Err("upto=True is every row so far and last= only so many of them: give one".into());
        }
        let sets = match self.of {
            None => own.clone(),
            Some(_) if stepped => return Err("upto, last and next step from this row along its own table, so they can't be asked of another (of=)".into()),
            Some(name) => match lookups.named(name) {
                Some((_, LookedUp::Rows(t))) => t.sets(),
                Some(_) => return Err(format!("{name} is a parameter table, whose rows are rules: read it with lookup(\"{name}\", …)")),
                None => return Err(format!("no table named {name} is read here: name it in quotes, rows(of=\"{name}\"), and save, so it's found by name")),
            },
        };
        let columns = |sets: &RowSets| self.within.iter().map(|w| sets.at(w)).collect::<Result<Vec<usize>, String>>();
        let mut within = columns(&sets)?;
        let mine = if self.of.is_some() { columns(own).map_err(|e| format!("within= is what this row and the others share: {e}"))? } else { within.clone() };
        // This row's own words on them, or those every row of the group shares.
        let word = |c: usize, r: u32| cell(&own.table.columns[c].values, r as usize);
        let mut words = Vec::with_capacity(mine.len());
        for (&c, level) in mine.iter().zip(&self.within) {
            let w = match here {
                Here::Row(r) => word(c, *r).ok_or_else(|| format!("this row has no {level}, so no rows are within it"))?,
                Here::Group(rows) => {
                    let first = rows.first().and_then(|&r| word(c, r));
                    first.filter(|w| rows.iter().all(|&r| word(c, r).as_ref() == Some(w))).ok_or_else(|| format!("these rows aren't all in one {level}"))?
                }
            };
            words.push(w);
        }
        let said = if log.is_some() { self.words(&words) } else { String::new() };
        // In the columns' own order, so the same levels named either way round are the same groups.
        let mut pairs: Vec<(usize, String)> = within.drain(..).zip(words).collect();
        pairs.sort();
        pairs.dedup_by(|a, b| a.0 == b.0);
        let (within, words): (Vec<usize>, Vec<String>) = pairs.into_iter().unzip();
        let arranged = sets.arranged(&within, self.filter, self.by)?;
        let (start, end) = arranged.groups.at.get(&words).map_or((0, 0), |&g| arranged.spans[g as usize]);
        let (start, end) = (start as usize, end as usize);
        let (mut from, mut to) = (start, end);
        let place = match here {
            _ if self.of.is_some() => Err("place is this row's among its own table's rows, so it can't be asked of another (of=)"),
            Here::Group(_) => Err(ONE_ROW),
            Here::Row(r) => {
                let at = arranged.place[*r as usize];
                let (before, picked) = ((at & !PICKED) as usize, at & PICKED != 0);
                if stepped {
                    let so_far = before + usize::from(picked);
                    from = if self.upto { start } else { self.last.map_or(so_far, |k| so_far.saturating_sub(k).max(start)) };
                    to = self.next.map_or(so_far, |k| (so_far + k).min(end));
                }
                Ok(picked.then_some(before - start + 1))
            }
        };
        if stepped && matches!(here, Here::Group(_)) {
            return Err(ONE_ROW.into());
        }
        Ok(Picked { sets, arranged, from, to, place, words: said, log })
    }
}

pub(crate) use globals::rows_globals;

/// `rows(…)` itself. It has an argument for each way of picking rows, most of them left out, and the macro that makes it
/// passes no `allow` on, so it's in a module that has one.
#[allow(clippy::too_many_arguments)]
mod globals {
    use super::*;

    #[starlark_module]
    pub(crate) fn rows_globals(builder: &mut GlobalsBuilder) {
        /// Other rows of the table, or of another (`of=`): `rows(by="margin down", upto=True).total("margin")`. `within=` a
        /// column or a list of them, those with this row's words in it; `where=` a filter in the tables' words; `by=` an
        /// order, `"ash up"`, else the table's own; `upto=True` every row so far, this one too; `last=` so many back, this
        /// one included; `next=` so many after it.
        fn rows<'v>(
            #[starlark(require = named, default = NoneOr::None)] of: NoneOr<&str>,
            #[starlark(require = named, default = NoneOr::None)] within: NoneOr<Value<'v>>,
            #[starlark(require = named, default = NoneOr::None)] r#where: NoneOr<&str>,
            #[starlark(require = named, default = NoneOr::None)] by: NoneOr<&str>,
            #[starlark(require = named, default = false)] upto: bool,
            #[starlark(require = named, default = NoneOr::None)] last: NoneOr<Value<'v>>,
            #[starlark(require = named, default = NoneOr::None)] next: NoneOr<Value<'v>>,
            eval: &mut Evaluator<'v, '_, '_>,
        ) -> anyhow::Result<Picked> {
            use starlark::values::UnpackValue;
            let run = lookups_of(eval).ok_or_else(|| anyhow::anyhow!("rows reads a table's rows from a calculated column's formula"))?;
            let here = run.rows.borrow();
            let Some((own, here)) = here.as_ref() else {
                anyhow::bail!("rows reads a table's rows from a calculated column's formula: this one isn't worked out on a table's rows");
            };
            let within = match within {
                NoneOr::None => Vec::new(),
                NoneOr::Other(v) => match (v.unpack_str(), UnpackList::<String>::unpack_value(v)) {
                    (Some(w), _) => vec![w.to_string()],
                    (None, Ok(Some(l))) => l.items,
                    _ => anyhow::bail!("within= names a column, or a list of them, in quotes, not {}", v.to_repr()),
                },
            };
            let asked = Asked { of: of.into_option(), within, filter: r#where.into_option().unwrap_or(""), by: by.into_option().unwrap_or(""), upto, last: how_many("last", last)?, next: how_many("next", next)? };
            asked.pick(own, here, &run.lookups, run.log.clone()).map_err(anyhow::Error::msg)
        }
    }
}
