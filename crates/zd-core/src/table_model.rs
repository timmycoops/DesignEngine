//! A table's nodes and fields (decision 0111, workstream 1, the Build Plan's "Nodes and fields plan"): the table's own
//! levels with their positions in order, a node's name and key, one rule a field for how it splits and adds, the basis
//! of a tonnage or quality, fraction sets for washability, the nodes above, below and along the strip, and the
//! conversion of a table saved before any of this.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use crate::fields::AddUp;

use crate::{ColumnKind, ColumnValues, Table, TableColumn};

/// What a field's total shows where it's the same for all of a node (decision 3): a process, a dip, a cycle time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SameTotal {
    /// The largest of the group (a threshold: the strictest of a group's plies).
    Largest,
    /// The smallest (the ash cut-off).
    Smallest,
    /// The words listed (`Dragline; Poststrip`).
    Words,
    /// No total.
    #[default]
    Nothing,
}

/// What a weighted field is weighted by (decision 4): a field that adds up, times a factor on each node where one is
/// named, so volume × RD is tonnes without a tonnes column for every basis. Each name is beside the field (in its
/// folders) unless it holds a `\`; one that isn't beside is looked for by its full name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeightBy {
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<String>,
}

impl WeightBy {
    pub fn field(field: &str) -> Self {
        WeightBy { field: field.to_string(), times: None }
    }

    pub fn times(field: &str, times: &str) -> Self {
        WeightBy { field: field.to_string(), times: Some(times.to_string()) }
    }
}

/// How a field splits and adds (decision 3): one rule a field, written or calculated, used by totals, reports and later
/// by moves and the scheduler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RuleFile", into = "RuleFile")]
pub enum FieldRule {
    /// Tonnes, BCM, metres, hours: summed, and split in proportion.
    AddsUp,
    /// A quality or a density, averaged by its weight.
    WeightedBy(WeightBy),
    /// The same for all of a node: unchanged on a part of it; a total shows what [`SameTotal`] says.
    Same(SameTotal),
    /// Worked out again from the totals: the sum of `of` over the sum of `per` (a strip ratio, a yield), never averaged.
    Ratio { of: String, per: String },
    /// Worked out again by its formula on the group's own inputs, each added up by its rule (a calculated column).
    FromInputs,
    /// Weighted as [`FieldRule::WeightedBy`], but not linear (CSN, fluidity, HGI): marked approximate wherever shown.
    Approximate(WeightBy),
}

impl FieldRule {
    /// The weight of a weighted or approximate field.
    pub fn weight(&self) -> Option<&WeightBy> {
        match self {
            FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => Some(w),
            _ => None,
        }
    }

    /// The rule in a planner's words.
    pub fn words(&self) -> String {
        let weight = |w: &WeightBy| match &w.times {
            Some(t) => format!("{} × {t}", w.field),
            None => w.field.clone(),
        };
        match self {
            FieldRule::AddsUp => "adds up".into(),
            FieldRule::WeightedBy(w) => format!("weighted by {}", weight(w)),
            FieldRule::Same(SameTotal::Largest) => "same for all of it, the largest shown".into(),
            FieldRule::Same(SameTotal::Smallest) => "same for all of it, the smallest shown".into(),
            FieldRule::Same(SameTotal::Words) => "same for all of it, the words listed".into(),
            FieldRule::Same(SameTotal::Nothing) => "same for all of it".into(),
            FieldRule::Ratio { of, per } => format!("worked out again, {of} over {per}"),
            FieldRule::FromInputs => "worked out again from its inputs".into(),
            FieldRule::Approximate(w) => format!("approximate, weighted by {}", weight(w)),
        }
    }
}

/// Today's column engine's rule as a table field's (decision 9): the engine keeps its own until workstream 5.
impl From<AddUp> for FieldRule {
    fn from(a: AddUp) -> Self {
        match a {
            AddUp::Sum => FieldRule::AddsUp,
            AddUp::Volume => FieldRule::WeightedBy(WeightBy::field("volume")),
            AddUp::Mass { density } => FieldRule::WeightedBy(WeightBy::times("volume", &density)),
            AddUp::Max => FieldRule::Same(SameTotal::Largest),
            AddUp::Min => FieldRule::Same(SameTotal::Smallest),
            AddUp::Ratio { of, per } => FieldRule::Ratio { of, per },
        }
    }
}

impl From<&AddUp> for FieldRule {
    fn from(a: &AddUp) -> Self {
        a.clone().into()
    }
}

/// A rule as the project file and the bridge hold it, `by` naming it. Today's names are read too, so a table saved
/// before reads as the same rule (decision 10): `volume` and `mass` are weighted by the volume, `max` and `min` the same
/// for all of it, a calculated column's `weighted_by` names its `column`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
enum RuleFile {
    Sum,
    WeightedBy {
        #[serde(alias = "column")]
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        times: Option<String>,
    },
    Same {
        #[serde(default)]
        total: SameTotal,
    },
    Ratio {
        of: String,
        per: String,
    },
    FromInputs,
    Approximate {
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        times: Option<String>,
    },
    Volume,
    Mass {
        density: String,
    },
    Max,
    Min,
}

impl From<RuleFile> for FieldRule {
    fn from(r: RuleFile) -> Self {
        match r {
            RuleFile::Sum => FieldRule::AddsUp,
            RuleFile::WeightedBy { field, times } => FieldRule::WeightedBy(WeightBy { field, times }),
            RuleFile::Same { total } => FieldRule::Same(total),
            RuleFile::Ratio { of, per } => FieldRule::Ratio { of, per },
            RuleFile::FromInputs => FieldRule::FromInputs,
            RuleFile::Approximate { field, times } => FieldRule::Approximate(WeightBy { field, times }),
            RuleFile::Volume => AddUp::Volume.into(),
            RuleFile::Mass { density } => AddUp::Mass { density }.into(),
            RuleFile::Max => FieldRule::Same(SameTotal::Largest),
            RuleFile::Min => FieldRule::Same(SameTotal::Smallest),
        }
    }
}

impl From<FieldRule> for RuleFile {
    fn from(r: FieldRule) -> Self {
        match r {
            FieldRule::AddsUp => RuleFile::Sum,
            FieldRule::WeightedBy(WeightBy { field, times }) => RuleFile::WeightedBy { field, times },
            FieldRule::Same(total) => RuleFile::Same { total },
            FieldRule::Ratio { of, per } => RuleFile::Ratio { of, per },
            FieldRule::FromInputs => RuleFile::FromInputs,
            FieldRule::Approximate(WeightBy { field, times }) => RuleFile::Approximate { field, times },
        }
    }
}

/// The basis a tonnage or a quality is on (decision 5), so the blender converts rather than assumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    InSitu,
    AirDried,
    AsReceived,
    Dry,
}

impl Basis {
    pub fn words(&self) -> &'static str {
        match self {
            Basis::InSitu => "in situ",
            Basis::AirDried => "air dried",
            Basis::AsReceived => "as received",
            Basis::Dry => "dry",
        }
    }
}

/// One of a table's levels (decision 1): its name, the column holding each node's word for it, and its positions in
/// order, edited in one place. A Fixed level's positions are the record (decision 0119): a word a row brings that isn't
/// on them is never added, only said ([`Table::off_lists`]); an Open one takes it at the end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableLevel {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fixed: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl TableLevel {
    pub fn new(name: &str) -> Self {
        TableLevel { name: name.to_string(), positions: Vec::new(), fixed: false }
    }

    /// A Fixed level with these positions, in order.
    pub fn fixed(name: &str, positions: &[&str]) -> Self {
        TableLevel { name: name.to_string(), positions: positions.iter().map(|p| p.to_string()).collect(), fixed: true }
    }
}

/// Words a row brings for a Fixed level that aren't on its list (decision 0119): the level, the word ("" for none) and
/// the rows that hold it, counted from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OffList {
    pub level: String,
    pub word: String,
    pub rows: Vec<usize>,
}

/// The longest range a typed list expands, so a slip (`1-100000`) is refused, not made.
const RANGE_MOST: u64 = 10_000;

/// A level's positions as typed (decision 0119): words set off by commas, semicolons, tabs or lines (a column pasted
/// from Excel), each trimmed, blanks skipped; `1-20` or `B01-B12` (or `B01-12`) a range, up or down, keeping the first's
/// zero padding. A hyphen between words that aren't a prefix and a number (`U-L`) is part of the word. Refused where a
/// word comes twice, naming it, or a range is longer than 10,000.
pub fn positions_from_text(text: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split([',', ';', '\t', '\n', '\r']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let words = match range_of(part) {
            Some(r) => r?,
            None => vec![part.to_string()],
        };
        for w in words {
            if out.contains(&w) {
                return Err(format!("{w} is listed twice"));
            }
            out.push(w);
        }
    }
    Ok(out)
}

/// A word split into its prefix and the number at its end: `B01` is `("B", "01")`.
fn number_end(w: &str) -> Option<(&str, &str)> {
    let digits = w.len() - w.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| w.split_at(w.len() - digits))
}

/// `B01-B12` as its words, where the part is a range; `None` where it's a word with a hyphen in it.
fn range_of(part: &str) -> Option<Result<Vec<String>, String>> {
    let (a, b) = part.split_once('-')?;
    let (a, b) = (a.trim(), b.trim());
    let (prefix, from) = number_end(a)?;
    let (other, to) = number_end(b)?;
    if !(other.is_empty() || other == prefix) {
        return None;
    }
    let (Ok(x), Ok(y)) = (from.parse::<u64>(), to.parse::<u64>()) else { return None };
    if x.abs_diff(y) >= RANGE_MOST {
        return Some(Err(format!("{part} is {} positions: a range is at most {RANGE_MOST}", x.abs_diff(y) + 1)));
    }
    let width = if from.len() > 1 && from.starts_with('0') { from.len() } else { 0 };
    let word = |n: u64| format!("{prefix}{n:0width$}");
    Some(Ok(if x <= y { (x..=y).map(word).collect() } else { (y..=x).rev().map(word).collect() }))
}

/// A level's positions written as [`positions_from_text`] reads them (decision 0119, workstream 3): three or more in a
/// run, one prefix counting up or down by one, as a range (`B01-B12`, `S5-S3`), the rest as words, set off by `, `. Read
/// back it gives the same list; where a range wouldn't (a prefix with a hyphen in it), the words are written one by one.
pub fn positions_words(positions: &[String]) -> String {
    let plain = positions.join(", ");
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < positions.len() {
        let run = run_from(positions, i);
        if run >= 3 {
            parts.push(format!("{}-{}", positions[i], positions[i + run - 1]));
            i += run;
        } else {
            parts.push(positions[i].clone());
            i += 1;
        }
    }
    let ranged = parts.join(", ");
    if positions_from_text(&ranged).ok().as_deref() == Some(positions) { ranged } else { plain }
}

/// How many positions from `at` run on as one range would write them: one prefix, counting by one, padded as the first.
fn run_from(positions: &[String], at: usize) -> usize {
    let Some((prefix, from)) = number_end(&positions[at]) else { return 1 };
    let Ok(first) = from.parse::<u64>() else { return 1 };
    if prefix.contains('-') {
        return 1;
    }
    let width = if from.len() > 1 && from.starts_with('0') { from.len() } else { 0 };
    let next = |k: usize, step: i64| first.checked_add_signed(step * k as i64).map(|n| format!("{prefix}{n:0width$}"));
    let step = if positions.get(at + 1) == next(1, 1).as_ref() { 1 } else { -1 };
    let mut k = 1;
    while at + k < positions.len() && next(k, step).as_ref() == Some(&positions[at + k]) {
        k += 1;
    }
    k
}

/// A fraction set (decision 6): washability as tonnes and quality mass at each density fraction, on the table's own cut
/// points, F1.30 then 1.30-1.40 and so on to S2.00. Each fraction's tonnes add up and its qualities are weighted by them,
/// so two blocks' fractions combine fraction by fraction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FractionSet {
    pub name: String,
    /// The densities the fractions are cut at, lightest first.
    pub cuts: Vec<f64>,
    /// The qualities each fraction carries (ash, CV, sulphur).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub qualities: Vec<String>,
}

impl FractionSet {
    /// Whether it holds together: a name, a cut at least, cuts rising, qualities named once and none called tonnes.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.contains('\\') {
            return Err("a fraction set needs a name without a \\".into());
        }
        if self.cuts.is_empty() {
            return Err(format!("the fraction set {} has no density cuts", self.name));
        }
        if self.cuts.iter().any(|c| !c.is_finite() || *c <= 0.0) || self.cuts.windows(2).any(|w| w[1] <= w[0]) {
            return Err(format!("the fraction set {}'s cuts must be densities rising from the lightest", self.name));
        }
        for (i, q) in self.qualities.iter().enumerate() {
            if q.trim().is_empty() || q.contains('\\') || q.eq_ignore_ascii_case("tonnes") || self.qualities[..i].iter().any(|r| r.eq_ignore_ascii_case(q)) {
                return Err(format!("the fraction set {}'s quality {q:?} can't be used", self.name));
            }
        }
        Ok(())
    }

    /// Its fractions' labels, lightest first: F1.30, 1.30-1.40 … S2.00.
    pub fn fractions(&self) -> Vec<String> {
        let mut out = vec![format!("F{:.2}", self.cuts[0])];
        out.extend(self.cuts.windows(2).map(|w| format!("{:.2}-{:.2}", w[0], w[1])));
        out.push(format!("S{:.2}", self.cuts[self.cuts.len() - 1]));
        out
    }

    /// Its columns, empty, `rows` long: for each fraction its tonnes (adding up) and each quality weighted by them.
    pub fn columns(&self, rows: usize, basis: Option<Basis>) -> Vec<TableColumn> {
        let mut out = Vec::new();
        for f in self.fractions() {
            let mut tonnes = TableColumn::adding(&format!("{}\\{f}\\tonnes", self.name), "t", FieldRule::AddsUp, vec![None; rows]);
            tonnes.basis = basis;
            out.push(tonnes);
            for q in &self.qualities {
                let mut c = TableColumn::adding(&format!("{}\\{f}\\{q}", self.name), "%", FieldRule::WeightedBy(WeightBy::field("tonnes")), vec![None; rows]);
                c.basis = basis;
                out.push(c);
            }
        }
        out
    }
}

/// Natural order: runs of digits compared as numbers, so 2 comes before 10 and B2 before B10.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let (mut m, mut n) = (String::new(), String::new());
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    m.push(c);
                    x.next();
                }
                while let Some(c) = y.peek().copied().filter(char::is_ascii_digit) {
                    n.push(c);
                    y.next();
                }
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(p), Some(q)) => {
                let order = p.to_ascii_lowercase().cmp(&q.to_ascii_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Where a bench sorts, top down: above the levels first, then the numbers highest first, then below them, then none.
pub fn bench_place(n: &str) -> (u8, f64) {
    if n.is_empty() {
        (3, 0.0)
    } else if let Ok(rl) = n.parse::<f64>() {
        (1, -rl)
    } else if let Some(rl) = n.strip_prefix("above ").and_then(|r| r.parse::<f64>().ok()) {
        (0, -rl)
    } else if let Some(rl) = n.strip_prefix("below ").and_then(|r| r.parse::<f64>().ok()) {
        (2, -rl)
    } else {
        (2, 0.0)
    }
}

/// Values of a level in the order a table first lists them: a seam as the run wrote it (the stack's order, top down), a
/// bench top down by its RL, any other level in natural order (B2 before B10). Empty values left out.
pub fn in_level_order(level: &str, mut values: Vec<String>) -> Vec<String> {
    values.retain(|v| !v.is_empty());
    if is_seam_level(level) {
        return values;
    }
    if level.eq_ignore_ascii_case("bench") {
        values.sort_by(|a, b| {
            let (x, y) = (bench_place(a), bench_place(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
        });
    } else {
        values.sort_by(|a, b| natural(a, b));
    }
    values
}

/// Whether a level is the seam one: what columns stack under.
pub fn is_seam_level(level: &str) -> bool {
    level.eq_ignore_ascii_case("seam") || level.eq_ignore_ascii_case("horizon")
}

/// The nodes next to one (decision 7), as rows of the table: above and below in its column, the next and the one before
/// along the strip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Neighbours {
    pub above: Option<usize>,
    pub below: Option<usize>,
    pub next: Option<usize>,
    pub before: Option<usize>,
}

/// What changed between two versions of a table's nodes, by key (decision 2): a node renamed or cut again is removed and
/// added, never matched to another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NodeChanges {
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// What setting a table's levels did (decision 0118): positions not listed added at the end (level, word), and the
/// levels whose words column was made, empty, because the table had none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelsSet {
    pub added: Vec<(String, String)>,
    pub made: Vec<String>,
}

/// The guess a table saved before made of its levels: its words columns outside any folder, but the case it's of and any
/// a person entered (a comment is no level).
pub fn guessed_levels(table: &Table) -> Vec<String> {
    // A table built from its inputs with no reserves dataflow (decision 0117) has the levels it's given, never a guess:
    // every words field it reads would be one.
    if !table.inputs.is_empty() && !table.has_setup() {
        return Vec::new();
    }
    table
        .columns
        .iter()
        .filter(|c| !c.name.contains('\\') && !c.name.eq_ignore_ascii_case("case") && !c.name.eq_ignore_ascii_case("name") && c.name != crate::INPUT_COLUMN && c.kind.is_written() && matches!(c.values, ColumnValues::Text(_)))
        .map(|c| c.name.clone())
        .collect()
}

impl Table {
    /// The table's levels, top down: its own (decision 1), else the guess a table saved before makes.
    pub fn level_names(&self) -> Vec<String> {
        if self.levels.is_empty() { guessed_levels(self) } else { self.levels.iter().map(|l| l.name.clone()).collect() }
    }

    /// Each level's word on each row, "" where it has none.
    pub fn level_words(&self) -> Vec<Vec<String>> {
        self.level_names()
            .iter()
            .map(|l| match self.column(l).map(|c| &c.values) {
                Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
                _ => vec![String::new(); self.rows()],
            })
            .collect()
    }

    /// A level's positions in order, when the table keeps them.
    pub fn positions(&self, level: &str) -> Option<&[String]> {
        self.levels.iter().find(|l| l.name.eq_ignore_ascii_case(level)).map(|l| l.positions.as_slice()).filter(|p| !p.is_empty())
    }

    /// Orders two words of a level: by its positions where it keeps them (a word not among them after, in natural
    /// order), else as [`in_level_order`] would.
    pub fn level_order(&self, level: &str, a: &str, b: &str) -> Ordering {
        if let Some(p) = self.positions(level) {
            let at = |w: &str| p.iter().position(|x| x == w).unwrap_or(usize::MAX);
            return at(a).cmp(&at(b)).then_with(|| natural(a, b));
        }
        if level.eq_ignore_ascii_case("bench") {
            let (x, y) = (bench_place(a), bench_place(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
        } else {
            natural(a, b)
        }
    }

    /// Keeps the table's levels and positions up to date with its rows (decision 1). A table with none takes them as the
    /// guess makes them, each level's positions in its order. A word a row holds that an Open level's positions haven't
    /// is added at the end, in that level's order, and returned (level, word), so a run or an import can say so; none is
    /// dropped. A Fixed level's list is never added to (decision 0119): its words off the list are [`Table::off_lists`].
    pub fn sync_levels(&mut self) -> Vec<(String, String)> {
        let first = self.levels.is_empty();
        if first {
            self.levels = guessed_levels(self).iter().map(|l| TableLevel::new(l)).collect();
        }
        let mut added = Vec::new();
        let words = self.level_words();
        for (level, words) in self.levels.iter_mut().zip(words) {
            if level.fixed {
                continue;
            }
            let mut seen: Vec<String> = Vec::new();
            for w in words {
                if !w.is_empty() && !level.positions.contains(&w) && !seen.contains(&w) {
                    seen.push(w);
                }
            }
            let new = in_level_order(&level.name, seen);
            if !first {
                added.extend(new.iter().map(|w| (level.name.clone(), w.clone())));
            }
            level.positions.extend(new);
        }
        added
    }

    /// The words rows hold for each Fixed level that aren't on its list (decision 0119), a row with none for it among
    /// them: by level top down, then by the first row that holds the word. Worked out whenever asked, never stored.
    pub fn off_lists(&self) -> Vec<OffList> {
        if !self.levels.iter().any(|l| l.fixed) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (level, words) in self.levels.iter().zip(self.level_words()) {
            if !level.fixed {
                continue;
            }
            let mut found: Vec<OffList> = Vec::new();
            for (row, w) in words.into_iter().enumerate() {
                if level.positions.contains(&w) {
                    continue;
                }
                match found.iter_mut().find(|o| o.word == w) {
                    Some(o) => o.rows.push(row),
                    None => found.push(OffList { level: level.name.clone(), word: w, rows: vec![row] }),
                }
            }
            out.extend(found);
        }
        out
    }

    /// The rows off a Fixed level's list in a planner's words, `Block: B13 isn't on its list, 4 rows; Seam: 2 rows have
    /// none`, the first ten words named; `None` where every row is on its lists.
    pub fn off_lists_said(&self) -> Option<String> {
        let off = self.off_lists();
        if off.is_empty() {
            return None;
        }
        let rows = |n: usize| if n == 1 { "1 row".to_string() } else { format!("{n} rows") };
        let mut parts: Vec<String> = off
            .iter()
            .take(10)
            .map(|o| match o.word.as_str() {
                "" => format!("{}: {} {} none", o.level, rows(o.rows.len()), if o.rows.len() == 1 { "has" } else { "have" }),
                w => format!("{}: {w} isn't on its list, {}", o.level, rows(o.rows.len())),
            })
            .collect();
        if off.len() > 10 {
            parts.push(format!("and {} more", off.len() - 10));
        }
        Some(parts.join("; "))
    }

    /// Sets the levels, top down: the table's structure (decision 0118). A level owns its words column: one the table
    /// has, matched by name with case ignored (a level Strip takes a column `strip`, keeping the column's name), else one
    /// made, empty in every row, so levels are named before any data. Their positions are kept where a level had them,
    /// the rest added in order. Refused where a level's column holds numbers, a level is named twice, a position is
    /// listed twice, or two nodes would share a name; nothing changes then.
    pub fn set_levels(&mut self, levels: Vec<TableLevel>) -> Result<LevelsSet, String> {
        let mut levels = levels;
        let mut made = Vec::new();
        for i in 0..levels.len() {
            let name = levels[i].name.trim().to_string();
            if name.is_empty() {
                return Err(format!("level {} has no name", i + 1));
            }
            if name.contains('\\') {
                return Err(format!("the level {name} has a folder in its name: a level is a plain word, Strip or Seam"));
            }
            let own = self.columns.iter().find(|c| c.name == name).or_else(|| self.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&name)));
            match own.map(|c| (&c.values, c.name.clone())) {
                Some((ColumnValues::Text(_), column)) => levels[i].name = column,
                Some((_, column)) => return Err(format!("the level {name} is the field {column}, which holds numbers: a level holds words, so make it words first")),
                None => {
                    levels[i].name = name.clone();
                    made.push(name);
                }
            }
            if levels[..i].iter().any(|m| m.name.eq_ignore_ascii_case(&levels[i].name)) {
                return Err(format!("the level {} is named twice", levels[i].name));
            }
            let mut seen = BTreeSet::new();
            if let Some(w) = levels[i].positions.iter().find(|w| !seen.insert(w.as_str())) {
                return Err(format!("the level {}'s position {w} is listed twice", levels[i].name));
            }
        }
        let rows = self.rows();
        let mut next = self.clone();
        for name in &made {
            next.columns.push(TableColumn { kind: ColumnKind::Source, ..TableColumn::text(name, vec![None; rows]) });
        }
        next.levels = levels;
        next.check_nodes()?;
        let added = next.sync_levels();
        *self = next;
        Ok(LevelsSet { added, made })
    }

    /// Each level without its words column given one, empty in every row (decision 0118: a level owns its words), as a
    /// run that writes none of a level's words leaves it; the levels given one, in order.
    pub fn own_level_columns(&mut self) -> Vec<String> {
        let rows = self.rows();
        let missing: Vec<String> = self.levels.iter().filter(|l| self.column(&l.name).is_none()).map(|l| l.name.clone()).collect();
        for name in &missing {
            self.columns.push(TableColumn { kind: ColumnKind::Source, ..TableColumn::text(name, vec![None; rows]) });
        }
        missing
    }

    /// Whether a column is one of the table's levels (decision 0118): its structure, never a field.
    pub fn is_level(&self, column: &str) -> bool {
        self.levels.iter().any(|l| l.name == column)
    }

    /// Each node's name (decision 2): its `name` column where the table has one, else its levels' words joined by `_`
    /// (Strip 3 › B1 › U is `3_B1_U`), leaving out the top levels every node shares (the pit), the last level always kept.
    pub fn node_names(&self) -> Vec<String> {
        if let Some(ColumnValues::Text(v)) = self.column("name").map(|c| &c.values) {
            return v.iter().map(|w| w.clone().unwrap_or_default()).collect();
        }
        let words = self.level_words();
        let shared = |w: &Vec<String>| w.iter().all(|x| *x == w[0]);
        let skip = words.iter().take(words.len().saturating_sub(1)).take_while(|w| shared(w)).count();
        (0..self.rows()).map(|i| words[skip..].iter().map(|w| w[i].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_")).collect()
    }

    /// Each node's key (decision 2): its name and its place in the levels, `3_B1_U @ Pit › 3 › B1 › U`. It never changes
    /// while the node is the same node.
    pub fn node_keys(&self) -> Vec<String> {
        let words = self.level_words();
        self.node_names().into_iter().enumerate().map(|(i, n)| format!("{n} @ {}", words.iter().map(|w| w[i].as_str()).collect::<Vec<_>>().join(" › "))).collect()
    }

    /// Refuses two nodes of one name, naming the name and both rows.
    pub fn check_nodes(&self) -> Result<(), String> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (i, n) in self.node_names().into_iter().enumerate() {
            if n.is_empty() {
                continue;
            }
            if let Some(j) = seen.insert(n.clone(), i) {
                return Err(format!("two nodes are named {n}: rows {} and {}", j + 1, i + 1));
            }
        }
        Ok(())
    }

    /// What changed in the nodes from `before` to this table, by key.
    pub fn node_changes(&self, before: &Table) -> NodeChanges {
        let (now, was): (BTreeSet<String>, BTreeSet<String>) = (self.node_keys().into_iter().collect(), before.node_keys().into_iter().collect());
        NodeChanges { removed: was.difference(&now).cloned().collect(), added: now.difference(&was).cloned().collect() }
    }

    /// The nodes above, below and along the strip from each (decision 7). A column is the levels above the seam level;
    /// up and down it goes by `horizons` (the seam model's or stack's order, top down) where given, else the seam level's
    /// positions, then any level below the seam (a bench) in its order. Along the strip is the level just above the
    /// seam (the block), within the levels above that (the strip), in its order, at the same seam and bench. A table
    /// with no seam level has no above or below; along the strip is then its last level within the ones above.
    pub fn neighbours(&self, horizons: &[String]) -> Vec<Neighbours> {
        let names = self.level_names();
        let words = self.level_words();
        let rows = self.rows();
        let mut out = vec![Neighbours::default(); rows];
        if names.is_empty() || rows == 0 {
            return out;
        }
        let seam = names.iter().position(|l| is_seam_level(l));
        let along = match seam {
            Some(0) => None,
            Some(s) => Some(s - 1),
            None => Some(names.len() - 1),
        };
        let key = |i: usize, levels: &mut dyn Iterator<Item = usize>| levels.map(|l| words[l][i].clone()).collect::<Vec<_>>();
        let order = |l: usize, a: &str, b: &str| -> Ordering {
            if Some(l) == seam && !horizons.is_empty() {
                let at = |w: &str| horizons.iter().position(|h| h.eq_ignore_ascii_case(w)).unwrap_or(usize::MAX);
                at(a).cmp(&at(b)).then_with(|| self.level_order(&names[l], a, b))
            } else {
                self.level_order(&names[l], a, b)
            }
        };
        // Up and down a column: the same words above the seam, in order of the seam and the levels below it.
        if let Some(s) = seam {
            let mut columns: BTreeMap<Vec<String>, Vec<usize>> = BTreeMap::new();
            for i in 0..rows {
                columns.entry(key(i, &mut (0..s))).or_default().push(i);
            }
            for members in columns.values_mut() {
                members.sort_by(|&a, &b| (s..names.len()).map(|l| order(l, &words[l][a], &words[l][b])).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal));
                for pair in members.windows(2) {
                    out[pair[0]].below = Some(pair[1]);
                    out[pair[1]].above = Some(pair[0]);
                }
            }
        }
        // Along the strip: the same words above the block level and at and below the seam, in the block level's order.
        if let Some(b) = along {
            let mut strips: BTreeMap<(Vec<String>, Vec<String>), Vec<usize>> = BTreeMap::new();
            for i in 0..rows {
                strips.entry((key(i, &mut (0..b)), key(i, &mut (b + 1..names.len())))).or_default().push(i);
            }
            for members in strips.values_mut() {
                members.sort_by(|&x, &y| order(b, &words[b][x], &words[b][y]));
                for pair in members.windows(2) {
                    out[pair[0]].next = Some(pair[1]);
                    out[pair[1]].before = Some(pair[0]);
                }
            }
        }
        out
    }

    /// Refuses a weight that can't be one (decision 4): each weighted or approximate field's weight must be a column of
    /// numbers that adds up, and its factor a column of numbers, each found beside the field or by its full name.
    pub fn check_rules(&self) -> Result<(), String> {
        let numbers = |name: &str| matches!(self.column(name).map(|c| &c.values), Some(ColumnValues::Number(_)));
        let check = |field: &str, rule: &FieldRule| -> Result<(), String> {
            let Some(w) = rule.weight() else { return Ok(()) };
            let weight = self.beside(field, &w.field).ok_or_else(|| format!("{field} is weighted by {}, which the table hasn't", w.field))?;
            if !numbers(weight) {
                return Err(format!("{field} is weighted by {weight}, which isn't a column of numbers"));
            }
            if self.column(weight).and_then(|c| c.rule.as_ref()) != Some(&FieldRule::AddsUp) {
                return Err(format!("{field} can't be weighted by {weight}: a weight has to add up (tonnes, a volume), and {weight} doesn't"));
            }
            if let Some(t) = &w.times {
                let factor = self.beside(field, t).ok_or_else(|| format!("{field} is weighted by {} × {t}, and the table hasn't {t}", w.field))?;
                if !numbers(factor) {
                    return Err(format!("{field}'s weight factor {factor} isn't a column of numbers"));
                }
            }
            Ok(())
        };
        for c in &self.columns {
            if let Some(r) = &c.rule {
                check(&c.name, r)?;
            }
        }
        for c in &self.calculated {
            check(&c.name, &c.rule)?;
        }
        Ok(())
    }

    /// The column a name means for a field, as a total finds a weight: beside it, in its folders, unless the name holds a
    /// `\` or the field is in no folder; then the name as it stands.
    pub fn beside<'a>(&'a self, field: &str, name: &'a str) -> Option<&'a str> {
        let path = match field.rsplit_once('\\') {
            Some((folder, _)) if !name.contains('\\') => format!("{folder}\\{name}"),
            _ => name.to_string(),
        };
        self.column(&path).map(|c| c.name.as_str())
    }

    /// Adds a fraction set (decision 6) with its columns, empty; refused where it doesn't hold together or its name is
    /// taken.
    pub fn add_fraction_set(&mut self, set: FractionSet, basis: Option<Basis>) -> Result<(), String> {
        set.check()?;
        if self.fraction_sets.iter().any(|s| s.name.eq_ignore_ascii_case(&set.name)) || self.columns.iter().any(|c| c.name.split('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(&set.name))) {
            return Err(format!("the table already has {}", set.name));
        }
        let rows = self.rows();
        self.columns.extend(set.columns(rows, basis));
        self.fraction_sets.push(set);
        Ok(())
    }
}

/// A field's values added up over some rows by a rule (decision 3), over the rows with a value: summed; weighted by its
/// weight (each row's weight field, times its factor where named, found beside the field); the largest or smallest of
/// a field the same for all of it; a ratio's sums divided. None where no row has a value or weight, for a field the same
/// for all of it that shows nothing, and for one worked out again by its formula, which its caller works.
pub fn total(table: &Table, field: &str, rule: &FieldRule, values: &[Option<f64>], rows: &[usize]) -> Option<f64> {
    let numbers = |name: &str| -> Option<&Vec<Option<f64>>> {
        match &table.column(table.beside(field, name)?)?.values {
            ColumnValues::Number(v) => Some(v),
            ColumnValues::Text(_) => None,
        }
    };
    match rule {
        FieldRule::AddsUp => {
            let v: Vec<f64> = rows.iter().filter_map(|&i| values[i]).collect();
            (!v.is_empty()).then(|| v.iter().sum())
        }
        FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => {
            let weight = numbers(&w.field);
            let factor = w.times.as_deref().map(numbers);
            let (mut sum, mut all) = (0.0, 0.0);
            for &i in rows {
                let w = match factor {
                    None => weight.and_then(|v| v[i]),
                    Some(f) => weight.and_then(|v| v[i]).zip(f.and_then(|f| f[i])).map(|(v, f)| v * f),
                };
                let (Some(x), Some(w)) = (values[i], w) else { continue };
                if w != 0.0 {
                    sum += w * x;
                    all += w;
                }
            }
            (all != 0.0).then(|| sum / all)
        }
        FieldRule::Same(SameTotal::Largest) => rows.iter().filter_map(|&i| values[i]).reduce(f64::max),
        FieldRule::Same(SameTotal::Smallest) => rows.iter().filter_map(|&i| values[i]).reduce(f64::min),
        FieldRule::Same(_) | FieldRule::FromInputs => None,
        FieldRule::Ratio { of, per } => {
            let (Some(of), Some(per)) = (numbers(of), numbers(per)) else { return None };
            let (top, bottom) = rows.iter().fold((0.0, 0.0), |(a, b), &i| (a + of[i].unwrap_or(0.0), b + per[i].unwrap_or(0.0)));
            (bottom != 0.0).then(|| top / bottom)
        }
    }
}

/// What converting a table saved before did (decision 10).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Converted {
    /// Its levels, set from its words columns as the guess makes them; none where it had its own.
    pub levels: Vec<String>,
    /// Fields marked Source: what came from the input.
    pub source: usize,
    /// Fields given a basis from what their name or weight says plainly.
    pub basis: usize,
    /// Tonnages and qualities whose basis it couldn't tell, for the planner to set.
    pub unplaced: Vec<String>,
    /// Two nodes of one name, where it found them.
    pub duplicate: Option<String>,
}

impl Converted {
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty() && self.source == 0 && self.basis == 0 && self.unplaced.is_empty() && self.duplicate.is_none()
    }

    /// One line for the note on open: counts and the fields to set, no values.
    pub fn words(&self, table: &str) -> String {
        let mut parts = Vec::new();
        if !self.levels.is_empty() {
            parts.push(format!("levels {} kept on the table", self.levels.join(" › ")));
        }
        if self.source > 0 {
            parts.push(format!("{} fields marked Source", self.source));
        }
        if self.basis > 0 {
            parts.push(format!("a basis set on {} fields", self.basis));
        }
        if !self.unplaced.is_empty() {
            let shown: Vec<&str> = self.unplaced.iter().take(8).map(String::as_str).collect();
            let more = if self.unplaced.len() > shown.len() { format!(" and {} more", self.unplaced.len() - shown.len()) } else { String::new() };
            parts.push(format!("{} fields need a basis set ({}{more})", self.unplaced.len(), shown.join(", ")));
        }
        if let Some(d) = &self.duplicate {
            parts.push(d.clone());
        }
        format!("{table}: converted as the project opened ({}); save to keep it", parts.join("; "))
    }
}

/// The basis a field's name or weight says plainly (decision 5), if it does: a density or tonnage by its name, a
/// quality by the density its weight is worked with.
fn plain_basis(c: &TableColumn) -> Option<Basis> {
    let last = |n: &str| n.rsplit('\\').next().unwrap_or(n).to_ascii_lowercase();
    let by_name = |n: &str| -> Option<Basis> {
        let n = last(n);
        if n.ends_with("_is") {
            Some(Basis::InSitu)
        } else if n.ends_with("_rom") {
            Some(Basis::AsReceived)
        } else if n.ends_with("_ad") || n.ends_with("_adt") || n == "rd" || n == "tonnes_ad_per_m3" {
            Some(Basis::AirDried)
        } else {
            None
        }
    };
    match &c.rule {
        Some(FieldRule::WeightedBy(w) | FieldRule::Approximate(w)) => match &w.times {
            Some(t) => by_name(t),
            None => by_name(&c.name),
        },
        _ if c.unit == "t" => {
            let top = c.name.split('\\').next().unwrap_or("").to_ascii_lowercase();
            by_name(&c.name).or(match (last(&c.name).as_str(), top.as_str()) {
                ("tonnes", "insitu" | "in situ") => Some(Basis::InSitu),
                ("tonnes", "rom") => Some(Basis::AsReceived),
                _ => None,
            })
        }
        _ => None,
    }
}

/// Settles a table a run or an import has just written (decisions 1, 5 and 8): what came from the input marked Source,
/// a basis where the field's name or weight says it plainly and none was set, and its levels kept up to date. Returns
/// the positions it added to a level the table already kept, so the run can say so.
pub fn settle_written(table: &mut Table) -> Vec<(String, String)> {
    for c in &mut table.columns {
        if c.kind == ColumnKind::Written && c.name.starts_with("Imported\\") {
            c.kind = ColumnKind::Source;
        }
        if c.basis.is_none() && matches!(c.values, ColumnValues::Number(_)) {
            c.basis = plain_basis(c);
        }
    }
    table.sync_levels()
}

/// Whether a field is a tonnage or a weighted quality with no basis, so a planner should set one (decision 5).
pub fn needs_basis(c: &TableColumn) -> bool {
    c.basis.is_none() && matches!(c.values, ColumnValues::Number(_)) && (c.unit == "t" || c.rule.as_ref().is_some_and(|r| r.weight().is_some_and(|w| w.times.is_some())))
}

/// Converts a table saved before this workstream (decision 10): its levels kept from the guess with their positions,
/// what came from the input marked Source, a basis where the name or weight says it plainly. Rules were read already
/// (`RuleFile`). Does nothing to a table that keeps its own levels.
pub fn convert_table(table: &mut Table) -> Converted {
    let mut done = Converted::default();
    if !table.levels.is_empty() || table.rows() == 0 {
        return done;
    }
    table.sync_levels();
    done.levels = table.levels.iter().map(|l| l.name.clone()).collect();
    for c in &mut table.columns {
        if c.kind == ColumnKind::Written && c.name.starts_with("Imported\\") {
            c.kind = ColumnKind::Source;
            done.source += 1;
        }
        if c.basis.is_none() && matches!(c.values, ColumnValues::Number(_)) {
            let weighted = c.rule.as_ref().is_some_and(|r| r.weight().is_some_and(|w| w.times.is_some()));
            match plain_basis(c) {
                Some(b) => {
                    c.basis = Some(b);
                    done.basis += 1;
                }
                None if weighted || c.unit == "t" => done.unplaced.push(c.name.clone()),
                None => {}
            }
        }
    }
    done.duplicate = table.check_nodes().err();
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TableColumn;

    fn n(v: &[f64]) -> Vec<Option<f64>> {
        v.iter().map(|x| x.is_finite().then_some(*x)).collect()
    }

    fn w(v: &[&str]) -> Vec<Option<String>> {
        v.iter().map(|x| (!x.is_empty()).then(|| x.to_string())).collect()
    }

    fn total_of(t: &Table, name: &str, rows: &[usize]) -> Option<f64> {
        let c = t.column(name).unwrap();
        let ColumnValues::Number(v) = &c.values else { panic!("{name} holds words") };
        total(t, name, c.rule.as_ref().unwrap(), v, rows)
    }

    /// Two blocks of coal: 1,000 m³ at RD 1.40 and 10.0 % ash, 3,000 m³ at RD 1.50 and 20.0 % ash.
    fn two_blocks() -> Table {
        Table {
            columns: vec![
                TableColumn::text("strip", w(&["3", "3"])),
                TableColumn::text("block", w(&["B1", "B2"])),
                TableColumn::adding("Insitu\\Coal\\volume", "m3", AddUp::Sum, n(&[1_000.0, 3_000.0])),
                TableColumn::adding("Insitu\\Coal\\rd", "t/m3", AddUp::Volume, n(&[1.4, 1.5])),
                TableColumn::adding("Insitu\\Coal\\ash", "%", AddUp::Mass { density: "rd".into() }, n(&[10.0, 20.0])),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn weighted_by_mass_gives_today_s_answer_and_by_volume_its_own() {
        let mut t = two_blocks();
        // By mass: (1,400 t × 10 + 4,500 t × 20) / 5,900 t = 17.627 %, exactly as the engine's rule gave it.
        let by_mass = total_of(&t, "Insitu\\Coal\\ash", &[0, 1]).unwrap();
        assert!((by_mass - 104_000.0 / 5_900.0).abs() < 1e-12, "{by_mass}");
        assert_eq!(t.column("Insitu\\Coal\\ash").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::times("volume", "rd"))));
        // By volume alone it would be 17.5 %.
        t.columns[4].rule = Some(FieldRule::WeightedBy(WeightBy::field("volume")));
        assert!((total_of(&t, "Insitu\\Coal\\ash", &[0, 1]).unwrap() - 17.5).abs() < 1e-12);
        // The density adds by volume: (1,400 + 4,500) / 4,000.
        assert!((total_of(&t, "Insitu\\Coal\\rd", &[0, 1]).unwrap() - 5_900.0 / 4_000.0).abs() < 1e-12);
        assert!(t.check_rules().is_ok());
    }

    #[test]
    fn a_ratio_is_worked_out_again_from_the_totals_never_averaged() {
        let t = Table {
            columns: vec![
                TableColumn::adding("Insitu\\waste", "bcm", AddUp::Sum, n(&[100_000.0, 50_000.0])),
                TableColumn::adding("Insitu\\coal", "t", AddUp::Sum, n(&[20_000.0, 5_000.0])),
                TableColumn::adding("Insitu\\strip_ratio", "bcm/t", AddUp::Ratio { of: "waste".into(), per: "coal".into() }, n(&[5.0, 10.0])),
            ],
            ..Default::default()
        };
        // 150,000 bcm over 25,000 t is 6.0; the average of 5.0 and 10.0 would be 7.5.
        assert_eq!(total_of(&t, "Insitu\\strip_ratio", &[0, 1]), Some(6.0));
    }

    #[test]
    fn same_for_all_of_it_shows_what_it_says() {
        let mut t = two_blocks();
        t.columns.push(TableColumn::adding("Insitu\\Coal\\dip", "deg", FieldRule::Same(SameTotal::Largest), n(&[4.0, 6.0])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\cutoff", "%", FieldRule::Same(SameTotal::Smallest), n(&[35.0, 30.0])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\seams", "", FieldRule::Same(SameTotal::Nothing), n(&[3.0, 3.0])));
        assert_eq!(total_of(&t, "Insitu\\Coal\\dip", &[0, 1]), Some(6.0));
        assert_eq!(total_of(&t, "Insitu\\Coal\\cutoff", &[0, 1]), Some(30.0));
        assert_eq!(total_of(&t, "Insitu\\Coal\\seams", &[0, 1]), None);
    }

    #[test]
    fn a_weight_that_doesn_t_add_up_is_refused_named() {
        let mut t = two_blocks();
        t.columns.push(TableColumn::adding("Insitu\\Coal\\cv", "MJ/kg", FieldRule::WeightedBy(WeightBy::field("ash")), n(&[25.0, 22.0])));
        let e = t.check_rules().unwrap_err();
        assert!(e.contains("Insitu\\Coal\\cv can't be weighted by Insitu\\Coal\\ash") && e.contains("has to add up"), "{e}");
        t.columns[5].rule = Some(FieldRule::WeightedBy(WeightBy::field("tonnes")));
        assert!(t.check_rules().unwrap_err().contains("which the table hasn't"));
        t.columns[5].rule = Some(FieldRule::Approximate(WeightBy::times("volume", "rd")));
        assert!(t.check_rules().is_ok(), "volume adds up and rd is numbers");
    }

    #[test]
    fn rules_read_from_a_table_saved_before_as_the_same_rule() {
        let old = r#"{"name":"ash","unit":"%","add_up":{"by":"mass","density":"rd"},"kind":"number","values":[10.0]}"#;
        let c: TableColumn = serde_json::from_str(old).unwrap();
        assert_eq!(c.rule, Some(FieldRule::WeightedBy(WeightBy::times("volume", "rd"))));
        let again: TableColumn = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(again, c, "written in the new form, read back the same");
        let read = |j: &str| serde_json::from_str::<FieldRule>(j).unwrap();
        assert_eq!(read(r#"{"by":"sum"}"#), FieldRule::AddsUp);
        assert_eq!(read(r#"{"by":"volume"}"#), FieldRule::WeightedBy(WeightBy::field("volume")));
        assert_eq!(read(r#"{"by":"max"}"#), FieldRule::Same(SameTotal::Largest));
        assert_eq!(read(r#"{"by":"min"}"#), FieldRule::Same(SameTotal::Smallest));
        assert_eq!(read(r#"{"by":"from_inputs"}"#), FieldRule::FromInputs);
        assert_eq!(read(r#"{"by":"weighted_by","column":"Insitu\\Coal\\tonnes"}"#), FieldRule::WeightedBy(WeightBy::field("Insitu\\Coal\\tonnes")));
        assert_eq!(read(r#"{"by":"ratio","of":"waste","per":"coal"}"#), FieldRule::Ratio { of: "waste".into(), per: "coal".into() });
    }

    #[test]
    fn a_fraction_set_combines_fraction_by_fraction() {
        let mut t = two_blocks();
        let set = FractionSet { name: "Wash".into(), cuts: vec![1.4, 1.6], qualities: vec!["ash".into()] };
        assert_eq!(set.fractions(), vec!["F1.40", "1.40-1.60", "S1.60"]);
        t.add_fraction_set(set.clone(), Some(Basis::AirDried)).unwrap();
        assert_eq!(t.columns.len(), 5 + 3 * 2);
        let fill = |t: &mut Table, name: &str, v: &[f64]| t.columns.iter_mut().find(|c| c.name == name).unwrap().values = ColumnValues::Number(n(v));
        fill(&mut t, "Wash\\F1.40\\tonnes", &[600.0, 900.0]);
        fill(&mut t, "Wash\\F1.40\\ash", &[6.0, 8.0]);
        // 600 t at 6.0 % and 900 t at 8.0 %: 1,500 t at 7.2 %.
        assert_eq!(total_of(&t, "Wash\\F1.40\\tonnes", &[0, 1]), Some(1_500.0));
        assert!((total_of(&t, "Wash\\F1.40\\ash", &[0, 1]).unwrap() - 7.2).abs() < 1e-12);
        assert_eq!(t.column("Wash\\F1.40\\ash").unwrap().basis, Some(Basis::AirDried));
        assert!(t.check_rules().is_ok());
        assert!(t.add_fraction_set(set, None).unwrap_err().contains("already has Wash"));
        let falling = FractionSet { name: "Bad".into(), cuts: vec![1.6, 1.4], qualities: vec![] };
        assert!(t.add_fraction_set(falling, None).unwrap_err().contains("rising"));
    }

    /// 2 strips × 3 blocks × 3 horizons, OB over U over L, in a muddled order.
    fn grid() -> Table {
        let mut strip = Vec::new();
        let mut block = Vec::new();
        let mut seam = Vec::new();
        for s in ["4", "3"] {
            for b in ["B3", "B1", "B2"] {
                for h in ["U", "L", "OB"] {
                    strip.push(Some(s.to_string()));
                    block.push(Some(b.to_string()));
                    seam.push(Some(h.to_string()));
                }
            }
        }
        let rows = strip.len();
        Table {
            columns: vec![
                TableColumn::text("pit", vec![Some("Pit".into()); rows]),
                TableColumn::text("strip", strip),
                TableColumn::text("block", block),
                TableColumn::text("seam", seam),
                TableColumn::adding("Insitu\\volume", "m3", FieldRule::AddsUp, vec![Some(1.0); rows]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn the_nodes_above_below_and_along_the_strip() {
        let t = grid();
        let names = t.node_names();
        let at = |name: &str| names.iter().position(|n| n == name).unwrap_or_else(|| panic!("no {name} in {names:?}"));
        let name = |i: Option<usize>| i.map(|i| names[i].as_str());
        let nb = t.neighbours(&["OB".into(), "U".into(), "L".into()]);
        let mid = nb[at("3_B2_U")];
        assert_eq!((name(mid.above), name(mid.below), name(mid.next), name(mid.before)), (Some("3_B2_OB"), Some("3_B2_L"), Some("3_B3_U"), Some("3_B1_U")));
        let corner = nb[at("3_B1_OB")];
        assert_eq!((corner.above, corner.before, name(corner.below), name(corner.next)), (None, None, Some("3_B1_U"), Some("3_B2_OB")));
        let end = nb[at("3_B3_L")];
        assert_eq!((end.below, end.next), (None, None));
        assert_eq!(nb[at("4_B1_U")].before, None, "strip 4 starts its own run");
        // Without the stack the seam level's positions decide: as a run wrote them (U, L, OB here), so a model's order
        // matters.
        let mut kept = t.clone();
        kept.sync_levels();
        let unordered = kept.neighbours(&[]);
        assert_eq!(name(unordered[at("3_B2_U")].below), Some("3_B2_L"));
        assert_eq!(name(unordered[at("3_B2_L")].below), Some("3_B2_OB"));
    }

    #[test]
    fn levels_keep_their_positions_and_say_what_s_new() {
        let mut t = grid();
        assert!(t.levels.is_empty());
        assert!(t.sync_levels().is_empty(), "a table taking its levels first says nothing new");
        assert_eq!(t.level_names(), vec!["pit", "strip", "block", "seam"]);
        assert_eq!(t.positions("strip").unwrap(), ["3", "4"]);
        assert_eq!(t.positions("block").unwrap(), ["B1", "B2", "B3"]);
        assert_eq!(t.positions("seam").unwrap(), ["U", "L", "OB"], "a seam keeps the order the run wrote");
        // A site's own order for the blocks, then a new block a run brings, added at the end.
        let mut levels = t.levels.clone();
        levels[2].positions = vec!["B3".into(), "B2".into(), "B1".into()];
        t.set_levels(levels).unwrap();
        assert_eq!(t.level_order("block", "B3", "B1"), Ordering::Less);
        if let ColumnValues::Text(v) = &mut t.columns[2].values {
            v[0] = Some("B10".into());
        }
        assert_eq!(t.sync_levels(), vec![("block".to_string(), "B10".to_string())]);
        assert_eq!(t.positions("block").unwrap(), ["B3", "B2", "B1", "B10"]);
        // Refused: a level with a folder (a field's name), one named twice, a position listed twice; nothing changes.
        let before = t.clone();
        assert!(t.set_levels(vec![TableLevel::new("Insitu\\volume")]).unwrap_err().contains("folder"));
        assert_eq!(t, before);
        // A level the table has no column for gets one, empty in every row (decision 0118).
        let mut made = t.clone();
        let set = made.set_levels(vec![TableLevel::new("pit"), TableLevel::new("Strip"), TableLevel::new("block"), TableLevel::new("seam"), TableLevel::new("Bench")]).unwrap();
        assert_eq!(set.made, ["Bench"]);
        assert_eq!(made.level_names(), ["pit", "strip", "block", "seam", "Bench"], "Strip takes the column strip, keeping its name");
        assert!(matches!(&made.column("Bench").unwrap().values, ColumnValues::Text(v) if v.len() == t.rows() && v.iter().all(Option::is_none)));
        assert!(t.set_levels(vec![TableLevel::new("strip"), TableLevel::new("strip")]).unwrap_err().contains("twice"));
        let twice = TableLevel { name: "strip".into(), positions: vec!["3".into(), "3".into()], fixed: false };
        assert!(t.set_levels(vec![twice]).unwrap_err().contains("listed twice"));
    }

    #[test]
    fn two_nodes_of_one_name_are_refused_and_a_renamed_block_is_removed_and_added() {
        let t = grid();
        assert!(t.check_nodes().is_ok());
        assert_eq!(t.node_names()[0], "4_B3_U", "the pit every node shares is left out of the name");
        let mut twin = t.clone();
        if let ColumnValues::Text(v) = &mut twin.columns[1].values {
            v[0] = Some("3".into());
        }
        let e = twin.check_nodes().unwrap_err();
        assert!(e.contains("two nodes are named 3_B3_U") && e.contains("rows"), "{e}");
        // Strip 4's B3 cut again as B4: removed and added, never matched.
        let mut recut = t.clone();
        if let ColumnValues::Text(v) = &mut recut.columns[2].values {
            for b in v.iter_mut().take(3) {
                *b = Some("B4".into());
            }
        }
        let changes = recut.node_changes(&t);
        assert_eq!(changes.removed.len(), 3);
        assert_eq!(changes.added.len(), 3);
        assert!(changes.removed[0].starts_with("4_B3_") && changes.added[0].starts_with("4_B4_"), "{changes:?}");
    }

    #[test]
    fn a_table_saved_before_converts_and_says_what_it_did() {
        let mut t = two_blocks();
        t.columns.push(TableColumn::adding("Imported\\Coal\\volume", "m3", AddUp::Sum, n(&[1_000.0, 3_000.0])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\tonnes", "t", AddUp::Sum, n(&[1_400.0, 4_500.0])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\ash_is", "%", AddUp::Mass { density: "Insitu\\Coal\\rd_is".into() }, n(&[9.0, 18.0])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\rd_is", "t/m3", AddUp::Volume, n(&[1.35, 1.45])));
        t.columns.push(TableColumn::adding("Insitu\\Coal\\odd", "%", AddUp::Mass { density: "grade".into() }, n(&[1.0, 2.0])));
        let before: Vec<Option<f64>> = t.columns.iter().filter(|c| c.rule.is_some()).map(|c| total_of(&t, &c.name, &[0, 1])).collect();
        let done = convert_table(&mut t);
        assert_eq!(done.levels, vec!["strip", "block"]);
        assert_eq!((done.source, done.basis), (1, 5), "{done:?}");
        assert_eq!(done.unplaced, vec!["Insitu\\Coal\\odd"]);
        assert_eq!(t.column("Imported\\Coal\\volume").unwrap().kind, ColumnKind::Source);
        assert_eq!(t.column("Insitu\\Coal\\ash").unwrap().basis, Some(Basis::AirDried));
        assert_eq!(t.column("Insitu\\Coal\\ash_is").unwrap().basis, Some(Basis::InSitu));
        assert_eq!(t.column("Insitu\\Coal\\tonnes").unwrap().basis, Some(Basis::InSitu));
        let after: Vec<Option<f64>> = t.columns.iter().filter(|c| c.rule.is_some()).map(|c| total_of(&t, &c.name, &[0, 1])).collect();
        assert_eq!(before.iter().map(|x| x.map(f64::to_bits)).collect::<Vec<_>>(), after.iter().map(|x| x.map(f64::to_bits)).collect::<Vec<_>>(), "every total the same, bit for bit");
        let said = done.words("Reserves");
        assert!(said.starts_with("Reserves: converted as the project opened (levels strip › block kept on the table; 1 fields marked Source; a basis set on 5 fields; 1 fields need a basis set (Insitu\\Coal\\odd)); save to keep it"), "{said}");
        assert!(convert_table(&mut t).is_empty(), "a table with its own levels isn't converted again");
    }

    #[test]
    fn converting_a_large_table_is_quick() {
        // 140,000 leaves (the large mine's blocks) and 60 fields.
        let rows = 140_000;
        let mut columns = vec![
            TableColumn::text("strip", (0..rows).map(|i| Some(format!("{}", i / 7_000))).collect()),
            TableColumn::text("block", (0..rows).map(|i| Some(format!("B{}", (i / 20) % 350))).collect()),
            TableColumn::text("seam", (0..rows).map(|i| Some(format!("S{}", i % 20))).collect()),
        ];
        for f in 0..60 {
            columns.push(TableColumn::adding(&format!("Insitu\\Coal\\f{f}"), "t", AddUp::Sum, (0..rows).map(|i| Some(i as f64)).collect()));
        }
        let mut t = Table { columns, ..Default::default() };
        let start = std::time::Instant::now();
        let done = convert_table(&mut t);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        println!("converted {rows} leaves × 60 fields in {ms:.0} ms");
        assert_eq!(done.levels.len(), 3);
        assert_eq!(t.positions("strip").unwrap().len(), 20);
        assert!(ms < 10_000.0, "{ms} ms");
    }
}
