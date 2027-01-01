//! Equipment paths (decision 0130, S5; the Equipment paths plan): what a unit may dig and in what order it goes after it.
//! Rates say how fast, dependencies say when a task may start, a path says where and in what order.
//!
//! The Paths table has a row a line of a unit's path: `unit` (a unit or a class, as Rates), `line` (a number, 1 first;
//! rows sharing a number are one line, worked together), `process`, `place` (filter words, as a Rates `where`; empty is
//! everywhere) and `advance` (yes or no; empty is yes). Whenever a unit is free it goes to the earliest line of its path
//! that has a released task it may do, and takes the first there in the line's order: the table's order (strip 1 up,
//! block B01 up, down the stack), a level written backwards on any of the line's rows (`strip: 30-1`) walked the other
//! way. With advance off on a line, the unit waits for the line's next task to be released rather than going on to
//! another. Dependencies are never bypassed: a path only reaches released tasks.
//!
//! A unit reaches a task only where a rates row gives it a rate there too. A process no row of the Paths table names is
//! open: every unit with a rate for it may dig it anywhere, its tasks taken as line 1 in the table's order, as a schedule
//! did before paths.
//!
//! The equipment window (decision 0131, S6a) adds three columns. A list is dug in the order written: `1-3, 8` is strips 1
//! to 3 then strip 8, `B05, B02` B05 first, and a span written high end first is walked high to low, as before. `order`
//! names the levels a line walks first (`block, strip` is across the strips, a block row over every strip before the
//! next); levels it doesn't name follow in the table's order. `add` and `leave out` are the blocks (any node, by key, as
//! a range keeps picked nodes, 0113) taken onto the line and left off it by hand, a comma list: the place stays as typed.
//! An added block is dug where it falls in the line's order, as if the place took it in. A node no leaf of the table is
//! under now is kept and listed, never dropped.
//!
//! The path pad (decision 0133) adds eight more, each optional: a table is given one when a line first uses it, and a path
//! using none of them runs as it did without them. They're a whole line's, so rows
//! sharing a line say them on its first row, and the others alike or not at all:
//! - `group`: the line's tasks in pieces, by a level (a strip is one with what's above it), a grouping or a field, or by
//!   several of them written like a place, `strip / horizon` or `Mining group / seam`: a piece is the tasks alike in every
//!   one, whatever the levels left out ([`group_names`]).
//! - `groups by`: the pieces' order, a field's total over the piece by its own rule (`rom_t down`), or one field's sum
//!   over another's (`waste / rom_t up`); empty is the order the line is written in.
//! - `stay`: yes, and a unit that starts a piece stays in it until it's mined out, waiting there while nothing in it is
//!   released; a time (`48 h`, `2 days`), and it leaves after waiting that long. Where units staying would wait on each
//!   other for ever, the first of them in the equipment gives up its stay, and the run says so.
//! - `claim`: yes, and while a unit stays in a piece no other unit takes that line's tasks in it.
//! - `pick`: which released task it takes, `first` in the line's order, the `nearest` to the last it dug, or the `lowest`
//!   or `highest` of a field.
//! - `label`: a name for the line, carried into the output.
//! - `note`: the planner's own words on the line, kept and never read.
//! - `deadhead`: a time (`36 h`, `2 days`), on a row of its own that digs nothing: the unit walks from the last of its work
//!   above to the first below (decision 0141, [`Deadhead`]). It goes no further down its path till everything above on it is
//!   dug, by it or another unit, then walks once, in its own operating hours, whether or not anything below is released.
//!
//! `order` may name fields too, and each of its names a direction: `strip, ash up`. It may also name one field over another
//! (`waste / rom_t up`), a grouping or a column of words (its groups in the order the Groups table writes them, its words
//! in the order first met), and a sort of the planner's own ([`crate::sorts`]), which every line naming it reads.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use zd_core::leaves::rows_fitting;
use zd_core::{AttrValue, ColumnValues, FieldRule, SameTotal, Table};

use crate::assign::{Assign, Fit, RateFrom};
use crate::inputs::{Fleet, Process, optional, words, words_or_empty, yes};
use crate::sorts::Sort;
use crate::tasks::Plan;

/// The columns a new Paths table is made with.
pub const COLUMNS: [&str; 8] = ["unit", "line#", "process", "place", "order", "add", "leave out", "advance"];
/// The columns a Paths table is given when a line first uses them (0133), in the order they're put in.
pub const LINE_COLUMNS: [&str; 8] = ["group", "groups by", "stay", "claim", "pick", "label", "note", "deadhead"];

/// A row of the Paths table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathRow {
    /// Its row in the Paths table, from 1.
    pub row: usize,
    /// A unit or a class.
    pub who: String,
    /// Its line: rows sharing one are worked together.
    pub line: f64,
    /// The process, its place in the processes worked.
    pub process: usize,
    /// The place as typed, and read.
    pub place: String,
    pub when: BTreeMap<String, String>,
    /// The levels its place writes backwards (`strip: 30-1`), walked high to low.
    pub backwards: Vec<String>,
    /// The levels it walks first, as named in its `order`; the rest follow in the table's order.
    pub order: Vec<String>,
    /// Its `order` as written, sorts by their names.
    pub order_written: Vec<String>,
    /// The sort each of `order` was written out from; none for one the line names itself.
    pub order_from: Vec<Option<String>>,
    /// The nodes taken onto it and left off it by hand, by key or by their words top down (`4 › B03`).
    pub add: Vec<String>,
    pub leave_out: Vec<String>,
    pub advance: bool,
    /// What its tasks are in pieces by, and the pieces' order; none is no pieces, and the order written.
    pub group: String,
    pub groups_by: Option<GroupsBy>,
    /// How long a unit waits in a piece before it leaves it unfinished: endless for one it stays in until mined out.
    pub stay: Option<f64>,
    pub claim: bool,
    pub pick: Pick,
    pub label: String,
}

impl PathRow {
    /// What another row of the same line says of the line that isn't what this one, its first, says; a row saying nothing
    /// goes by the first's.
    fn differs_on_the_line(&self, other: &PathRow) -> Option<&'static str> {
        [
            ("group", !other.group.is_empty() && !other.group.eq_ignore_ascii_case(&self.group)),
            ("groups by", other.groups_by.is_some() && other.groups_by != self.groups_by),
            ("stay", other.stay.is_some() && other.stay != self.stay),
            ("claim", other.claim && !self.claim),
            ("pick", other.pick != Pick::First && other.pick != self.pick),
            ("label", !other.label.is_empty() && other.label != self.label),
        ]
        .into_iter()
        .find_map(|(what, differs)| differs.then_some(what))
    }
}

/// A row of the Paths table that's a deadhead: the unit, or every unit of the class, walks there, and digs nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Deadhead {
    /// Its row in the Paths table, from 1.
    pub row: usize,
    pub who: String,
    /// Its line: one of its own, between those it's walked from and to.
    pub line: f64,
    /// Its operating hours.
    pub hours: f64,
}

/// A deadhead on one unit's path.
#[derive(Debug, Clone, PartialEq)]
pub struct DeadheadOn {
    /// Its row in the Paths table, from 1.
    pub row: usize,
    pub hours: f64,
    /// How many of the unit's steps are above it.
    pub before: usize,
}

/// Which of the released tasks a unit takes from a line.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Pick {
    /// The first in the line's order.
    #[default]
    First,
    /// The nearest in plan to the last it dug.
    Nearest,
    Lowest(String),
    Highest(String),
}

/// The order pieces are dug in: a field's total over each, or one field's sum over another's.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupsBy {
    pub of: String,
    pub per: Option<String>,
    pub down: bool,
}

/// A name and its direction, as `order` and `groups by` write them: `ash up`, `cv ↓`; up where none is given.
pub fn directed(words: &str) -> (String, bool) {
    let w = words.trim();
    for (end, down) in [("↓", true), ("↑", false), (" down", true), (" up", false)] {
        if w.len() >= end.len() && w.is_char_boundary(w.len() - end.len()) && w[w.len() - end.len()..].eq_ignore_ascii_case(end) {
            return (w[..w.len() - end.len()].trim().to_string(), down);
        }
    }
    (w.to_string(), false)
}

/// A stay as a line writes it: empty or no is none, yes is until it's mined out, else a time it waits (`48`, `48 h`,
/// `2 days`) in clock hours. None for anything else.
fn stay_from(word: &str) -> Option<Option<f64>> {
    let w = word.trim().to_ascii_lowercase();
    if let Some(on) = yes(&w).filter(|_| w.parse::<f64>().is_err()) {
        return Some((on && !w.is_empty()).then_some(f64::INFINITY));
    }
    hours_from(&w).map(Some)
}

/// A time as a line writes it, `48`, `48 h` or `2 days`, in hours; none for anything else, or no time at all.
fn hours_from(word: &str) -> Option<f64> {
    let w = word.trim().to_ascii_lowercase();
    let at = w.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(w.len());
    let hours = match w[at..].trim() {
        "" | "h" | "hr" | "hrs" | "hour" | "hours" => 1.0,
        "d" | "day" | "days" => 24.0,
        _ => return None,
    };
    w[..at].parse::<f64>().ok().map(|x| x * hours).filter(|h| *h > 0.0 && h.is_finite())
}

fn pick_from(word: &str) -> Option<Pick> {
    let w = word.trim();
    let low = w.to_ascii_lowercase();
    match low.as_str() {
        "" | "first" => Some(Pick::First),
        "nearest" => Some(Pick::Nearest),
        _ => {
            let field = |n: usize| Some(w[n..].trim().to_string()).filter(|f| !f.is_empty());
            if low.starts_with("lowest ") { field(7).map(Pick::Lowest) } else if low.starts_with("highest ") { field(8).map(Pick::Highest) } else { None }
        }
    }
}

/// An `order`'s names with each sort it names written out, every way round turned where the sort is walked `down`; and
/// the sort each came from.
pub fn sorts_written_out(order: Vec<String>, sorts: &[Sort]) -> (Vec<String>, Vec<Option<String>>) {
    let mut out = (Vec::new(), Vec::new());
    for item in order {
        let (name, back) = directed(&item);
        match sorts.iter().find(|s| s.name.eq_ignore_ascii_case(&name)) {
            None => {
                out.0.push(item);
                out.1.push(None);
            }
            Some(s) => {
                for by in &s.by {
                    let (n, down) = directed(by);
                    out.0.push(if back { format!("{n} {}", if down { "up" } else { "down" }) } else { by.clone() });
                    out.1.push(Some(s.name.clone()));
                }
            }
        }
    }
    out
}

/// Every field a Paths table names in its `order`, `group`, `groups by` and `pick` and a Sorts table in its `by`, as
/// typed: those of the scheduled table's calculated columns they read are worked out before a run.
pub fn fields_named(paths: Option<&Table>, sorts: Option<&Table>) -> Vec<String> {
    let of = |table: Option<&Table>, name: &str| table.and_then(|t| optional(t, name)).map(words).unwrap_or_default();
    let col = |name: &str| of(paths, name);
    let mut out: Vec<String> = Vec::new();
    for item in col("order").iter().chain(&of(sorts, "by")).flat_map(|o| list_items(o)) {
        let (names, _) = directed(&item);
        out.extend(names.split(" / ").map(|n| n.trim().to_string()));
    }
    for g in col("group") {
        // A name may have a stroke in it, so it's looked for whole and parted.
        out.extend(g.split(" / ").chain(g.split('/')).map(|n| n.trim().to_string()));
        out.push(g);
    }
    for w in col("groups by") {
        let (names, _) = directed(&w);
        out.extend(names.split(" / ").map(|n| n.trim().to_string()));
    }
    for w in col("pick") {
        if let Some(Pick::Lowest(f) | Pick::Highest(f)) = pick_from(&w) {
            out.push(f);
        }
    }
    out.retain(|n| !n.is_empty());
    out
}

/// The Paths table's deadheads. One on a row that digs something, with no unit, no line or no time is refused, naming the row.
pub fn deadheads_from_table(table: &Table, fleet: &Fleet) -> Result<Vec<Deadhead>, String> {
    let Some(times) = optional(table, "deadhead").map(words) else { return Ok(Vec::new()) };
    let (who, lines) = (words_or_empty(table, "unit"), words_or_empty(table, "line"));
    let digs: Vec<Vec<String>> = ["process", "place", "order", "add", "leave out", "leave_out", "group", "groups by", "stay", "claim", "pick"].iter().map(|n| words_or_empty(table, n)).collect();
    let mut out = Vec::new();
    for (r, time) in times.iter().enumerate().filter(|(_, t)| !t.trim().is_empty()) {
        let what = format!("paths row {}", r + 1);
        if digs.iter().any(|c| !c[r].trim().is_empty()) {
            return Err(format!("{what}: a deadhead digs nothing, so it needs a line of its own"));
        }
        if who[r].is_empty() {
            return Err(format!("{what} has no unit or class"));
        }
        if !fleet.units.iter().any(|u| u.is(&who[r])) {
            return Err(format!("{what}: {} is no unit or class of the equipment", who[r]));
        }
        let line = lines[r].trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{what}: line is {:?}, a number, 1 first", lines[r]))?;
        let hours = hours_from(time).ok_or_else(|| format!("{what}: deadhead is {time:?}, how long the walk takes, like 36 h or 2 days"))?;
        out.push(Deadhead { row: r + 1, who: who[r].clone(), line, hours });
    }
    Ok(out)
}

/// The Paths table read: a row a line, blank rows and deadheads ([`deadheads_from_table`]) passed over, rows of a process switched off left out. A row naming
/// no unit or class of the fleet, a process the schedule hasn't, a line that isn't a number, or an advance that isn't
/// yes or no is refused, naming the row. An `order` naming one of the `sorts` goes by what that sort does.
pub fn paths_from_table(table: &Table, sorts: &[Sort], processes: &[Process], off: &[String], fleet: &Fleet) -> Result<Vec<PathRow>, String> {
    let col = |name: &str| words_or_empty(table, name);
    let (who, lines, procs, places, advance) = (col("unit"), col("line"), col("process"), col("place"), col("advance"));
    let (orders, adds) = (col("order"), col("add"));
    let leaves = optional(table, "leave out").or_else(|| optional(table, "leave_out")).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let (groups, groups_by, stays, claims, picks) = (col("group"), col("groups by"), col("stay"), col("claim"), col("pick"));
    let (labels, notes, walks) = (col("label"), col("note"), col("deadhead"));
    let mut out = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let what = format!("paths row {row}");
        // A row that says nothing to dig: a blank one, one with only a label, or a unit's note after its path's last line.
        let nothing = [&procs, &places, &orders, &adds, &leaves, &advance, &groups, &groups_by, &stays, &claims, &picks].iter().all(|c| c[r].is_empty());
        if nothing && (who[r].is_empty() && lines[r].is_empty() || !notes[r].is_empty()) || !walks[r].trim().is_empty() {
            continue;
        }
        if who[r].is_empty() {
            return Err(format!("{what} has no unit or class"));
        }
        if !fleet.units.iter().any(|u| u.is(&who[r])) {
            return Err(format!("{what}: {} is no unit or class of the equipment", who[r]));
        }
        if off.iter().any(|o| o.eq_ignore_ascii_case(&procs[r])) {
            continue;
        }
        let process = processes.iter().position(|p| p.name.eq_ignore_ascii_case(&procs[r])).ok_or_else(|| format!("{what}: {:?} isn't a process", procs[r]))?;
        let line = match lines[r].trim().parse::<f64>() {
            Ok(x) if x.is_finite() => x,
            _ if lines[r].is_empty() => return Err(format!("{what} has no line: a number, 1 first")),
            _ => return Err(format!("{what}: line is {:?}, a number, 1 first", lines[r])),
        };
        let advance = yes(&advance[r]).ok_or_else(|| format!("{what}: advance is {:?}, yes or no", advance[r]))?;
        let when = zd_core::filter_from_words(&places[r]).map_err(|e| format!("{what}: place {e}"))?;
        let backwards = when.iter().filter(|(_, list)| list.split(',').any(|item| written_backwards(item.trim()))).map(|(k, _)| k.clone()).collect();
        let order_written = list_items(&orders[r]);
        let (order, order_from) = sorts_written_out(order_written.clone(), sorts);
        let (add, leave_out) = (list_items(&adds[r]), list_items(&leaves[r]));
        let group = groups[r].trim().to_string();
        let by = Some(groups_by[r].trim()).filter(|w| !w.is_empty()).map(|w| {
            let (names, down) = directed(w);
            // A field's own name may hold a slash or a backslash: only one set off by spaces divides.
            match names.split_once(" / ") {
                Some((of, per)) => GroupsBy { of: of.trim().into(), per: Some(per.trim().into()), down },
                None => GroupsBy { of: names, per: None, down },
            }
        });
        let stay = stay_from(&stays[r]).ok_or_else(|| format!("{what}: stay is {:?}, yes, no or how long it waits before it leaves, like 48 h or 2 days", stays[r]))?;
        let claim = !claims[r].is_empty() && yes(&claims[r]).ok_or_else(|| format!("{what}: claim is {:?}, yes or no", claims[r]))?;
        let pick = pick_from(&picks[r]).ok_or_else(|| format!("{what}: pick is {:?}: first, nearest, lowest and a field, or highest and a field", picks[r]))?;
        for (has, name) in [(by.is_some(), "groups by"), (stay.is_some(), "stay")] {
            if has && group.is_empty() {
                return Err(format!("{what}: {name} needs a group: what it {}", if name == "stay" { "stays in, like strip" } else { "puts in order, like strip" }));
            }
        }
        if claim && stay.is_none() {
            return Err(format!("{what}: claim needs stay: it's what keeps the unit in the group it claims"));
        }
        out.push(PathRow { row, who: who[r].clone(), line, process, place: places[r].trim().to_string(), when, backwards, order, order_written, order_from, add, leave_out, advance, group, groups_by: by, stay, claim, pick, label: labels[r].trim().to_string() });
    }
    Ok(out)
}

/// A comma list's items, trimmed, the empty ones left out.
fn list_items(list: &str) -> Vec<String> {
    list.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// How a paths row walks the levels: the levels in the order walked, and for each level whose list it writes, each word's
/// place along it.
struct RowWay {
    walk: Vec<Walk>,
    levels: Vec<Option<LevelWay>>,
    /// Whether the way differs from the table's: a list written out of order, or a level walked first out of turn.
    reorders: bool,
}

/// One thing a line is walked by: a level, or a field's values by their place among them (a leaf with none last), high
/// first or low.
enum Walk {
    Level { at: usize, down: bool },
    Field { place: Vec<i64> },
}

/// A field's values as whole numbers in order, by the table's row: low first or high, those with none last.
fn places_of(values: &[Option<f64>], down: bool) -> Vec<i64> {
    let mut sorted: Vec<f64> = values.iter().flatten().copied().filter(|x| x.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    sorted.dedup();
    let last = sorted.len() as i64;
    values
        .iter()
        .map(|x| match x.filter(|x| x.is_finite()) {
            None => last,
            Some(x) => {
                let k = sorted.partition_point(|s| *s < x) as i64;
                if down { last - 1 - k } else { k }
            }
        })
        .collect()
}

/// A number column of the table by name, case aside.
fn numbers_of<'a>(table: &'a Table, name: &str) -> Option<&'a Vec<Option<f64>>> {
    match &optional(table, name)?.values {
        ColumnValues::Number(v) => Some(v),
        ColumnValues::Text(_) => None,
    }
}

/// What an `order` names besides a level, as each of the table's rows' value: a number field, one field over another, or
/// a column of words by its place in order (a grouping's groups as the Groups table writes them, any other's words as
/// first met). None for a name the table hasn't.
pub fn order_values(table: &Table, plan: &Plan, name: &str) -> Option<Vec<Option<f64>>> {
    if let Some(v) = numbers_of(table, name) {
        return Some(v.clone());
    }
    if let Some(g) = plan.groups.named(name) {
        // A group's own order where it has one, else the row that made it; then made groups as first met.
        let mut met: HashMap<&str, usize> = HashMap::new();
        let mut keys: Vec<Option<(f64, usize)>> = Vec::with_capacity(g.words.len());
        for (i, w) in g.words.iter().enumerate() {
            let n = met.len();
            let at = *met.entry(w).or_insert(n);
            keys.push(g.from[i].map(|row| (g.order[i].unwrap_or(row as f64), if g.made[i] { at } else { 0 })));
        }
        let mut sorted: Vec<(f64, usize)> = keys.iter().flatten().copied().collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        sorted.dedup();
        return Some(keys.iter().map(|k| k.map(|k| sorted.partition_point(|s| s.0.total_cmp(&k.0).then(s.1.cmp(&k.1)).is_lt()) as f64)).collect());
    }
    if let Some(ColumnValues::Text(v)) = optional(table, name).map(|c| &c.values) {
        let mut met: HashMap<String, usize> = HashMap::new();
        return Some(
            v.iter()
                .map(|w| {
                    let w = w.as_deref().map(str::trim).filter(|w| !w.is_empty())?.to_lowercase();
                    let n = met.len();
                    Some(*met.entry(w).or_insert(n) as f64)
                })
                .collect(),
        );
    }
    let (of, per) = name.split_once(" / ")?;
    let (of, per) = (numbers_of(table, of.trim())?, numbers_of(table, per.trim())?);
    Some(of.iter().zip(per).map(|(a, b)| Some((*a)? / (*b)?).filter(|x| x.is_finite())).collect())
}

impl RowWay {
    fn new(table: &Table, plan: &Plan, rank_of_word: &[BTreeMap<String, usize>], r: &PathRow) -> RowWay {
        let lists = written_lists(table, &r.when);
        let levels: Vec<Option<LevelWay>> = plan
            .levels
            .iter()
            .enumerate()
            .map(|(lv, name)| {
                let list = lists.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())?;
                let mut words: Vec<(&String, &usize)> = rank_of_word[lv].iter().collect();
                words.sort_by_key(|(_, at)| **at);
                LevelWay::new(list, &words)
            })
            .collect();
        let mut walk: Vec<Walk> = Vec::new();
        let walked = |walk: &[Walk], lv: usize| walk.iter().any(|w| matches!(w, Walk::Level { at, .. } if *at == lv));
        for item in &r.order {
            let (name, down) = directed(item);
            match plan.levels.iter().position(|l| l.eq_ignore_ascii_case(&name)) {
                Some(at) if !walked(&walk, at) => walk.push(Walk::Level { at, down }),
                Some(_) => {}
                None => walk.extend(order_values(table, plan, &name).map(|v| Walk::Field { place: places_of(&v, down) })),
            }
        }
        for at in 0..plan.levels.len() {
            if !walked(&walk, at) {
                walk.push(Walk::Level { at, down: false });
            }
        }
        let out_of_turn = walk.iter().enumerate().any(|(i, w)| !matches!(w, Walk::Level { at, down: false } if *at == i));
        let reorders = out_of_turn || levels.iter().flatten().any(|l| l.reordered);
        RowWay { walk, levels, reorders }
    }
}

/// A place's lists as written, its own first, then those of the word ranges it names (0113), each level once.
fn written_lists(table: &Table, when: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = when.iter().filter(|(k, v)| !k.eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY) && !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut todo: Vec<&BTreeMap<String, String>> = vec![when];
    let mut seen = BTreeSet::new();
    while let Some(words) = todo.pop() {
        for item in zd_core::ranges::named_in(words) {
            let Some(range) = zd_core::ranges::find(&table.ranges, item) else { continue };
            if !seen.insert(range.id) {
                continue;
            }
            for (k, v) in range.words.iter().filter(|(k, v)| !k.eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY) && !v.trim().is_empty()) {
                if !out.iter().any(|(o, _)| o.eq_ignore_ascii_case(k)) {
                    out.push((k.clone(), v.clone()));
                }
            }
            todo.push(&range.words);
        }
    }
    out
}

/// A level's list as written: each word it names, its place in the written order, and whether the item that named it
/// runs high to low.
struct LevelWay {
    placed: HashMap<String, (i64, bool)>,
    /// The words named, by their place in the table's order: (table's place, written place, high to low).
    by_table: Vec<(i64, i64, bool)>,
    reordered: bool,
}

impl LevelWay {
    /// None where the list gives no order of its own: `*`, or only words left out (`!U`) and comparisons.
    fn new(list: &str, words: &[(&String, &usize)]) -> Option<LevelWay> {
        let items: Vec<&str> = list.split(',').map(str::trim).filter(|i| !i.is_empty()).collect();
        if items.contains(&"*") {
            return None;
        }
        let mut placed = HashMap::new();
        let mut by_table = Vec::new();
        for item in items.into_iter().filter(|i| !i.starts_with('!') && !i.starts_with('<') && !i.starts_with('>')) {
            let back = written_backwards(item);
            let mut fit: Vec<(&String, &usize)> = words.iter().copied().filter(|(w, _)| zd_core::list_fits(item, Some(&AttrValue::Text((*w).clone())))).collect();
            if back {
                fit.reverse();
            }
            for (w, &at) in fit {
                if !placed.contains_key(w) {
                    let k = placed.len() as i64;
                    placed.insert(w.clone(), (k, back));
                    by_table.push((at as i64, k, back));
                }
            }
        }
        if placed.is_empty() {
            return None;
        }
        by_table.sort();
        let reordered = by_table.windows(2).any(|p| p[1].1 < p[0].1);
        Some(LevelWay { placed, by_table, reordered })
    }

    /// A word's place along the level: where the list puts it, or, for a word it doesn't name (a block added by hand),
    /// beside the nearest word it does in the table's order, on the side that word's item walks towards it.
    fn place_of(&self, word: &str, at: i64) -> [i64; 2] {
        if let Some(&(k, _)) = self.placed.get(word) {
            return [k * 4 + 2, 0];
        }
        let &(near, k, back) = self.by_table.iter().min_by_key(|(t, _, _)| ((t - at).abs(), *t)).expect("a word placed");
        let after = (at > near) != back;
        [k * 4 + 2 + if after { 1 } else { -1 }, if back { -at } else { at }]
    }
}

/// The table's leaves by every node above them, for blocks named by key in an `add` or `leave out`.
struct NodeIndex {
    under: HashMap<String, Vec<usize>>,
    /// The words of the top levels every leaf shares (`Pit`), for a node named without them.
    shared: Vec<String>,
}

impl NodeIndex {
    /// From each leaf's words, top down, a row a leaf.
    fn new(leaves: &[Vec<String>]) -> NodeIndex {
        let mut under: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, words) in leaves.iter().enumerate() {
            let mut key = String::new();
            for w in words {
                if !key.is_empty() {
                    key.push('\u{1f}');
                }
                key.push_str(&w.trim().to_lowercase());
                under.entry(key.clone()).or_default().push(i);
            }
        }
        let levels = leaves.first().map_or(0, Vec::len);
        let first = leaves.first();
        let shared = (0..levels.saturating_sub(1)).take_while(|&lv| leaves.iter().all(|w| Some(&w[lv]) == first.map(|f| &f[lv]))).map(|lv| first.expect("a leaf")[lv].clone()).collect();
        NodeIndex { under, shared }
    }

    /// The leaves under a node named by its key (`4_B03 @ Pit › 4 › B03`) or its words top down (`4 › B03`), the
    /// shared top levels left off or not.
    fn under(&self, key: &str) -> &[usize] {
        let path: Vec<String> = zd_core::ranges::path_of(key).iter().map(|w| w.to_lowercase()).collect();
        let look = |p: &[String]| self.under.get(&p.join("\u{1f}")).map(Vec::as_slice);
        if let Some(found) = look(&path) {
            return found;
        }
        let full: Vec<String> = self.shared.iter().map(|w| w.trim().to_lowercase()).chain(path).collect();
        look(&full).unwrap_or(&[])
    }
}

/// Each of a table's leaves by its words top down, a row a leaf.
fn leaves_of(table: &Table) -> Vec<Vec<String>> {
    let words = table.level_words();
    (0..table.rows()).map(|i| words.iter().map(|w| w[i].clone()).collect()).collect()
}

/// The table's rows a paths row keeps by itself: its place's, those added by hand, less those left out. What the
/// commands that edit a line read; a run reads every row together ([`Reach`]).
pub fn row_keeps(table: &Table, r: &PathRow) -> Vec<bool> {
    let mut keep = vec![false; table.rows()];
    for i in rows_fitting(table, &r.when) {
        keep[i] = true;
    }
    if r.add.is_empty() && r.leave_out.is_empty() {
        return keep;
    }
    let nodes = NodeIndex::new(&leaves_of(table));
    for key in &r.add {
        for &i in nodes.under(key) {
            keep[i] = true;
        }
    }
    for key in &r.leave_out {
        for &i in nodes.under(key) {
            keep[i] = false;
        }
    }
    keep
}

/// A table's nodes, for the commands that name blocks by key (0131): built once a command, as a stroke names hundreds.
pub struct Nodes {
    index: NodeIndex,
}

impl Nodes {
    pub fn of(table: &Table) -> Nodes {
        Nodes { index: NodeIndex::new(&leaves_of(table)) }
    }

    /// The table's rows a node is over, named by its key or its words top down, the shared top levels left off or not.
    pub fn under(&self, key: &str) -> &[usize] {
        self.index.under(key)
    }

    /// A node's key, as a range keeps a picked node (0113): its words below the levels every leaf shares, set off by `_`,
    /// and its place in the levels, `4_B03 @ Pit › 4 › B03`.
    pub fn key(&self, words: &[String]) -> String {
        let shared = self.index.shared.len().min(words.len().saturating_sub(1));
        format!("{} @ {}", words[shared..].join("_"), words.join(" › "))
    }

    /// A node's place in the levels from the top, lower case, the shared top levels put on where it was named without.
    fn path(&self, key: &str) -> Vec<String> {
        let shared: Vec<String> = self.index.shared.iter().map(|w| w.trim().to_lowercase()).collect();
        let path: Vec<String> = zd_core::ranges::path_of(key).iter().map(|w| w.trim().to_lowercase()).collect();
        if path.len() >= shared.len() && path[..shared.len()] == shared[..] { path } else { shared.into_iter().chain(path).collect() }
    }

    /// Whether a node is under another, or is it.
    pub fn within(&self, node: &str, over: &str) -> bool {
        let (n, o) = (self.path(node), self.path(over));
        o.len() <= n.len() && n[..o.len()] == o[..]
    }
}

/// A level's words put in a paths row's order along it: as its list (or a range it names) writes them, words it doesn't
/// name beside their neighbours; as given (the table's order) where it writes none.
pub fn in_line_order(table: &Table, r: &PathRow, level: &str, words: &[String]) -> Vec<String> {
    let lists = written_lists(table, &r.when);
    let Some(list) = lists.iter().find(|(k, _)| k.eq_ignore_ascii_case(level)).map(|(_, v)| v.as_str()) else { return words.to_vec() };
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let ranks: Vec<usize> = (0..words.len()).collect();
    let pairs: Vec<(&String, &usize)> = lower.iter().zip(&ranks).collect();
    let Some(way) = LevelWay::new(list, &pairs) else { return words.to_vec() };
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by_key(|&i| way.place_of(&lower[i], i as i64));
    order.into_iter().map(|i| words[i].clone()).collect()
}

/// Whether a list's item is a span written high end first: `30-1`, `B09-B04`.
fn written_backwards(item: &str) -> bool {
    let number = |w: &str| w.trim().parse::<f64>().ok();
    let ends = item.char_indices().skip(1).filter(|&(_, c)| c == '-').find_map(|(i, _)| Some((number(&item[..i])?, number(&item[i + 1..])?)));
    if let Some((a, b)) = ends {
        return a > b;
    }
    let tail = |w: &str| {
        let w = w.trim();
        let digits = w.len() - w.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        (digits > 0).then(|| w[w.len() - digits..].parse::<u64>().ok()).flatten()
    };
    match item.split_once('-') {
        Some((a, b)) => matches!((tail(a), tail(b)), (Some(x), Some(y)) if x > y),
        None => false,
    }
}

/// A piece of a line: its tasks that share a strip, a grouping's group or a field's word, one run of the line's order.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its word, `3`; empty for tasks no row of the line put on it (an open process's), which are never stayed in.
    pub name: String,
    pub start: usize,
    pub end: usize,
    /// What the pieces were put in order by, where they were.
    pub total: Option<f64>,
}

/// A line of a unit's path, worked out: its tasks in the order the unit goes after them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub line: f64,
    /// Its rows in the Paths table, from 1; none for the open processes' tasks alone.
    pub rows: Vec<usize>,
    /// Whether the unit may go on past a task not yet released.
    pub advance: bool,
    /// Its tasks in order, each with the rate the unit digs it at and the paths row that put it here (none for an open
    /// process's task).
    pub tasks: Vec<usize>,
    pub fits: Vec<Fit>,
    pub from: Vec<Option<usize>>,
    /// Tasks its rows keep that a line above took first.
    pub above: usize,
    /// Its pieces in the order they're dug, none where it has no group, and each task's piece.
    pub pieces: Vec<Piece>,
    pub piece_of: Vec<usize>,
    pub stay: Option<f64>,
    pub claim: bool,
    pub pick: Pick,
    /// What `pick` weighs, by the task's place in the line, for the lowest or highest of a field.
    pub weighs: Vec<f64>,
    pub label: String,
}

/// Every unit's path worked out against the scheduled table: for each unit its lines in order, each task once, at the
/// earliest line that holds it.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    pub steps: Vec<Vec<Step>>,
    /// For each task, the units that reach it: (unit, step, place in the step).
    pub holders: Vec<Vec<(usize, usize, usize)>>,
    /// For each process, whether no paths row names it (every unit with a rate may dig it anywhere).
    pub open: Vec<bool>,
    /// For each paths row (their order as read), the table's rows it keeps: its place's, those added by hand, less those
    /// left out.
    keeps: Vec<Vec<bool>>,
    /// For each paths row, the table's rows taken onto it by hand that its place doesn't keep, and those its place keeps
    /// that are left off it by hand.
    pub added: Vec<BTreeSet<usize>>,
    pub left: Vec<BTreeSet<usize>>,
    /// Nodes named in an `add` or `leave out` that no leaf of the table is under now: (paths row from 1, the key).
    pub gone: Vec<(usize, String)>,
    /// The rows read.
    pub rows: Vec<PathRow>,
    /// The middle in plan of each of the table's rows' solids, where a line picks the nearest.
    pub centres: Vec<Option<[f64; 2]>>,
    /// Each unit's deadheads, top down; empty where no path has one.
    walks: Vec<Vec<DeadheadOn>>,
    /// The rates that change on a date, each from every day it does, as [`Fit::dated`] gives its place.
    dated: Vec<Vec<RateFrom>>,
}

/// What something came to as 16 hex digits, the same only while it's the same: FNV-1a, a number at a time. It's written
/// into a run's output, so it can't be a hash that changes from build to build.
pub struct Mark(u64);

impl Default for Mark {
    fn default() -> Mark {
        Mark(0xcbf2_9ce4_8422_2325)
    }
}

impl Mark {
    pub fn add(&mut self, x: u64) {
        self.0 = (self.0 ^ x).wrapping_mul(0x0100_0000_01b3);
    }

    /// A word, and where it ends.
    pub fn word(&mut self, w: &str) {
        w.bytes().for_each(|b| self.add(b.into()));
        self.add(0x100);
    }

    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

impl Reach {
    /// The paths read against the table (`table` as the rates read it, groupings on it): a place naming a column the
    /// table hasn't is refused, naming the row. A unit reaches a task only where the rates give it a rate.
    pub fn new(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign, rows: Vec<PathRow>) -> Result<Reach, String> {
        Reach::made(table, plan, fleet, assign, rows, None)
    }

    /// One unit's path alone, every other unit's left with no lines: enough to see an order before it's written.
    pub fn of_unit(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign, rows: Vec<PathRow>, unit: usize) -> Result<Reach, String> {
        Reach::made(table, plan, fleet, assign, rows, Some(unit))
    }

    fn made(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign, rows: Vec<PathRow>, only: Option<usize>) -> Result<Reach, String> {
        let find = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
        let nodes = if rows.iter().any(|r| !r.add.is_empty() || !r.leave_out.is_empty()) { Some(NodeIndex::new(&plan.words)) } else { None };
        let (mut keeps, mut added, mut left, mut gone) = (Vec::with_capacity(rows.len()), Vec::new(), Vec::new(), Vec::new());
        for r in &rows {
            if let Some(key) = r.when.keys().find(|k| !k.eq_ignore_ascii_case("range") && find(k).is_none()) {
                return Err(format!("paths row {}: place names {key}, which the table hasn't", r.row));
            }
            let number = |name: &str| numbers_of(table, name).is_some();
            let orders = |name: &str| find(name).is_some() || name.split_once(" / ").is_some_and(|(a, b)| number(a.trim()) && number(b.trim()));
            if let Some((k, name)) = r.order.iter().map(|n| directed(n).0).enumerate().find(|(_, n)| !plan.levels.iter().any(|l| l.eq_ignore_ascii_case(n)) && !orders(n)) {
                let levels = plan.levels.join(", ");
                return Err(match r.order_from.get(k).and_then(Option::as_ref) {
                    Some(sort) => format!("paths row {}: its sort {sort} goes by {name}, which isn't a level of the table ({levels}), a field or a grouping", r.row),
                    None => format!("paths row {}: order names {name}, which isn't a level of the table ({levels}), a field, a grouping or a sort of yours", r.row),
                });
            }
            if !r.group.is_empty() {
                let has = |n: &str| find(n).is_some() || plan.levels.iter().any(|l| l.eq_ignore_ascii_case(n));
                let names = group_names(&r.group, &has).map_err(|n| format!("paths row {}: group names {n}, which isn't a level ({}), a grouping or a field of the table", r.row, plan.levels.join(", ")))?;
                if let Some(k) = (1..names.len()).find(|&k| names[..k].iter().any(|n| n.eq_ignore_ascii_case(names[k]))) {
                    return Err(format!("paths row {}: group names {} twice", r.row, names[k]));
                }
            }
            if let Some(by) = &r.groups_by {
                if let Some(name) = std::iter::once(&by.of).chain(&by.per).find(|n| !number(n)) {
                    return Err(format!("paths row {}: groups by names {name}, which isn't a number field of the table", r.row));
                }
                let rule = optional(table, &by.of).and_then(|c| c.rule.as_ref());
                if by.per.is_none() && !rule.is_some_and(|r| !matches!(r, FieldRule::FromInputs | FieldRule::Same(SameTotal::Nothing | SameTotal::Words | SameTotal::Last))) {
                    return Err(format!("paths row {}: groups by {}: the field has no rule to total a piece by. Write it as one field over another, like waste / coal", r.row, by.of));
                }
            }
            if let Pick::Lowest(f) | Pick::Highest(f) = &r.pick
                && !number(f)
            {
                return Err(format!("paths row {}: pick names {f}, which isn't a number field of the table", r.row));
            }
            let mut keep = vec![false; table.rows()];
            for i in rows_fitting(table, &r.when) {
                keep[i] = true;
            }
            let (mut on, mut off) = (BTreeSet::new(), BTreeSet::new());
            if let Some(nodes) = &nodes {
                for key in &r.add {
                    let under = nodes.under(key);
                    if under.is_empty() {
                        gone.push((r.row, key.clone()));
                    }
                    on.extend(under.iter().copied().filter(|&i| !keep[i]));
                }
                for key in &r.leave_out {
                    let under = nodes.under(key);
                    if under.is_empty() {
                        gone.push((r.row, key.clone()));
                    }
                    off.extend(under.iter().copied().filter(|&i| keep[i] || on.contains(&i)));
                }
            }
            for &i in &on {
                keep[i] = true;
            }
            for &i in &off {
                keep[i] = false;
            }
            on.retain(|i| !off.contains(i));
            keeps.push(keep);
            added.push(on);
            left.push(off);
        }
        let processes = plan.processes.len();
        let open: Vec<bool> = (0..processes).map(|p| !rows.iter().any(|r| r.process == p)).collect();

        // Each level's words in the table's order, for a line walking a level backwards.
        let rank_of_word: Vec<BTreeMap<String, usize>> = (0..plan.levels.len())
            .map(|k| {
                let mut m = BTreeMap::new();
                for w in &plan.words {
                    let n = m.len();
                    m.entry(w[k].to_lowercase()).or_insert(n);
                }
                m
            })
            .collect();

        // Each row's way along each level, and the levels in the table's order for tasks no row put on a line.
        let table_walk: Vec<Walk> = (0..plan.levels.len()).map(|at| Walk::Level { at, down: false }).collect();
        let level_words = table.level_words();
        let ways: Vec<RowWay> = rows.iter().map(|r| RowWay::new(table, plan, &rank_of_word, r)).collect();

        let mut gathered: HashMap<String, Gathered> = HashMap::new();
        let units = fleet.units.len();
        let mut steps: Vec<Vec<Step>> = Vec::with_capacity(units);
        let mut holders: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); plan.tasks.len()];
        let mut dated: Vec<Vec<RateFrom>> = Vec::new();
        let mut dated_as: HashMap<Vec<(usize, u64)>, u32> = HashMap::new();
        for u in 0..units {
            if only.is_some_and(|o| o != u) {
                steps.push(Vec::new());
                continue;
            }
            let mine: Vec<usize> = (0..rows.len()).filter(|&i| fleet.units[u].is(&rows[i].who)).collect();
            let mut lines: Vec<f64> = mine.iter().map(|&i| rows[i].line).collect();
            if open.iter().any(|&o| o) {
                lines.push(1.0);
            }
            lines.sort_by(f64::total_cmp);
            lines.dedup();
            let mut own: Vec<Step> = lines
                .iter()
                .map(|&line| {
                    let on: Vec<usize> = mine.iter().copied().filter(|&i| rows[i].line == line).collect();
                    Step { line, rows: on.iter().map(|&i| rows[i].row).collect(), advance: on.iter().all(|&i| rows[i].advance), ..Step::default() }
                })
                .collect();
            for (t, task) in plan.tasks.iter().enumerate() {
                let Some(mut fit) = assign.fit(fleet, u, task) else { continue };
                let by_day = assign.by_day(fleet, u, task);
                if !by_day.is_empty() {
                    // One list for every block the same rates fit.
                    let key: Vec<(usize, u64)> = by_day.iter().map(|r| (r.row, r.rate.to_bits())).collect();
                    fit.dated = Some(*dated_as.entry(key).or_insert_with(|| {
                        dated.push(by_day);
                        dated.len() as u32 - 1
                    }));
                }
                if open[task.process] {
                    let s = lines.iter().position(|&l| l == 1.0).expect("line 1 made for the open processes");
                    own[s].tasks.push(t);
                    own[s].fits.push(fit);
                    own[s].from.push(None);
                    continue;
                }
                let mut first = true;
                for (s, &line) in lines.iter().enumerate() {
                    let Some(&i) = mine.iter().find(|&&i| rows[i].line == line && rows[i].process == task.process && keeps[i][task.row]) else { continue };
                    if first {
                        own[s].tasks.push(t);
                        own[s].fits.push(fit);
                        own[s].from.push(Some(rows[i].row));
                        first = false;
                    } else {
                        own[s].above += 1;
                    }
                }
            }
            // A line's order: the table's, unless a row of it writes a list out of the table's order, walks a level first or
            // takes blocks on by hand; then each task by its row's way along each level, in the levels its row walks.
            for step in own.iter_mut() {
                let on: Vec<usize> = mine.iter().copied().filter(|&i| rows[i].line == step.line).collect();
                if !on.iter().any(|&i| ways[i].reorders) {
                    continue;
                }
                let key = |t: usize, from: Option<usize>| -> Vec<i64> {
                    let row = plan.tasks[t].row;
                    let way = from.and_then(|n| rows.iter().position(|r| r.row == n)).map(|i| &ways[i]);
                    let walk = way.map(|w| w.walk.as_slice()).unwrap_or(&table_walk);
                    let mut k = Vec::with_capacity(walk.len() * 2 + 1);
                    for w in walk {
                        let (lv, down) = match w {
                            Walk::Field { place } => {
                                k.push(place[row]);
                                continue;
                            }
                            Walk::Level { at, down } => (*at, *down),
                        };
                        let word = plan.words[row][lv].to_lowercase();
                        let at = rank_of_word[lv].get(&word).copied().unwrap_or(0) as i64;
                        let place = match way.and_then(|w| w.levels[lv].as_ref()) {
                            Some(level) => level.place_of(&word, at),
                            None => [at * 4 + 2, 0],
                        };
                        k.extend(if down { place.map(|x| -x) } else { place });
                    }
                    k.push(plan.tasks[t].rank as i64);
                    k
                };
                let mut order: Vec<usize> = (0..step.tasks.len()).collect();
                order.sort_by_cached_key(|&j| key(step.tasks[j], step.from[j]));
                step.tasks = order.iter().map(|&j| step.tasks[j]).collect();
                step.fits = order.iter().map(|&j| step.fits[j]).collect();
                step.from = order.iter().map(|&j| step.from[j]).collect();
            }
            for step in own.iter_mut() {
                let on: Vec<usize> = mine.iter().copied().filter(|&i| rows[i].line == step.line).collect();
                let Some(&first) = on.first() else { continue };
                for &other in &on[1..] {
                    if let Some(what) = rows[first].differs_on_the_line(&rows[other]) {
                        return Err(format!("paths row {}: its {what} isn't row {}'s, which shares line {} of {}. Give them the same, or leave row {}'s empty", rows[other].row, rows[first].row, words_of(step.line), fleet.units[u].name, rows[other].row));
                    }
                }
                let group = &rows[first].group;
                let gathered = (!group.is_empty()).then(|| &*gathered.entry(group.to_lowercase()).or_insert_with(|| Gathered::new(table, plan, &level_words, group)));
                in_pieces(step, table, plan, gathered, &rows[first], on.iter().any(|&i| ways[i].reorders), &|row| on.iter().any(|&i| keeps[i][row]));
            }
            for (s, step) in own.iter().enumerate() {
                for (k, &t) in step.tasks.iter().enumerate() {
                    holders[t].push((u, s, k));
                }
            }
            steps.push(own);
        }
        Ok(Reach { steps, holders, open, keeps, added, left, gone, rows, centres: Vec::new(), walks: Vec::new(), dated })
    }

    /// With each unit's deadheads put between its lines. One sharing a line with something to dig is refused.
    pub fn walking(mut self, fleet: &Fleet, deadheads: &[Deadhead]) -> Result<Reach, String> {
        if deadheads.is_empty() {
            return Ok(self);
        }
        for (unit, steps) in fleet.units.iter().zip(&self.steps) {
            let mut mine: Vec<&Deadhead> = deadheads.iter().filter(|d| unit.is(&d.who)).collect();
            mine.sort_by(|a, b| a.line.total_cmp(&b.line));
            if let Some(d) = mine.iter().find(|d| steps.iter().any(|s| s.line == d.line && !s.rows.is_empty())) {
                return Err(format!("paths row {}: a deadhead needs a line of its own, and {} digs on line {} too", d.row, unit.name, words_of(d.line)));
            }
            self.walks.push(mine.into_iter().map(|d| DeadheadOn { row: d.row, hours: d.hours, before: steps.iter().filter(|s| s.line < d.line).count() }).collect());
        }
        Ok(self)
    }

    /// The rates that change on a date, each from every day it does ([`Fit::dated`]).
    pub fn dated(&self) -> &[Vec<RateFrom>] {
        &self.dated
    }

    /// A unit's deadheads, top down.
    pub fn walks_of(&self, unit: usize) -> &[DeadheadOn] {
        self.walks.get(unit).map_or(&[], Vec::as_slice)
    }

    /// Each unit's path as a mark, 16 hex digits, the same only while the unit would go after the same tasks in the same
    /// order under the same rules: a run keeps them, so its dates can be told from another path's. What changes neither
    /// (a line's number, its label, a note) leaves it as it was.
    pub fn path_marks(&self) -> Vec<String> {
        let mark = |(u, steps): (usize, &Vec<Step>)| {
            let mut h = Mark::default();
            for s in steps.iter().filter(|s| !s.tasks.is_empty()) {
                let (pick, field) = match &s.pick {
                    Pick::First => (0, ""),
                    Pick::Nearest => (1, ""),
                    Pick::Lowest(f) => (2, f.as_str()),
                    Pick::Highest(f) => (3, f.as_str()),
                };
                [s.tasks.len() as u64, s.advance as u64, s.stay.map_or(0, |x| x.to_bits() | 1), s.claim as u64, pick].into_iter().for_each(|x| h.add(x));
                h.word(&field.to_lowercase());
                s.pieces.iter().for_each(|p| h.add(p.end as u64));
                s.tasks.iter().for_each(|&t| h.add(t as u64));
            }
            // A deadhead by its time and how many tasks are above it: a path with none keeps the mark it had before them.
            for w in self.walks_of(u) {
                h.word("deadhead");
                h.add(w.hours.to_bits());
                h.add(steps[..w.before].iter().map(|s| s.tasks.len() as u64).sum());
            }
            h.hex()
        };
        self.steps.iter().enumerate().map(mark).collect()
    }

    /// Whether a line picks the nearest, so it needs the blocks' places in plan.
    pub fn picks_nearest(&self) -> bool {
        self.steps.iter().flatten().any(|s| s.pick == Pick::Nearest)
    }

    /// The piece a unit dug a task in, by name; none on a line with no pieces.
    pub fn piece_of(&self, unit: usize, task: usize) -> Option<&str> {
        let &(_, s, k) = self.holders[task].iter().find(|h| h.0 == unit)?;
        let step = &self.steps[unit][s];
        step.piece_of.get(k).map(|&p| step.pieces[p].name.as_str()).filter(|n| !n.is_empty())
    }

    /// The label of the line a unit dug a task on.
    pub fn label_of(&self, unit: usize, task: usize) -> Option<&str> {
        let &(_, s, _) = self.holders[task].iter().find(|h| h.0 == unit)?;
        Some(self.steps[unit][s].label.as_str()).filter(|l| !l.is_empty())
    }

    /// No paths: every unit with a rate for a task may dig it, in the table's order.
    pub fn everywhere(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign) -> Reach {
        Reach::new(table, plan, fleet, assign, Vec::new()).expect("no rows to refuse")
    }

    /// Whether the paths row at `i` (its place in the rows read) keeps the table's row `row` by its place.
    pub fn keeps(&self, i: usize, row: usize) -> bool {
        self.keeps.get(i).and_then(|k| k.get(row)).copied().unwrap_or(false)
    }

    /// Whether any paths rows were read.
    pub fn any(&self) -> bool {
        !self.rows.is_empty()
    }

    /// The paths row (from 1) that put a unit on a task, if a row did.
    pub fn line_of(&self, unit: usize, task: usize) -> Option<usize> {
        self.holders[task].iter().find(|h| h.0 == unit).and_then(|&(_, s, k)| self.steps[unit][s].from[k])
    }

    /// A paths row in a planner's words: `EX2, path line 3: bench: Pre-strip; strip: 1-3`.
    pub fn row_said(&self, row: usize) -> String {
        match self.rows.iter().find(|r| r.row == row) {
            Some(r) => format!("{}, path line {}: {}", r.who, words_of(r.line), if r.place.is_empty() { "everywhere" } else { &r.place }),
            None => format!("paths row {row}"),
        }
    }

    /// For each unit, the lines wholly held by the lines above them on its path (every task they keep taken by a line
    /// above): the unit and the step.
    pub fn covered(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (u, steps) in self.steps.iter().enumerate() {
            for (s, step) in steps.iter().enumerate() {
                if !step.rows.is_empty() && step.tasks.is_empty() && step.above > 0 {
                    out.push((u, s));
                }
            }
        }
        out
    }
}

/// What a line's `group` names, in the order written: the whole cell where the table has it, else its parts between
/// strokes, `strip / horizon`. The part the table hasn't is given back where one isn't there.
pub fn group_names<'a>(group: &'a str, has: &dyn Fn(&str) -> bool) -> Result<Vec<&'a str>, String> {
    let whole = group.trim();
    if has(whole) {
        return Ok(vec![whole]);
    }
    // A name with a stroke in it (t/h) stands beside others set off by spaces.
    let spaced: Vec<&str> = whole.split(" / ").map(str::trim).collect();
    if spaced.iter().all(|n| has(n)) {
        return Ok(spaced);
    }
    let parts: Vec<&str> = whole.split('/').map(str::trim).collect();
    match parts.iter().find(|n| !has(n)) {
        None => Ok(parts),
        Some(&"") => Err("nothing between its strokes".into()),
        Some(n) => Err(n.to_string()),
    }
}

/// One name of a group: the group each leaf is in by it, and a grouping's own order for the leaf (none for a level or a field).
type GroupPart = (Vec<usize>, Option<Vec<Option<f64>>>);

/// The table's rows gathered by what a line's `group` names: which group each row is in, and the groups' names. Made
/// once for a check, however many lines gather by it.
struct Gathered {
    of: Vec<usize>,
    names: Vec<String>,
    /// Where a line gathers by a grouping: each name up to the last of them, as written, by the group each row is in and
    /// (a grouping's) its place in the order the Groups table gives.
    parts: Vec<GroupPart>,
}

impl Gathered {
    fn new(table: &Table, plan: &Plan, level_words: &[Vec<String>], group: &str) -> Gathered {
        let level = |n: &str| plan.levels.iter().position(|l| l.eq_ignore_ascii_case(n));
        let has = |n: &str| level(n).is_some() || optional(table, n).is_some();
        let named = group_names(group, &has).unwrap_or_default();
        let mut parts: Vec<(Vec<usize>, Vec<String>)> = named
            .iter()
            .map(|n| match level(n) {
                // A strip or a block is one with what's above it. A level below the block is too on its own; beside other
                // names it's that of every block they keep, as in `strip / horizon` or `Mining group / horizon`.
                Some(lv) => Gathered::by_level(table, level_words, if lv <= plan.block || named.len() == 1 { 0 } else { lv }, lv),
                None => Gathered::by_field(table, n),
            })
            .collect();
        let last = named.iter().rposition(|n| level(n).is_none() && plan.groups.named(n).is_some());
        let place = |k: usize| if level(named[k]).is_none() && plan.groups.named(named[k]).is_some() { order_values(table, plan, named[k]) } else { None };
        if parts.len() < 2 {
            let (of, names) = parts.pop().unwrap_or_else(|| (vec![0; table.rows()], vec![String::new()]));
            let parts = if last.is_some() { vec![(of.clone(), place(0))] } else { Vec::new() };
            return Gathered { of, names, parts };
        }
        let mut names: Vec<String> = Vec::new();
        let mut at: HashMap<Vec<usize>, usize> = HashMap::new();
        let mut of: Vec<usize> = Vec::with_capacity(table.rows());
        for row in 0..table.rows() {
            let g = if row > 0 && parts.iter().all(|p| p.0[row] == p.0[row - 1]) {
                of[row - 1]
            } else {
                *at.entry(parts.iter().map(|p| p.0[row]).collect()).or_insert_with(|| {
                    names.push(parts.iter().map(|p| p.1[p.0[row]].as_str()).collect::<Vec<_>>().join(" / "));
                    names.len() - 1
                })
            };
            of.push(g);
        }
        let upto = last.map_or(0, |k| k + 1);
        let parts = parts.into_iter().take(upto).enumerate().map(|(k, p)| (p.0, place(k))).collect();
        Gathered { of, names, parts }
    }

    /// The rows by their words from one level down to another: down to a strip, strip 3 of one pit isn't strip 3 of another.
    fn by_level(table: &Table, level_words: &[Vec<String>], from: usize, lv: usize) -> (Vec<usize>, Vec<String>) {
        let mut names: Vec<String> = Vec::new();
        let mut at: HashMap<Vec<&str>, usize> = HashMap::new();
        let same = |a: usize, b: usize| level_words[from..=lv].iter().all(|w| w[a] == w[b]);
        let mut of: Vec<usize> = Vec::with_capacity(table.rows());
        for row in 0..table.rows() {
            // A row is mostly in the group of the row before.
            let g = if row > 0 && same(row, row - 1) {
                of[row - 1]
            } else {
                *at.entry(level_words[from..=lv].iter().map(|w| w[row].as_str()).collect()).or_insert_with(|| {
                    names.push(level_words[lv][row].clone());
                    names.len() - 1
                })
            };
            of.push(g);
        }
        (of, names)
    }

    /// The rows by their word in a field or a grouping.
    fn by_field(table: &Table, name: &str) -> (Vec<usize>, Vec<String>) {
        let mut names: Vec<String> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        let of = optional(table, name)
            .map(words)
            .unwrap_or_default()
            .into_iter()
            .map(|cell| {
                *at.entry(cell).or_insert_with_key(|cell| {
                    names.push(if cell.is_empty() { "(none)".to_string() } else { cell.clone() });
                    names.len() - 1
                })
            })
            .collect();
        (of, names)
    }
}

/// A line's stay, claim, pick and label from its first row, and its tasks in pieces: each piece one run of the line, its
/// tasks in the order they were, the pieces in the order first met or by their totals over the leaves the line keeps. A
/// grouping's come in the order the Groups table writes them, unless the line has an order of its own (`ordered`).
fn in_pieces(step: &mut Step, table: &Table, plan: &Plan, gathered: Option<&Gathered>, r: &PathRow, ordered: bool, keeps: &dyn Fn(usize) -> bool) {
    (step.stay, step.claim, step.pick, step.label) = (r.stay, r.claim, r.pick.clone(), r.label.clone());
    if let Some(gathered) = gathered {
        // Each group's piece on this line, and last the piece of the tasks no row put on it.
        let mut at: Vec<Option<usize>> = vec![None; gathered.names.len() + 1];
        let mut names: Vec<String> = Vec::new();
        let mut mine: Vec<Vec<usize>> = Vec::new();
        for (k, &t) in step.tasks.iter().enumerate() {
            let row = plan.tasks[t].row;
            // A task no row of the line put on it keeps out of its pieces.
            let by_hand = step.from[k].is_some();
            let group = if by_hand { gathered.of[row] } else { gathered.names.len() };
            let p = *at[group].get_or_insert_with(|| {
                names.push(gathered.names.get(group).cloned().unwrap_or_default());
                mine.push(Vec::new());
                names.len() - 1
            });
            mine[p].push(k);
        }
        let mut totals: Vec<Option<f64>> = vec![None; names.len()];
        let mut order: Vec<usize> = (0..names.len()).collect();
        if let Some(by) = &r.groups_by {
            let mut leaves: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
            for row in (0..table.rows()).filter(|&row| keeps(row)) {
                if let Some(p) = at[gathered.of[row]] {
                    leaves[p].push(row);
                }
            }
            let sum = |name: &str, rows: &[usize]| numbers_of(table, name).map(|v| rows.iter().filter_map(|&i| v[i]).sum::<f64>()).unwrap_or(0.0);
            for (p, rows) in leaves.iter().enumerate() {
                totals[p] = match &by.per {
                    Some(per) => Some(sum(per, rows)).filter(|x| *x != 0.0).map(|per| sum(&by.of, rows) / per),
                    None => optional(table, &by.of).zip(numbers_of(table, &by.of)).and_then(|(c, v)| zd_core::table_model::total(table, &c.name, c.rule.as_ref()?, v, rows)),
                };
            }
            order = places_of(&totals, by.down).into_iter().enumerate().map(|(p, place)| (place, p)).collect::<BTreeSet<_>>().into_iter().map(|(_, p)| p).collect();
        } else if !ordered && !gathered.parts.is_empty() {
            // Each name in turn up to the last grouping: a grouping's groups in their own order, a strip's as first met.
            let row_of = |p: usize| plan.tasks[step.tasks[mine[p][0]]].row;
            let keys: Vec<Vec<f64>> = {
                let mut met: Vec<HashMap<usize, usize>> = vec![HashMap::new(); gathered.parts.len()];
                (0..names.len())
                    .map(|p| {
                        let row = row_of(p);
                        let key = |((of, place), met): (&GroupPart, &mut HashMap<usize, usize>)| match place {
                            Some(v) => v.get(row).copied().flatten().unwrap_or(f64::INFINITY),
                            None => {
                                let n = met.len();
                                *met.entry(of[row]).or_insert(n) as f64
                            }
                        };
                        gathered.parts.iter().zip(met.iter_mut()).map(key).collect()
                    })
                    .collect()
            };
            order.sort_by(|&a, &b| keys[a].iter().zip(&keys[b]).map(|(x, y)| x.total_cmp(y)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
        }
        let mut walk: Vec<usize> = Vec::with_capacity(step.tasks.len());
        for (n, &p) in order.iter().enumerate() {
            step.pieces.push(Piece { name: names[p].clone(), start: walk.len(), end: walk.len() + mine[p].len(), total: totals[p] });
            walk.extend(&mine[p]);
            step.piece_of.resize(walk.len(), n);
        }
        step.tasks = walk.iter().map(|&k| step.tasks[k]).collect();
        step.fits = walk.iter().map(|&k| step.fits[k]).collect();
        step.from = walk.iter().map(|&k| step.from[k]).collect();
    }
    // The lowest weighs its field as it is, the highest the other way round; a leaf with no value comes last.
    if let Pick::Lowest(f) | Pick::Highest(f) = &step.pick
        && let Some(v) = numbers_of(table, f)
    {
        let way = if matches!(step.pick, Pick::Highest(_)) { -1.0 } else { 1.0 };
        step.weighs = step.tasks.iter().map(|&t| v[plan.tasks[t].row].filter(|x| x.is_finite()).map_or(f64::INFINITY, |x| x * way)).collect();
    }
}

/// Rows of words, a row a block or a leaf.
type WordRows = Vec<Vec<String>>;

/// The filter words that keep exactly the picked blocks' leaves: the picked blocks of each strip as a short list, strips
/// whose lists are the same together, a level above the strip said only where the table has more than one word on it.
/// Read back, the words must fit exactly the picked leaves; where a short list would keep another block (a block named
/// out of its number's order), each block is written by name.
pub fn blocks_in_words(table: &Table, levels: &[String], strip: usize, block: usize, picked: &[Vec<String>]) -> Result<Vec<String>, String> {
    let words = table.level_words();
    let rows = table.rows();
    let key = |r: usize| (0..=block).map(|k| words[k][r].as_str()).collect::<Vec<_>>();
    // Every block in the table's order, so a short list keeps the table's order, and each row's block by its place there:
    // what's asked of a block is asked once, not on each of its leaves. A row is mostly in the block of the row before.
    let mut order: Vec<Vec<&str>> = Vec::new();
    let mut at: HashMap<Vec<&str>, usize> = HashMap::new();
    let mut block_of: Vec<usize> = Vec::with_capacity(rows);
    let mut first_row: Vec<usize> = Vec::new();
    for r in 0..rows {
        if r > 0 && (0..=block).all(|k| words[k][r] == words[k][r - 1]) {
            block_of.push(block_of[r - 1]);
            continue;
        }
        let k = key(r);
        block_of.push(*at.entry(k.clone()).or_insert_with(|| {
            order.push(k);
            first_row.push(r);
            order.len() - 1
        }));
    }
    // Blocks matched case ignored, by hash: a pick of every block on the large mine is 70,000 of them.
    let lower = |k: &[&str]| k.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>();
    let order_lc: Vec<Vec<String>> = order.iter().map(|k| lower(k)).collect();
    let seen_lc: std::collections::HashSet<&Vec<String>> = order_lc.iter().collect();
    let mut wanted: std::collections::HashSet<Vec<String>> = std::collections::HashSet::new();
    for b in picked {
        let b: Vec<&str> = b.iter().map(|w| w.trim()).collect();
        if b.len() != block + 1 {
            return Err(format!("a block is named by its {} words, {}: {} given", block + 1, levels[..=block].join(" › "), b.join(" › ")));
        }
        let lc = lower(&b);
        if !seen_lc.contains(&lc) {
            return Err(format!("it has no block {}", b.join(" › ")));
        }
        wanted.insert(lc);
    }
    let picked: Vec<bool> = order_lc.iter().map(|k| wanted.contains(k)).collect();
    let many = |k: usize| (0..rows).map(|r| words[k][r].as_str()).collect::<std::collections::HashSet<_>>().len() > 1;
    let say_level: Vec<bool> = (0..strip).map(many).collect();
    let name = |k: usize| levels[k].to_lowercase();

    // The picked blocks of each strip, in order; then strips sharing their blocks (and what's above them) together.
    let mut by_strip: Vec<(Vec<&str>, Vec<String>)> = Vec::new();
    let mut strip_at: std::collections::HashMap<Vec<&str>, usize> = std::collections::HashMap::new();
    for (k, _) in order.iter().zip(&picked).filter(|(_, picked)| **picked) {
        let strip_key = k[..=strip].to_vec();
        let at = *strip_at.entry(strip_key.clone()).or_insert_with(|| {
            by_strip.push((strip_key, Vec::new()));
            by_strip.len() - 1
        });
        by_strip[at].1.push(k[block..].join(" › "));
    }
    let written = |short: bool| -> Vec<String> {
        let list = |ws: &[String]| if short { zd_core::table_model::positions_words(ws) } else { ws.join(", ") };
        let mut together: Vec<(Vec<&str>, Vec<String>, Vec<String>)> = Vec::new();
        for (s, bs) in &by_strip {
            let above = s[..strip].to_vec();
            match together.iter_mut().find(|(a, _, b)| *a == above && b == bs) {
                Some((_, strips, _)) => strips.push(s[strip].to_string()),
                None => together.push((above, vec![s[strip].to_string()], bs.clone())),
            }
        }
        together
            .iter()
            .map(|(above, strips, bs)| {
                let mut parts: Vec<String> = (0..strip).filter(|&k| say_level[k]).map(|k| format!("{}: {}", name(k), above[k])).collect();
                parts.push(format!("{}: {}", name(strip), list(strips)));
                parts.push(format!("{}: {}", name(block), list(bs)));
                parts.join("; ")
            })
            .collect()
    };
    // The words name the levels down to the block and no more, so they're read back on a row a block: a strip's words
    // tried on every leaf of a large mine, a strip at a time, is most of a second. Where a level's name would find
    // another column of the table, they're read back on the table itself, as a run reads them.
    let column = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
    let own = (0..=block).all(|k| matches!((column(&name(k)), table.column(&levels[k])), (Some(a), Some(b)) if std::ptr::eq(a, b)));
    let blocks = Table {
        columns: (0..=block).map(|k| zd_core::TableColumn::text(&levels[k], first_row.iter().map(|&r| Some(words[k][r].clone())).collect())).collect(),
        ..Table::default()
    };
    let (read_on, want) = if own { (&blocks, picked.clone()) } else { (table, block_of.iter().map(|&b| picked[b]).collect()) };
    let kept_by = |rows_words: &[String]| -> Result<Vec<bool>, String> {
        let mut out = vec![false; want.len()];
        for w in rows_words {
            let when: BTreeMap<String, String> = zd_core::filter_from_words(w)?;
            for r in rows_fitting(read_on, &when) {
                out[r] = true;
            }
        }
        Ok(out)
    };
    for short in [true, false] {
        let rows_words = written(short);
        if kept_by(&rows_words)? == want {
            return Ok(rows_words);
        }
    }
    Err("the picked blocks can't be said in words that keep only them (two blocks of one name on a strip?)".into())
}

/// The filter words that keep exactly the picked leaves, each its words down to the table's last level: a block picked
/// whole as [`blocks_in_words`] says it, and where only some of a block's horizons are, those named (`strip: 3; block:
/// B4-B9; horizon: U`), blocks with the same ones picked together. With more levels below the block, a part picked whole is
/// said by its own word alone (`seam: U` for its every bench). Read back, the words must fit exactly those leaves.
pub fn leaves_in_words(table: &Table, levels: &[String], strip: usize, block: usize, picked: &[Vec<String>]) -> Result<Vec<String>, String> {
    let words = table.level_words();
    let lower = |k: &mut dyn Iterator<Item = &str>| k.map(|w| w.trim().to_lowercase()).collect::<Vec<_>>();
    let mut wanted: BTreeMap<Vec<String>, bool> = BTreeMap::new();
    for p in picked {
        if p.len() != levels.len() {
            return Err(format!("a horizon is named by its {} words, {}: {} given", levels.len(), levels.join(" › "), p.join(" › ")));
        }
        wanted.insert(lower(&mut p.iter().map(String::as_str)), false);
    }
    // Each block with a leaf picked: its horizons picked, and whether that's all of them, in the table's order.
    let mut at: HashMap<Vec<String>, usize> = HashMap::new();
    let mut blocks: Vec<(Vec<String>, Vec<Vec<String>>, bool)> = Vec::new();
    let mut under: Vec<Vec<Under>> = Vec::new();
    let mut want = vec![false; table.rows()];
    let keys: Vec<Vec<String>> = (0..table.rows()).map(|r| lower(&mut words.iter().map(|w| w[r].as_str()))).collect();
    let has: BTreeSet<Vec<String>> = wanted.keys().map(|k| k[..=block].to_vec()).collect();
    for (r, key) in keys.iter().enumerate() {
        if !has.contains(&key[..=block]) {
            continue;
        }
        let b = *at.entry(key[..=block].to_vec()).or_insert_with(|| {
            blocks.push(((0..=block).map(|k| words[k][r].clone()).collect(), Vec::new(), true));
            under.push(Vec::new());
            blocks.len() - 1
        });
        under[b].push(((block + 1..levels.len()).map(|k| words[k][r].clone()).collect(), wanted.contains_key(key)));
        match wanted.get_mut(key) {
            Some(found) => {
                (*found, want[r]) = (true, true);
                let below: Vec<String> = (block + 1..levels.len()).map(|k| words[k][r].clone()).collect();
                if !blocks[b].1.contains(&below) {
                    blocks[b].1.push(below);
                }
            }
            None => blocks[b].2 = false,
        }
    }
    if let Some((k, _)) = wanted.iter().find(|(_, found)| !**found) {
        return Err(format!("it has no {}", k.join(" › ")));
    }
    if block + 2 < levels.len() {
        // Each block's leaves as the fewest words below it, and those with the same words together.
        for (b, leaves) in blocks.iter_mut().zip(&under) {
            b.1 = parts_in_words(&levels[block + 1..], &leaves.iter().collect::<Vec<_>>()).into_iter().map(|w| vec![w]).collect();
        }
    }
    // The blocks picked whole together, but for one whose horizons are those picked of others.
    let some: Vec<Vec<Vec<String>>> = blocks.iter().filter(|b| !b.2).map(|b| b.1.clone()).collect();
    let mut together: Vec<(Option<WordRows>, WordRows)> = Vec::new();
    for (words, below, whole) in blocks {
        let key = if whole && !some.contains(&below) { None } else { Some(below) };
        match together.iter_mut().find(|t| t.0 == key) {
            Some(t) => t.1.push(words),
            None => together.push((key, vec![words])),
        }
    }
    let name = |k: usize| levels[k].to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for (below, blocks) in &together {
        for range in blocks_in_words(table, levels, strip, block, blocks)? {
            match below {
                None => out.push(range),
                Some(b) if block + 2 == levels.len() => out.push(format!("{range}; {}: {}", name(block + 1), b.iter().map(|w| w[0].as_str()).collect::<Vec<_>>().join(", "))),
                Some(b) => out.extend(b.iter().map(|w| if w[0].is_empty() { range.clone() } else { format!("{range}; {}", w[0]) })),
            }
        }
    }
    let mut kept = vec![false; table.rows()];
    for w in &out {
        for r in rows_fitting(table, &zd_core::filter_from_words(w)?) {
            kept[r] = true;
        }
    }
    if kept != want {
        return Err("the picked horizons can't be said in words that keep only them (two of one name in a block?)".into());
    }
    Ok(out)
}

/// A leaf's words below its block, and whether it's picked.
type Under = (Vec<String>, bool);

/// The picked leaves under a block in the fewest words: nothing more said where all are, else each word of the next level
/// that holds one, those alike below it listed together.
fn parts_in_words(levels: &[String], leaves: &[&Under]) -> Vec<String> {
    if levels.is_empty() || leaves.iter().all(|l| l.1) {
        return vec![String::new()];
    }
    let depth = leaves[0].0.len() - levels.len();
    let mut children: Vec<(&str, Vec<&Under>)> = Vec::new();
    for &l in leaves {
        let word = l.0[depth].as_str();
        match children.iter_mut().find(|c| c.0.trim().eq_ignore_ascii_case(word.trim())) {
            Some(c) => c.1.push(l),
            None => children.push((word, vec![l])),
        }
    }
    let mut alike: Vec<(Vec<String>, Vec<&str>)> = Vec::new();
    for (word, leaves) in children.into_iter().filter(|c| c.1.iter().any(|l| l.1)) {
        let below = parts_in_words(&levels[1..], &leaves);
        // A blank has no word to list: it's left unsaid, and refused when read back if that takes in more.
        match alike.iter_mut().find(|a| a.0 == below && !word.is_empty() && !a.1[0].is_empty()) {
            Some(a) => a.1.push(word),
            None => alike.push((below, vec![word])),
        }
    }
    let mut out = Vec::new();
    for (below, words) in alike {
        let said = if words[0].is_empty() { String::new() } else { format!("{}: {}", levels[0].to_lowercase(), words.join(", ")) };
        out.extend(below.iter().map(|b| [said.as_str(), b.as_str()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("; ")));
    }
    out
}

/// Picked blocks as one line (decision 0131, 7): the range round them (the picked strips and blocks, each a list in the
/// table's order, a level above the strip said where the table has more than one word on it) and the blocks inside it not
/// picked, by key, to leave out. Read back, the line keeps exactly the picked blocks' leaves. None where the pick spans
/// two words of a level above the strip; then [`blocks_in_words`] says it in rows.
pub fn pick_as_line(table: &Table, levels: &[String], strip: usize, block: usize, picked: &[Vec<String>]) -> Result<Option<(String, Vec<String>)>, String> {
    let words = table.level_words();
    let rows = table.rows();
    let lower = |k: &[String]| k.iter().map(|w| w.trim().to_lowercase()).collect::<Vec<_>>();
    let block_of = |r: usize| (0..=block).map(|k| words[k][r].clone()).collect::<Vec<_>>();
    let mut wanted: BTreeSet<Vec<String>> = BTreeSet::new();
    for b in picked {
        if b.len() != block + 1 {
            return Err(format!("a block is named by its {} words, {}: {} given", block + 1, levels[..=block].join(" › "), b.join(" › ")));
        }
        wanted.insert(lower(b));
    }
    let picked_rows: Vec<usize> = (0..rows).filter(|&r| wanted.contains(&lower(&block_of(r)))).collect();
    let found: BTreeSet<Vec<String>> = picked_rows.iter().map(|&r| lower(&block_of(r))).collect();
    if let Some(missing) = wanted.iter().find(|b| !found.contains(*b)) {
        return Err(format!("it has no block {}", missing.join(" › ")));
    }
    let many = |k: usize| (0..rows).map(|r| words[k][r].to_lowercase()).collect::<BTreeSet<_>>().len() > 1;
    let mut parts = Vec::new();
    for k in (0..strip).filter(|&k| many(k)) {
        let on: BTreeSet<String> = picked_rows.iter().map(|&r| words[k][r].clone()).collect();
        if on.len() > 1 {
            return Ok(None);
        }
        parts.push(format!("{}: {}", levels[k].to_lowercase(), on.into_iter().next().unwrap_or_default()));
    }
    let in_order = |k: usize| {
        let mut out: Vec<String> = Vec::new();
        for &r in &picked_rows {
            if !out.iter().any(|w| w.eq_ignore_ascii_case(&words[k][r])) {
                out.push(words[k][r].clone());
            }
        }
        // The table's order of the level, not the pick's.
        let rank: HashMap<String, usize> = (0..rows).rev().map(|r| (words[k][r].to_lowercase(), r)).collect();
        out.sort_by_key(|w| rank.get(&w.to_lowercase()).copied().unwrap_or(usize::MAX));
        out
    };
    parts.push(format!("{}: {}", levels[strip].to_lowercase(), zd_core::table_model::positions_words(&in_order(strip))));
    parts.push(format!("{}: {}", levels[block].to_lowercase(), zd_core::table_model::positions_words(&in_order(block))));
    let place = parts.join("; ");
    let when = zd_core::filter_from_words(&place)?;
    let nodes = Nodes::of(table);
    let mut leave: Vec<String> = Vec::new();
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    for r in rows_fitting(table, &when) {
        let b = block_of(r);
        if wanted.contains(&lower(&b)) {
            kept.insert(r);
        } else {
            let key = nodes.key(&b);
            if !leave.contains(&key) {
                leave.push(key);
            }
        }
    }
    if kept.iter().copied().collect::<Vec<_>>() != picked_rows {
        return Ok(None);
    }
    Ok(Some((place, leave)))
}

/// A place's words with one part's list set (`strip: 4`), the other parts as written and in their order; a part it
/// hasn't goes on the end.
pub fn place_with(place: &str, key: &str, list: &str) -> String {
    let mut parts: Vec<String> = place.split(';').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
    let part = format!("{key}: {list}");
    match parts.iter().position(|p| p.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))) {
        Some(i) => parts[i] = part,
        None => parts.push(part),
    }
    parts.join("; ")
}

/// A place's words for a person to read: as written, each range it names by its name (0113).
pub fn place_said(place: &str, ranges: &[zd_core::Range]) -> String {
    place
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once(':') {
            Some((k, v)) if k.trim().eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY) => {
                let names: Vec<String> = v.split(',').map(str::trim).filter(|i| !i.is_empty()).map(|i| zd_core::ranges::find(ranges, i).map_or_else(|| i.to_string(), |r| r.name.clone())).collect();
                format!("{}: {}", k.trim(), names.join(", "))
            }
            _ => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The output's Path column: each task's line on its unit's path, `line 3: strip: 1-3`, empty where its process is open
/// to every unit.
pub fn path_column(reach: &Reach, events: &[crate::sequence::Event]) -> zd_core::TableColumn {
    let said = |row: usize| match reach.rows.iter().find(|r| r.row == row) {
        Some(r) => format!("line {}: {}", words_of(r.line), if r.place.is_empty() { "everywhere" } else { &r.place }),
        None => format!("paths row {row}"),
    };
    zd_core::TableColumn::text("Path", events.iter().map(|e| e.line.map(said)).collect())
}

/// The output's Path group and Path label columns, where a line has a group or a label: the piece a unit was in (strip 3,
/// a group of the planner's own) and the line's label as it dug each task. A schedule using neither has neither column.
pub fn piece_columns(reach: &Reach, events: &[crate::sequence::Event]) -> Vec<zd_core::TableColumn> {
    let column = |name: &str, of: &dyn Fn(&crate::sequence::Event) -> Option<String>| {
        let cells: Vec<Option<String>> = events.iter().map(of).collect();
        cells.iter().any(Option::is_some).then(|| zd_core::TableColumn::text(name, cells))
    };
    [column("Path group", &|e| reach.piece_of(e.unit, e.task).map(str::to_string)), column("Path label", &|e| reach.label_of(e.unit, e.task).map(str::to_string))].into_iter().flatten().collect()
}

/// The why of each task put on a path line, its line named first (`path line 2; released at the start`), so the output
/// says where on its path a unit took it. A task of an open process is left as it was.
pub fn name_path_lines(reach: &Reach, events: &[crate::sequence::Event], output: &mut zd_core::Table) {
    let Some(zd_core::ColumnValues::Text(why)) = output.columns.iter_mut().find(|c| c.name == "Why").map(|c| &mut c.values) else { return };
    for (w, e) in why.iter_mut().zip(events) {
        let Some(r) = e.line.and_then(|row| reach.rows.iter().find(|x| x.row == row)) else { continue };
        let said = w.take().unwrap_or_default();
        *w = Some(format!("path line {}; {said}", words_of(r.line)));
    }
}

/// A line number as typed: `3`, `2.5`.
pub fn words_of(x: f64) -> String {
    if x.fract() == 0.0 { format!("{x:.0}") } else { x.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_written_high_first_is_walked_backwards() {
        assert!(written_backwards("30-1"));
        assert!(written_backwards("B09-B04"));
        assert!(written_backwards("B9-4"));
        assert!(!written_backwards("1-30"));
        assert!(!written_backwards("B04-B09"));
        assert!(!written_backwards("U"));
        assert!(!written_backwards("-20--5"));
        assert!(written_backwards("-5--20"));
    }
}
