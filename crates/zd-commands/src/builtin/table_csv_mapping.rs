//! Reading a CSV through a mapping (decision 0124, the Build Plan's "CSV mapping plan", workstream 1): what each of its
//! columns becomes (a level, a field, the row name, or left out), guessed with the reason said, the rows it makes, and
//! the preview the app shows before anything is read. The preview is worked out by the same code that reads the file in,
//! so what's shown is what's read.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use zd_core::{AttrValue, ColumnAs, ColumnKind, ColumnValues, CsvColumnAs, CsvMapping, FieldRule, Table, TableColumn, TableLevel, WeightBy, attribute_word};

use super::table_inputs::NAME_COLUMN;
use super::update_records::{File, read_file};

/// What a column of the file holds, read once.
struct Seen<'a> {
    name: &'a str,
    unit: &'a str,
    cells: Vec<&'a str>,
    filled: usize,
    /// Filled cells that are numbers.
    numbers: usize,
    different: usize,
}

impl Seen<'_> {
    /// Numbers in every filled cell, and one at least.
    fn all_numbers(&self) -> bool {
        self.filled > 0 && self.numbers == self.filled
    }
}

fn is_number(cell: &str) -> bool {
    cell.parse::<f64>().is_ok_and(f64::is_finite)
}

fn seen(file: &File) -> Vec<Seen<'_>> {
    (0..file.names.len())
        .map(|k| {
            let cells: Vec<&str> = file.rows.iter().map(|r| r[k].as_str()).collect();
            let filled = cells.iter().filter(|c| !c.is_empty()).count();
            let numbers = cells.iter().filter(|c| is_number(c)).count();
            let different = cells.iter().filter(|c| !c.is_empty()).map(|c| level_word(c)).collect::<BTreeSet<_>>().len();
            Seen { name: &file.names[k], unit: &file.units[k], cells, filled, numbers, different }
        })
        .collect()
}

/// A cell as a level's word: a number written as one (`3`, `3.0` and `03` the same), words as they are.
fn level_word(cell: &str) -> String {
    match cell.trim().parse::<f64>() {
        Ok(x) if x.is_finite() => attribute_word(&AttrValue::Number(x)),
        _ => cell.trim().to_string(),
    }
}

/// The words of a header, lower case: `STRIP_NO` is `strip`, `no`.
fn tokens(header: &str) -> Vec<String> {
    header.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(str::to_lowercase).collect()
}

/// The levels a mine names, top down by rank, with the words a header may use for each.
const LEVEL_WORDS: &[(&str, &[&str], u8)] = &[
    ("pit", &["pit"], 0),
    ("area", &["area"], 1),
    ("zone", &["zone"], 1),
    ("domain", &["domain"], 1),
    ("panel", &["panel", "pnl"], 2),
    ("strip", &["strip", "strp"], 3),
    ("block", &["block", "blk"], 4),
    ("cut", &["cut"], 5),
    ("pass", &["pass"], 5),
    ("seam", &["seam"], 6),
    ("horizon", &["horizon"], 6),
    ("ply", &["ply"], 7),
    ("bench", &["bench", "bch"], 8),
    ("flitch", &["flitch"], 8),
];

/// Words that make a header a name or a note, never a level (`Block name`, `Seam ID`).
const NOT_A_LEVEL: &[&str] = &["name", "id", "desc", "description", "comment", "comments", "note", "notes"];

/// The level a header is named like, and its rank top down.
fn level_like(header: &str) -> Option<(&'static str, u8)> {
    let t = tokens(header);
    if t.iter().any(|w| NOT_A_LEVEL.contains(&w.as_str())) {
        return None;
    }
    t.iter().find_map(|w| LEVEL_WORDS.iter().find(|(_, words, _)| words.contains(&w.as_str())).map(|(level, _, rank)| (*level, *rank)))
}

/// The table's level a header fills: its own name, case ignored, else the level both are named like.
fn table_level_of(header: &str, levels: &[TableLevel]) -> Option<String> {
    if let Some(l) = levels.iter().find(|l| l.name.eq_ignore_ascii_case(header.trim())) {
        return Some(l.name.clone());
    }
    let (like, _) = level_like(header)?;
    levels.iter().find(|l| level_like(&l.name).is_some_and(|(m, _)| m == like)).map(|l| l.name.clone())
}

/// What a unit says a number is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitIs {
    Volume,
    Tonnes,
    Metres,
    Hours,
    Density,
    Percent,
    Energy,
    Unknown,
}

fn unit_is(unit: &str) -> UnitIs {
    let u = unit.trim().to_lowercase().replace(' ', "");
    match u.as_str() {
        "m3" | "m³" | "m^3" | "bcm" | "lcm" => UnitIs::Volume,
        "t" | "tonnes" | "tonne" => UnitIs::Tonnes,
        "m" | "metres" | "meters" => UnitIs::Metres,
        "h" | "hr" | "hrs" | "hours" => UnitIs::Hours,
        "t/m3" | "t/m³" | "g/cm3" | "g/cm³" | "g/cc" => UnitIs::Density,
        "mj/kg" | "kcal/kg" | "kj/kg" => UnitIs::Energy,
        _ if u.starts_with('%') || u == "pct" || u == "percent" => UnitIs::Percent,
        _ => UnitIs::Unknown,
    }
}

const DENSITY_NAMES: &[&str] = &["rd", "density", "sg", "ard", "trd"];
const QUALITY_NAMES: &[&str] = &["ash", "as", "ts", "sulphur", "sulfur", "vm", "fc", "cv", "gcv", "ncv", "im", "tm", "moisture", "yield"];
const APPROXIMATE_NAMES: &[&str] = &["csn", "fsi", "hgi", "fluidity"];

fn named(header: &str, names: &[&str]) -> bool {
    tokens(header).iter().any(|t| names.contains(&t.as_str()))
}

/// What a number column is, by its unit then its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumberIs {
    AddsUp,
    Density,
    Quality,
    Approximate,
    Unknown,
}

fn number_is(s: &Seen) -> NumberIs {
    match unit_is(s.unit) {
        UnitIs::Volume | UnitIs::Tonnes | UnitIs::Metres | UnitIs::Hours => NumberIs::AddsUp,
        UnitIs::Density => NumberIs::Density,
        _ if named(s.name, APPROXIMATE_NAMES) => NumberIs::Approximate,
        UnitIs::Percent | UnitIs::Energy => NumberIs::Quality,
        _ if named(s.name, DENSITY_NAMES) => NumberIs::Density,
        _ if named(s.name, QUALITY_NAMES) => NumberIs::Quality,
        _ => NumberIs::Unknown,
    }
}

/// A column's guess: what it becomes, and why, in a planner's words.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColumnGuess {
    pub becomes: ColumnAs,
    pub reason: String,
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

fn field(name: &str, unit: &str, rule: Option<FieldRule>, words: bool) -> ColumnAs {
    ColumnAs::Field { name: name.to_string(), unit: unit.to_string(), rule, words }
}

/// The folder a field new to the table is guessed into, as Spry's imported snapshot is (decision 0124, decision 3):
/// a table's breakdown shows the fields under a folder.
pub const IMPORTED: &str = "Imported";

/// A column new to the table as the guess names its field: under `Imported`.
fn imported(column: &str) -> String {
    format!("{IMPORTED}\\{column}")
}

/// A field's last part, as a reason says it.
fn short(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}

/// The columns a quality or density is weighed by, as the guess names them: a coal column first, else the first.
struct Weights {
    volume: Option<String>,
    tonnes: Option<String>,
    density: Option<String>,
}

fn pick_weight(candidates: &[(&str, String)]) -> Option<String> {
    candidates.iter().find(|(header, _)| tokens(header).iter().any(|t| t == "coal")).or(candidates.first()).map(|(_, name)| name.clone())
}

/// The guessed mapping of a file into a table (decision 0124, decision 3), each column with its reason. `picks` are the
/// level picks of an input read before 0124 (0118), which fill their levels as before.
pub(crate) fn guess_mapping(file: &File, table: Option<&Table>, picks: Option<&BTreeMap<String, String>>) -> (CsvMapping, Vec<ColumnGuess>) {
    guess_from(file, &seen(file), table, picks)
}

fn guess_from(file: &File, seen: &[Seen], table: Option<&Table>, picks: Option<&BTreeMap<String, String>>) -> (CsvMapping, Vec<ColumnGuess>) {
    let rows = file.rows.len();
    let empty = Table::default();
    let table = table.unwrap_or(&empty);
    let has_levels = !table.levels.is_empty();
    // A column picked for a level, or of the table's own level or field, is that.
    let mut guesses: Vec<Option<ColumnGuess>> = vec![None; seen.len()];
    let mut levels_taken: BTreeSet<String> = BTreeSet::new();
    for (k, s) in seen.iter().enumerate() {
        if s.filled == 0 {
            guesses[k] = Some(ColumnGuess { becomes: ColumnAs::LeaveOut, reason: "empty in every row: left out".into() });
            continue;
        }
        if let Some((level, _)) = picks.and_then(|p| p.iter().find(|(_, c)| c.as_str() == s.name)) {
            if levels_taken.insert(level.clone()) {
                guesses[k] = Some(ColumnGuess { becomes: ColumnAs::Level { level: level.clone() }, reason: format!("picked for the table's level {level} before") });
            }
            continue;
        }
        if let Some(level) = table_level_of(s.name, &table.levels)
            && !levels_taken.contains(&level)
        {
            levels_taken.insert(level.clone());
            let how = if level.eq_ignore_ascii_case(s.name) { "by name".to_string() } else { format!("named like it ({})", plural(s.different, "word")) };
            guesses[k] = Some(ColumnGuess { becomes: ColumnAs::Level { level: level.clone() }, reason: format!("the table's level {level}, {how}") });
            continue;
        }
        let same = |c: &zd_core::TableColumn| c.name.eq_ignore_ascii_case(s.name) || c.name.eq_ignore_ascii_case(&imported(s.name));
        if let Some(c) = table.columns.iter().find(|c| !table.is_level(&c.name) && c.name != zd_core::INPUT_COLUMN && c.name != NAME_COLUMN && same(c)) {
            let words = matches!(c.values, ColumnValues::Text(_));
            guesses[k] = Some(ColumnGuess { becomes: field(&c.name, &c.unit, c.rule.clone(), words), reason: format!("the table's field {}, by name", c.name) });
        }
    }
    // The row name: `name`, else a column of words all different and filled in every row, one named as a name first.
    let row_name = seen.iter().enumerate().position(|(k, s)| guesses[k].is_none() && s.name.eq_ignore_ascii_case(NAME_COLUMN)).or_else(|| {
        let all_different: Vec<usize> = (0..seen.len()).filter(|&k| guesses[k].is_none() && rows > 1 && !seen[k].all_numbers() && seen[k].filled == rows && seen[k].different == rows && level_like(seen[k].name).is_none()).collect();
        all_different.iter().copied().find(|&k| tokens(seen[k].name).iter().any(|t| t == "name" || t == "id")).or(all_different.first().copied())
    });
    if let Some(k) = row_name {
        let reason = if seen[k].name.eq_ignore_ascii_case(NAME_COLUMN) { "the row's name, by name".to_string() } else { format!("words, all {rows} different: the row's name") };
        guesses[k] = Some(ColumnGuess { becomes: ColumnAs::RowName, reason });
    }
    // Levels: into a table with none, a column named like a level; into one with levels, such a column is a field.
    let mut new_levels: Vec<(u8, usize, String)> = Vec::new();
    for (k, s) in seen.iter().enumerate() {
        if guesses[k].is_some() {
            continue;
        }
        if let Some((like, rank)) = level_like(s.name) {
            let kind = if s.all_numbers() { "numbers" } else { "words" };
            if has_levels {
                guesses[k] = Some(ColumnGuess {
                    becomes: field(&imported(s.name), s.unit, None, true),
                    reason: format!("{kind}, named like a level: the table has no {like} level, so it's a field; make it a level to add one"),
                });
            } else if !new_levels.iter().any(|(_, _, l)| l == like) {
                new_levels.push((rank, k, like.to_string()));
                guesses[k] = Some(ColumnGuess {
                    becomes: ColumnAs::Level { level: like.to_string() },
                    reason: format!("{kind}, {} different in {}, named like a level", s.different, plural(rows, "row")),
                });
            }
        }
    }
    // Fields: words as they are; numbers with a rule after, once the columns they're weighed by are known.
    let name_of = |k: usize, g: &[Option<ColumnGuess>]| match g[k].as_ref().map(|g| &g.becomes) {
        Some(ColumnAs::Field { name, .. }) => Some(name.clone()),
        None => Some(imported(seen[k].name)),
        _ => None,
    };
    let numbers: Vec<usize> = (0..seen.len()).filter(|&k| seen[k].all_numbers() && (guesses[k].is_none() || matches!(guesses[k].as_ref().map(|g| &g.becomes), Some(ColumnAs::Field { words: false, .. })))).collect();
    let by = |is: UnitIs| -> Vec<(&str, String)> { numbers.iter().filter(|&&k| unit_is(seen[k].unit) == is).filter_map(|&k| name_of(k, &guesses).map(|n| (seen[k].name, n))).collect() };
    let densities: Vec<(&str, String)> = numbers.iter().filter(|&&k| number_is(&seen[k]) == NumberIs::Density).filter_map(|&k| name_of(k, &guesses).map(|n| (seen[k].name, n))).collect();
    let weights = Weights { volume: pick_weight(&by(UnitIs::Volume)), tonnes: pick_weight(&by(UnitIs::Tonnes)), density: pick_weight(&densities) };
    for k in 0..seen.len() {
        if guesses[k].is_some() {
            continue;
        }
        let s = &seen[k];
        if !s.all_numbers() {
            let reason = if s.numbers > 0 { format!("mostly numbers, words in {}: read as words", plural(s.filled - s.numbers, "row")) } else { format!("words, {} different", s.different) };
            guesses[k] = Some(ColumnGuess { becomes: field(&imported(s.name), s.unit, None, true), reason });
            continue;
        }
        let (rule, reason) = rule_guess(s, &weights);
        guesses[k] = Some(ColumnGuess { becomes: field(&imported(s.name), s.unit, rule, false), reason });
    }
    let guesses: Vec<ColumnGuess> = guesses.into_iter().map(|g| g.expect("every column guessed")).collect();
    let columns = seen.iter().zip(&guesses).map(|(s, g)| CsvColumnAs { column: s.name.to_string(), becomes: g.becomes.clone() }).collect();
    new_levels.sort_by_key(|(rank, k, _)| (*rank, *k));
    let levels = if has_levels {
        table.levels.iter().map(|l| l.name.clone()).collect()
    } else {
        new_levels.into_iter().map(|(_, _, l)| l).collect()
    };
    (CsvMapping { columns, levels, words: BTreeMap::new() }, guesses)
}

/// How a column of numbers adds up, by the reserves conventions (decision 0124, decision 4), and why.
fn rule_guess(s: &Seen, w: &Weights) -> (Option<FieldRule>, String) {
    let unit = if s.unit.is_empty() { String::new() } else { format!(" in {}", s.unit) };
    match number_is(s) {
        NumberIs::AddsUp => (Some(FieldRule::AddsUp), format!("numbers{unit}: adds up")),
        NumberIs::Density => match &w.volume {
            Some(v) => (Some(FieldRule::WeightedBy(WeightBy::field(v))), format!("a density: weighted by volume ({})", short(v))),
            None => (None, "a density, and no volume in the file to weigh it by: no rule yet".into()),
        },
        is @ (NumberIs::Quality | NumberIs::Approximate) => {
            let what = match unit_is(s.unit) {
                UnitIs::Percent => "a %",
                UnitIs::Energy => "an energy",
                _ => "a quality",
            };
            let (weight, by) = match (&w.tonnes, &w.volume, &w.density) {
                (Some(t), _, _) => (Some(WeightBy::field(t)), format!("tonnes ({})", short(t))),
                (None, Some(v), Some(d)) => (Some(WeightBy::times(v, d)), format!("volume × RD ({} × {})", short(v), short(d))),
                (None, Some(v), None) => (Some(WeightBy::field(v)), format!("volume ({}), as the file has no tonnes or RD", short(v))),
                _ => (None, String::new()),
            };
            match (weight, is) {
                (Some(weight), NumberIs::Approximate) => (Some(FieldRule::Approximate(weight)), format!("{what}: weighted by {by}, approximate")),
                (Some(weight), _) => (Some(FieldRule::WeightedBy(weight)), format!("{what}: weighted by {by}")),
                (None, _) => (None, format!("{what}, and no tonnes or volume in the file to weigh it by: no rule yet")),
            }
        }
        NumberIs::Unknown => match FieldRule::of_measure(s.name) {
            // A block's own measure by its name (decision 0129): the rule it was totalled by before rules said so.
            Some(rule) => (Some(rule.clone()), format!("a block's {}, by name: {}", short(s.name), rule.words())),
            None => (None, format!("numbers{unit}, no unit or name the app knows: no rule yet")),
        },
    }
}

/// A file read through a mapping: the rows it gives the table, the table's levels after, and what stops it.
pub(crate) struct Mapped {
    /// The rows: the levels' words in the levels' order, `name`, then the fields in the file's order. Every column Source.
    pub rows: Table,
    /// The table's levels after the read, top down: its own as they were, the new ones placed by the mapping.
    pub levels: Vec<TableLevel>,
    pub new_levels: Vec<String>,
    /// Which column (or word) fills each level.
    pub filled_by: BTreeMap<String, Filled>,
    /// Field (and `name`), the file's column it's read from.
    pub fields_from: BTreeMap<String, String>,
    pub left_out: Vec<String>,
    /// Columns of the file the mapping doesn't name: left out, and said.
    pub unmapped: Vec<String>,
    /// Columns the mapping names that the file hasn't got.
    pub gone: Vec<String>,
    /// What stops the read.
    pub problems: Vec<String>,
}

/// What fills a level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Filled {
    Column { column: String },
    Word { word: String },
}

/// Whether a weight's field is read: by the file's fields or the table's, beside the field (in its folders) or by its full
/// name, as a weighted field looks it up.
fn weight_found(weight: &str, beside: &str, fields: &BTreeSet<String>, table: &Table) -> bool {
    let has = |n: &str| fields.contains(n) || table.column(n).is_some() || table.calculated.iter().any(|c| c.name == n);
    let folder = beside.rfind('\\').map(|i| &beside[..i]);
    has(weight) || (!weight.contains('\\') && folder.is_some_and(|f| has(&format!("{f}\\{weight}"))))
}

/// The file read through `mapping` into `table` (decision 0124): the rows, the levels after, and what stops it, nothing
/// written.
pub(crate) fn map_csv(file: &File, mapping: &CsvMapping, table: &Table) -> Mapped {
    let rows = file.rows.len();
    let mut problems: Vec<String> = Vec::new();
    let at = |name: &str| file.names.iter().position(|n| n == name).or_else(|| file.names.iter().position(|n| n.eq_ignore_ascii_case(name)));
    let mut gone = Vec::new();
    let mut named: BTreeSet<usize> = BTreeSet::new();
    let mut level_cols: Vec<(String, usize)> = Vec::new();
    let mut fields: Vec<(usize, String, String, Option<FieldRule>, bool)> = Vec::new();
    let mut row_name: Option<usize> = None;
    let mut left_out = Vec::new();
    for c in &mapping.columns {
        let Some(k) = at(&c.column) else {
            gone.push(c.column.clone());
            continue;
        };
        if !named.insert(k) {
            problems.push(format!("the mapping names the column {} twice", file.names[k]));
            continue;
        }
        match &c.becomes {
            ColumnAs::Level { level } => {
                let level = level.trim();
                if level.is_empty() || level.contains('\\') || level == zd_core::INPUT_COLUMN || level == NAME_COLUMN {
                    problems.push(format!("{} can't fill a level called '{level}'", file.names[k]));
                } else if let Some((_, other)) = level_cols.iter().find(|(l, _)| l == level) {
                    problems.push(format!("{level} is filled by both {} and {}: make one of them a field", file.names[*other], file.names[k]));
                } else {
                    level_cols.push((level.to_string(), k));
                }
            }
            ColumnAs::Field { name, unit, rule, words } => fields.push((k, name.trim().to_string(), unit.trim().to_string(), rule.clone(), *words)),
            ColumnAs::RowName => match row_name {
                Some(other) => problems.push(format!("{} and {} are both the row's name: make one of them a field", file.names[other], file.names[k])),
                None => row_name = Some(k),
            },
            ColumnAs::LeaveOut => left_out.push(file.names[k].clone()),
        }
    }
    let unmapped: Vec<String> = (0..file.names.len()).filter(|k| !named.contains(k)).map(|k| file.names[k].clone()).collect();
    // Words for the levels the file has no column for.
    let mut words: Vec<(String, String)> = Vec::new();
    for (level, word) in &mapping.words {
        let (level, word) = (level.trim(), word.trim());
        if word.is_empty() {
            continue;
        }
        if level_cols.iter().any(|(l, _)| l == level) {
            problems.push(format!("{level} is filled by a column and by the word {word}: keep one"));
        } else {
            words.push((level.to_string(), word.to_string()));
        }
    }
    // The levels after: the table's in their order, each new one after the one above it in the mapping's chain.
    let mut chain: Vec<String> = mapping.levels.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    for l in level_cols.iter().map(|(l, _)| l).chain(words.iter().map(|(l, _)| l)) {
        if !chain.contains(l) {
            chain.push(l.clone());
        }
    }
    let mut levels: Vec<TableLevel> = table.levels.clone();
    let mut new_levels = Vec::new();
    for (i, l) in chain.iter().enumerate() {
        if levels.iter().any(|t| t.name == *l) {
            continue;
        }
        let above = chain[..i].iter().rev().find_map(|a| levels.iter().position(|t| t.name == *a)).map(|p| p + 1);
        let below = || chain[i + 1..].iter().find_map(|b| levels.iter().position(|t| t.name == *b));
        let place = above.or_else(below).unwrap_or(levels.len());
        levels.insert(place, TableLevel::new(l));
        new_levels.push(l.clone());
    }
    for l in &new_levels {
        if !level_cols.iter().any(|(c, _)| c == l) && !words.iter().any(|(w, _)| w == l) {
            problems.push(format!("{l} is a new level and nothing fills it: pick a column for it or type its word"));
        }
        if table.column(l).is_some_and(|c| matches!(c.values, ColumnValues::Number(_))) {
            problems.push(format!("the table's field {l} holds numbers, so it can't be a level: name the level something else"));
        }
    }
    // The fields: names given once, never a level's, `input` or `name`.
    let level_names: BTreeSet<String> = levels.iter().map(|l| l.name.clone()).collect();
    let mut field_names: BTreeSet<String> = BTreeSet::new();
    for (k, name, _, _, _) in &fields {
        if name.is_empty() || name.starts_with('\\') || name.ends_with('\\') || name.contains("\\\\") {
            problems.push(format!("{} needs a field name, its folders split by \\", file.names[*k]));
        } else if name == zd_core::INPUT_COLUMN || name == NAME_COLUMN {
            problems.push(format!("{} can't be the field '{name}': that's {}", file.names[*k], if name == NAME_COLUMN { "the row's name" } else { "which input a row came from" }));
        } else if level_names.contains(name) {
            problems.push(format!("{} is named {name}, a level of the table: make it the level, or name the field something else", file.names[*k]));
        } else if !field_names.insert(name.clone()) {
            problems.push(format!("two columns are read into the field {name}"));
        }
    }
    // The rows.
    let text_of = |k: usize, as_level: bool| -> Vec<Option<String>> {
        file.rows.iter().map(|r| Some(if as_level { level_word(&r[k]) } else { r[k].trim().to_string() }).filter(|w| !w.is_empty())).collect()
    };
    let mut columns: Vec<TableColumn> = Vec::new();
    let mut filled_by = BTreeMap::new();
    for l in &levels {
        if let Some((_, k)) = level_cols.iter().find(|(c, _)| *c == l.name) {
            columns.push(TableColumn::text(&l.name, text_of(*k, true)));
            filled_by.insert(l.name.clone(), Filled::Column { column: file.names[*k].clone() });
        } else if let Some((_, w)) = words.iter().find(|(c, _)| *c == l.name) {
            columns.push(TableColumn::text(&l.name, vec![Some(w.clone()); rows]));
            filled_by.insert(l.name.clone(), Filled::Word { word: w.clone() });
        }
    }
    let mut fields_from = BTreeMap::new();
    if let Some(k) = row_name {
        columns.push(TableColumn::text(NAME_COLUMN, text_of(k, false)));
        fields_from.insert(NAME_COLUMN.to_string(), file.names[k].clone());
    }
    for (k, name, unit, rule, words) in &fields {
        if name.is_empty() || columns.iter().any(|c| c.name == *name) {
            continue;
        }
        fields_from.insert(name.clone(), file.names[*k].clone());
        let cells = &file.rows;
        let numbers = !words && cells.iter().all(|r| r[*k].is_empty() || is_number(&r[*k])) && cells.iter().any(|r| !r[*k].is_empty());
        let on_table = table.column(name);
        let column = if numbers || (on_table.is_some_and(|c| matches!(c.values, ColumnValues::Number(_))) && cells.iter().all(|r| r[*k].is_empty())) {
            let values = cells.iter().map(|r| r[*k].parse::<f64>().ok().filter(|x| x.is_finite())).collect();
            TableColumn { rule: rule.clone(), ..TableColumn::number(name, unit, values) }
        } else {
            if on_table.is_some_and(|c| matches!(c.values, ColumnValues::Number(_))) {
                problems.push(format!("the field {name} holds numbers, and the input's {} is words", file.names[*k]));
            } else if rule.is_some() {
                problems.push(format!("{} is words, and words don't add up: take its rule off, or fix the file", file.names[*k]));
            }
            TableColumn::text(name, text_of(*k, false))
        };
        columns.push(column);
    }
    // A weight on a field that isn't read.
    for (k, name, _, rule, _) in &fields {
        if let Some(w) = rule.as_ref().and_then(FieldRule::weight) {
            for by in std::iter::once(&w.field).chain(w.times.as_ref()) {
                if !weight_found(by, name, &field_names, table) {
                    let column = &file.names[*k];
                    problems.push(format!("{column} is weighted by {by}, which isn't read: read it as a field, or weigh {column} by another"));
                }
            }
        }
    }
    for c in &mut columns {
        c.kind = ColumnKind::Source;
    }
    let rows = Table { columns, ..Table::default() };
    Mapped { rows, levels, new_levels, filled_by, fields_from, left_out, unmapped, gone, problems }
}

/// A file's column as the preview shows it: what it holds, its guess and why, and what the mapping makes it.
#[derive(Debug, Clone, Serialize)]
pub struct ColumnSeen {
    pub column: String,
    pub unit: String,
    /// Numbers in every filled cell.
    pub numbers: bool,
    pub filled: usize,
    pub different: usize,
    /// Its first different words, up to five.
    pub first: Vec<String>,
    pub guess: ColumnAs,
    pub reason: String,
    /// What the mapping makes it; left out where the mapping doesn't name it.
    pub becomes: ColumnAs,
    /// Whether the mapping differs from the guess.
    pub by_you: bool,
}

/// A level of the chain: what fills it, whether it's new to the table, its nodes and rows without a word.
#[derive(Debug, Clone, Serialize)]
pub struct ChainLevel {
    pub level: String,
    pub filled_by: Option<Filled>,
    pub new: bool,
    pub nodes: usize,
    pub without: usize,
}

/// A check before the read: one that stops it, or a warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CsvCheck {
    pub stops: bool,
    pub words: String,
}

/// A node of the tree the read makes, depth first: its word at its level ("" for rows without one), its rows and total.
#[derive(Debug, Clone, Serialize)]
pub struct TreeNode {
    pub depth: usize,
    pub word: String,
    pub rows: usize,
    pub total: Option<f64>,
}

/// What reading a CSV through a mapping would do (decision 0124, decision 7), nothing written.
#[derive(Debug, Clone, Serialize)]
pub struct CsvPreview {
    pub rows: usize,
    pub mapping: CsvMapping,
    pub columns: Vec<ColumnSeen>,
    pub levels: Vec<ChainLevel>,
    /// Its leaves: the nodes the table names, a row each unless rows share one.
    pub leaves: usize,
    pub checks: Vec<CsvCheck>,
    pub tree: Vec<TreeNode>,
    /// Nodes past the first [`TREE_SHOWN`], counted.
    pub more_nodes: usize,
    /// The field each node totals, and its unit.
    pub total_of: Option<(String, String)>,
    pub headers: Vec<String>,
    pub first_rows: Vec<Vec<Option<String>>>,
}

/// How many nodes of the tree the preview lists.
pub const TREE_SHOWN: usize = 500;
/// How many rows the preview shows as read.
pub const FIRST_ROWS: usize = 8;

/// The checks on a mapped file (decision 0124, decision 6), the stops first.
fn csv_checks(seen: &[Seen], mapped: &Mapped, table: &Table, without: &[usize], names: &[String]) -> Vec<CsvCheck> {
    let mut out: Vec<CsvCheck> = mapped.problems.iter().map(|p| CsvCheck { stops: true, words: p.clone() }).collect();
    for g in &mapped.gone {
        out.push(CsvCheck { stops: true, words: format!("the mapping reads {g}, which the file hasn't got") });
    }
    for (l, &without) in mapped.levels.iter().zip(without) {
        if !mapped.filled_by.contains_key(&l.name) {
            out.push(CsvCheck { stops: false, words: format!("nothing in the file fills {}: its rows will have no {}; pick a column or type its word", l.name, l.name) });
        } else if without > 0 {
            out.push(CsvCheck { stops: false, words: format!("{} {} no {}", plural(without, "row"), if without == 1 { "has" } else { "have" }, l.name) });
        }
    }
    let shared = shared_leaves(names);
    if !shared.is_empty() {
        let named: Vec<String> = shared.iter().take(5).map(|(n, k)| format!("{n} ({k} rows)")).collect();
        let more = if shared.len() > 5 { format!(" and {} more", shared.len() - 5) } else { String::new() };
        out.push(CsvCheck {
            stops: false,
            words: format!(
                "{} more than one row, read in as separate rows: {}{more}; a level or the row's name would tell them apart",
                if shared.len() == 1 { "1 leaf has".to_string() } else { format!("{} leaves have", shared.len()) },
                named.join(", ")
            ),
        });
    }
    for c in &mapped.rows.columns {
        if matches!(c.values, ColumnValues::Number(_)) && c.rule.is_none() && table.column(&c.name).is_none_or(|t| t.rule.is_none()) {
            out.push(CsvCheck { stops: false, words: format!("{} has no rule yet: say how it adds up, or it won't total", c.name) });
        }
    }
    for s in seen {
        let read_as_words = mapped.fields_from.iter().any(|(f, c)| c == s.name && mapped.rows.column(f).is_some_and(|c| matches!(c.values, ColumnValues::Text(_))));
        if s.numbers > 0 && s.numbers < s.filled && read_as_words {
            let words: BTreeSet<&str> = s.cells.iter().filter(|c| !c.is_empty() && !is_number(c)).copied().collect();
            let shown: Vec<&str> = words.iter().take(3).copied().collect();
            out.push(CsvCheck { stops: false, words: format!("{} is mostly numbers with words in {} ({}): read as words", s.name, plural(s.filled - s.numbers, "row"), shown.join(", ")) });
        }
    }
    for u in &mapped.unmapped {
        out.push(CsvCheck { stops: false, words: format!("{u} isn't in the mapping: left out until it's mapped") });
    }
    out.sort_by_key(|c| !c.stops);
    out
}

/// The rows as the table would hold them: its levels, a column each (empty where nothing fills it).
fn shaped(mapped: &Mapped) -> Table {
    let mut t = Table { columns: mapped.rows.columns.clone(), levels: mapped.levels.clone(), ..Table::default() };
    let rows = mapped.rows.rows();
    for l in &mapped.levels {
        if t.column(&l.name).is_none() {
            t.columns.push(TableColumn::text(&l.name, vec![None; rows]));
        }
    }
    t
}

/// The node names more than one row shares, with how many, in the order first met.
fn shared_leaves(names: &[String]) -> Vec<(String, usize)> {
    let mut count: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for n in names.iter().filter(|n| !n.is_empty()) {
        let k = count.entry(n.as_str()).or_insert(0);
        if *k == 0 {
            order.push(n);
        }
        *k += 1;
    }
    order.into_iter().filter_map(|n| count.get(n).filter(|k| **k > 1).map(|k| (n.to_string(), *k))).collect()
}

/// What reading `csv` into `table` through `mapping` (the guess, where none is given) would do (decision 0124, decision
/// 7): each column's guess and reason, the levels with their nodes, the checks, the tree and the first rows. Nothing is
/// written. `picks` are an input's level picks from before 0124.
pub fn csv_preview(table: &Table, csv: &str, mapping: Option<&CsvMapping>, picks: Option<&BTreeMap<String, String>>) -> Result<CsvPreview, String> {
    let file = read_file(csv)?;
    let seen = seen(&file);
    let (guess, guesses) = guess_from(&file, &seen, Some(table), picks);
    let mapping = mapping.cloned().unwrap_or(guess);
    let mapped = map_csv(&file, &mapping, table);
    let shaped = shaped(&mapped);
    let words = shaped.level_words();
    let rows = shaped.rows();
    let without: Vec<usize> = words.iter().map(|w| w.iter().filter(|w| w.is_empty()).count()).collect();
    let names = shaped.node_names();
    let checks = csv_checks(&seen, &mapped, table, &without, &names);
    let columns = seen
        .iter()
        .zip(&guesses)
        .map(|(s, g)| {
            let becomes = mapping.columns.iter().find(|c| c.column.eq_ignore_ascii_case(s.name)).map_or(ColumnAs::LeaveOut, |c| c.becomes.clone());
            let mut first: Vec<String> = Vec::new();
            for c in s.cells.iter().filter(|c| !c.is_empty()) {
                if first.len() == 5 {
                    break;
                }
                if !first.iter().any(|f| f == c) {
                    first.push(c.to_string());
                }
            }
            ColumnSeen { column: s.name.to_string(), unit: s.unit.to_string(), numbers: s.all_numbers(), filled: s.filled, different: s.different, first, by_you: becomes != g.becomes, guess: g.becomes.clone(), reason: g.reason.clone(), becomes }
        })
        .collect();
    let leaves = names.iter().filter(|n| !n.is_empty()).collect::<std::collections::HashSet<_>>().len();
    // The tree: each node's rows and its total of the first field that adds up, a volume first.
    let adds_up = |c: &&TableColumn| matches!(c.values, ColumnValues::Number(_)) && c.rule == Some(FieldRule::AddsUp);
    let total_column = mapped.rows.columns.iter().filter(adds_up).find(|c| unit_is(&c.unit) == UnitIs::Volume).or_else(|| mapped.rows.columns.iter().find(adds_up));
    let totals: Option<&Vec<Option<f64>>> = total_column.and_then(|c| match &c.values {
        ColumnValues::Number(v) => Some(v),
        ColumnValues::Text(_) => None,
    });
    let (tree, more_nodes, per_level) = tree_of(&words, rows, totals);
    let levels = mapped
        .levels
        .iter()
        .enumerate()
        .map(|(d, l)| ChainLevel { level: l.name.clone(), filled_by: mapped.filled_by.get(&l.name).cloned(), new: mapped.new_levels.contains(&l.name), nodes: per_level[d], without: without[d] })
        .collect();
    let headers: Vec<String> = mapped.rows.columns.iter().map(|c| c.name.clone()).collect();
    let first_rows = (0..rows.min(FIRST_ROWS))
        .map(|i| {
            mapped
                .rows
                .columns
                .iter()
                .map(|c| match &c.values {
                    ColumnValues::Text(v) => v[i].clone(),
                    ColumnValues::Number(v) => v[i].map(|x| attribute_word(&AttrValue::Number(x))),
                })
                .collect()
        })
        .collect();
    Ok(CsvPreview {
        rows: file.rows.len(),
        mapping,
        columns,
        levels,
        leaves,
        checks,
        tree,
        more_nodes,
        total_of: total_column.map(|c| (c.name.clone(), c.unit.clone())),
        headers,
        first_rows,
    })
}

/// The tree of nodes the levels' words make, depth first in the order first met, the first [`TREE_SHOWN`] listed; the
/// rest counted, and the nodes with a word at each level.
fn tree_of(words: &[Vec<String>], rows: usize, totals: Option<&Vec<Option<f64>>>) -> (Vec<TreeNode>, usize, Vec<usize>) {
    struct Node {
        word: String,
        depth: usize,
        rows: usize,
        total: Option<f64>,
        children: Vec<usize>,
        at: std::collections::HashMap<String, usize>,
    }
    let mut nodes: Vec<Node> = vec![Node { word: String::new(), depth: 0, rows: 0, total: None, children: Vec::new(), at: Default::default() }];
    let mut per_level = vec![0; words.len()];
    for i in 0..rows {
        let mut here = 0;
        for (d, level) in words.iter().enumerate() {
            let w = &level[i];
            let next = match nodes[here].at.get(w) {
                Some(&n) => n,
                None => {
                    let n = nodes.len();
                    nodes.push(Node { word: w.clone(), depth: d, rows: 0, total: None, children: Vec::new(), at: Default::default() });
                    if !w.is_empty() {
                        per_level[d] += 1;
                    }
                    nodes[here].at.insert(w.clone(), n);
                    nodes[here].children.push(n);
                    n
                }
            };
            nodes[next].rows += 1;
            if let Some(x) = totals.and_then(|t| t[i]) {
                nodes[next].total = Some(nodes[next].total.unwrap_or(0.0) + x);
            }
            here = next;
        }
    }
    let mut out = Vec::new();
    let mut stack: Vec<usize> = nodes[0].children.iter().rev().copied().collect();
    let mut count = 0;
    while let Some(n) = stack.pop() {
        count += 1;
        if out.len() < TREE_SHOWN {
            out.push(TreeNode { depth: nodes[n].depth, word: nodes[n].word.clone(), rows: nodes[n].rows, total: nodes[n].total });
        }
        stack.extend(nodes[n].children.iter().rev());
    }
    let more = count - out.len();
    (out, more, per_level)
}

/// A mapped read in words: the levels it fills (and the new ones), the fields it brings, the row's name and what it leaves
/// out.
pub(crate) fn mapped_words(mapped: &Mapped) -> String {
    let mut parts = Vec::new();
    if !mapped.new_levels.is_empty() {
        parts.push(format!("new {}: {}", if mapped.new_levels.len() == 1 { "level" } else { "levels" }, mapped.new_levels.join(" › ")));
    }
    if let Some(c) = mapped.fields_from.get(NAME_COLUMN) {
        parts.push(format!("the row's name from {c}"));
    }
    if !mapped.left_out.is_empty() {
        parts.push(format!("left out: {}", mapped.left_out.join(", ")));
    }
    if !mapped.unmapped.is_empty() {
        parts.push(format!("new in the file, left out until mapped: {}", mapped.unmapped.join(", ")));
    }
    if !mapped.gone.is_empty() {
        parts.push(format!("gone from the file: {}", mapped.gone.join(", ")));
    }
    parts.join("; ")
}

/// The preview for a table of the project (decision 0124, decision 7): a file about to be added at `path`, or the table's
/// CSV input `at` read again from its file, through `mapping`, else the input's kept mapping, else the guess (with an
/// older input's level picks).
///
/// With no table, the file is previewed into a new, empty one: Import a table (`table.import` with a mapping, ws3).
pub fn csv_preview_for(project: &zd_core::Project, table: Option<zd_core::ObjectId>, path: Option<&str>, at: Option<usize>, mapping: Option<&CsvMapping>) -> Result<CsvPreview, String> {
    let Some(table) = table else {
        let path = path.map(str::trim).filter(|p| !p.is_empty()).ok_or("give the CSV's file")?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path} can't be read: {e}"))?;
        return csv_preview(&Table::default(), &text, mapping, None);
    };
    let object = project.object(table).ok_or("the table isn't in the project")?;
    let zd_core::Body::Table(t) = &object.body else { return Err(format!("{} isn't a table", object.name)) };
    let (file, kept, picks) = match (path.map(str::trim).filter(|p| !p.is_empty()), at) {
        (Some(p), _) => (p.to_string(), None, None),
        (None, Some(at)) => match t.inputs.get(at) {
            Some(zd_core::TableIn::Csv(c)) if !c.file.is_empty() => (c.file.clone(), c.mapping.as_ref(), (!c.levels.is_empty()).then_some(&c.levels)),
            Some(zd_core::TableIn::Csv(c)) => return Err(format!("{} was given as text, not a file: add it again to map it", c.name)),
            Some(other) => return Err(format!("{} has no mapping: only a CSV is read through one", other.kind_words())),
            None => return Err(format!("{} has no input {}", object.name, at + 1)),
        },
        (None, None) => return Err("give the CSV's file, or which input".into()),
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file} can't be read: {e}"))?;
    csv_preview(t, &text, mapping.or(kept), picks)
}
