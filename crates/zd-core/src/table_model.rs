//! A table's nodes and fields (decision 0111, workstream 1, the Build Plan's "Nodes and fields plan"): the table's own
//! levels with their positions in order, a node's name and key, one rule a field for how it splits and adds, the basis
//! of a tonnage or quality, fraction sets for washability, and the nodes above, below and along the strip. A table
//! saved before any of this is rewritten as its file opens (decision 0129).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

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
    /// The group's last row's, in the table's own order: where a running total had got to (decision 0151).
    Last,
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

/// How a block's own measure totals over blocks (decision 0129, workstream 2): a block is a row's words on the levels
/// above the seam, with its case. Down a block, a thickness is added and the rest are its largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockTotal {
    /// A thickness: added down a block (its benches and seams stacked), averaged over blocks by their areas.
    Stacked,
    /// An area: each block's largest, added over blocks.
    Footprint,
    /// A length: a block's own, and no total above a block.
    Own,
    /// A width or a dip: a block's own, averaged over blocks by their areas.
    ByArea,
}

/// How a field splits and adds (decision 3): one rule a field, written or calculated, used by totals, reports and later
/// by moves and the scheduler. A dataflow's field holds the same rule (decision 0129, workstream 2).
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
    /// A block's own measure (a thickness, an area, a length, a width, a dip), totalled by block as [`BlockTotal`] says,
    /// the areas those of the `area` beside it.
    ByBlock(BlockTotal),
}

impl FieldRule {
    /// Weighted by the `volume` beside it: a density on its basis.
    pub fn by_volume() -> Self {
        FieldRule::WeightedBy(WeightBy::field("volume"))
    }

    /// Weighted by the `volume` beside it times a density: a quality, by its tonnes.
    pub fn by_tonnes(density: &str) -> Self {
        FieldRule::WeightedBy(WeightBy::times("volume", density))
    }

    /// The same for all of it, the largest shown (a threshold: the strictest of a group's plies).
    pub fn largest() -> Self {
        FieldRule::Same(SameTotal::Largest)
    }

    /// The same for all of it, the smallest shown (the ash cut-off).
    pub fn smallest() -> Self {
        FieldRule::Same(SameTotal::Smallest)
    }

    /// A thickness: stacked down a block.
    pub fn stacked() -> Self {
        FieldRule::ByBlock(BlockTotal::Stacked)
    }

    /// An area: a block's footprint.
    pub fn footprint() -> Self {
        FieldRule::ByBlock(BlockTotal::Footprint)
    }

    /// A length: a block's own.
    pub fn block_own() -> Self {
        FieldRule::ByBlock(BlockTotal::Own)
    }

    /// A width or a dip: a block's own, averaged by area.
    pub fn block_by_area() -> Self {
        FieldRule::ByBlock(BlockTotal::ByArea)
    }

    /// The rule as the Edit schema sheet and a script write it: `adds`, `weighted by volume × rd`, `same largest`,
    /// `ratio of waste per coal`, `block stacked`.
    pub fn token(&self) -> String {
        let weight = |w: &WeightBy| match &w.times {
            Some(t) => format!("{} × {t}", w.field),
            None => w.field.clone(),
        };
        match self {
            FieldRule::AddsUp => "adds".into(),
            FieldRule::WeightedBy(w) => format!("weighted by {}", weight(w)),
            FieldRule::Approximate(w) => format!("approximate by {}", weight(w)),
            FieldRule::Same(SameTotal::Nothing) => "same".into(),
            FieldRule::Same(SameTotal::Largest) => "same largest".into(),
            FieldRule::Same(SameTotal::Smallest) => "same smallest".into(),
            FieldRule::Same(SameTotal::Words) => "same words".into(),
            FieldRule::Same(SameTotal::Last) => "same last".into(),
            FieldRule::Ratio { of, per } => format!("ratio of {of} per {per}"),
            FieldRule::FromInputs => "worked out again".into(),
            FieldRule::ByBlock(BlockTotal::Stacked) => "block stacked".into(),
            FieldRule::ByBlock(BlockTotal::Footprint) => "block footprint".into(),
            FieldRule::ByBlock(BlockTotal::Own) => "block own".into(),
            FieldRule::ByBlock(BlockTotal::ByArea) => "block by area".into(),
        }
    }

    /// The by-block rule a column starts with when it is made with none and named for a block's own measure (decision
    /// 0129): `thickness` stacked, `area` a footprint, `length` a block's own, `width` and `dip` a block's own by area,
    /// by the last part of its name as it is written. Only for where a column is made (rows from solids' attributes, a
    /// CSV, a typed cell, a script): the rule is then on the column to see and change, and no total reads a name.
    pub fn of_measure(name: &str) -> Option<FieldRule> {
        match name.rsplit_once('\\').map_or(name, |(_, last)| last) {
            "thickness" => Some(FieldRule::stacked()),
            "area" => Some(FieldRule::footprint()),
            "length" => Some(FieldRule::block_own()),
            "width" | "dip" => Some(FieldRule::block_by_area()),
            _ => None,
        }
    }

    /// The rule a token names, as [`FieldRule::token`] writes it; none where it names no rule.
    pub fn from_token(token: &str) -> Option<FieldRule> {
        let token = token.trim();
        let lower = token.to_lowercase();
        let after = |prefix: &str| lower.starts_with(prefix).then(|| token[prefix.len()..].trim());
        let weight = |text: &str| match text.split_once(" × ").or_else(|| text.split_once(" x ")) {
            Some((f, t)) => WeightBy::times(f.trim(), t.trim()),
            None => WeightBy::field(text.trim()),
        };
        Some(match lower.as_str() {
            "adds" | "adds up" | "sum" => FieldRule::AddsUp,
            "same" => FieldRule::Same(SameTotal::Nothing),
            "same largest" => FieldRule::Same(SameTotal::Largest),
            "same smallest" => FieldRule::Same(SameTotal::Smallest),
            "same words" => FieldRule::Same(SameTotal::Words),
            "same last" => FieldRule::Same(SameTotal::Last),
            "worked out again" => FieldRule::FromInputs,
            "block stacked" => FieldRule::ByBlock(BlockTotal::Stacked),
            "block footprint" => FieldRule::ByBlock(BlockTotal::Footprint),
            "block own" => FieldRule::ByBlock(BlockTotal::Own),
            "block by area" => FieldRule::ByBlock(BlockTotal::ByArea),
            _ => {
                if let Some(w) = after("weighted by ") {
                    FieldRule::WeightedBy(weight(w))
                } else if let Some(w) = after("approximate by ") {
                    FieldRule::Approximate(weight(w))
                } else {
                    // ASCII lower case keeps every byte where it was, so the place found is the place in the words.
                    let ratio = after("ratio of ")?;
                    let at = ratio.to_ascii_lowercase().find(" per ")?;
                    FieldRule::Ratio { of: ratio[..at].trim().into(), per: ratio[at + 5..].trim().into() }
                }
            }
        })
    }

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
            FieldRule::Same(SameTotal::Last) => "the last row's".into(),
            FieldRule::Same(SameTotal::Nothing) => "same for all of it".into(),
            FieldRule::Ratio { of, per } => format!("worked out again, {of} over {per}"),
            FieldRule::FromInputs => "worked out again from its inputs".into(),
            FieldRule::Approximate(w) => format!("approximate, weighted by {}", weight(w)),
            FieldRule::ByBlock(BlockTotal::Stacked) => "stacked down a block".into(),
            FieldRule::ByBlock(BlockTotal::Footprint) => "a block's footprint".into(),
            FieldRule::ByBlock(BlockTotal::Own) => "a block's own".into(),
            FieldRule::ByBlock(BlockTotal::ByArea) => "a block's own, averaged by area".into(),
        }
    }
}

/// A rule as the project file and the bridge hold it, `by` naming it. The names of before decision 0111 (`volume`,
/// `mass`, `max`, `min`, a weight's `column`) are rewritten as an older file opens (decision 0129), and are not read.
#[derive(Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
enum RuleFile {
    Sum,
    WeightedBy {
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
    Block {
        total: BlockTotal,
    },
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
            RuleFile::Block { total } => FieldRule::ByBlock(total),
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
            FieldRule::ByBlock(total) => RuleFile::Block { total },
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
/// on them is never added, only said ([`Table::off_lists`]); an Open one takes it at the end. Its default is the word
/// a solid with none for the level is placed at (pit `Pit`), kept here and nowhere else (decision 0129, workstream 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableLevel {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fixed: bool,
    /// Whether it's the seam level, what a block's rows stack under (decision 0159): marked so, or marked not. Unmarked,
    /// its name says: see [`seam_among`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<bool>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl TableLevel {
    pub fn new(name: &str) -> Self {
        TableLevel { name: name.to_string(), default: None, positions: Vec::new(), fixed: false, seam: None }
    }

    /// The level marked as the seam, whatever it's called.
    pub fn as_seam(mut self) -> Self {
        self.seam = Some(true);
        self
    }

    /// The level with this default word; none or a blank one is no default.
    pub fn with_default(mut self, default: Option<&str>) -> Self {
        self.default = default.map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        self
    }

    /// A Fixed level with these positions, in order.
    pub fn fixed(name: &str, positions: &[&str]) -> Self {
        TableLevel { name: name.to_string(), default: None, positions: positions.iter().map(|p| p.to_string()).collect(), fixed: true, seam: None }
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

/// Values of a level in the order a table first lists them: a seam as given (its order comes from the blocks,
/// [`seams_down_the_blocks`]), a bench top down by its RL, any other level in natural order (B2 before B10). Empty values left out.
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

/// The seams of a table in one order, top down (0111 decision 1): the order each block lists its own in, put together, so
/// a first strip at the subcrop, with only the deep seams, doesn't set it. Those in `kept` stay in their order, and a new
/// one goes where the blocks have it among them. Two seams no block orders go by the first met, a kept one before a new;
/// where blocks disagree, the one the fewest have something above.
pub fn seams_down_the_blocks(kept: &[String], blocks: &[Vec<&str>]) -> Vec<String> {
    seams_down(kept, blocks, &SeamsOver::default())
}

/// [`seams_down_the_blocks`] with what the solids say of two seams going before the order the blocks' rows are in: rows
/// needn't be top down, a solid's place is where it is.
fn seams_down(kept: &[String], blocks: &[Vec<&str>], solids: &SeamsOver<'_>) -> Vec<String> {
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut seams: Vec<&str> = Vec::new();
    for w in kept.iter().map(String::as_str).chain(blocks.iter().flatten().copied()) {
        at.entry(w).or_insert_with(|| {
            seams.push(w);
            seams.len() - 1
        });
    }
    // How many blocks have one seam straight above another.
    let mut above: Vec<BTreeMap<usize, usize>> = vec![BTreeMap::new(); seams.len()];
    for block in blocks {
        for pair in block.windows(2) {
            let (a, b) = (at[pair[0]], at[pair[1]]);
            if a != b && (a >= kept.len() || b >= kept.len()) {
                *above[b].entry(a).or_default() += 1;
            }
        }
    }
    let mut left: Vec<usize> = (0..seams.len()).collect();
    let mut out = Vec::with_capacity(seams.len());
    while !left.is_empty() {
        let next_kept = left[0];
        let (place, &seam) = left
            .iter()
            .enumerate()
            .filter(|&(_, &s)| s >= kept.len() || s == next_kept)
            .min_by_key(|&(_, &s)| (left.iter().filter(|&&o| solids.over(seams[o], seams[s])).count(), above[s].values().sum::<usize>(), s))
            .expect("one left");
        left.remove(place);
        for a in &mut above {
            a.remove(&seam);
        }
        out.push(seams[seam].to_string());
    }
    out
}

/// Each block's own rows with a seam, in the table's order: a block is the levels above the seam level `seam`, or those
/// below it where it's the top one.
fn rows_by_block(words: &[Vec<String>], seam: usize) -> Vec<Vec<usize>> {
    let of = if seam == 0 { &words[1..] } else { &words[..seam] };
    let mut blocks: Vec<Vec<usize>> = Vec::new();
    let mut at: HashMap<Vec<&str>, usize> = HashMap::new();
    for (row, _) in words[seam].iter().enumerate().filter(|(_, w)| !w.is_empty()) {
        let b = *at.entry(of.iter().map(|l| l[row].as_str()).collect()).or_insert_with(|| {
            blocks.push(Vec::new());
            blocks.len() - 1
        });
        blocks[b].push(row);
    }
    blocks
}

/// Each block's own seams in the order its rows list them, each once.
fn seams_by_block(words: &[Vec<String>], seam: usize) -> Vec<Vec<&str>> {
    let own = |rows: Vec<usize>| {
        rows.into_iter().map(|r| words[seam][r].as_str()).fold(Vec::new(), |mut own: Vec<&str>, w| {
            if !own.contains(&w) {
                own.push(w);
            }
            own
        })
    };
    rows_by_block(words, seam).into_iter().map(own).collect()
}

/// How near two heights are one, in metres: a seam cut by a bench has the bench's own top or floor.
const SAME_HEIGHT: f64 = 0.01;

/// In how many blocks the solids have one seam over another. In a block, a seam is over one it's higher than at both its
/// top and its floor: on a dip the two overlap in height, and still the one above has the higher of each.
#[derive(Debug, Default)]
struct SeamsOver<'a> {
    at: HashMap<&'a str, usize>,
    /// By the one above then the one below.
    blocks: Vec<u32>,
}

impl<'a> SeamsOver<'a> {
    /// From each row's solids' top and floor, none for a row without one: `words` are the table's, `seam` its seam level.
    fn of(words: &'a [Vec<String>], seam: usize, heights: &[Option<[f64; 2]>]) -> Self {
        let mut at: HashMap<&str, usize> = HashMap::new();
        for (w, _) in words[seam].iter().zip(heights).filter(|(w, h)| !w.is_empty() && h.is_some()) {
            let n = at.len();
            at.entry(w).or_insert(n);
        }
        let n = at.len();
        let mut blocks = vec![0u32; n * n];
        for rows in if n > 1 { rows_by_block(words, seam) } else { Vec::new() } {
            let mut own: Vec<(usize, [f64; 2])> = Vec::new();
            for (r, [top, floor]) in rows.into_iter().filter_map(|r| Some((r, (*heights.get(r)?)?))) {
                let s = at[words[seam][r].as_str()];
                match own.iter_mut().find(|o| o.0 == s) {
                    Some((_, h)) => *h = [h[0].max(top), h[1].min(floor)],
                    None => own.push((s, [top, floor])),
                }
            }
            for &(a, x) in &own {
                for &(b, y) in own.iter().filter(|o| o.0 != a) {
                    let higher = |k: usize| x[k] - y[k];
                    if higher(0).min(higher(1)) >= -SAME_HEIGHT && higher(0).max(higher(1)) > SAME_HEIGHT {
                        blocks[a * n + b] += 1;
                    }
                }
            }
        }
        SeamsOver { at, blocks }
    }

    fn count(&self, above: &str, below: &str) -> u32 {
        self.at.get(above).zip(self.at.get(below)).map_or(0, |(a, b)| self.blocks[a * self.at.len() + b])
    }

    /// Whether more blocks have one over the other than under it.
    fn over(&self, above: &str, below: &str) -> bool {
        self.count(above, below) > self.count(below, above)
    }

    /// Whether the solids say which of two is on top.
    fn settle(&self, a: &str, b: &str) -> bool {
        self.count(a, b) != self.count(b, a)
    }
}

/// Two seams of a level's list the wrong way round, and what says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamsWrong {
    pub level: String,
    /// The one listed above, and the one that's really over it.
    pub listed: String,
    pub over: String,
    /// How many blocks' solids have it so, and how many other pairs they have the wrong way round; none where it's only the
    /// order the blocks' rows are in that says so.
    pub solids: Option<(u32, usize)>,
}

/// Whether a level's name says it's the seam one, what columns stack under: seam or horizon, in any case. All a
/// dataflow's levels have to say so. A table's may be marked instead: ask the table, [`Table::seam_level`].
pub fn is_seam_level(level: &str) -> bool {
    level.eq_ignore_ascii_case("seam") || level.eq_ignore_ascii_case("horizon")
}

/// How many of these levels, top down, are above the seam: those that name a column of units, a block. Every level
/// but the last where none is the seam.
pub fn levels_above_seam<S: AsRef<str>>(levels: &[S]) -> usize {
    levels.iter().position(|l| is_seam_level(l.as_ref())).unwrap_or(levels.len().saturating_sub(1))
}

/// Which of a table's levels is the seam (decision 0159): the one marked, else the first named seam or horizon that isn't
/// marked as not it.
pub fn seam_among(levels: &[TableLevel]) -> Option<usize> {
    levels.iter().position(|l| l.seam == Some(true)).or_else(|| levels.iter().position(|l| l.seam.is_none() && is_seam_level(&l.name)))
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

/// The levels a table's own columns name, for a way of making a table that is told none (a CSV imported whole, a
/// table a script or a schedule writes): its words columns outside any folder, but the case it's of and any a person
/// entered (a comment is no level). The maker writes them with [`Table::levels_from_words`]; nothing reads a table's
/// levels this way afterwards (decision 0129, workstream 3).
pub fn words_as_levels(table: &Table) -> Vec<String> {
    // A table built from its inputs with no reserves dataflow (decision 0117) has the levels it's given: every words
    // field it reads would be one.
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
    /// The table's levels, top down: its own list and nothing else (decision 1; decision 0129, workstream 3).
    pub fn level_names(&self) -> Vec<String> {
        self.levels.iter().map(|l| l.name.clone()).collect()
    }

    /// Which level is the seam, what a block's rows stack under ([`seam_among`]).
    pub fn seam_level(&self) -> Option<usize> {
        seam_among(&self.levels)
    }

    /// Whether a name is the seam level's. One that isn't any of the table's levels goes by its name alone.
    pub fn is_seam(&self, level: &str) -> bool {
        match self.levels.iter().position(|l| l.name.eq_ignore_ascii_case(level)) {
            Some(i) => self.seam_level() == Some(i),
            None => is_seam_level(level),
        }
    }

    /// How many levels, top down, are above the seam: those that name a block. Every one but the last where none is it.
    pub fn levels_above_seam(&self) -> usize {
        self.seam_level().unwrap_or(self.levels.len().saturating_sub(1))
    }

    /// Each level's default word, for the levels that have one (level, word).
    pub fn level_defaults(&self) -> Vec<(String, String)> {
        self.levels.iter().filter_map(|l| l.default.as_ref().map(|d| (l.name.clone(), d.clone()))).collect()
    }

    /// Gives a table just made its levels, each one's positions taken from its rows in the level's order: how every
    /// way of making a table writes them (decision 0129, workstream 3). The levels it had are replaced.
    pub fn start_levels(&mut self, levels: Vec<TableLevel>) {
        self.levels = levels;
        self.sync_levels();
    }

    /// Names a table's levels as its words columns, with no positions kept, where it has none: for a table worked out
    /// each time it is shown and never stored (the Objects table, the units at a step), where a list of every word a
    /// row holds is of no use and costly on a large pit.
    pub fn name_levels_from_words(&mut self) {
        if self.levels.is_empty() {
            self.levels = words_as_levels(self).iter().map(|l| TableLevel::new(l)).collect();
        }
    }

    /// The table with [`Table::levels_from_words`] done: for a maker that builds its table in one expression.
    pub fn with_levels_from_words(mut self) -> Self {
        self.levels_from_words();
        self
    }

    /// Gives a table just made, and told no levels, those its own words columns name ([`words_as_levels`]); a table
    /// with levels keeps them.
    pub fn levels_from_words(&mut self) {
        if self.levels.is_empty() {
            self.start_levels(words_as_levels(self).iter().map(|l| TableLevel::new(l)).collect());
        }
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

    /// The words of one level in the order its groups are listed: by its positions where the table keeps them, a seam as
    /// first met where it doesn't, a row with none last.
    fn in_order_of<'a>(&self, level: &str, met: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
        let mut seen = std::collections::HashSet::new();
        let mut words: Vec<&str> = met.filter(|w| seen.insert(*w)).collect();
        if let Some(p) = self.positions(level) {
            let at: HashMap<&str, usize> = p.iter().enumerate().map(|(i, w)| (w.as_str(), i)).collect();
            let place = |w: &str| at.get(w).copied().unwrap_or(usize::MAX);
            words.sort_by(|a, b| place(a).cmp(&place(b)).then_with(|| natural(a, b)));
        } else if !self.is_seam(level) {
            words.sort_by(|a, b| self.level_order(level, a, b));
        }
        words.sort_by_key(|w| w.is_empty());
        words
    }

    fn words_at(&self, level: &str) -> Option<&Vec<Option<String>>> {
        match self.column(level).map(|c| &c.values) {
            Some(ColumnValues::Text(v)) => Some(v),
            _ => None,
        }
    }

    /// The table's rows in its own order, as its grid lists them: by its levels, top down, each in its positions' order,
    /// then as the rows are held; a table with no levels as its rows are held. What `rows(…)` steps along (decision 0151).
    pub fn own_order(&self) -> Vec<u32> {
        let n = self.rows();
        let mut order: Vec<u32> = (0..n as u32).collect();
        // Each row's group so far, numbered in the order the groups are listed.
        let mut group = vec![0u32; n];
        for level in self.level_names() {
            let Some(words) = self.words_at(&level) else { continue };
            let word = |r: usize| words[r].as_deref().unwrap_or("");
            let mut keys: Vec<u32> = Vec::with_capacity(n);
            if self.positions(&level).is_none() && self.is_seam(&level) {
                // As first met under each group, for a seam the table keeps no order of.
                let mut met: HashMap<(u32, &str), u32> = HashMap::new();
                for (r, &g) in group.iter().enumerate() {
                    let at = *met.entry((g, word(r))).or_insert(r as u32);
                    keys.push(if word(r).is_empty() { u32::MAX } else { at });
                }
            } else {
                let listed = self.in_order_of(&level, (0..n).map(word));
                let at: HashMap<&str, u32> = listed.iter().enumerate().map(|(i, w)| (*w, i as u32)).collect();
                keys.extend((0..n).map(|r| at[word(r)]));
            }
            order.sort_by_key(|&r| (group[r as usize], keys[r as usize]));
            let mut next = vec![0u32; n];
            for pair in order.windows(2) {
                let (a, b) = (pair[0] as usize, pair[1] as usize);
                next[b] = next[a] + u32::from((group[a], keys[a]) != (group[b], keys[b]));
            }
            group = next;
        }
        order
    }

    /// The last of some rows in the table's own order ([`Table::own_order`]), found without ordering the rest.
    pub fn last_row(&self, rows: &[usize]) -> Option<usize> {
        let mut left = rows.to_vec();
        for level in self.level_names() {
            let Some(words) = self.words_at(&level) else { continue };
            let word = |r: usize| words[r].as_deref().unwrap_or("");
            left.sort_unstable();
            let last = self.in_order_of(&level, left.iter().map(|&r| word(r))).last().copied()?.to_string();
            left.retain(|&r| word(r) == last);
        }
        left.into_iter().max()
    }

    /// Keeps the positions of the table's levels up to date with its rows (decision 1); a table with no levels stays
    /// with none. A word a row holds that an Open level's positions haven't is added at the end, in that level's order, a
    /// seam where the blocks have it ([`seams_down_the_blocks`]), and returned (level, word), so a run or an import can
    /// say so; none is dropped and none already listed moves. A Fixed level's list is never
    /// added to (decision 0119): its words off the list are [`Table::off_lists`].
    pub fn sync_levels(&mut self) -> Vec<(String, String)> {
        let mut added = Vec::new();
        let (words, seam) = (self.level_words(), self.seam_level());
        for (i, level) in self.levels.iter_mut().enumerate() {
            if level.fixed {
                continue;
            }
            let mut seen: Vec<String> = Vec::new();
            for w in &words[i] {
                if !w.is_empty() && !level.positions.contains(w) && !seen.contains(w) {
                    seen.push(w.clone());
                }
            }
            if seam == Some(i) && !seen.is_empty() {
                let order = seams_down_the_blocks(&level.positions, &seams_by_block(&words, i));
                added.extend(order.iter().filter(|w| seen.contains(w)).map(|w| (level.name.clone(), w.clone())));
                level.positions = order;
                continue;
            }
            let new = in_level_order(&level.name, seen);
            added.extend(new.iter().map(|w| (level.name.clone(), w.clone())));
            level.positions.extend(new);
        }
        added
    }

    /// The seam level's words as the blocks have them, top down, whatever its list says: what Levels… puts it in as the
    /// data brings them. `heights` is each row's solids' top and floor, and goes first; where they don't say, or there are
    /// none, the order each block's rows are in. Empty for any other level.
    pub fn seams_as_the_blocks_have_them(&self, heights: &[Option<[f64; 2]>]) -> Vec<Vec<String>> {
        let Some(seam) = self.seam_level() else { return vec![Vec::new(); self.levels.len()] };
        let words = self.level_words();
        (0..self.levels.len()).map(|i| if i == seam { seams_down(&[], &seams_by_block(&words, i), &SeamsOver::of(&words, i, heights)) } else { Vec::new() }).collect()
    }

    /// Two seams of the table's seam level listed the wrong way round. Its solids say so whoever made the list: `heights`
    /// is each row's top and floor. Seams they don't settle go by the blocks' rows, and only where the list is no more than
    /// the order its words were first met in, how every one was made before 30 December 2026: one a planner has put in any
    /// other order is theirs. A pair is said only where [`Table::seams_as_the_blocks_have_them`] puts it right.
    pub fn seams_out_of_order(&self, heights: &[Option<[f64; 2]>]) -> Option<SeamsWrong> {
        let i = self.seam_level().filter(|&i| self.levels[i].positions.len() > 1)?;
        let (words, list) = (self.level_words(), &self.levels[i].positions);
        let solids = SeamsOver::of(&words, i, heights);
        let blocks = seams_by_block(&words, i);
        let order = seams_down(&[], &blocks, &solids);
        let place: HashMap<&str, usize> = list.iter().enumerate().map(|(k, w)| (w.as_str(), k)).collect();
        let listed_under = |a: &str, b: &str| place.get(a).zip(place.get(b)).is_some_and(|(a, b)| a > b);
        let wrong = |over: &str, listed: &str, solids| SeamsWrong { level: self.levels[i].name.clone(), listed: listed.into(), over: over.into(), solids };
        let pairs = order.iter().enumerate().flat_map(|(k, a)| order[k + 1..].iter().map(move |b| (a.as_str(), b.as_str())));
        let by_solids: Vec<(&str, &str)> = pairs.filter(|(a, b)| solids.over(a, b) && listed_under(a, b)).collect();
        // The pair most blocks show, the first of them down the pit.
        if let Some(&(a, b)) = by_solids.iter().rev().max_by_key(|(a, b)| solids.count(a, b)) {
            return Some(wrong(a, b, Some((solids.count(a, b), by_solids.len() - 1))));
        }
        let mut met: Vec<&String> = Vec::new();
        for w in words[i].iter().filter(|w| !w.is_empty()) {
            if !met.contains(&w) {
                met.push(w);
            }
        }
        if !met.iter().copied().eq(list.iter()) {
            return None;
        }
        // Only a pair the blocks really have the other way round: where they say nothing either order will do.
        let own: BTreeSet<(&str, &str)> = blocks.iter().flat_map(|b| b.windows(2).map(|p| (p[0], p[1]))).collect();
        order.windows(2).map(|p| (p[0].as_str(), p[1].as_str())).chain(own.iter().copied()).find(|(a, b)| listed_under(a, b) && !solids.settle(a, b) && own.contains(&(*a, *b)) && !own.contains(&(*b, *a))).map(|(a, b)| wrong(a, b, None))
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
        let seams: Vec<&str> = levels.iter().filter(|l| l.seam == Some(true)).map(|l| l.name.as_str()).collect();
        if seams.len() > 1 {
            return Err(format!("{} are each marked as the seam: a table has one seam level", seams.join(" and ")));
        }
        // A mark is kept only where it says what the names don't: one not the seam, of a name that says it is and with no
        // other marked; one the seam, where its name alone wouldn't make it so.
        let any = !seams.is_empty();
        levels.iter_mut().filter(|l| l.seam == Some(false) && (any || !is_seam_level(&l.name))).for_each(|l| l.seam = None);
        if let Some(i) = levels.iter().position(|l| l.seam == Some(true)) {
            levels[i].seam = None;
            if seam_among(&levels) != Some(i) {
                levels[i].seam = Some(true);
            }
        }
        let rows = self.rows();
        let mut next = self.clone();
        for name in &made {
            next.columns.push(TableColumn { kind: ColumnKind::Source, ..TableColumn::text(name, vec![None; rows]) });
        }
        next.levels = levels;
        // A level only now the seam, its list as its words sort: nobody ordered it, so its blocks do.
        let was = self.seam_level().map(|i| self.levels[i].name.as_str());
        let newly = |l: &TableLevel| was != Some(l.name.as_str()) && self.levels.iter().any(|k| k.name == l.name);
        let unordered = |l: &TableLevel| !l.fixed && l.positions.is_sorted_by(|a, b| natural(a, b) != Ordering::Greater);
        let sorted = next.seam_level().map(|i| &mut next.levels[i]).filter(|l| newly(l) && unordered(l)).map(|l| (l.name.clone(), std::mem::take(&mut l.positions)));
        next.check_nodes()?;
        let mut added = next.sync_levels();
        if let Some((level, had)) = sorted {
            added.retain(|(l, w)| *l != level || !had.contains(w));
            // A word no row holds stays on the list, at the end.
            let list = &mut next.levels.iter_mut().find(|l| l.name == level).expect("just set").positions;
            let gone: Vec<String> = had.into_iter().filter(|w| !list.contains(w)).collect();
            list.extend(gone);
        }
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
        let seam = self.seam_level();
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
    /// numbers that adds up, and its factor a column of numbers, each found beside the field or by its full name. A
    /// calculated column may be weighted by another that gives numbers (Table calculations plan, TC1).
    pub fn check_rules(&self) -> Result<(), String> {
        // A column's kind and rule: whether it holds numbers, and how it adds up.
        let found = |field: &str, name: &str, calculated: bool| -> Option<(String, bool, Option<&FieldRule>)> {
            let path = Self::named_beside(field, name);
            self.column(&path)
                .map(|c| (path.clone(), matches!(c.values, ColumnValues::Number(_)), c.rule.as_ref()))
                .or_else(|| self.calculated.iter().find(|c| calculated && c.name == path && c.name != field).map(|c| (path.clone(), !c.words, Some(&c.rule))))
        };
        let check = |field: &str, rule: &FieldRule, calculated: bool| -> Result<(), String> {
            let Some(w) = rule.weight() else { return Ok(()) };
            let (weight, numbers, adds) = found(field, &w.field, calculated).ok_or_else(|| format!("{field} is weighted by {}, which the table hasn't", w.field))?;
            if !numbers {
                return Err(format!("{field} is weighted by {weight}, which isn't a column of numbers"));
            }
            if adds != Some(&FieldRule::AddsUp) {
                return Err(format!("{field} can't be weighted by {weight}: a weight has to add up (tonnes, a volume), and {weight} doesn't"));
            }
            if let Some(t) = &w.times {
                let (factor, numbers, _) = found(field, t, calculated).ok_or_else(|| format!("{field} is weighted by {} × {t}, and the table hasn't {t}", w.field))?;
                if !numbers {
                    return Err(format!("{field}'s weight factor {factor} isn't a column of numbers"));
                }
            }
            Ok(())
        };
        for c in &self.columns {
            if let Some(r) = &c.rule {
                check(&c.name, r, false)?;
            }
        }
        for c in &self.calculated {
            check(&c.name, &c.rule, true)?;
        }
        Ok(())
    }

    /// The full name a name beside a field means: in the field's folders, unless it holds a `\` or the field is in none.
    pub fn named_beside(field: &str, name: &str) -> String {
        match field.rsplit_once('\\') {
            Some((folder, _)) if !name.contains('\\') => format!("{folder}\\{name}"),
            _ => name.to_string(),
        }
    }

    /// The column a name means for a field, as a total finds a weight: beside it, in its folders, unless the name holds a
    /// `\` or the field is in no folder; then the name as it stands.
    pub fn beside<'a>(&'a self, field: &str, name: &'a str) -> Option<&'a str> {
        self.column(&Self::named_beside(field, name)).map(|c| c.name.as_str())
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

    /// Keeps a fraction set whose columns a step writes (0135): no columns are added. One already on the table is taken
    /// over where it has nothing in it, its empty columns taken off for the step to write; one with values is refused.
    pub fn keep_fraction_set(&mut self, set: FractionSet) -> Result<(), String> {
        set.check()?;
        let its = |c: &TableColumn| c.name.split('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(&set.name));
        let filled = |c: &TableColumn| match &c.values {
            ColumnValues::Number(v) => v.iter().any(Option::is_some),
            ColumnValues::Text(v) => v.iter().any(Option::is_some),
        };
        let named = self.fraction_sets.iter().any(|s| s.name.eq_ignore_ascii_case(&set.name));
        if self.columns.iter().any(|c| its(c) && (!named || filled(c))) {
            return Err(format!("the table already has {} with values in it: give this one another name", set.name));
        }
        self.columns.retain(|c| !its(c));
        self.fraction_sets.retain(|s| !s.name.eq_ignore_ascii_case(&set.name));
        self.fraction_sets.push(set);
        Ok(())
    }
}

/// A field's values added up over some rows by a rule (decision 3), over the rows with a value: summed; weighted by its
/// weight (each row's weight field, times its factor where named, found beside the field); the largest or smallest of
/// a field the same for all of it; a ratio's sums divided. None where no row has a value or weight, for a field the same
/// for all of it that shows nothing, and for one worked out again by its formula, which its caller works. A block's own
/// measure is totalled by block ([`BlockTotal`]).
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
            (all != 0.0).then_some(sum / all)
        }
        FieldRule::Same(SameTotal::Largest) => rows.iter().filter_map(|&i| values[i]).reduce(f64::max),
        FieldRule::Same(SameTotal::Smallest) => rows.iter().filter_map(|&i| values[i]).reduce(f64::min),
        FieldRule::Same(SameTotal::Last) => table.last_row(rows).and_then(|r| values[r]),
        FieldRule::Same(SameTotal::Words | SameTotal::Nothing) | FieldRule::FromInputs => None,
        FieldRule::Ratio { of, per } => {
            let (Some(of), Some(per)) = (numbers(of), numbers(per)) else { return None };
            let (top, bottom) = rows.iter().fold((0.0, 0.0), |(a, b), &i| (a + of[i].unwrap_or(0.0), b + per[i].unwrap_or(0.0)));
            (bottom != 0.0).then_some(top / bottom)
        }
        // The areas are those of the `area` in the field's own folder; a field in no folder has none, as before.
        FieldRule::ByBlock(how) => total_by_block(table, *how, values, field.contains('\\').then(|| numbers("area")).flatten(), rows),
    }
}

/// Each row's block: its words on the levels above the seam (the column a reserves run makes) and its case; every
/// level but the last where the table has no seam level.
fn blocks_of(table: &Table, rows: &[usize]) -> Vec<String> {
    let levels = table.level_names();
    let upper = table.levels_above_seam();
    let words: Vec<&Vec<Option<String>>> = levels[..upper]
        .iter()
        .chain(std::iter::once(&"case".to_string()))
        .filter_map(|l| match table.column(l).map(|c| &c.values) {
            Some(ColumnValues::Text(v)) => Some(v),
            _ => None,
        })
        .collect();
    rows.iter().map(|&i| words.iter().map(|v| v[i].as_deref().unwrap_or("")).collect::<Vec<_>>().join("\u{1}")).collect()
}

/// A block's own measure over some rows (decision 0086): a row its own; above it, by block. A thickness is added down a
/// block (its benches and seams stacked) and averaged over blocks by their areas; an area is each block's largest,
/// added over blocks; a length is a block's own, with none above it; a width or a dip is a block's own, averaged over
/// blocks by their areas. A block's area is the largest of its rows'; with no areas the average is a plain one.
fn total_by_block(table: &Table, how: BlockTotal, v: &[Option<f64>], area: Option<&Vec<Option<f64>>>, rows: &[usize]) -> Option<f64> {
    let held: Vec<usize> = rows.iter().copied().filter(|&i| v[i].is_some()).collect();
    if held.is_empty() {
        return None;
    }
    // Each block's added thickness or largest value, and its largest area.
    let mut blocks: Vec<(String, f64, Option<f64>)> = Vec::new();
    for (i, block) in held.iter().zip(blocks_of(table, &held)) {
        let x = v[*i].unwrap_or(0.0);
        let a = area.and_then(|a| a[*i]);
        match blocks.iter_mut().find(|b| b.0 == block) {
            Some(b) => {
                b.1 = if how == BlockTotal::Stacked { b.1 + x } else { b.1.max(x) };
                b.2 = match (b.2, a) {
                    (Some(p), Some(q)) => Some(p.max(q)),
                    (p, q) => p.or(q),
                };
            }
            None => blocks.push((block, x, a)),
        }
    }
    match how {
        BlockTotal::Own => (blocks.len() == 1).then(|| blocks[0].1),
        BlockTotal::Footprint => Some(blocks.iter().map(|b| b.1).sum()),
        BlockTotal::Stacked | BlockTotal::ByArea => {
            let weighed: f64 = blocks.iter().map(|b| b.2.unwrap_or(0.0)).sum();
            if weighed > 0.0 {
                Some(blocks.iter().map(|b| b.1 * b.2.unwrap_or(0.0)).sum::<f64>() / weighed)
            } else {
                Some(blocks.iter().map(|b| b.1).sum::<f64>() / blocks.len() as f64)
            }
        }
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
                TableColumn::adding("Insitu\\Coal\\volume", "m3", FieldRule::AddsUp, n(&[1_000.0, 3_000.0])),
                TableColumn::adding("Insitu\\Coal\\rd", "t/m3", FieldRule::by_volume(), n(&[1.4, 1.5])),
                TableColumn::adding("Insitu\\Coal\\ash", "%", FieldRule::by_tonnes("rd"), n(&[10.0, 20.0])),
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
                TableColumn::adding("Insitu\\waste", "bcm", FieldRule::AddsUp, n(&[100_000.0, 50_000.0])),
                TableColumn::adding("Insitu\\coal", "t", FieldRule::AddsUp, n(&[20_000.0, 5_000.0])),
                TableColumn::adding("Insitu\\strip_ratio", "bcm/t", FieldRule::Ratio { of: "waste".into(), per: "coal".into() }, n(&[5.0, 10.0])),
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

    /// One strip, as a reserves run writes it: block B10 with seam U on benches 110 and 100 (3 m and 2 m over 1,000 m²)
    /// and seam L (1.5 m over 1,200 m²), 100 m long, 50 m wide, dipping 4°; block B2 with seam U (4 m over 3,000 m²),
    /// 120 m long, 30 m wide, dipping 8°. Every measure says in its rule how it totals over blocks.
    fn by_block() -> Table {
        let coal = |name: &str, unit: &str, rule: FieldRule, v: &[f64]| TableColumn::adding(&format!("ROM\\Coal\\{name}"), unit, rule, n(v));
        Table {
            columns: vec![
                TableColumn::text("case", w(&["Base"; 4])),
                TableColumn::text("strip", w(&["1"; 4])),
                TableColumn::text("block", w(&["B10", "B10", "B10", "B2"])),
                TableColumn::text("seam", w(&["U", "U", "L", "U"])),
                TableColumn::text("bench", w(&["110", "100", "", ""])),
                coal("thickness", "m", FieldRule::stacked(), &[3.0, 2.0, 1.5, 4.0]),
                coal("area", "m2", FieldRule::footprint(), &[1_000.0, 1_000.0, 1_200.0, 3_000.0]),
                coal("length", "m", FieldRule::block_own(), &[100.0, 100.0, 100.0, 120.0]),
                coal("width", "m", FieldRule::block_by_area(), &[50.0, 50.0, 50.0, 30.0]),
                coal("dip", "deg", FieldRule::block_by_area(), &[4.0, 4.0, 4.0, 8.0]),
                // A name the table never knew, by the same rules: its rule says how, not its name.
                coal("cover", "m", FieldRule::stacked(), &[3.0, 2.0, 1.5, 4.0]),
                // In no folder there are no areas beside it.
                TableColumn::adding("dip", "deg", FieldRule::block_by_area(), n(&[4.0, 4.0, 4.0, 8.0])),
            ],
            levels: ["strip", "block", "seam", "bench"].iter().map(|l| TableLevel::new(l)).collect(),
            ..Default::default()
        }
    }

    /// Each answer by hand from the numbers in [`by_block`]; exact but for the two area-weighted averages, to 1e-12.
    #[test]
    fn a_block_s_own_measure_totals_by_block_from_its_rule() {
        let t = by_block();
        let at = |name: &str, rows: &[usize]| total_of(&t, &format!("ROM\\Coal\\{name}"), rows);
        let close = |got: Option<f64>, want: f64| (got.unwrap() - want).abs() < 1e-12;
        // A row is its own.
        assert_eq!((at("thickness", &[1]), at("area", &[2]), at("length", &[3]), at("dip", &[3])), (Some(2.0), Some(1_200.0), Some(120.0), Some(8.0)));
        // Within a block: a thickness stacked down it (3 + 2, then + 1.5); its area the largest of its rows, not 3,200.
        assert_eq!((at("thickness", &[0, 1]), at("thickness", &[0, 1, 2])), (Some(5.0), Some(6.5)));
        assert_eq!((at("area", &[0, 1]), at("area", &[0, 1, 2])), (Some(1_000.0), Some(1_200.0)));
        assert_eq!((at("length", &[0, 1, 2]), at("width", &[0, 1, 2]), at("dip", &[0, 1, 2])), (Some(100.0), Some(50.0), Some(4.0)));
        // Over blocks: thickness (6.5 x 1,200 + 4 x 3,000) / 4,200; areas added, 1,200 + 3,000; a length has none; a
        // width (50 x 1,200 + 30 x 3,000) / 4,200 and a dip (4 x 1,200 + 8 x 3,000) / 4,200.
        let all = [0, 1, 2, 3];
        assert!(close(at("thickness", &all), 19_800.0 / 4_200.0));
        assert_eq!((at("area", &all), at("length", &all)), (Some(4_200.0), None));
        assert!(close(at("width", &all), 150_000.0 / 4_200.0));
        assert!(close(at("dip", &all), 28_800.0 / 4_200.0));
        // The rule decides, not the name: `cover` totals as the thickness does.
        assert_eq!((at("cover", &[0, 1, 2]), at("cover", &all)), (at("thickness", &[0, 1, 2]), at("thickness", &all)));
        // No areas beside it: a plain average over the blocks, (4 + 8) / 2.
        assert_eq!(total_of(&t, "dip", &all), Some(6.0));
        // Rows with no value are left out; none at all is none.
        assert_eq!((at("thickness", &[]), at("area", &[])), (None, None));
        // Two cases of one block are two blocks: B10's thickness in Base and in another case is not stacked.
        let mut two = by_block();
        if let ColumnValues::Text(v) = &mut two.columns[0].values {
            v[1] = Some("50m".into());
        }
        let c = two.column("ROM\\Coal\\thickness").unwrap();
        let ColumnValues::Number(v) = &c.values else { panic!() };
        assert_eq!(total(&two, "ROM\\Coal\\thickness", c.rule.as_ref().unwrap(), v, &[0, 1]), Some(2.5), "(3 x 1,000 + 2 x 1,000) / 2,000");
    }

    /// The seam marked whatever it's called (decision 0159), with [`by_block`]'s own answers, and only as it needs to be.
    #[test]
    fn a_level_marked_as_the_seam_is_it_whatever_its_called() {
        let levels = |marks: [Option<bool>; 4]| -> Vec<TableLevel> { ["pit", "Seam", "Horizon", "Ply"].iter().zip(marks).map(|(n, seam)| TableLevel { seam, ..TableLevel::new(n) }).collect() };
        assert_eq!(seam_among(&levels([None; 4])), Some(1), "by name");
        assert_eq!(seam_among(&levels([None, None, None, Some(true)])), Some(3), "a mark before a name");
        assert_eq!(seam_among(&levels([None, Some(false), None, None])), Some(2), "one marked not the seam isn't it");
        assert_eq!(seam_among(&levels([None, Some(false), Some(false), None])), None);
        let mut t = by_block();
        t.columns[3].name = "Ply".into();
        t.levels[2] = TableLevel::new("Ply");
        assert_eq!((t.seam_level(), t.is_seam("Ply")), (None, false));
        // Marked beside the bench level below it, a block is the levels above it again.
        let mut next = t.levels.clone();
        next[2].seam = Some(true);
        t.set_levels(next).unwrap();
        assert_eq!((t.seam_level(), t.levels_above_seam(), t.is_seam("ply")), (Some(2), 2, true));
        assert_eq!(total_of(&t, "ROM\\Coal\\thickness", &[0, 1, 2]), Some(6.5));
        // A mark the names say already isn't kept, and two are refused.
        let mut all = vec![TableLevel::new("strip"), TableLevel::new("block"), TableLevel::new("seam").as_seam(), TableLevel::new("bench")];
        let mut u = by_block();
        u.set_levels(all.clone()).unwrap();
        assert!(u.levels.iter().all(|l| l.seam.is_none()));
        all[1].seam = Some(true);
        assert_eq!(u.set_levels(all).unwrap_err(), "block and seam are each marked as the seam: a table has one seam level");
        // What an older file holds reads as it did.
        assert_eq!(serde_json::from_value::<TableLevel>(serde_json::json!({ "name": "Ply" })).unwrap(), TableLevel::new("Ply"));
        assert_eq!(serde_json::to_value(TableLevel::new("Ply").as_seam()).unwrap(), serde_json::json!({ "name": "Ply", "seam": true }));
    }

    /// One seam test (decision 0129, workstream 3): a level named seam or horizon, in any case, is the seam, so a
    /// block is the levels above it. The answers are those of [`by_block`], by hand: B10's thickness 3 + 2 + 1.5, the
    /// strip's (6.5 x 1,200 + 4 x 3,000) / 4,200 to 1e-12, its area 1,200 + 3,000. Read as all levels but the last,
    /// B10's seams would be two blocks and its thickness (5 x 1,000 + 1.5 x 1,200) / 2,200.
    #[test]
    fn a_block_is_the_levels_above_the_seam_level_however_it_is_spelt() {
        for seam in ["seam", "Seam", "horizon", "HORIZON"] {
            let mut t = by_block();
            t.columns[3].name = seam.into();
            t.levels[2].name = seam.into();
            let at = |name: &str, rows: &[usize]| total_of(&t, &format!("ROM\\Coal\\{name}"), rows);
            assert_eq!(at("thickness", &[0, 1, 2]), Some(6.5), "{seam}");
            assert!((at("thickness", &[0, 1, 2, 3]).unwrap() - 19_800.0 / 4_200.0).abs() < 1e-12, "{seam}");
            assert_eq!(at("area", &[0, 1, 2, 3]), Some(4_200.0), "{seam}");
        }
        assert!(is_seam_level("Horizon") && is_seam_level("SEAM") && !is_seam_level("seams") && !is_seam_level("bench"));
        assert_eq!(levels_above_seam(&["pit", "strip", "block", "Horizon", "bench"]), 3);
        assert_eq!(levels_above_seam(&["pit", "stage", "bench"]), 2, "no seam level: all but the last");
        assert_eq!((levels_above_seam(&["seam"]), levels_above_seam::<&str>(&[])), (0, 0));
    }

    /// A level's default word (decision 0129, workstream 3) is on the level: written only where it has one, read back
    /// the same, and a blank one is none.
    #[test]
    fn a_level_keeps_its_default_word_and_a_table_says_them() {
        let pit = TableLevel::new("pit").with_default(Some("Pit"));
        assert_eq!(serde_json::to_value(&pit).unwrap(), serde_json::json!({ "name": "pit", "default": "Pit" }));
        assert_eq!(serde_json::to_value(TableLevel::new("strip")).unwrap(), serde_json::json!({ "name": "strip" }));
        assert_eq!(serde_json::from_value::<TableLevel>(serde_json::json!({ "name": "pit", "default": "Pit" })).unwrap(), pit);
        assert_eq!(TableLevel::new("pit").with_default(Some("  ")).default, None);
        let t = Table { levels: vec![pit, TableLevel::new("strip"), TableLevel::new("block").with_default(Some("None yet"))], ..Default::default() };
        assert_eq!(t.level_defaults(), [("pit".to_string(), "Pit".to_string()), ("block".to_string(), "None yet".to_string())]);
    }

    /// A rule's words, as the schema sheet and a script write them, read back as the same rule; and its JSON.
    #[test]
    fn a_rule_s_words_and_its_json_read_back_as_the_same_rule() {
        let rules = [
            (FieldRule::AddsUp, "adds", r#"{"by":"sum"}"#),
            (FieldRule::by_volume(), "weighted by volume", r#"{"by":"weighted_by","field":"volume"}"#),
            (FieldRule::by_tonnes("rd"), "weighted by volume × rd", r#"{"by":"weighted_by","field":"volume","times":"rd"}"#),
            (FieldRule::Approximate(WeightBy::field("tonnes")), "approximate by tonnes", r#"{"by":"approximate","field":"tonnes"}"#),
            (FieldRule::Same(SameTotal::Nothing), "same", r#"{"by":"same","total":"nothing"}"#),
            (FieldRule::largest(), "same largest", r#"{"by":"same","total":"largest"}"#),
            (FieldRule::smallest(), "same smallest", r#"{"by":"same","total":"smallest"}"#),
            (FieldRule::Same(SameTotal::Words), "same words", r#"{"by":"same","total":"words"}"#),
            (FieldRule::Same(SameTotal::Last), "same last", r#"{"by":"same","total":"last"}"#),
            (FieldRule::Ratio { of: "waste".into(), per: "coal".into() }, "ratio of waste per coal", r#"{"by":"ratio","of":"waste","per":"coal"}"#),
            (FieldRule::FromInputs, "worked out again", r#"{"by":"from_inputs"}"#),
            (FieldRule::stacked(), "block stacked", r#"{"by":"block","total":"stacked"}"#),
            (FieldRule::footprint(), "block footprint", r#"{"by":"block","total":"footprint"}"#),
            (FieldRule::block_own(), "block own", r#"{"by":"block","total":"own"}"#),
            (FieldRule::block_by_area(), "block by area", r#"{"by":"block","total":"by_area"}"#),
        ];
        for (rule, words, json) in &rules {
            assert_eq!(rule.token(), *words);
            assert_eq!(FieldRule::from_token(words).as_ref(), Some(rule), "{words}");
            assert_eq!(FieldRule::from_token(&format!("  {}  ", words.to_uppercase().replace('×', "x"))).map(|r| r.token().to_lowercase()), Some(words.to_lowercase()), "any case, x for ×");
            assert_eq!(serde_json::to_string(rule).unwrap(), *json);
            assert_eq!(serde_json::from_str::<FieldRule>(json).unwrap(), *rule);
            assert!(!rule.words().is_empty());
        }
        for none in ["", "block", "block stack", "average", "weighted", "ratio of waste"] {
            assert_eq!(FieldRule::from_token(none), None, "{none}");
        }
        assert!(serde_json::from_str::<FieldRule>(r#"{"by":"block"}"#).is_err(), "a by-block rule says how");
        assert!(serde_json::from_str::<FieldRule>(r#"{"by":"block","total":"largest"}"#).is_err());
        assert_eq!(FieldRule::stacked().words(), "stacked down a block");
        // A column made with no rule starts with its measure's, by the last part of its name as written.
        assert_eq!(FieldRule::of_measure("ROM\\Coal\\thickness"), Some(FieldRule::stacked()));
        assert_eq!((FieldRule::of_measure("area"), FieldRule::of_measure("length")), (Some(FieldRule::footprint()), Some(FieldRule::block_own())));
        assert_eq!((FieldRule::of_measure("Waste\\width"), FieldRule::of_measure("dip")), (Some(FieldRule::block_by_area()), Some(FieldRule::block_by_area())));
        for other in ["Thickness", "true_thickness", "plan_area", "thickness\\min", "volume", ""] {
            assert_eq!(FieldRule::of_measure(other), None, "{other}");
        }
        assert_eq!(FieldRule::footprint().words(), "a block's footprint");
        assert_eq!(FieldRule::block_own().words(), "a block's own");
        assert_eq!(FieldRule::block_by_area().words(), "a block's own, averaged by area");
    }

    /// Held out of order: B10 before B2, strip 10 before strip 2, a row with no strip first, a strip's seams top down as
    /// its rows list them. In its own order strip 2 comes before 10 and B2 before B10; positions, where kept, go first.
    #[test]
    fn a_table_s_own_order_is_its_levels_order() {
        let w = |v: &[&str]| v.iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect::<Vec<_>>();
        let t = Table {
            columns: vec![
                TableColumn::text("strip", w(&["", "10", "2", "2", "2", "10", "2"])),
                TableColumn::text("block", w(&["B1", "B1", "B10", "B2", "B2", "B1", "B10"])),
                TableColumn::text("seam", w(&["U", "M", "L", "U", "L", "L", "U"])),
                TableColumn::number("t", "t", (0..7).map(|i| Some(f64::from(i))).collect()),
            ],
            levels: vec![TableLevel::new("strip"), TableLevel::new("block"), TableLevel::new("seam")],
            ..Default::default()
        };
        // Strip 2: B2 U, B2 L, B10 L, B10 U (as met); strip 10: B1 M, B1 L; then the row with no strip.
        assert_eq!(t.own_order(), [3, 4, 2, 6, 1, 5, 0]);
        assert_eq!((t.last_row(&[2, 3, 4, 6]), t.last_row(&[3, 4]), t.last_row(&[1, 5, 3]), t.last_row(&[])), (Some(6), Some(4), Some(5), None));
        let ColumnValues::Number(v) = &t.columns[3].values else { panic!("numbers") };
        assert_eq!(total(&t, "t", &FieldRule::Same(SameTotal::Last), v, &[6, 2, 3]), Some(6.0), "whatever order they're given in");
        let mut kept = t.clone();
        kept.levels[1].positions = vec!["B10".into(), "B2".into(), "B1".into()];
        kept.levels[2].positions = vec!["U".into(), "M".into(), "L".into()];
        assert_eq!(kept.own_order(), [6, 2, 3, 4, 1, 5, 0]);
        // With no levels, as its rows are held.
        assert_eq!(Table { levels: Vec::new(), ..t }.own_order(), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn a_rule_is_read_in_todays_names_and_no_others() {
        let column = r#"{"name":"ash","unit":"%","rule":{"by":"weighted_by","field":"volume","times":"rd"},"kind":"number","values":[10.0]}"#;
        let c: TableColumn = serde_json::from_str(column).unwrap();
        assert_eq!(c.rule, Some(FieldRule::WeightedBy(WeightBy::times("volume", "rd"))));
        assert_eq!(serde_json::to_string(&c).unwrap(), column, "written as it was read");
        let read = |j: &str| serde_json::from_str::<FieldRule>(j);
        assert_eq!(read(r#"{"by":"sum"}"#).unwrap(), FieldRule::AddsUp);
        assert_eq!(read(r#"{"by":"same","total":"largest"}"#).unwrap(), FieldRule::Same(SameTotal::Largest));
        assert_eq!(read(r#"{"by":"same"}"#).unwrap(), FieldRule::Same(SameTotal::Nothing));
        assert_eq!(read(r#"{"by":"from_inputs"}"#).unwrap(), FieldRule::FromInputs);
        assert_eq!(read(r#"{"by":"weighted_by","field":"Insitu\\Coal\\tonnes"}"#).unwrap(), FieldRule::WeightedBy(WeightBy::field("Insitu\\Coal\\tonnes")));
        assert_eq!(read(r#"{"by":"ratio","of":"waste","per":"coal"}"#).unwrap(), FieldRule::Ratio { of: "waste".into(), per: "coal".into() });
        // The names of before decision 0111 are rewritten as an older file opens (decision 0129), and refused here.
        for older in [r#"{"by":"volume"}"#, r#"{"by":"mass","density":"rd"}"#, r#"{"by":"max"}"#, r#"{"by":"min"}"#, r#"{"by":"weighted_by","column":"volume"}"#] {
            assert!(read(older).is_err(), "{older}");
        }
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
        let mut t = grid();
        t.levels = ["pit", "strip", "block", "seam"].iter().map(|l| TableLevel::new(l)).collect();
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

    /// Rows of strip, block and seam, in the order given.
    fn stacked(rows: &[(&str, &str, &str)]) -> Table {
        let col = |k: usize| rows.iter().map(|r| Some([r.0, r.1, r.2][k].to_string())).collect();
        let mut t = Table { columns: vec![TableColumn::text("strip", col(0)), TableColumn::text("block", col(1)), TableColumn::text("seam", col(2))], ..Default::default() };
        t.levels_from_words();
        t
    }

    #[test]
    fn seams_go_by_every_blocks_own_order_not_the_first_strips() {
        // Strip 1 is at the subcrop: only the overburden and the lowest seam. By hand the stack is OB, U, M, L.
        let rows = [("1", "B1", "OB"), ("1", "B1", "L"), ("2", "B1", "OB"), ("2", "B1", "M"), ("2", "B1", "L"), ("3", "B1", "OB"), ("3", "B1", "U"), ("3", "B1", "M"), ("3", "B1", "L")];
        let mut t = stacked(&rows);
        assert_eq!(t.positions("seam").unwrap(), ["OB", "U", "M", "L"]);
        assert_eq!(t.seams_out_of_order(&[]), None);
        // The same rows with strip 3 brought by a later run: its new seam goes in where its block has it.
        let mut later = stacked(&rows[..5]);
        assert_eq!(later.positions("seam").unwrap(), ["OB", "M", "L"]);
        later.columns = t.columns.clone();
        assert_eq!(later.sync_levels(), vec![("strip".to_string(), "3".to_string()), ("seam".to_string(), "U".to_string())]);
        assert_eq!(later.positions("seam").unwrap(), ["OB", "U", "M", "L"]);
        // A list as it used to be made is told, with a pair to look at, and put right as the blocks list it.
        t.levels[2].positions = ["OB", "L", "M", "U"].map(String::from).to_vec();
        assert!(t.sync_levels().is_empty(), "a list already kept never moves by itself");
        assert_eq!(t.seams_out_of_order(&[]), Some(SeamsWrong { level: "seam".into(), listed: "M".into(), over: "U".into(), solids: None }));
        assert_eq!(t.seams_as_the_blocks_have_them(&[])[2], ["OB", "U", "M", "L"]);
        // One in any other order is the planner's, and nothing is said of it.
        t.levels[2].positions = ["L", "OB", "M", "U"].map(String::from).to_vec();
        assert_eq!(t.seams_out_of_order(&[]), None);
    }

    #[test]
    fn seams_go_by_their_solids_whatever_order_the_rows_are_in() {
        // Rows as words sort, L, M, OB, U, where the stack is OB, U, M, L. Block B1 is flat; B2 dips, so each seam's top is
        // higher than the floor of the one over it, and only the two together say which is on top.
        let seams = ["L", "M", "OB", "U"];
        let rows: Vec<(&str, &str, &str)> = ["B1", "B2"].iter().flat_map(|b| seams.map(|s| ("1", *b, s))).collect();
        let flat = [[40.0, 35.0], [60.0, 55.0], [100.0, 80.0], [80.0, 75.0]];
        let dips = [[60.0, 35.0], [80.0, 55.0], [110.0, 80.0], [100.0, 75.0]];
        let heights: Vec<Option<[f64; 2]>> = flat.into_iter().chain(dips).map(Some).collect();
        let mut t = stacked(&rows);
        assert_eq!(t.positions("seam").unwrap(), ["L", "M", "OB", "U"], "made with no solids to go by");
        assert_eq!(t.seams_as_the_blocks_have_them(&heights)[2], ["OB", "U", "M", "L"]);
        assert_eq!(t.seams_as_the_blocks_have_them(&heights[..4])[2], ["OB", "U", "M", "L"], "from the flat block");
        let second: Vec<_> = heights.iter().enumerate().map(|(r, h)| h.filter(|_| r >= 4)).collect();
        assert_eq!(t.seams_as_the_blocks_have_them(&second)[2], ["OB", "U", "M", "L"], "from the one that dips");
        // Of the six pairs, all but OB over U is the wrong way round, each in both blocks: the first down the pit is said.
        assert_eq!(t.seams_out_of_order(&heights), Some(SeamsWrong { level: "seam".into(), listed: "M".into(), over: "OB".into(), solids: Some((2, 4)) }));
        // One a planner put in another order is said too, as the solids are where they are; in order, nothing is, though the
        // rows still have L first.
        t.levels[2].positions = ["OB", "M", "U", "L"].map(String::from).to_vec();
        assert_eq!(t.seams_out_of_order(&heights), Some(SeamsWrong { level: "seam".into(), listed: "M".into(), over: "U".into(), solids: Some((2, 0)) }));
        t.levels[2].positions = ["OB", "U", "M", "L"].map(String::from).to_vec();
        assert_eq!(t.seams_out_of_order(&heights), None);
    }

    #[test]
    fn a_seam_in_benches_is_judged_whole_and_one_with_no_solid_goes_where_the_rows_have_it() {
        // U dips across bench 90 and M under it is cut by the same bench: they share its top, and U's floor is the higher.
        let mut t = stacked(&[("1", "B1", "M"), ("1", "B1", "U"), ("1", "B1", "M"), ("1", "B1", "L")]);
        let heights = [Some([100.0, 90.0]), Some([100.0, 95.0]), Some([90.0, 85.0]), None];
        assert_eq!(t.seams_as_the_blocks_have_them(&heights)[2], ["U", "M", "L"]);
        assert_eq!(t.seams_out_of_order(&heights).unwrap().solids, Some((1, 0)));
        // Where one is higher at its top and lower at its floor, or the blocks are even, the solids don't say.
        let even = [Some([100.0, 80.0]), Some([95.0, 90.0]), None, None];
        assert_eq!(t.seams_as_the_blocks_have_them(&even)[2], ["M", "U", "L"], "as the rows have them");
        assert_eq!(t.seams_out_of_order(&even), None);
        t.levels[2].positions.clear();
        assert_eq!(t.seams_out_of_order(&heights), None, "a list with nothing on it says nothing");
    }

    #[test]
    fn seams_no_block_orders_and_blocks_that_disagree_still_give_every_seam_once() {
        // No block has both U and L, so either could be on top: they stay as met, and nothing's said.
        let t = stacked(&[("1", "B1", "OB"), ("1", "B1", "L"), ("2", "B1", "OB"), ("2", "B1", "U")]);
        assert_eq!(t.positions("seam").unwrap(), ["OB", "L", "U"]);
        assert_eq!(t.seams_out_of_order(&[]), None);
        // Two blocks have U over L and one has it under: the two win.
        let t = stacked(&[("1", "B1", "L"), ("1", "B1", "U"), ("2", "B1", "U"), ("2", "B1", "L"), ("3", "B1", "U"), ("3", "B1", "L")]);
        assert_eq!(t.positions("seam").unwrap(), ["U", "L"]);
        // Kept seams stay as they are though every block has them the other way; the new one goes in under U.
        let blocks = [vec!["U", "M", "L"], vec!["U", "L"]];
        assert_eq!(seams_down_the_blocks(&["L".into(), "U".into()], &blocks), ["L", "U", "M"]);
    }

    #[test]
    fn levels_keep_their_positions_and_say_what_s_new() {
        let mut t = grid();
        assert!(t.levels.is_empty() && t.level_names().is_empty(), "a table told no levels has none: nothing guesses them when asked");
        assert!(t.sync_levels().is_empty() && t.levels.is_empty(), "and keeping positions up to date gives it none");
        t.levels_from_words();
        assert_eq!(t.level_names(), vec!["pit", "strip", "block", "seam"], "its maker writes those its words columns name");
        assert!(t.sync_levels().is_empty(), "a table taking its levels first says nothing new");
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
        let twice = TableLevel { name: "strip".into(), default: None, positions: vec!["3".into(), "3".into()], fixed: false, seam: None };
        assert!(t.set_levels(vec![twice]).unwrap_err().contains("listed twice"));
    }

    #[test]
    fn two_nodes_of_one_name_are_refused_and_a_renamed_block_is_removed_and_added() {
        let mut t = grid();
        t.levels_from_words();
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
}
