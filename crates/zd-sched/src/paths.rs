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

use std::collections::{BTreeMap, BTreeSet};

use zd_core::Table;
use zd_core::leaves::rows_fitting;

use crate::assign::{Assign, Fit};
use crate::inputs::{Fleet, Process, optional, words, yes};
use crate::tasks::Plan;

/// The columns a new Paths table is made with.
pub const COLUMNS: [&str; 5] = ["unit", "line#", "process", "place", "advance"];

/// A row of the Paths table.
#[derive(Debug, Clone, PartialEq)]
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
    pub advance: bool,
}

/// The Paths table read: a row a line, blank rows passed over, rows of a process switched off left out. A row naming
/// no unit or class of the fleet, a process the schedule hasn't, a line that isn't a number, or an advance that isn't
/// yes or no is refused, naming the row.
pub fn paths_from_table(table: &Table, processes: &[Process], off: &[String], fleet: &Fleet) -> Result<Vec<PathRow>, String> {
    let col = |name: &str| optional(table, name).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let (who, lines, procs, places, advance) = (col("unit"), col("line"), col("process"), col("place"), col("advance"));
    let mut out = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let what = format!("paths row {row}");
        if [&who, &lines, &procs, &places, &advance].iter().all(|c| c[r].is_empty()) {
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
        out.push(PathRow { row, who: who[r].clone(), line, process, place: places[r].trim().to_string(), when, backwards, advance });
    }
    Ok(out)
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
    /// For each paths row (their order as read), the table's rows its place keeps.
    keeps: Vec<Vec<bool>>,
    /// The rows read.
    pub rows: Vec<PathRow>,
}

impl Reach {
    /// The paths read against the table (`table` as the rates read it, groupings on it): a place naming a column the
    /// table hasn't is refused, naming the row. A unit reaches a task only where the rates give it a rate.
    pub fn new(table: &Table, plan: &Plan, fleet: &Fleet, assign: &Assign, rows: Vec<PathRow>) -> Result<Reach, String> {
        let find = |name: &str| table.column(name).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
        let mut keeps = Vec::with_capacity(rows.len());
        for r in &rows {
            if let Some(key) = r.when.keys().find(|k| !k.eq_ignore_ascii_case("range") && find(k).is_none()) {
                return Err(format!("paths row {}: place names {key}, which the table hasn't", r.row));
            }
            let mut keep = vec![false; table.rows()];
            for i in rows_fitting(table, &r.when) {
                keep[i] = true;
            }
            keeps.push(keep);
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
            // A line's order: the table's, a level written backwards on any of its rows walked high to low.
            for step in own.iter_mut() {
                let backwards: BTreeSet<usize> = mine
                    .iter()
                    .filter(|&&i| rows[i].line == step.line)
                    .flat_map(|&i| rows[i].backwards.iter())
                    .filter_map(|name| plan.levels.iter().position(|l| l.eq_ignore_ascii_case(name)))
                    .collect();
                if backwards.is_empty() {
                    continue;
                }
                let key = |t: usize| -> Vec<i64> {
                    let row = plan.tasks[t].row;
                    let mut k: Vec<i64> = (0..plan.levels.len())
                        .map(|lv| {
                            let n = rank_of_word[lv].get(&plan.words[row][lv].to_lowercase()).copied().unwrap_or(0) as i64;
                            if backwards.contains(&lv) { -n } else { n }
                        })
                        .collect();
                    k.push(plan.tasks[t].rank as i64);
                    k
                };
                let mut order: Vec<usize> = (0..step.tasks.len()).collect();
                order.sort_by_cached_key(|&j| key(step.tasks[j]));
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
        Ok(Reach { steps, holders, open, keeps, rows })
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
