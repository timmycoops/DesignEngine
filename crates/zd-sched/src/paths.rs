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

use std::collections::{BTreeMap, BTreeSet, HashMap};

use zd_core::leaves::rows_fitting;
use zd_core::{AttrValue, Table};

use crate::assign::{Assign, Fit};
use crate::inputs::{Fleet, Process, optional, words, yes};
use crate::tasks::Plan;

/// The columns a new Paths table is made with.
pub const COLUMNS: [&str; 8] = ["unit", "line#", "process", "place", "order", "add", "leave out", "advance"];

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
    /// The nodes taken onto it and left off it by hand, by key or by their words top down (`4 › B03`).
    pub add: Vec<String>,
    pub leave_out: Vec<String>,
    pub advance: bool,
}

/// The Paths table read: a row a line, blank rows passed over, rows of a process switched off left out. A row naming
/// no unit or class of the fleet, a process the schedule hasn't, a line that isn't a number, or an advance that isn't
/// yes or no is refused, naming the row.
pub fn paths_from_table(table: &Table, processes: &[Process], off: &[String], fleet: &Fleet) -> Result<Vec<PathRow>, String> {
    let col = |name: &str| optional(table, name).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let (who, lines, procs, places, advance) = (col("unit"), col("line"), col("process"), col("place"), col("advance"));
    let (orders, adds) = (col("order"), col("add"));
    let leaves = optional(table, "leave out").or_else(|| optional(table, "leave_out")).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let mut out = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let what = format!("paths row {row}");
        if [&who, &lines, &procs, &places, &orders, &adds, &leaves, &advance].iter().all(|c| c[r].is_empty()) {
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
        let order = list_items(&orders[r]);
        let (add, leave_out) = (list_items(&adds[r]), list_items(&leaves[r]));
        out.push(PathRow { row, who: who[r].clone(), line, process, place: places[r].trim().to_string(), when, backwards, order, add, leave_out, advance });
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
    walk: Vec<usize>,
    levels: Vec<Option<LevelWay>>,
    /// Whether the way differs from the table's: a list written out of order, or a level walked first out of turn.
    reorders: bool,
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
        let mut walk: Vec<usize> = r.order.iter().filter_map(|n| plan.levels.iter().position(|l| l.eq_ignore_ascii_case(n))).collect();
        walk.dedup();
        for lv in 0..plan.levels.len() {
            if !walk.contains(&lv) {
                walk.push(lv);
            }
        }
        let out_of_turn = walk.iter().enumerate().any(|(i, &lv)| i != lv);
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

/// A line of a unit's path, worked out: its tasks in the order the unit goes after them.
#[derive(Debug, Clone, PartialEq)]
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
}

impl Reach {
    /// The paths read against the table (`table` as the rates read it, groupings on it): a place naming a column the
    /// table hasn't is refused, naming the row. A unit reaches a task only where the rates give it a rate.
    pub fn new(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign, rows: Vec<PathRow>) -> Result<Reach, String> {
        let find = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
        let nodes = if rows.iter().any(|r| !r.add.is_empty() || !r.leave_out.is_empty()) { Some(NodeIndex::new(&plan.words)) } else { None };
        let (mut keeps, mut added, mut left, mut gone) = (Vec::with_capacity(rows.len()), Vec::new(), Vec::new(), Vec::new());
        for r in &rows {
            if let Some(key) = r.when.keys().find(|k| !k.eq_ignore_ascii_case("range") && find(k).is_none()) {
                return Err(format!("paths row {}: place names {key}, which the table hasn't", r.row));
            }
            if let Some(name) = r.order.iter().find(|n| !plan.levels.iter().any(|l| l.eq_ignore_ascii_case(n))) {
                return Err(format!("paths row {}: order names {name}, which isn't a level of the table ({})", r.row, plan.levels.join(", ")));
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
        let table_walk: Vec<usize> = (0..plan.levels.len()).collect();
        let ways: Vec<RowWay> = rows.iter().map(|r| RowWay::new(table, plan, &rank_of_word, r)).collect();

        let units = fleet.units.len();
        let mut steps: Vec<Vec<Step>> = Vec::with_capacity(units);
        let mut holders: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); plan.tasks.len()];
        for u in 0..units {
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
                    Step { line, rows: on.iter().map(|&i| rows[i].row).collect(), advance: on.iter().all(|&i| rows[i].advance), tasks: Vec::new(), fits: Vec::new(), from: Vec::new(), above: 0 }
                })
                .collect();
            for (t, task) in plan.tasks.iter().enumerate() {
                let Some(fit) = assign.fit(fleet, u, task) else { continue };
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
                    for &lv in walk {
                        let word = plan.words[row][lv].to_lowercase();
                        let at = rank_of_word[lv].get(&word).copied().unwrap_or(0) as i64;
                        match way.and_then(|w| w.levels[lv].as_ref()) {
                            Some(level) => k.extend(level.place_of(&word, at)),
                            None => k.extend([at * 4 + 2, 0]),
                        }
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
            for (s, step) in own.iter().enumerate() {
                for (k, &t) in step.tasks.iter().enumerate() {
                    holders[t].push((u, s, k));
                }
            }
            steps.push(own);
        }
        Ok(Reach { steps, holders, open, keeps, added, left, gone, rows })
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

/// The filter words that keep exactly the picked blocks' leaves: the picked blocks of each strip as a short list, strips
/// whose lists are the same together, a level above the strip said only where the table has more than one word on it.
/// Read back, the words must fit exactly the picked leaves; where a short list would keep another block (a block named
/// out of its number's order), each block is written by name.
pub fn blocks_in_words(table: &Table, levels: &[String], strip: usize, block: usize, picked: &[Vec<String>]) -> Result<Vec<String>, String> {
    let words = table.level_words();
    let rows = table.rows();
    let key = |r: usize| (0..=block).map(|k| words[k][r].as_str()).collect::<Vec<_>>();
    // Every block in the table's order, so a short list keeps the table's order.
    let mut order: Vec<Vec<&str>> = Vec::new();
    let mut seen: std::collections::HashSet<Vec<&str>> = std::collections::HashSet::new();
    for r in 0..rows {
        let k = key(r);
        if seen.insert(k.clone()) {
            order.push(k);
        }
    }
    // Blocks matched case ignored, by hash: a pick of every block on the large mine is 70,000 of them.
    let lower = |k: &[&str]| k.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>();
    let seen_lc: std::collections::HashSet<Vec<String>> = order.iter().map(|k| lower(k)).collect();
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
    let is_picked = |k: &[&str]| wanted.contains(&lower(k));
    let many = |k: usize| (0..rows).map(|r| words[k][r].as_str()).collect::<std::collections::HashSet<_>>().len() > 1;
    let say_level: Vec<bool> = (0..strip).map(many).collect();
    let name = |k: usize| levels[k].to_lowercase();

    // The picked blocks of each strip, in order; then strips sharing their blocks (and what's above them) together.
    let mut by_strip: Vec<(Vec<&str>, Vec<String>)> = Vec::new();
    let mut strip_at: std::collections::HashMap<Vec<&str>, usize> = std::collections::HashMap::new();
    for k in order.iter().filter(|k| is_picked(k)) {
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
    let leaves_of = |rows_words: &[String]| -> Result<std::collections::BTreeSet<usize>, String> {
        let mut out = std::collections::BTreeSet::new();
        for w in rows_words {
            let when: BTreeMap<String, String> = zd_core::filter_from_words(w)?;
            out.extend(zd_core::leaves::rows_fitting(table, &when));
        }
        Ok(out)
    };
    let want: std::collections::BTreeSet<usize> = (0..rows).filter(|&r| is_picked(&key(r))).collect();
    for short in [true, false] {
        let rows_words = written(short);
        if leaves_of(&rows_words)? == want {
            return Ok(rows_words);
        }
    }
    Err("the picked blocks can't be said in words that keep only them (two blocks of one name on a strip?)".into())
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
