//! Dumps (decision 0139): where waste goes, when each dump opens, and how it fills.
//!
//! A dump is a solid cut into strips by 37° faces and, where it's wanted, into blocks and lifts, and those solids make a
//! table as the pit's do. Three tables:
//!
//! - **Dumps**, an input any scenario may pick: an ordinary table whose levels name a dump block (`Dump`, `Strip`,
//!   `Lift`) and whose `room` (else its one volume) is what it holds, in cubes as dumped.
//! - **Where waste goes**, the scenario's own: `process`, `where`, `dumps`, `from` and `to` (days, both in), `pick` and
//!   `swell`. Read top down: a load goes by the first line that fits it with a dump block open and room in it, so the
//!   order of the lines is the order dumps are filled in. An empty cell fits anything, and an empty process is every one
//!   that digs a volume. `pick` chooses among a line's open blocks: `shortest` (as empty), the least truck time by the
//!   cycle times; `order`, the dumps table's; `low to low`, the one nearest the block's own level. `swell` is the cubes a BCM makes, 1.25 unless
//!   it's typed.
//! - **Releases**, the scenario's own: `dump`, `after`, `process`, `after dump`, `lag` and `from`. The dump place opens
//!   once everything in `after` is dug (by `process`, else every one) and everything in `after dump` is full, a lag after,
//!   and not before `from`. `strip: same` there is the dump's own strip, by its name; `strip: +2` the second there is
//!   after it, or the last there is. A row with a `ramp` and its way `up` keeps a ramp in the dumps instead ([`ramps`]).
//!
//! A lift opens once the one below it in its strip is full: a table whose last level is a lift or a bench has them in the
//! order they're filled. Nothing goes by distance.
//!
//! Swell only counts in a dump: a dig, a rate and a truck are in BCM. A task is dug in pieces, one a dump block it goes
//! to, and a unit with nowhere to tip stands until there is ([`crate::sequence`]).

mod page;
mod ramps;

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use chrono::{Duration, NaiveDate};
use zd_core::leaves::rows_fitting;
use zd_core::{ColumnValues, FieldRule, Table, TableColumn};

use crate::before::{Word, word_of};
use crate::calendar::{Timeline, when};
use crate::deps::Lag;
use crate::ramps::{Ramps, StripGround};
use crate::inputs::{column, maybe_date, numbers, words, words_or_empty};
use crate::sequence::Event;
use crate::setup::{Part, amount};
use crate::tasks::Plan;

pub use ramps::ramp_that_fits;
pub use page::{Choice, LineFits, RanDumps, ReleaseOpens, Sent, Shut, Unsent};

/// The columns of a table of where waste goes and of a releases table, in order.
pub const TIP_COLUMNS: [&str; 8] = ["process", "where", "dumps", "from", "to", "pick", "swell#", "note"];
pub const RELEASE_COLUMNS: [&str; 9] = ["dump", "after", "process", "after dump", "lag", "from", "ramp", "up", "note"];
/// The cubes a BCM makes in a dump, where a line doesn't say.
pub const SWELL: f64 = 1.25;
/// A dump block with less than this part of its room left is full.
const FULL: f64 = 1e-9;

/// How a line picks among its open dump blocks.
#[derive(Debug, Clone, PartialEq)]
enum Pick {
    Shortest,
    Order,
    /// Each leaf's level and each dump block's, from these fields of the two tables.
    LowToLow { dig: Vec<Option<f64>>, dump: Vec<Option<f64>> },
}

/// A line of where waste goes.
#[derive(Debug, Clone, PartialEq)]
struct TipRow {
    /// Its row in the table, from 1.
    row: usize,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    pick: Pick,
    swell: f64,
}

impl TipRow {
    fn on(&self, day: NaiveDate) -> bool {
        self.from.is_none_or(|d| day >= d) && self.to.is_none_or(|d| day <= d)
    }
}

/// What must be done before a dump place opens: tasks dug and dump blocks full, then a lag.
#[derive(Debug, Clone, PartialEq)]
struct Gate {
    tasks: Vec<u32>,
    blocks: Vec<u32>,
    lag: f64,
    /// The releases row it's from, from 1; none for the lift below.
    row: Option<usize>,
}

/// The tables dumps are read from.
#[derive(Debug, Clone, Copy)]
pub struct DumpTables<'a> {
    pub dumps: &'a Table,
    pub tips: &'a Table,
    pub releases: Option<&'a Table>,
    /// The processes table: one that loads coal isn't tipped, whatever its unit, but by a line that names it.
    pub processes: &'a Table,
    /// Where the dump blocks' solids are along their strips, for a ramp at a grade: none where no release asks or none has one.
    pub strips: Option<&'a StripGround>,
}

/// A scenario's dumps worked out against its table and its tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct Dumps {
    pub levels: Vec<String>,
    /// Each dump block's words, a row of the dumps table each, and the cubes it holds.
    pub words: Vec<Vec<String>>,
    pub room: Vec<f64>,
    /// The field that says so.
    pub room_field: String,
    /// The level whose blocks are filled one on another, if any.
    lift: Option<usize>,
    rows: Vec<TipRow>,
    /// For each line, the dump blocks it may use.
    blocks_of: Vec<Vec<u32>>,
    /// For each dump block, the lines that may use it.
    lines_of: Vec<Vec<u32>>,
    /// For each task, the lines that fit it whatever the day, in order; none for one that isn't tipped.
    tips: Vec<Vec<u32>>,
    gates: Vec<Gate>,
    /// For each dump block, its gates and the clock hour it can't open before, with the row that says so.
    gates_of: Vec<Vec<u32>>,
    not_before: Vec<Option<(f64, usize)>>,
    /// For each task and each dump block, the gates it's in.
    task_gates: HashMap<u32, Vec<u32>>,
    block_gates: Vec<Vec<u32>>,
    /// The gates' own dump blocks.
    opens: Vec<Vec<u32>>,
    /// The ramps up them, a row a dump block, and how many blocks over one the other releases left out.
    ramps: Ramps,
    ramps_left_out: usize,
    line: Timeline,
}

/// Where a piece of a task goes: the dump block, the line that sent it there (from 1), and the cubes it makes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    pub block: usize,
    pub row: usize,
    pub loose: f64,
}

/// Why nothing went into a dump block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unused {
    /// No line of where waste goes names it.
    NoLine,
    /// It was open and nothing was sent to it.
    NotNeeded,
    /// It was open and no road came to it (DH3).
    NoRoad,
    /// Its releases row (none: the lift below) still waited for this task or this dump block at the end.
    AfterTask { row: usize, task: usize },
    AfterDump { row: Option<usize>, block: usize },
    /// It would have opened after the last task was done.
    Later(f64),
    /// It holds nothing.
    NoRoom,
    /// It's over a ramp that stays.
    OverRamp { block: usize },
}

/// How a dump block filled, in clock hours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    /// The cubes put in it.
    pub loose: f64,
    pub opened: Option<f64>,
    pub first: Option<f64>,
    /// When its last load so far was tipped.
    pub last: Option<f64>,
    pub full: Option<f64>,
    pub unused: Option<Unused>,
}

fn is_volume(unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "m3" | "m³" | "bcm" | "lcm")
}

/// The column that says what a dump block holds: `room`, else the only volume.
fn room_of(dumps: &Table) -> Result<(&TableColumn, Vec<f64>), String> {
    let last = |c: &TableColumn| c.name.rsplit('\\').next().unwrap_or_default().trim().to_lowercase();
    let is_number = |c: &&TableColumn| matches!(c.values, ColumnValues::Number(_));
    let volumes: Vec<&TableColumn> = dumps.columns.iter().filter(is_number).filter(|c| is_volume(&c.unit) || last(c) == "volume").collect();
    let c = match dumps.columns.iter().filter(is_number).find(|c| last(c) == "room") {
        Some(c) => c,
        None => match volumes.as_slice() {
            [c] => c,
            [] => return Err("the dumps table has no volume, so what a dump block holds isn't known: give it a column called room, in m³".into()),
            many => return Err(format!("the dumps table has {} volumes ({}): give it a column called room, for the one its blocks hold", many.len(), many.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "))),
        },
    };
    let room = numbers(c)
        .into_iter()
        .enumerate()
        .map(|(r, x)| match x {
            None => Ok(0.0),
            Some(x) if x.is_finite() && x >= 0.0 => Ok(x),
            Some(x) => Err(format!("the dumps table's row {} holds {x}: a dump block's room can't be below zero", r + 1)),
        })
        .collect::<Result<_, _>>()?;
    Ok((c, room))
}

/// A level blocks are filled one on another at: the last, where it's called a lift or a bench.
fn lift_level(levels: &[String]) -> Option<usize> {
    let k = levels.len().checked_sub(1)?;
    let w = levels[k].to_lowercase();
    ["lift", "bench", "flitch"].iter().any(|n| w.contains(n)).then_some(k)
}

/// A table's words a level, a row a leaf.
fn level_rows(table: &Table) -> Vec<Vec<String>> {
    let by_level = table.level_words();
    (0..table.rows()).map(|r| by_level.iter().map(|l| l[r].trim().to_string()).collect()).collect()
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The words some rows have at a level, each once, in the table's order.
fn words_at(table: &Table, level: &str, k: usize, words: &[Vec<String>], rows: &[usize]) -> Vec<String> {
    let mut all: Vec<String> = rows.iter().map(|&r| words[r][k].clone()).collect::<BTreeSet<_>>().into_iter().collect();
    all.sort_by(|a, b| table.level_order(level, a, b));
    all
}

fn few(all: &[String]) -> String {
    let more = if all.len() > 12 { format!(" and {} more", all.len() - 12) } else { String::new() };
    format!("{}{more}", all.iter().take(12).cloned().collect::<Vec<_>>().join(", "))
}

/// A place in a release: the words that are the same for every dump block, and those counted from the block's own.
struct Place {
    fixed: BTreeMap<String, String>,
    /// The level in the place's table, how many on, and what was written.
    counted: Vec<(usize, i64, String)>,
}

fn place(cell: &str, table: &Table, levels: &[String], what: &str) -> Result<Place, String> {
    let read = zd_core::filter_from_words(cell).map_err(|e| format!("{what} {e}"))?;
    let mut p = Place { fixed: BTreeMap::new(), counted: Vec::new() };
    for (key, list) in read {
        let on = match word_of(&list) {
            Word::Same => Some(0),
            Word::Count(n) => Some(n),
            Word::All => continue,
            Word::List(_) => None,
        };
        let level = levels.iter().position(|l| same(l, &key));
        match (on, level) {
            (Some(n), Some(k)) => p.counted.push((k, n, format!("{key}: {list}"))),
            (Some(_), None) => return Err(format!("{what}: {key} {list} is counted from the dump's own, so {key} must be a level: they are {}", levels.join(", "))),
            (None, _) if !same(&key, "range") && !table.columns.iter().any(|c| same(&c.name, &key)) => return Err(format!("{what} names {key}, which the table hasn't")),
            (None, _) => drop(p.fixed.insert(key, list)),
        }
    }
    p.counted.sort_by_key(|c| c.0);
    Ok(p)
}

/// The rows of a table that fit words, `what` naming them; refused where none does.
pub(crate) fn fitting(table: &Table, when: &BTreeMap<String, String>, what: &str) -> Result<Vec<usize>, String> {
    if let Some(key) = when.keys().find(|k| !same(k, "range") && !table.columns.iter().any(|c| same(&c.name, k))) {
        return Err(format!("{what} names {key}, which the table hasn't"));
    }
    let rows = rows_fitting(table, when);
    if rows.is_empty() {
        let said: Vec<String> = when.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        return Err(format!("{what}: nothing in the table is {}", if said.is_empty() { "there".into() } else { said.join("; ") }));
    }
    Ok(rows)
}

impl Dumps {
    /// A scenario's dumps, read against its scheduled table (its groupings on it) and its tasks; `off` are the processes
    /// switched off.
    pub fn read(t: DumpTables<'_>, scheduled: &Table, plan: &Plan, off: &[String], start: NaiveDate) -> Result<Dumps, (Part, String)> {
        let levels = t.dumps.level_names();
        if levels.is_empty() || t.dumps.rows() == 0 {
            return Err((Part::Dumps, "the dumps table has no blocks: it needs a level at least, a row a dump block".into()));
        }
        let (field, room) = room_of(t.dumps).map_err(|e| (Part::Dumps, e))?;
        let words = level_rows(t.dumps);
        let mut seen: HashMap<&[String], usize> = HashMap::new();
        for (b, w) in words.iter().enumerate() {
            if let Some(a) = seen.insert(w, b) {
                return Err((Part::Dumps, format!("the dumps table has {} twice, rows {} and {}", w.join(" › "), a + 1, b + 1)));
            }
        }
        let mut d = Dumps {
            lift: lift_level(&levels),
            room_field: field.name.clone(),
            lines_of: vec![Vec::new(); words.len()],
            gates_of: vec![Vec::new(); words.len()],
            not_before: vec![None; words.len()],
            block_gates: vec![Vec::new(); words.len()],
            tips: vec![Vec::new(); plan.tasks.len()],
            levels,
            words,
            room,
            rows: Vec::new(),
            blocks_of: Vec::new(),
            gates: Vec::new(),
            task_gates: HashMap::new(),
            opens: Vec::new(),
            ramps: Ramps::default(),
            ramps_left_out: 0,
            line: Timeline { start },
        };
        let coal = crate::trucks::coal_loaders(t.processes, plan);
        d.read_tips(&t, &coal, scheduled, plan, off).map_err(|e| (Part::Tips, e))?;
        d.lifts(t.dumps);
        if let Some(r) = t.releases {
            d.roll_ramps(r, t.dumps, t.strips).map_err(|e| (Part::Releases, e))?;
            d.read_releases(r, t.dumps, scheduled, plan, off).map_err(|e| (Part::Releases, e))?;
        }
        for (g, gate) in d.gates.iter().enumerate() {
            gate.tasks.iter().for_each(|&t| d.task_gates.entry(t).or_default().push(g as u32));
            gate.blocks.iter().for_each(|&b| d.block_gates[b as usize].push(g as u32));
        }
        d.no_ring().map_err(|e| (Part::Releases, e))?;
        Ok(d)
    }

    fn read_tips(&mut self, t: &DumpTables<'_>, coal: &[bool], scheduled: &Table, plan: &Plan, off: &[String]) -> Result<(), String> {
        let (table, dumps) = (t.tips, t.dumps);
        let swell_column = crate::inputs::optional(table, "swell");
        let swells = swell_column.map(|c| (numbers(c), words(c)));
        let [procs, wheres, to_dumps, from, to, picks] = ["process", "where", "dumps", "from", "to", "pick"].map(|n| words_or_empty(table, n));
        let volume: Vec<bool> = plan.units.iter().map(|u| is_volume(u)).collect();
        let mucks = |p: usize| volume[p] && !coal[p];
        let digs = |p: usize| plan.processes[p].digs && mucks(p);
        let some_dig = (0..plan.processes.len()).any(digs);
        for r in 0..table.rows() {
            let what = format!("where waste goes, row {}", r + 1);
            if !procs[r].is_empty() && off.iter().any(|o| same(o, &procs[r])) {
                continue;
            }
            let process = match procs[r].as_str() {
                "" => None,
                w => {
                    let p = plan.processes.iter().position(|p| same(&p.name, w)).ok_or_else(|| format!("{what}: {w:?} isn't a process"))?;
                    if !volume[p] {
                        return Err(format!("{what}: {} is in {}, and a dump is filled by volume, in BCM", plan.processes[p].name, plan.units[p]));
                    }
                    Some(p)
                }
            };
            let filter = zd_core::filter_from_words(&wheres[r]).map_err(|e| format!("{what}: where {e}"))?;
            let mut keeps = vec![false; scheduled.rows()];
            fitting(scheduled, &filter, &format!("{what}: where"))?.into_iter().for_each(|i| keeps[i] = true);
            let filter = zd_core::filter_from_words(&to_dumps[r]).map_err(|e| format!("{what}: dumps {e}"))?;
            let blocks = fitting(dumps, &filter, &format!("{what}: dumps"))?;
            let (from, to) = (maybe_date(&from[r], &what)?, maybe_date(&to[r], &what)?);
            if let (Some(a), Some(b)) = (from, to)
                && b < a
            {
                return Err(format!("{what}: {b} is before {a}"));
            }
            let swell = match swells.as_ref().map(|s| (s.0[r], s.1[r].as_str())) {
                None | Some((None, "")) => SWELL,
                Some((Some(x), _)) if x.is_finite() && x >= 1.0 => x,
                Some((_, w)) => return Err(format!("{what}: swell is {w:?}, the cubes a BCM makes in the dump, 1 or more")),
            };
            let pick = read_pick(&picks[r], scheduled, dumps).map_err(|e| format!("{what}: {e}"))?;
            let line = self.rows.len() as u32;
            for (t, task) in plan.tasks.iter().enumerate() {
                let fits = process.map_or(digs(task.process) || !some_dig && mucks(task.process), |p| p == task.process);
                if fits && keeps[task.row] {
                    self.tips[t].push(line);
                }
            }
            blocks.iter().for_each(|&b| self.lines_of[b].push(line));
            self.blocks_of.push(blocks.into_iter().map(|b| b as u32).collect());
            self.rows.push(TipRow { row: r + 1, from, to, pick, swell });
        }
        if self.rows.is_empty() {
            return Err("no line says where waste goes: add one, and it may be left empty to send all of it to any dump".into());
        }
        Ok(())
    }

    fn add_gate(&mut self, gate: Gate, opens: Vec<u32>) {
        if gate.tasks.is_empty() && gate.blocks.is_empty() || opens.is_empty() {
            return;
        }
        let g = self.gates.len() as u32;
        opens.iter().for_each(|&b| self.gates_of[b as usize].push(g));
        self.gates.push(gate);
        self.opens.push(opens);
    }

    /// Each lift waits for the one below it.
    fn lifts(&mut self, dumps: &Table) {
        let Some(k) = self.lift else { return };
        let mut stacks: BTreeMap<&[String], Vec<usize>> = BTreeMap::new();
        for (b, w) in self.words.iter().enumerate() {
            stacks.entry(&w[..k]).or_default().push(b);
        }
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for mut stack in stacks.into_values() {
            stack.sort_by(|&a, &b| dumps.level_order(&self.levels[k], &self.words[a][k], &self.words[b][k]));
            pairs.extend(stack.windows(2).map(|w| (w[0] as u32, w[1] as u32)));
        }
        for (below, above) in pairs {
            self.add_gate(Gate { tasks: Vec::new(), blocks: vec![below], lag: 0.0, row: None }, vec![above]);
        }
    }

    fn read_releases(&mut self, table: &Table, dumps: &Table, scheduled: &Table, plan: &Plan, off: &[String]) -> Result<(), String> {
        let dump_cells = words(column(table, "releases", "dump")?);
        let [after, procs, after_dump, lags, from] = ["after", "process", "after dump", "lag", "from"].map(|n| words_or_empty(table, n));
        let dig_levels = scheduled.level_names();
        let dig_words = level_rows(scheduled);
        let mut on_row: Vec<Vec<u32>> = vec![Vec::new(); scheduled.rows()];
        for (t, task) in plan.tasks.iter().enumerate() {
            task.parts.iter().for_each(|&(r, _)| on_row[r].push(t as u32));
        }
        let ramp = words_or_empty(table, "ramp");
        let mut left_out: BTreeSet<u32> = BTreeSet::new();
        for r in (0..table.rows()).filter(|&r| ramp[r].is_empty()) {
            let what = format!("releases row {}", r + 1);
            if [&dump_cells[r], &after[r], &procs[r], &after_dump[r], &lags[r], &from[r]].iter().all(|w| w.is_empty()) {
                continue;
            }
            if after[r].is_empty() && after_dump[r].is_empty() && from[r].is_empty() {
                return Err(format!("{what} says nothing to wait for: give what must be dug under after, a dump that must be full under after dump, or a date under from"));
            }
            let filter = zd_core::filter_from_words(&dump_cells[r]).map_err(|e| format!("{what}: dump {e}"))?;
            let blocks = fitting(dumps, &filter, &format!("{what}: dump"))?;
            let lag = match Lag::read(&lags[r]).map_err(|e| format!("{what}: {e}"))? {
                Lag::None => 0.0,
                Lag::Hours(h) => h,
                Lag::Share(_) => return Err(format!("{what}: a dump opens once all of what it waits for is done, so its lag is in days or h")),
            };
            if let Some(day) = maybe_date(&from[r], &what)? {
                let at = self.line.hours_at(day);
                for &b in &blocks {
                    if self.not_before[b].is_none_or(|(h, _)| at > h) {
                        self.not_before[b] = Some((at, r + 1));
                    }
                }
            }
            if !after[r].is_empty() {
                let mut processes: Vec<usize> = Vec::new();
                for w in procs[r].split(',').map(str::trim).filter(|w| !w.is_empty()) {
                    match plan.processes.iter().position(|p| same(&p.name, w)) {
                        Some(p) => processes.push(p),
                        None if off.iter().any(|o| same(o, w)) => {}
                        None => return Err(format!("{what}: {w:?} isn't a process")),
                    }
                }
                let any = procs[r].is_empty();
                let what = format!("{what}: after");
                let p = place(&after[r], scheduled, &dig_levels, &what)?;
                let rows = fitting(scheduled, &p.fixed, &what)?;
                for (key, opens) in self.by_own_words(&p, &dig_levels, &blocks, &what)? {
                    let Some(rows) = counted_rows(&p, &key, scheduled, &dig_levels, &dig_words, rows.clone(), true, &what)? else { continue };
                    let tasks: BTreeSet<u32> = rows.iter().flat_map(|&i| &on_row[i]).copied().filter(|&t| any || processes.contains(&plan.tasks[t as usize].process)).collect();
                    self.add_gate(Gate { tasks: tasks.into_iter().collect(), blocks: Vec::new(), lag, row: Some(r + 1) }, opens);
                }
            }
            if !after_dump[r].is_empty() {
                let what = format!("{what}: after dump");
                let mut p = place(&after_dump[r], dumps, &self.levels, &what)?;
                // What it leaves out above the first level it names is the dump's own.
                let named = |k: usize| p.counted.iter().any(|c| c.0 == k) || p.fixed.keys().any(|w| same(w, &self.levels[k]));
                let first = (0..self.levels.len()).find(|&k| named(k)).unwrap_or(0);
                let own: Vec<_> = (0..first).map(|k| (k, 0, format!("{}: same", self.levels[k]))).collect();
                p.counted.splice(0..0, own);
                let rows = fitting(dumps, &p.fixed, &what)?;
                for (key, opens) in self.by_own_words(&p, &self.levels, &blocks, &what)? {
                    let Some(rows) = counted_rows(&p, &key, dumps, &self.levels, &self.words, rows.clone(), false, &what)? else { continue };
                    let (over, full): (Vec<u32>, Vec<u32>) = rows.iter().map(|&b| b as u32).partition(|&b| self.ramps.holds(b as usize));
                    left_out.extend(over);
                    if let Some(b) = opens.iter().find(|b| full.contains(b)) {
                        return Err(format!("{what}: {} would wait for itself to be full", self.block_words(*b as usize)));
                    }
                    self.add_gate(Gate { tasks: Vec::new(), blocks: full, lag, row: Some(r + 1) }, opens);
                }
            }
        }
        self.ramps_left_out = left_out.len();
        Ok(())
    }

    /// The dump blocks a release opens, together where the words it's counted from are the same.
    #[allow(clippy::type_complexity)]
    fn by_own_words(&self, p: &Place, levels: &[String], blocks: &[usize], what: &str) -> Result<BTreeMap<Vec<String>, Vec<u32>>, String> {
        let at: Vec<usize> = p
            .counted
            .iter()
            .map(|(k, _, said)| self.levels.iter().position(|l| same(l, &levels[*k])).ok_or_else(|| format!("{what}: {said} is counted from the dump's own {}, and the dumps table's levels are {}", levels[*k], self.levels.join(", "))))
            .collect::<Result<_, _>>()?;
        let mut out: BTreeMap<Vec<String>, Vec<u32>> = BTreeMap::new();
        for &b in blocks {
            out.entry(at.iter().map(|&k| self.words[b][k].clone()).collect()).or_default().push(b as u32);
        }
        Ok(out)
    }

    /// Refuses dumps that wait for each other to be full.
    fn no_ring(&self) -> Result<(), String> {
        let mut waits: Vec<usize> = self.gates_of.iter().map(|g| g.iter().filter(|&&g| !self.gates[g as usize].blocks.is_empty()).count()).collect();
        let mut left: Vec<usize> = self.gates.iter().map(|g| g.blocks.len()).collect();
        let mut free: Vec<usize> = (0..waits.len()).filter(|&b| waits[b] == 0).collect();
        while let Some(b) = free.pop() {
            for &g in &self.block_gates[b] {
                left[g as usize] -= 1;
                if left[g as usize] == 0 {
                    for &o in &self.opens[g as usize] {
                        waits[o as usize] -= 1;
                        if waits[o as usize] == 0 {
                            free.push(o as usize);
                        }
                    }
                }
            }
        }
        match (0..waits.len()).find(|&b| waits[b] > 0) {
            Some(b) => Err(format!("releases: dumps wait for each other to be full, {} among them, so none of them would ever open", self.block_words(b))),
            None => Ok(()),
        }
    }

    pub fn block_words(&self, b: usize) -> String {
        self.words[b].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ")
    }

    /// Whether a task's waste goes to a dump.
    pub fn tipped(&self, task: usize) -> bool {
        !self.tips[task].is_empty()
    }

    /// The lines that fit a task, by their places.
    pub(crate) fn lines(&self, task: usize) -> &[u32] {
        &self.tips[task]
    }

    /// The lines that fit a task and are on at a clock hour, by their places, each with its swell.
    pub(crate) fn lines_on(&self, task: usize, at: f64) -> Vec<(usize, f64)> {
        let day = self.line.at(at).date();
        self.tips[task].iter().map(|&l| l as usize).filter(|&l| self.rows[l].on(day)).map(|l| (l, self.rows[l].swell)).collect()
    }

    /// How many lines there are, and the dump blocks one may use.
    pub(crate) fn line_blocks(&self) -> &[Vec<u32>] {
        &self.blocks_of
    }

    /// The cubes all of a scenario's tipped waste makes, by the first line that fits each task; and the room there is, but
    /// what's over a ramp that stays.
    pub fn needs(&self, plan: &Plan) -> (f64, f64) {
        let loose = plan.tasks.iter().zip(&self.tips).filter_map(|(t, l)| l.first().map(|&l| t.quantity * self.rows[l as usize].swell)).sum();
        (loose, (0..self.room.len()).map(|b| self.holds_ever(b)).sum())
    }

    /// The dumps and what goes to them, in a sentence each.
    pub fn said(&self, plan: &Plan) -> String {
        let (loose, room) = self.needs(plan);
        let n = self.words.len();
        let mut out = vec![format!("{} dump block{} with room for {} m³ ({}).", amount(n as f64), if n == 1 { "" } else { "s" }, amount(room), self.room_field)];
        for (p, process) in plan.processes.iter().enumerate() {
            let of = |tipped: bool| plan.tasks.iter().zip(&self.tips).filter(|(t, l)| t.process == p && !l.is_empty() == tipped).fold((0usize, 0.0), |a, (t, _)| (a.0 + 1, a.1 + t.quantity));
            let (on, not) = (of(true), of(false));
            if on.0 > 0 {
                out.push(format!("{}: {} BCM goes to them.", process.name, amount(on.1)));
                if not.0 > 0 {
                    out.push(format!("No line sends {} task{} of it ({} BCM) anywhere, so {} dug with nowhere to go.", amount(not.0 as f64), if not.0 == 1 { "" } else { "s" }, amount(not.1), if not.0 == 1 { "it's" } else { "they're" }));
                }
            }
        }
        out.push(if loose <= room { format!("It makes {} m³.", amount(loose)) } else { format!("It makes {} m³, {} more than there's room for, so a run stops when they're full.", amount(loose), amount(loose - room)) });
        if let Some(k) = self.lift {
            let mut lifts: Vec<&str> = Vec::new();
            for w in &self.words {
                if !lifts.contains(&w[k].as_str()) && lifts.len() < 40 {
                    lifts.push(&w[k]);
                }
            }
            if let [_, _, ..] = lifts.as_slice()
                && let Some(g) = self.gates.iter().zip(&self.opens).find(|(g, _)| g.row.is_none())
            {
                out.push(format!("A {} opens once the one below it is full, {} before {}.", self.levels[k].to_lowercase(), self.words[g.0.blocks[0] as usize][k], self.words[g.1[0] as usize][k]));
            }
        }
        out.extend(self.ramps_said());
        let rows: BTreeSet<usize> = self.gates.iter().filter_map(|g| g.row).chain(self.not_before.iter().flatten().map(|n| n.1)).collect();
        let held = (0..self.words.len()).filter(|&b| self.not_before[b].is_some() || self.gates_of[b].iter().any(|&g| self.gates[g as usize].row.is_some())).count();
        out.push(if rows.is_empty() { "Nothing in the pit holds them, so every one is open from the start.".into() } else { format!("{} of them wait for {} release{}.", amount(held as f64), rows.len(), if rows.len() == 1 { "" } else { "s" }) });
        out.join(" ")
    }

    /// Why nothing went into a dump block, in a planner's words.
    pub fn why(&self, plan: &Plan, f: &Fill) -> Option<String> {
        Some(match f.unused? {
            Unused::NoLine => "No line of where waste goes sends any here.".into(),
            Unused::NotNeeded => "Open, and nothing was sent here.".into(),
            Unused::NoRoad => "Open, and no road comes to it.".into(),
            Unused::NoRoom => "It holds nothing.".into(),
            Unused::OverRamp { block } => match self.ramp_over(block) {
                Some((row, name)) => format!("Left open over ramp {name}, with no strip after it to bury it (releases row {row})."),
                None => "Left open over a ramp.".into(),
            },
            Unused::AfterTask { row, task } => format!("Not open: {} isn't done (releases row {row}).", plan.task_words(task)),
            Unused::AfterDump { row: Some(row), block } => format!("Not open: {} isn't full (releases row {row}).", self.block_words(block)),
            Unused::AfterDump { row: None, block } => format!("Not open: {} below it isn't full.", self.block_words(block)),
            Unused::Later(at) => format!("Not open until {}, after the last task.", when(self.line.at(at))),
        })
    }

    /// How each dump block filled, a row each (a column a level already has the name of as [`fill_column`] says): its levels, its room and what went in, and when it opened, was first
    /// tipped into and was full, or why it wasn't used.
    pub fn table(&self, plan: &Plan, fills: &[Fill]) -> Table {
        let hour = |f: &dyn Fn(&Fill) -> Option<f64>| fills.iter().map(|x| f(x).map(|h| when(self.line.at(h)))).collect::<Vec<_>>();
        let own = |name: &str| fill_column(&self.levels, name);
        let mut columns: Vec<TableColumn> = self.levels.iter().enumerate().map(|(k, l)| TableColumn::text(l, self.words.iter().map(|w| Some(w[k].clone()).filter(|w| !w.is_empty())).collect())).collect();
        columns.push(TableColumn::adding(&own("Room"), "m³", FieldRule::AddsUp, self.room.iter().map(|x| Some(*x)).collect()));
        columns.push(TableColumn::adding(&own("Tipped"), "m³", FieldRule::AddsUp, fills.iter().map(|f| Some(f.loose)).collect()));
        columns.push(TableColumn::text(&own("Opened"), hour(&|f| f.opened)));
        columns.push(TableColumn::text(&own("First load"), hour(&|f| f.first)));
        columns.push(TableColumn::text(&own("Last load"), hour(&|f| f.last)));
        columns.push(TableColumn::text(&own("Full"), hour(&|f| f.full)));
        columns.push(TableColumn::text(&own("Why"), fills.iter().map(|f| self.why(plan, f)).collect()));
        let mut table = Table { columns, ..Table::default() };
        table.start_levels(self.levels.iter().map(|l| zd_core::TableLevel::new(l)).collect());
        table
    }
}

/// A column of [`DumpTables::table`], as it's named beside the dumps' own levels: `Full`, or `Full (dump)` where a level is
/// called that.
pub fn fill_column(levels: &[String], name: &str) -> String {
    if levels.iter().any(|l| l.trim().eq_ignore_ascii_case(name)) { format!("{name} (dump)") } else { name.to_string() }
}

/// The rows a place counted from a dump block's own words is; none where it's before the first. Past the last it's the
/// last (`past`), or none.
#[allow(clippy::too_many_arguments)]
fn counted_rows(p: &Place, key: &[String], table: &Table, levels: &[String], words: &[Vec<String>], mut rows: Vec<usize>, past: bool, what: &str) -> Result<Option<Vec<usize>>, String> {
    for ((k, n, said), own) in p.counted.iter().zip(key) {
        let there = words_at(table, &levels[*k], *k, words, &rows);
        let at = there.iter().position(|w| same(w, own)).ok_or_else(|| format!("{what}: {said} is counted from the dump's own {} {own}, and there's none of that name there. They are {}", levels[*k], few(&there)))?;
        let to = at as i64 + n;
        let to = if past { to.min(there.len() as i64 - 1) } else { to };
        let Some(word) = usize::try_from(to).ok().and_then(|i| there.get(i)) else { return Ok(None) };
        rows.retain(|&r| words[r][*k] == *word);
    }
    Ok(Some(rows))
}

fn read_pick(cell: &str, scheduled: &Table, dumps: &Table) -> Result<Pick, String> {
    let (word, field) = cell.split_once(':').map_or((cell, None), |(w, f)| (w, Some(f.trim())));
    match (word.trim().to_ascii_lowercase().as_str(), field) {
        ("" | "shortest" | "shortest time", None) => Ok(Pick::Shortest),
        ("order" | "in order", None) => Ok(Pick::Order),
        ("low to low", field) => {
            let last = |c: &TableColumn| c.name.rsplit('\\').next().unwrap_or_default().trim().to_lowercase();
            let level = |t: &Table, whose: &str| -> Result<Vec<Option<f64>>, String> {
                let found = t.columns.iter().find(|c| match field {
                    Some(f) => same(&c.name, f),
                    None => last(c) == "centroid_z",
                });
                match (found.map(|c| &c.values), field) {
                    (Some(ColumnValues::Number(v)), _) => Ok(v.clone()),
                    (Some(_), _) => Err(format!("low to low needs a number, and {} in the {whose} is words", field.unwrap_or("centroid_z"))),
                    (None, Some(f)) => Err(format!("low to low goes by {f}, which the {whose} hasn't")),
                    (None, None) => Err(format!("low to low goes by centroid_z, which the {whose} hasn't: measure it, or name a field both have, as in low to low: RL")),
                }
            };
            Ok(Pick::LowToLow { dig: level(scheduled, "scheduled table")?, dump: level(dumps, "dumps table")? })
        }
        _ => Err(format!("pick is {cell:?}: shortest, order or low to low")),
    }
}

/// A clock hour a dump block opens at, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Opening(f64, usize);

impl Eq for Opening {}

impl PartialOrd for Opening {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Opening {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

/// The dumps of a run as they fill.
pub(crate) struct Filling<'a> {
    dumps: &'a Dumps,
    /// The room not yet spoken for, and the pieces on their way.
    left: Vec<f64>,
    pouring: Vec<u32>,
    fills: Vec<Fill>,
    /// What each gate still waits for, what each block does, and the latest any of it was done.
    gate_left: Vec<usize>,
    waits: Vec<usize>,
    at: Vec<f64>,
    opening: BinaryHeap<Reverse<Opening>>,
    /// For each line, its blocks open with room.
    open: Vec<BTreeSet<u32>>,
    /// The clock hours a line starts or stops or the roads change, in order.
    dates: Vec<f64>,
    /// The day it is.
    day: NaiveDate,
}

impl<'a> Filling<'a> {
    /// `roads` are the clock hours what a load may use changes with the roads.
    pub fn new(dumps: &'a Dumps, roads: &[f64]) -> Filling<'a> {
        let n = dumps.words.len();
        let mut dates: Vec<f64> = dumps.rows.iter().flat_map(|r| [r.from, r.to.map(|d| d + Duration::days(1))]).flatten().map(|d| dumps.line.hours_at(d)).filter(|h| *h > 0.0).chain(roads.iter().copied()).collect();
        dates.sort_by(f64::total_cmp);
        let mut f = Filling {
            dumps,
            left: dumps.room.clone(),
            pouring: vec![0; n],
            fills: vec![Fill { loose: 0.0, opened: None, first: None, last: None, full: None, unused: None }; n],
            gate_left: dumps.gates.iter().map(|g| g.tasks.len() + g.blocks.len()).collect(),
            // What's over a ramp that stays never opens: it waits for one more thing than there is.
            waits: dumps.gates_of.iter().enumerate().map(|(b, g)| g.len() + usize::from(dumps.ramps.keeps(b))).collect(),
            at: dumps.not_before.iter().map(|n| n.map_or(0.0, |n| n.0.max(0.0))).collect(),
            opening: BinaryHeap::new(),
            open: vec![BTreeSet::new(); dumps.rows.len()],
            dates,
            day: dumps.line.start,
        };
        for b in (0..n).filter(|&b| f.waits[b] == 0) {
            f.opening.push(Reverse(Opening(f.at[b], b)));
        }
        f.advance(0.0);
        f
    }

    fn is_full(&self, b: usize) -> bool {
        self.left[b] <= FULL * self.dumps.room[b]
    }

    /// Opens what's due by clock hour `now`.
    pub fn advance(&mut self, now: f64) {
        self.day = self.dumps.line.at(now).date();
        while let Some(&Reverse(Opening(at, b))) = self.opening.peek() {
            if at > now {
                break;
            }
            self.opening.pop();
            self.fills[b].opened = Some(at);
            if self.is_full(b) {
                self.filled(b, at);
            } else {
                for &l in &self.dumps.lines_of[b] {
                    self.open[l as usize].insert(b as u32);
                }
            }
        }
    }

    /// The next clock hour after `now` a dump opens, a line starts or stops or the roads change, on its own.
    pub fn next(&self, now: f64) -> Option<f64> {
        let date = self.dates.get(self.dates.partition_point(|d| *d <= now)).copied();
        [self.opening.peek().map(|o| o.0.0), date].into_iter().flatten().min_by(f64::total_cmp)
    }

    fn met(&mut self, g: u32, at: f64) {
        let g = g as usize;
        self.gate_left[g] -= 1;
        // What's done last opens it: everything here is met in the order it's done.
        if self.gate_left[g] > 0 {
            return;
        }
        let at = at + self.dumps.gates[g].lag;
        for &b in &self.dumps.opens[g] {
            let b = b as usize;
            self.at[b] = self.at[b].max(at);
            self.waits[b] -= 1;
            if self.waits[b] == 0 {
                self.opening.push(Reverse(Opening(self.at[b], b)));
            }
        }
    }

    fn filled(&mut self, b: usize, at: f64) {
        self.fills[b].full = Some(at);
        for &g in &self.dumps.block_gates[b] {
            self.met(g, at);
        }
    }

    /// A task is done.
    pub fn dug(&mut self, task: usize, now: f64) {
        for &g in self.dumps.task_gates.get(&(task as u32)).map_or(&[][..], Vec::as_slice) {
            self.met(g, now);
        }
        self.advance(now);
    }

    /// The first line that fits a task now with a block open that its load can get to.
    fn line(&self, task: usize, gets: &dyn Fn(usize) -> bool) -> Option<usize> {
        self.dumps.tips[task].iter().map(|&l| l as usize).find(|&l| self.dumps.rows[l].on(self.day) && self.open[l].iter().any(|&b| gets(b as usize)))
    }

    /// Whether a task's waste has somewhere to go now.
    pub fn takes(&self, task: usize, gets: &dyn Fn(usize) -> bool) -> bool {
        self.line(task, gets).is_some()
    }

    /// Where a task's next load goes now: by the first line that fits it with a block open, that line's pick among them.
    /// `minutes` is the cycle to each, where it depends on which, and `roads` whether one with none can't be used.
    pub fn choose(&self, plan: &Plan, task: usize, minutes: Option<&dyn Fn(usize) -> Option<f64>>, roads: bool) -> Option<(usize, usize)> {
        let gets = |b: usize| !roads || minutes.is_none_or(|m| m(b).is_some());
        let line = self.line(task, &gets)?;
        let all = self.open[line].iter().map(|&b| b as usize);
        let open = all.clone().filter(|&b| gets(b));
        // The first of those alike is the first in the dumps table. What gives none can't be used.
        let least = |by: &dyn Fn(usize) -> Option<f64>| all.clone().filter_map(|b| Some((by(b)?, b))).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|x| x.1);
        let block = match &self.dumps.rows[line].pick {
            Pick::Order => open.clone().next(),
            Pick::Shortest => match minutes {
                // Asked once a block: on a large mine there are hundreds open, and it's most of a run.
                Some(minutes) => least(&|b| minutes(b).or((!roads).then_some(f64::INFINITY))),
                None => open.clone().next(),
            },
            Pick::LowToLow { dig, dump } => {
                let own = dig[plan.tasks[task].row];
                least(&|b| gets(b).then(|| own.zip(dump[b]).map_or(f64::INFINITY, |(a, z)| (a - z).abs())))
            }
        };
        block.map(|b| (line, b))
    }

    /// The BCM of `quantity` a chosen block takes, its room kept for them: all of it where it has the room.
    pub fn take(&mut self, (line, b): (usize, usize), quantity: f64, whole: f64, now: f64) -> (f64, Tip) {
        let row = &self.dumps.rows[line];
        let fits = self.left[b] / row.swell;
        // What's left over is never a crumb of a task: the block takes it.
        let bcm = if fits >= quantity - 1e-9 * whole { quantity } else { fits };
        let loose = bcm * row.swell;
        self.left[b] = (self.left[b] - loose).max(0.0);
        self.pouring[b] += 1;
        self.fills[b].first.get_or_insert(now);
        if self.is_full(b) {
            for &l in &self.dumps.lines_of[b] {
                self.open[l as usize].remove(&(b as u32));
            }
        }
        (bcm, Tip { block: b, row: row.row, loose })
    }

    /// A piece is all in its dump block.
    pub fn poured(&mut self, tip: Tip, now: f64) {
        let b = tip.block;
        self.pouring[b] -= 1;
        self.fills[b].loose += tip.loose;
        self.fills[b].last = Some(now);
        if self.pouring[b] == 0 && self.is_full(b) {
            self.filled(b, now);
        }
        self.advance(now);
    }

    /// How each block filled by the end, and why nothing went into those it didn't.
    /// `way` says whether a load could ever get to one.
    pub fn finish(self, end: f64, done: &[bool], way: impl Fn(usize) -> bool) -> Vec<Fill> {
        let d = self.dumps;
        let mut out = self.fills;
        for (b, f) in out.iter_mut().enumerate().filter(|(_, f)| f.first.is_none()) {
            let held = || {
                let g = d.gates_of[b].iter().map(|&g| g as usize).find(|&g| self.gate_left[g] > 0)?;
                let gate = &d.gates[g];
                match gate.tasks.iter().find(|&&t| !done[t as usize]) {
                    Some(&t) => Some(Unused::AfterTask { row: gate.row.expect("a release"), task: t as usize }),
                    None => gate.blocks.iter().map(|&x| x as usize).find(|&x| self.pouring[x] > 0 || self.left[x] > FULL * d.room[x] || self.waits[x] > 0).map(|block| Unused::AfterDump { row: gate.row, block }),
                }
            };
            f.unused = Some(match f.opened {
                _ if d.room[b] <= 0.0 => Unused::NoRoom,
                _ if d.lines_of[b].is_empty() => Unused::NoLine,
                _ if d.ramps.keeps(b) => Unused::OverRamp { block: b },
                Some(_) if !way(b) => Unused::NoRoad,
                Some(_) => Unused::NotNeeded,
                None => held().unwrap_or(Unused::Later(self.at[b].max(end))),
            });
        }
        out
    }
}

/// The event log's columns for dumps: where each piece went, that dump block's row in the dumps table and the line that
/// sent it there, the cubes it made, and how long its unit stood with nowhere to tip before it.
pub const DUMP_TO: &str = "Dump to";
pub const DUMP_ROW: &str = "Dumps row";
pub const LOOSE: &str = "Tipped";
pub const STOOD: &str = "Nowhere to tip";

pub fn dump_columns(dumps: &Dumps, events: &[Event]) -> Vec<TableColumn> {
    vec![
        TableColumn::text(DUMP_TO, events.iter().map(|e| e.tip.map(|t| dumps.block_words(t.block))).collect()),
        TableColumn::number(DUMP_ROW, "", events.iter().map(|e| e.tip.map(|t| t.block as f64 + 1.0)).collect()),
        TableColumn::number("Waste line", "", events.iter().map(|e| e.tip.map(|t| t.row as f64)).collect()),
        TableColumn::adding(LOOSE, "m³", FieldRule::AddsUp, events.iter().map(|e| e.tip.map(|t| t.loose)).collect()),
        TableColumn::adding(STOOD, "h", FieldRule::AddsUp, events.iter().map(|e| (e.tip.is_some() || e.stood > 0.0).then_some(e.stood)).collect()),
    ]
}
