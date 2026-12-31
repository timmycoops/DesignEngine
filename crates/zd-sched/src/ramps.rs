//! Rolling ramps (decision 0142): a ramp kept in the pit by a line of the dependencies, made from the reserves as they
//! are by strip, block and bench. No solid is cut.
//!
//! Each strip is dug a bench deeper at each block along the ramp. What that leaves standing is the strip's ramp ground,
//! and nothing on it starts until the next strip has dug everything it digs down to the same bench. So the ramp moves
//! on with the strips. The last strip's has no strip after it, so it stays, with whatever is under it.
//!
//! A row of the dependencies table gives the ramp's name in `ramp` and the way it goes down in `down`:
//! - `blocks 1 to 7`: a bench a block, from the table's own order of blocks, and of benches (or partings) down a block.
//! - `blocks 5 to 2, then back 3 to 5`: a switchback, the second leg going the other way.
//! - either with `, at 10 %`: each piece is dug from the first block whose far end is far enough down at that grade, by
//!   the floors of the blocks' own solids. `from block 1 east, at 10 %` goes that way to the end of the strip.
//!
//! A ramp that starts part way along a strip goes down behind its start as well, the other way from the same place, a
//! bench a block or at its grade: each side is dug with the strip, with a way out up to the start. A switchback doesn't:
//! its way back runs under what's behind its start, so that stands until the next strip.
//!
//! `where` keeps it to pits and strips. Two rows are two ramps, and a strip digs only what both let it. Nothing here goes
//! by how near blocks are to each other but the distance along the strip a grade is over.
//!
//! A dump's ramp ([`crate::dumps`]) is the same thing upside down: each strip is filled a lift higher at each block, and
//! what that leaves open over the ramp waits until the next strip is filled to the same lift. So it's worked out here on the
//! dump turned over: its lifts from the bottom up in place of benches from the top down, its heights the other way
//! ([`StripGround::turned_over`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use zd_core::Table;

use crate::deps::Order;
use crate::names::Levels;
use crate::setup::{amount, and};
use crate::tasks::{Placed, Plan, strip_and_block};
use crate::way_out::Dug;

/// How far under the ramp a floor may be and still count as reached (m).
const REACHED: f64 = 0.01;

/// How steep a truck gets from one block's floor to the next's, unless a line has a steeper ramp.
const ROAD: f64 = 0.1;

/// Where a leaf's solids are: from and to along its strip (m, going up as its blocks do), and their top and floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeafGround {
    pub along: [f64; 2],
    pub top: f64,
    pub floor: f64,
}

/// Where a table's leaves are, for ramps at a grade: a row a leaf, none for one with no solid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StripGround {
    pub leaves: Vec<Option<LeafGround>>,
    /// The way each leaf's strip runs in plan as its blocks go up, of length 1.
    pub way: Vec<Option<[f64; 2]>>,
}

impl StripGround {
    /// Worked out from where each leaf's solids are: their middle in plan, their top and floor, and how far each
    /// reaches along the way given for it in plan. None where the table has no strips and blocks.
    pub fn new(table: &Table, middle: &[Option<[f64; 2]>], heights: &[Option<[f64; 2]>], reach: impl FnOnce(&[Option<[f64; 2]>]) -> Vec<Option<[f64; 2]>>) -> Option<StripGround> {
        StripGround::along(table, strip_and_block(&table.level_names()).ok()?, middle, heights, reach)
    }

    /// The same for a table whose strips and blocks are these levels.
    pub fn along(table: &Table, (strip, block): (usize, usize), middle: &[Option<[f64; 2]>], heights: &[Option<[f64; 2]>], reach: impl FnOnce(&[Option<[f64; 2]>]) -> Vec<Option<[f64; 2]>>) -> Option<StripGround> {
        let Placed { at, .. } = Placed::of(table, &table.level_names());
        // Each strip's first and last blocks that have solids, and the way from one to the other.
        type Ends = [(usize, [f64; 2], f64); 2];
        let mut ends: BTreeMap<&[usize], Ends> = BTreeMap::new();
        for (r, at) in at.iter().enumerate() {
            let (Some(m), b) = (middle[r], at[block]) else { continue };
            let e = ends.entry(&at[..=strip]).or_insert([(usize::MAX, [0.0; 2], 0.0), (0, [0.0; 2], 0.0)]);
            for (k, x) in e.iter_mut().enumerate() {
                if x.2 == 0.0 || (k == 0 && b < x.0) || (k == 1 && b > x.0) {
                    *x = (b, m, 1.0);
                } else if b == x.0 {
                    *x = (b, [x.1[0] + m[0], x.1[1] + m[1]], x.2 + 1.0);
                }
            }
        }
        let way = |e: &Ends| {
            let [a, b] = e.map(|x| [x.1[0] / x.2, x.1[1] / x.2]);
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let long = x.hypot(y);
            (e[0].0 != e[1].0 && long > 0.0).then_some([x / long, y / long])
        };
        let ways: BTreeMap<&[usize], [f64; 2]> = ends.iter().filter_map(|(k, e)| Some((*k, way(e)?))).collect();
        // A strip of one block runs as the first of its pit that has more.
        let of = |at: &[usize]| ways.get(&at[..=strip]).or_else(|| ways.iter().find(|(k, _)| k[..strip] == at[..strip]).map(|(_, w)| w)).copied();
        let way: Vec<Option<[f64; 2]>> = at.iter().map(|at| of(at)).collect();
        let along = reach(&way);
        let leaves = (0..at.len()).map(|r| Some(LeafGround { along: along[r]?, top: heights[r]?[0], floor: heights[r]?[1] })).collect();
        Some(StripGround { leaves, way })
    }

    /// Upside down, as a dump's ramp is worked out: each leaf's floor is its own top, the other way up.
    pub(crate) fn turned_over(&self) -> StripGround {
        let over = |x: &LeafGround| LeafGround { along: x.along, top: -x.floor, floor: -x.top };
        StripGround { leaves: self.leaves.iter().map(|l| l.as_ref().map(over)).collect(), way: self.way.clone() }
    }
}

/// The side a ramp is on, for what it says of itself: a pit's goes down and leaves ground standing, a dump's goes up and
/// leaves room open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Pit,
    Dump,
}

impl Side {
    /// Which way it goes, and the column that says it.
    fn way(self) -> &'static str {
        match self {
            Side::Pit => "down",
            Side::Dump => "up",
        }
    }

    fn whole(self) -> &'static str {
        match self {
            Side::Pit => "the pit",
            Side::Dump => "the dump",
        }
    }
}

/// The way a ramp goes down, as its row says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Down {
    /// Its first block, and the last of its first leg: none goes on that way to the end of the strip.
    pub from: String,
    pub to: Option<String>,
    /// The way in plan, where it's said that way.
    pub way: Option<Compass>,
    /// The leg back: its first block, the next one back where it isn't said, and its last.
    pub back: Option<(Option<String>, String)>,
    /// Its grade, as a share: 0.1 for 10 %.
    pub grade: Option<f64>,
}

/// A way in plan, of length 1, and its word.
#[derive(Debug, Clone, PartialEq)]
pub struct Compass {
    pub word: String,
    pub to: [f64; 2],
}

fn compass(word: &str) -> Option<Compass> {
    let w = word.trim().to_ascii_lowercase().replace([' ', '-'], "");
    let d = std::f64::consts::FRAC_1_SQRT_2;
    let to = match w.as_str() {
        "north" => [0.0, 1.0],
        "south" => [0.0, -1.0],
        "east" => [1.0, 0.0],
        "west" => [-1.0, 0.0],
        "northeast" => [d, d],
        "northwest" => [-d, d],
        "southeast" => [d, -d],
        "southwest" => [-d, -d],
        _ => return None,
    };
    Some(Compass { word: word.trim().to_ascii_lowercase(), to })
}

/// What follows some words at the start of others, case and spaces aside.
fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let t = text.trim_start();
    let head = t.get(..start.len())?;
    let rest = &t[start.len()..];
    (head.eq_ignore_ascii_case(start) && (rest.is_empty() || rest.starts_with(char::is_whitespace))).then(|| rest.trim())
}

/// `1 to 7` as its two words.
fn from_to(text: &str) -> Option<(String, String)> {
    let at = text.to_ascii_lowercase().find(" to ")?;
    let (a, b) = (text[..at].trim(), text[at + 4..].trim());
    (!a.is_empty() && !b.is_empty()).then(|| (a.to_string(), b.to_string()))
}

impl std::fmt::Display for Down {
    /// As its row says it, so it reads back the same.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.to, &self.way) {
            (Some(to), _) => write!(f, "blocks {} to {to}", self.from)?,
            (None, Some(way)) => write!(f, "from block {} {}", self.from, way.word)?,
            (None, None) => write!(f, "from block {}", self.from)?,
        }
        match &self.back {
            Some((Some(from), to)) => write!(f, ", then back {from} to {to}")?,
            Some((None, to)) => write!(f, ", then back to {to}")?,
            None => {}
        }
        match self.grade {
            // As typed: 7.25 % and not the share's own last digits.
            Some(g) => write!(f, ", at {} %", (g * 1e11).round() / 1e9),
            None => Ok(()),
        }
    }
}

impl Down {
    /// The same way down with each block it names changed.
    pub fn with_blocks(&self, change: impl Fn(&str) -> Result<String, String>) -> Result<Down, String> {
        Ok(Down {
            from: change(&self.from)?,
            to: self.to.as_deref().map(&change).transpose()?,
            back: self.back.as_ref().map(|(from, to)| Ok::<_, String>((from.as_deref().map(&change).transpose()?, change(to)?))).transpose()?,
            ..self.clone()
        })
    }

    /// The same shape going the other way in plan, where it's said that way.
    pub(crate) fn way_about(self) -> Down {
        const OTHER: [(&str, &str); 4] = [("north", "south"), ("east", "west"), ("north-east", "south-west"), ("north-west", "south-east")];
        let turned = |w: Compass| {
            let plain = |s: &str| s.replace([' ', '-'], "");
            let other = OTHER.iter().find_map(|(a, b)| if plain(a) == plain(&w.word) { Some(*b) } else if plain(b) == plain(&w.word) { Some(*a) } else { None });
            Compass { word: other.unwrap_or(&w.word).to_string(), to: w.to.map(|x| -x) }
        };
        Down { way: self.way.map(turned), ..self }
    }

    /// Read from `blocks 5 to 2, then back 3 to 5, at 10 %` or `from block 1 east, at 10 %`.
    pub fn read(text: &str) -> Result<Down, String> {
        const SAY: &str = "say the blocks it goes down, like blocks 1 to 7 or blocks 5 to 2, then back 3 to 5, or a way and a grade, like from block 1 east, at 10 %";
        let mut parts = text.split(',').map(str::trim).filter(|p| !p.is_empty());
        let first = parts.next().ok_or(SAY)?;
        let mut out = if let Some(rest) = after(first, "from block").or_else(|| after(first, "from")) {
            match from_to(rest) {
                Some((from, to)) => Down { from, to: Some(to), way: None, back: None, grade: None },
                None => {
                    let (from, way) = rest.split_once(char::is_whitespace).ok_or_else(|| format!("{first:?} doesn't say which way it goes: {SAY}"))?;
                    let way = compass(way).ok_or_else(|| format!("{way:?} isn't a way: north, east, south, west or between two of them, like north-east"))?;
                    Down { from: from.to_string(), to: None, way: Some(way), back: None, grade: None }
                }
            }
        } else {
            let rest = after(first, "blocks").or_else(|| after(first, "block")).ok_or_else(|| format!("{first:?} isn't a way down: {SAY}"))?;
            let (from, to) = from_to(rest).ok_or_else(|| format!("{first:?} isn't two blocks: {SAY}"))?;
            Down { from, to: Some(to), way: None, back: None, grade: None }
        };
        for part in parts {
            if let Some(rest) = after(part, "then back") {
                if out.back.is_some() {
                    return Err("it turns back once: a ramp has one switchback".into());
                }
                if out.way.is_some() {
                    return Err("to turn back, say the blocks of its first leg, like blocks 1 to 4, then back 3 to 1".into());
                }
                out.back = Some(match (from_to(rest), after(rest, "to").filter(|t| !t.is_empty())) {
                    (Some((from, to)), _) => (Some(from), to),
                    (None, Some(to)) => (None, to.to_string()),
                    (None, None) => return Err(format!("{part:?} doesn't say the blocks it goes back along, like then back 3 to 5")),
                });
            } else if let Some(rest) = after(part, "at") {
                let number = rest.strip_suffix('%').map(str::trim).and_then(|n| n.parse::<f64>().ok()).ok_or_else(|| format!("{part:?} isn't a grade, like at 10 %"))?;
                if !(number > 0.0 && number <= 50.0) {
                    return Err(format!("a grade of {number} % isn't one a truck goes up: give one above 0 and up to 50 %"));
                }
                out.grade = Some(number / 100.0);
            } else {
                return Err(format!("{part:?} isn't part of a way down: {SAY}"));
            }
        }
        if out.way.is_some() && out.grade.is_none() {
            return Err("a ramp that goes a way needs its grade, like from block 1 east, at 10 %".into());
        }
        Ok(out)
    }
}

/// What a rolling ramp came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RampLine {
    /// Its rule, by its place among the plan's.
    pub rule: usize,
    pub name: String,
    /// The strips it's in, and the pieces it leaves standing in them, those that stay among them.
    pub strips: usize,
    pub pieces: usize,
    pub stays: usize,
    /// The steepest even grade that gets down to every bench it reaches, and the strip that's on; the tallest step from
    /// one block to the next. None where the solids don't say.
    pub grade: Option<(f64, String)>,
    pub step: Option<f64>,
    /// The strips whose blocks double back on the way down, which no grade is worked out for.
    pub doubled: Option<DoublesBack>,
    /// Strips without a block the line names, the nearest there is standing for it.
    pub filled: usize,
}

/// Strips whose blocks don't run one way on a ramp's way down by their solids: how many, and the first of them, with the
/// block that's back past the one before it.
#[derive(Debug, Clone, PartialEq)]
pub struct DoublesBack {
    pub strips: usize,
    pub on: String,
    pub block: String,
    pub past: String,
}

impl DoublesBack {
    /// In a planner's words: `block 12 is back past block 11 on Pit 1 › 7, so its grade isn't worked out`.
    pub fn said(&self) -> String {
        let others = match self.strips {
            0 | 1 => String::new(),
            2 => ", and 1 more strip's blocks double back too".into(),
            n => format!(", and {} more strips' blocks double back too", n - 1),
        };
        format!("block {} is back past block {} on {}, so the grade there isn't worked out{others}", self.block, self.past, self.on)
    }
}

/// A strip's ramp ground and how long it stands, in the unit of the digging it's worked out from.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub ground: Vec<u32>,
    pub from: f64,
    /// Without end where some of it stays.
    pub until: f64,
}

/// What one ramp leaves in a strip, and how long it stands, in the unit of the digging it's worked out from.
#[derive(Debug, Clone, PartialEq)]
pub struct StripRamp {
    /// The ramp, by its place in the list.
    pub line: usize,
    pub ground: Vec<u32>,
    /// None where digging never starts on the strip.
    pub from: Option<f64>,
    /// None where some of it is never dug.
    pub until: Option<f64>,
    /// Whether some of it stays for good, with no strip after it to dig past.
    pub stays: bool,
}

/// A block of a pit with a ramp: its pieces that are dug, from the top down, and each one's place among the pit's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stack {
    pub block: usize,
    pub leaves: Vec<u32>,
    pub place: Vec<i32>,
    /// How many places down the next block along may be and still be a step of the ramp.
    pub step: i32,
    /// Its top, then the floor of each piece, and how far a truck gets up or down over its length (m). Not a number where
    /// a piece has no solid, so only the places count there.
    pub floors: Vec<f64>,
    pub climb: f64,
}

/// The rolling ramps on a table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ramps {
    pub lines: Vec<RampLine>,
    /// Whether each leaf is ramp ground, and whether it stays; empty with no ramps.
    pub held: Vec<bool>,
    pub stays: Vec<bool>,
    /// The first line that leaves it standing, by its place in the list; meant only for ramp ground.
    pub line: Vec<u32>,
    /// What's left where the last ramps stay: each process and how much.
    pub left: Vec<(usize, f64)>,
    /// How much of each process is in each piece of ramp ground: the piece, the process and the amount, by piece.
    pub amounts: Vec<(u32, u32, f64)>,
    /// Blast units half on a ramp, split there.
    pub blasts: usize,
    /// The pits with a ramp, strip by strip in the order they're dug, for the way out ([`crate::way_out`]).
    pub(crate) pits: Vec<Vec<Vec<Stack>>>,
    /// The grade a truck goes up in each of them, as a share.
    pub(crate) grades: Vec<f64>,
}

impl Ramps {
    pub fn any(&self) -> bool {
        !self.lines.is_empty()
    }

    pub fn holds(&self, r: usize) -> bool {
        self.held.get(r).copied().unwrap_or(false)
    }

    pub fn keeps(&self, r: usize) -> bool {
        self.stays.get(r).copied().unwrap_or(false)
    }

    /// The strips with a ramp left standing by some digging, in the order they're dug in each pit: from when digging starts
    /// on the strip to when the last of its ramp is dug.
    pub fn standing(&self, dug: &[Dug]) -> Vec<Standing> {
        let strip = |strip: &Vec<Stack>| {
            let leaves = || strip.iter().flat_map(|b| b.leaves.iter().copied());
            let ground: Vec<u32> = leaves().filter(|&r| self.holds(r as usize)).collect();
            let from = leaves().filter_map(|r| dug[r as usize]).map(|d| d[0]).fold(f64::INFINITY, f64::min);
            let until = ground.iter().map(|&r| dug[r as usize].map_or(f64::INFINITY, |d| d[1])).fold(f64::NEG_INFINITY, f64::max);
            (!ground.is_empty() && from.is_finite()).then_some(Standing { ground, from, until })
        };
        self.pits.iter().flatten().filter_map(strip).collect()
    }

    /// Each ramp's part of each strip, in the order the strips are dug in each pit: from when digging starts on the strip to
    /// when the last of it is dug.
    pub fn by_strip(&self, dug: &[Dug]) -> Vec<StripRamp> {
        let mut out = Vec::new();
        for strip in self.pits.iter().flatten() {
            let leaves = || strip.iter().flat_map(|b| b.leaves.iter().copied());
            let from = leaves().filter_map(|r| dug[r as usize]).map(|d| d[0]).reduce(f64::min);
            let mut lines: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            leaves().filter(|&r| self.holds(r as usize)).for_each(|r| lines.entry(self.line[r as usize]).or_default().push(r));
            out.extend(lines.into_iter().map(|(line, ground)| StripRamp {
                line: line as usize,
                from,
                until: ground.iter().map(|&r| dug[r as usize].map(|d| d[1]).filter(|x| x.is_finite())).collect::<Option<Vec<f64>>>().and_then(|x| x.into_iter().reduce(f64::max)),
                stays: ground.iter().any(|&r| self.keeps(r as usize)),
                ground,
            }));
        }
        out
    }

    /// How much of each process is in a piece of ramp ground.
    pub fn amounts_in(&self, leaf: u32) -> &[(u32, u32, f64)] {
        let at = |leaf: u32| self.amounts.partition_point(|a| a.0 < leaf);
        &self.amounts[at(leaf)..at(leaf + 1)]
    }

    /// For the check: a sentence a ramp, then what's left under the last ones and the blast units split.
    pub fn said(&self, plan: &Plan) -> String {
        let count = |n: usize, one: &str| format!("{} {one}{}", amount(n as f64), if n == 1 { "" } else { "s" });
        let mut said: Vec<String> = Vec::new();
        for l in &self.lines {
            let mut s = format!("{}: {} left standing in {}", l.name, count(l.pieces, "piece"), count(l.strips, "strip"));
            if let Some((grade, on)) = &l.grade {
                s.push_str(&format!(", {} % at its steepest, on {} {on}", percent(*grade), plan.levels[plan.strip].to_lowercase()));
            }
            if let Some(step) = l.step {
                s.push_str(&format!(", its tallest step {} m", (step * 10.0).round() / 10.0));
            }
            if l.filled > 0 {
                s.push_str(&format!("; {} without a block it names, so the nearest stands for it", count(l.filled, "strip")));
            }
            said.push(format!("{s}."));
        }
        if !self.left.is_empty() {
            let each: Vec<String> = self.left.iter().map(|&(p, q)| format!("{}{} of {}", amount(q), if plan.units[p].is_empty() { String::new() } else { format!(" {}", plan.units[p]) }, plan.processes[p].name)).collect();
            said.push(format!("Left under the last ramps, with no strip after them to dig past: {}.", and(&each)));
        }
        if self.blasts > 0 {
            said.push(format!("{} half on a ramp {} split there.", count(self.blasts, "blast unit"), if self.blasts == 1 { "is" } else { "are" }));
        }
        let out: Vec<String> = plan.rules.iter().zip(&plan.gaps).filter(|(r, g)| r.on && g.ramp > 0).map(|(r, g)| format!("{} leaves out {}", r.name, count(g.ramp, "piece"))).collect();
        if !out.is_empty() {
            said.push(format!("Ramp ground goes by its ramp alone: {}.", and(&out)));
        }
        said.join(" ")
    }
}

/// The leaves dug with no way out for trucks, in a sentence: how many, and the first few. `when` says when the first is.
pub fn no_way_out_said(plan: &Plan, trapped: &[usize]) -> String {
    const SHOWN: usize = 5;
    if trapped.is_empty() {
        return "every piece dug has a way out.".into();
    }
    let words = |&r: &usize| plan.words[r].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
    let mut first: Vec<String> = trapped.iter().take(SHOWN).map(words).collect();
    if trapped.len() > SHOWN {
        first.push(format!("{} more", amount((trapped.len() - SHOWN) as f64)));
    }
    format!("{} piece{} dug with no way out for trucks along the strips or up a ramp: {}.", amount(trapped.len() as f64), if trapped.len() == 1 { " is" } else { "s are" }, and(&first))
}

impl Plan {
    /// When each leaf's digging starts and ends: from its digging tasks' own times, none where one is never done.
    pub fn dug(&self, time: impl Fn(usize) -> Option<[f64; 2]>) -> Vec<Dug> {
        let mut out: Vec<Option<Dug>> = vec![None; self.words.len()];
        for (t, task) in self.tasks.iter().enumerate().filter(|(_, t)| self.processes[t.process].digs) {
            let at = time(t);
            for &(r, _) in &task.parts {
                out[r] = Some(match (out[r], at) {
                    (None, at) => at,
                    (Some(Some(a)), Some(b)) => Some([a[0].min(b[0]), a[1].max(b[1])]),
                    // Part of it is never dug: it's a floor nobody gets under, and its digging never ends.
                    (Some(a), b) => a.or(b).map(|x| [x[0], f64::INFINITY]),
                });
            }
        }
        out.into_iter().map(Option::flatten).collect()
    }
}

/// Leaves that wait and those they wait for, by which line.
pub(crate) struct Rolls {
    pub rule: usize,
    pub from: Vec<usize>,
    pub to: Vec<usize>,
}

/// A line to work out: its rule, the leaves of the pits it's in, those its `where` keeps and what it's kept within.
pub(crate) struct Asked<'a> {
    pub rule: usize,
    pub name: &'a str,
    pub way: Option<&'a Down>,
    pub side: Side,
    pub pits: Vec<bool>,
    pub keep: Vec<bool>,
    pub within: Vec<String>,
    /// The order the strips are dug in.
    pub order: &'a Order,
}

/// A strip in its pit: its blocks in the table's order, each with its leaves from the top down.
struct Strip {
    blocks: Vec<(usize, Vec<usize>)>,
    kept: bool,
}

/// A leg of a ramp on one pit's blocks: its first and last by their places in the level's order, and which way it goes.
#[derive(Clone, Copy)]
struct Leg {
    from: usize,
    to: usize,
    up: bool,
}

impl Leg {
    /// Where a block is on it: before its first, on it, or past its last.
    fn at(&self, b: usize) -> std::cmp::Ordering {
        let (b, from, to) = if self.up { (b as i64, self.from as i64, self.to as i64) } else { (-(b as i64), -(self.from as i64), -(self.to as i64)) };
        if b < from {
            std::cmp::Ordering::Less
        } else if b > to {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }

    /// The way down behind its first block, on some blocks in the table's order: from the nearest one there to the last.
    fn behind(&self, blocks: impl Iterator<Item = usize>) -> Option<Leg> {
        let mut back: Vec<usize> = blocks.filter(|&b| self.at(b).is_lt()).collect();
        if self.up {
            back.reverse();
        }
        Some(Leg { from: *back.first()?, to: *back.last()?, up: !self.up })
    }

    /// Those of some blocks, in the table's order, that are on it, the first it comes to first.
    fn along(&self, blocks: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut on: Vec<usize> = blocks.filter(|&b| self.at(b).is_eq()).collect();
        if !self.up {
            on.reverse();
        }
        on
    }
}

fn few(words: &[&str]) -> String {
    format!("{}{}", words.iter().take(12).copied().collect::<Vec<_>>().join(", "), if words.len() > 12 { format!(" and {} more", words.len() - 12) } else { String::new() })
}

/// The ramps some lines make on the leaves that are dug (`digs`), and what waits for what. `order_rows` are the leaves in
/// the table's order. An error comes with the rule it's on.
pub(crate) fn work_out(l: &Levels<'_>, asked: &[Asked<'_>], digs: &[bool], order_rows: &[usize], ground: Option<&StripGround>) -> Result<(Ramps, Vec<Rolls>), (usize, String)> {
    let rows = l.at.len();
    let mut out = Ramps { held: vec![false; rows], stays: vec![false; rows], line: vec![0; rows], ..Ramps::default() };
    // Each line's pits, their strips in the order dug.
    let mut pits_of: Vec<Vec<Vec<Strip>>> = Vec::with_capacity(asked.len());
    for (i, a) in asked.iter().enumerate() {
        let down = a.way.ok_or_else(|| (a.rule, format!("say its way {0} in {0}, like blocks 1 to 7", a.side.way())))?;
        let pits = strips_dug(l, a, digs, order_rows, ground).map_err(|e| (a.rule, e))?;
        let mut line = RampLine { rule: a.rule, name: a.name.to_string(), ..RampLine::default() };
        for strips in &pits {
            stand(l, a.side, down, i, strips, ground, &mut out, &mut line).map_err(|e| (a.rule, e))?;
        }
        out.lines.push(line);
        pits_of.push(pits);
    }
    // What each strip's ramp ground on a bench waits for: all the next strip digs down to there.
    let below = |r: usize| &l.at[r][l.block + 1..];
    let mut rolls: Vec<Rolls> = Vec::new();
    for (i, (a, pits)) in asked.iter().zip(&pits_of).enumerate() {
        for strips in pits {
            for (s, strip) in strips.iter().enumerate().filter(|(_, s)| s.kept) {
                let mut benches: BTreeMap<&[usize], Vec<usize>> = BTreeMap::new();
                for &r in strip.blocks.iter().flat_map(|b| &b.1).filter(|&&r| out.held[r] && out.line[r] == i as u32) {
                    benches.entry(below(r)).or_default().push(r);
                }
                let Some(next) = strips.get(s + 1) else {
                    benches.into_values().flatten().for_each(|r| out.stays[r] = true);
                    continue;
                };
                let dug: Vec<usize> = next.blocks.iter().flat_map(|b| &b.1).copied().filter(|&r| !out.held[r]).collect();
                let top = dug.iter().map(|&r| below(r)).min();
                for (bench, to) in benches {
                    // A next strip that starts lower down waits at its own first bench.
                    let bench = top.map_or(bench, |t| t.max(bench));
                    rolls.push(Rolls { rule: a.rule, from: dug.iter().copied().filter(|&r| below(r) <= bench).collect(), to });
                }
            }
        }
    }

    // What waits for something that stays, or is under it, stays too.
    loop {
        let mut more = false;
        for strip in pits_of.iter().flatten().flatten() {
            for (_, leaves) in &strip.blocks {
                let mut under = None;
                for &r in leaves {
                    if let Some(line) = under.filter(|_| !out.stays[r]) {
                        (more, out.stays[r]) = (true, true);
                        if !out.held[r] {
                            out.line[r] = line;
                        }
                    }
                    under = out.stays[r].then_some(out.line[r]);
                }
            }
        }
        for w in &rolls {
            if w.to.iter().any(|&r| !out.stays[r]) && (w.from.is_empty() || w.from.iter().any(|&r| out.stays[r])) {
                w.to.iter().for_each(|&r| out.stays[r] = true);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    for r in (0..rows).filter(|&r| out.held[r]) {
        out.lines[out.line[r] as usize].pieces += 1;
    }
    // A piece under what stays is ramp ground too: nothing else may wait for it.
    for r in (0..rows).filter(|&r| out.stays[r]) {
        out.held[r] = true;
        out.lines[out.line[r] as usize].stays += 1;
    }
    for w in &mut rolls {
        w.to.retain(|&r| !out.stays[r]);
        w.from.retain(|&r| !out.stays[r]);
    }
    rolls.retain(|w| !w.to.is_empty() && !w.from.is_empty());

    // The pits, once each, for the way out.
    let mut roads: BTreeMap<usize, (f64, &[Strip])> = BTreeMap::new();
    for (a, pits) in asked.iter().zip(&pits_of) {
        let grade = a.way.and_then(|d| d.grade).map_or(ROAD, |g| g.max(ROAD));
        for strips in pits {
            let road = roads.entry(strips[0].blocks[0].1[0]).or_insert((grade, strips));
            road.0 = road.0.max(grade);
        }
    }
    out.grades = roads.values().map(|r| r.0).collect();
    out.pits = roads.values().map(|&(grade, strips)| stacks(l, strips, &out.held, ground, grade)).collect();
    Ok((out, rolls))
}

/// A line's pits, each its strips in the order they're dug with the blocks that have something to dig. Refused where it has
/// none, keeps part of a strip, or the table has a block's pieces the other way up from its solids.
fn strips_dug(l: &Levels<'_>, a: &Asked<'_>, digs: &[bool], order_rows: &[usize], ground: Option<&StripGround>) -> Result<Vec<Vec<Strip>>, String> {
    let mut pits: BTreeMap<(&[usize], &str), BTreeMap<usize, Strip>> = BTreeMap::new();
    for &r in order_rows.iter().filter(|&&r| digs[r] && a.pits[r]) {
        let (at, k) = (&l.at[r], a.order.rank(&l.words[r][l.strip], l.at[r][l.strip], l.place[l.strip].len()));
        let strip = pits.entry((&at[..l.strip], a.within[r].as_str())).or_default().entry(k).or_insert_with(|| Strip { blocks: Vec::new(), kept: a.keep[r] });
        if strip.kept != a.keep[r] {
            return Err(match a.side {
                Side::Pit => "a rolling ramp is for whole strips: name pits and strips in where, not blocks or seams".into(),
                Side::Dump => "a rolling ramp is for whole strips: name dumps and strips in dump, not blocks or lifts".to_string(),
            });
        }
        match strip.blocks.last_mut().filter(|b| b.0 == at[l.block]) {
            Some(b) => b.1.push(r),
            None => strip.blocks.push((at[l.block], vec![r])),
        }
    }
    let pits: Vec<Vec<Strip>> = pits.into_values().map(|s| s.into_values().collect::<Vec<_>>()).filter(|s| s.iter().any(|s| s.kept)).collect();
    if pits.is_empty() {
        return Err(format!("it's in no strip that has {}", if a.side == Side::Pit { "something to dig" } else { "room" }));
    }
    if let Some((above, below)) = ground.and_then(|g| pits.iter().find_map(|strips| upside_down(l, strips, g))) {
        let k = (l.block + 1..l.levels.len()).find(|&k| l.at[above][k] != l.at[below][k]).unwrap_or(l.levels.len() - 1);
        let on = l.words[above][..=l.block].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
        let (upper, lower, to) = (&l.words[above][k], &l.words[below][k], &l.levels[k]);
        return Err(match a.side {
            Side::Pit => format!("in {on} the table has {upper} above {lower}, and its solids have it below: put the positions of the table's {to} level in order, top down"),
            Side::Dump => format!("in {on} the table fills {upper} before {lower}, and its solids have it on top: put the positions of the dumps table's {to} level in order, bottom up"),
        });
    }
    Ok(pits)
}

/// A line's pits, to try other ways down on.
pub(crate) struct RampPits(Vec<Vec<Strip>>);

impl RampPits {
    pub fn of(l: &Levels<'_>, a: &Asked<'_>, digs: &[bool], order_rows: &[usize], ground: Option<&StripGround>) -> Result<RampPits, String> {
        strips_dug(l, a, digs, order_rows, ground).map(RampPits)
    }

    /// The blocks its strips have, in the level's order.
    pub fn blocks(&self, l: &Levels<'_>) -> Vec<String> {
        let words: BTreeMap<usize, &String> = self.0.iter().flatten().filter(|s| s.kept).flat_map(|s| &s.blocks).map(|b| (b.0, &l.words[b.1[0]][l.block])).collect();
        words.into_values().cloned().collect()
    }

    /// What a way down would leave standing in them, on its own; or why it can't go that way.
    pub fn with(&self, l: &Levels<'_>, down: &Down, ground: Option<&StripGround>) -> Result<RampLine, String> {
        let rows = l.at.len();
        let mut out = Ramps { held: vec![false; rows], line: vec![0; rows], ..Ramps::default() };
        let mut line = RampLine::default();
        for strips in &self.0 {
            stand(l, Side::Pit, down, 0, strips, ground, &mut out, &mut line)?;
        }
        line.pieces = out.held.iter().filter(|h| **h).count();
        Ok(line)
    }
}

/// Two neighbours of a block, one under the other in the table's order and wholly over it by their solids. Seams are judged
/// whole: where they dip, a bench of the lower one up the dip is over a bench of the upper one down it, and rightly under
/// it in the order.
fn upside_down(l: &Levels<'_>, strips: &[Strip], g: &StripGround) -> Option<(usize, usize)> {
    let whole = |leaves: &[usize], r: usize, k: usize| {
        let own = leaves.iter().filter(|&&x| l.at[x][..=k] == l.at[r][..=k]).filter_map(|&x| g.leaves[x]);
        own.map(|x| [x.top, x.floor]).reduce(|a, b| [a[0].max(b[0]), a[1].min(b[1])])
    };
    strips.iter().flat_map(|s| &s.blocks).find_map(|(_, leaves)| {
        leaves.windows(2).map(|w| (w[0], w[1])).find(|&(a, b)| {
            let Some(k) = (l.block + 1..l.levels.len()).find(|&k| l.at[a][k] != l.at[b][k]) else { return false };
            whole(leaves, a, k).zip(whole(leaves, b, k)).is_some_and(|(above, below)| below[1] >= above[0] && below[0] > above[0] + REACHED)
        })
    })
}

/// Marks what a line leaves standing in one pit's strips.
#[allow(clippy::too_many_arguments)]
fn stand(l: &Levels<'_>, side: Side, down: &Down, i: usize, strips: &[Strip], ground: Option<&StripGround>, out: &mut Ramps, line: &mut RampLine) -> Result<(), String> {
    let kept: Vec<&Strip> = strips.iter().filter(|s| s.kept).collect();
    let any = kept[0].blocks[0].1[0];
    let pit = if l.strip == 0 { side.whole().to_string() } else { l.words[any][..l.strip].join(" › ") };
    let blocks: BTreeSet<usize> = kept.iter().flat_map(|s| s.blocks.iter().map(|b| b.0)).collect();
    let word: HashMap<usize, &str> = kept.iter().flat_map(|s| &s.blocks).map(|b| (b.0, l.words[b.1[0]][l.block].as_str())).collect();
    let block = |w: &str| {
        l.place_of(l.block, w).filter(|b| blocks.contains(b)).ok_or_else(|| format!("{pit} has no {} {w}. In order they are {}", l.levels[l.block], few(&blocks.iter().map(|b| word[b]).collect::<Vec<_>>())))
    };
    let (first, last) = (*blocks.first().expect("a strip has blocks"), *blocks.last().expect("a strip has blocks"));
    let from = block(&down.from)?;
    let mut legs: Vec<Leg> = Vec::new();
    match (&down.to, &down.way) {
        (Some(to), _) => {
            let to = block(to)?;
            legs.push(Leg { from, to, up: to >= from });
        }
        (None, Some(way)) => {
            let runs = kept.iter().flat_map(|s| &s.blocks).flat_map(|b| &b.1).find_map(|&r| ground?.way[r]).ok_or_else(|| format!("which way is {} needs the blocks' solids, and {pit} has none in the project: say blocks {} to {}", way.word, down.from, word[&last]))?;
            let with = runs[0] * way.to[0] + runs[1] * way.to[1];
            if with.abs() < 0.38 {
                let (a, b) = if runs[0].abs() > runs[1].abs() { ("east", "west") } else { ("north", "south") };
                return Err(format!("the strips of {pit} don't run {}: say {a} or {b}, or its blocks, like blocks 1 to 7", way.word));
            }
            legs.push(Leg { from, to: if with > 0.0 { last } else { first }, up: with > 0.0 });
        }
        (None, None) => return Err(format!("say its way {0} in {0}, like blocks 1 to 7", side.way())),
    }
    if let Some((from, to)) = &down.back {
        let turn = legs[0];
        let to = block(to)?;
        let from = match from {
            Some(w) => block(w)?,
            None if turn.up => blocks.range(..turn.to).next_back().copied().unwrap_or(turn.to),
            None => blocks.range(turn.to + 1..).next().copied().unwrap_or(turn.to),
        };
        if from != to && (to > from) == turn.up {
            return Err(format!("the way back has to go the other way from blocks {} to {}", down.from, down.to.as_deref().unwrap_or_default()));
        }
        legs.push(Leg { from, to, up: !turn.up });
    }

    let mut cut_all: Vec<(Vec<Vec<bool>>, Option<f64>)> = Vec::with_capacity(kept.len());
    match down.grade {
        Some(grade) => {
            for strip in &kept {
                cut_all.push(by_grade(l, side, strip, &legs, grade, ground)?);
            }
        }
        None => {
            // A bench a block: the pit's benches from the top, and the block the ramp is on at each.
            let benches: BTreeSet<&[usize]> = kept.iter().flat_map(|s| &s.blocks).flat_map(|b| &b.1).map(|&r| &l.at[r][l.block + 1..]).collect();
            let steps: Vec<(usize, bool)> = legs.iter().flat_map(|leg| leg.along(blocks.iter().copied()).into_iter().map(|b| (b, leg.up))).collect();
            if steps.len() < benches.len() {
                let end = *steps.last().expect("a leg has a block");
                let short = benches.len() - steps.len();
                let on = if end.1 { blocks.range(end.0 + 1..).nth(short - 1) } else { blocks.range(..end.0).nth_back(short - 1) };
                let fix = match on {
                    Some(b) => format!("end it at {} {}", l.levels[l.block], word[b]),
                    None => "there aren't enough blocks that way, so turn it back or give it a grade".to_string(),
                };
                let n = steps.len();
                let each = match side {
                    Side::Pit => format!("down {n} bench{}", if n == 1 { "" } else { "es" }),
                    Side::Dump => format!("up {n} lift{}", if n == 1 { "" } else { "s" }),
                };
                return Err(format!("it goes {each} and {pit} has {}: {fix}", benches.len()));
            }
            // How many blocks behind its start the way down there has come, by the block.
            let back = if legs.len() == 1 { legs[0].behind(blocks.iter().copied()) } else { None };
            let behind: HashMap<usize, usize> = back.map(|b| b.along(blocks.iter().copied())).unwrap_or_default().into_iter().zip(0..).collect();
            let at: HashMap<&[usize], (usize, usize, bool)> = benches.into_iter().zip(steps).enumerate().map(|(k, (bench, (v, up)))| (bench, (k, v, up))).collect();
            for strip in &kept {
                let dug = |b: usize, r: usize| {
                    let (k, v, up) = at[&l.at[r][l.block + 1..]];
                    behind.get(&b).map_or(if up { b >= v } else { b <= v }, |&gone| gone >= k)
                };
                let of = |b: &(usize, Vec<usize>)| b.1.iter().map(|&r| dug(b.0, r)).collect::<Vec<bool>>();
                cut_all.push((strip.blocks.iter().map(of).collect(), None));
            }
        }
    }

    for (strip, (cut, turn)) in kept.iter().zip(&cut_all) {
        line.strips += 1;
        let has = |b: usize| strip.blocks.iter().any(|x| x.0 == b);
        // Only the ends the line itself names: a way goes to the end of each strip, wherever that is.
        let named = legs.iter().enumerate().flat_map(|(k, leg)| [Some(leg.from), (k > 0 || down.to.is_some()).then_some(leg.to)]).flatten();
        if named.into_iter().any(|b| !has(b)) {
            line.filled += 1;
        }
        for ((_, leaves), cut) in strip.blocks.iter().zip(cut) {
            for (&r, _) in leaves.iter().zip(cut).filter(|(_, c)| !**c) {
                if !out.held[r] {
                    (out.held[r], out.line[r]) = (true, i as u32);
                }
            }
        }
        let on = || l.words[strip.blocks[0].1[0]][..=l.strip].join(" › ");
        let steep = ground.map(|g| {
            let behind = if legs.len() == 1 { legs[0].behind(strip.blocks.iter().map(|b| b.0)) } else { None };
            let main = steepest(strip, cut, &legs, *turn, g);
            match behind {
                Some(b) => main.or_worse(steepest(strip, cut, &[b], None, g)),
                None => main,
            }
        });
        match steep {
            Some(Steepness::Even { grade, step }) => {
                if line.grade.as_ref().is_none_or(|g| grade > g.0 + 1e-9) {
                    line.grade = Some((grade, on()));
                }
                line.step = Some(line.step.map_or(step, |s: f64| s.max(step)));
            }
            Some(Steepness::DoublesBack { block, past }) => {
                let first = || DoublesBack { strips: 0, on: on(), block: word[&block].into(), past: word[&past].into() };
                line.doubled.get_or_insert_with(first).strips += 1;
            }
            Some(Steepness::Unsaid) | None => {}
        }
    }
    Ok(())
}

/// A block's reach along its strip, all its pieces together.
fn reach(leaves: &[usize], g: &StripGround) -> Option<[f64; 2]> {
    leaves.iter().filter_map(|&r| g.leaves[r]).map(|x| x.along).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

/// The blocks of a leg on a strip, each with how far its near and far ends are from the near end of the first; the nearest
/// block there is where the strip has none on it.
fn distances(strip: &Strip, leg: &Leg, g: &StripGround) -> Vec<(usize, [f64; 2])> {
    let mut on: Vec<usize> = leg.along(strip.blocks.iter().map(|b| b.0));
    if on.is_empty() {
        on.extend(strip.blocks.iter().map(|b| b.0).min_by_key(|b| b.abs_diff(leg.from)));
    }
    let of = |b: usize| strip.blocks.iter().find(|x| x.0 == b).and_then(|x| reach(&x.1, g));
    let Some(start) = on.first().and_then(|&b| of(b)).map(|e| if leg.up { e[0] } else { e[1] }) else { return Vec::new() };
    on.into_iter().filter_map(|b| of(b).map(|e| (b, if leg.up { [e[0] - start, e[1] - start] } else { [start - e[1], start - e[0]] }))).collect()
}

/// What of a strip is dug with it where its ramp goes down at a grade: a yes or no for each block's leaves, and the height
/// it turns back at where it does.
fn by_grade(l: &Levels<'_>, side: Side, strip: &Strip, legs: &[Leg], grade: f64, ground: Option<&StripGround>) -> Result<(Vec<Vec<bool>>, Option<f64>), String> {
    let said = |r: usize, to: usize| l.words[r][..=to].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
    let leaves = || strip.blocks.iter().flat_map(|b| b.1.iter().copied());
    let none = |r: usize| format!("a grade is worked out from the blocks' solids, and {} has none in the project: say the blocks it goes {} instead, like blocks 1 to 7", said(r, l.levels.len() - 1), side.way());
    let g = ground.ok_or_else(|| none(leaves().next().expect("a strip has leaves")))?;
    if let Some(r) = leaves().find(|&r| g.leaves[r].is_none()) {
        return Err(none(r));
    }
    let of = |r: usize| g.leaves[r].expect("just looked");
    let on_strip = said(strip.blocks[0].1[0], l.strip);
    // Each leg's height at the far end of each of its blocks, and where it starts and ends.
    let first = distances(strip, &legs[0], g);
    let start = strip.blocks.iter().find(|b| Some(b.0) == first.first().map(|x| x.0)).map(|b| b.1.iter().map(|&r| of(r).top).fold(f64::NEG_INFINITY, f64::max)).expect("the strip has blocks");
    let mut from = start;
    let mut heights: Vec<(f64, HashMap<usize, f64>, f64)> = Vec::new();
    for (k, leg) in legs.iter().enumerate() {
        let along = if k == 0 { first.clone() } else { distances(strip, leg, g) };
        let at: HashMap<usize, f64> = along.iter().map(|&(b, d)| (b, from - grade * d[1])).collect();
        let end = from - grade * along.last().expect("a leg has a block on every strip").1[1];
        // The strip's own last block of the last leg has to get to its floor.
        if k + 1 == legs.len() {
            let b = along.last().expect("just seen").0;
            let floor = strip.blocks.iter().find(|x| x.0 == b).expect("one of them").1.iter().map(|&r| of(r).floor).fold(f64::INFINITY, f64::min);
            if floor < end - REACHED {
                let (way, end_of) = if side == Side::Pit { ("down", "floor") } else { ("up", "top") };
                return Err(format!("at {} % it's {:.0} m {way} by {} {} of {on_strip}, and the {end_of} there is {:.0} m {way}: make it steeper or longer, or turn it back", percent(grade), start - end, l.levels[l.block], l.words[strip.blocks.iter().find(|x| x.0 == b).expect("one of them").1[0]][l.block], start - floor));
            }
        }
        heights.push((from, at, end));
        from = end;
    }
    // The way down behind its start, from the same place: how high it is at the far end of each block there.
    let near = first.first().and_then(|&(b, _)| strip.blocks.iter().find(|x| x.0 == b)).and_then(|x| reach(&x.1, g)).filter(|_| legs.len() == 1);
    let behind: HashMap<usize, f64> = strip
        .blocks
        .iter()
        .filter(|b| legs[0].at(b.0).is_lt())
        .filter_map(|(b, leaves)| {
            let (near, e) = (near?, reach(leaves, g)?);
            Some((*b, start - grade * if legs[0].up { near[0] - e[0] } else { e[1] - near[1] }))
        })
        .collect();
    let cut = |b: usize, r: usize| {
        let floor = of(r).floor;
        // The first leg gets down to its end, and the way back takes it from there.
        let k = if legs.len() == 2 && floor < heights[0].2 - REACHED { 1 } else { 0 };
        let (from, at, _) = &heights[k];
        match (at.get(&b), legs[k].at(b)) {
            (Some(z), _) => floor >= z - REACHED,
            (None, std::cmp::Ordering::Greater) => true,
            // Before its first block, or on a leg the strip has none of.
            (None, _) => floor >= behind.get(&b).unwrap_or(from) - REACHED && k == 0,
        }
    };
    let cuts = strip
        .blocks
        .iter()
        .map(|(b, leaves)| {
            let mut open = true;
            leaves
                .iter()
                .map(|&r| {
                    // Under what one leg leaves standing nothing is dug first, whatever its solids' floors say.
                    open = cut(*b, r) && (open || legs.len() == 2);
                    open
                })
                .collect()
        })
        .collect();
    Ok((cuts, (legs.len() == 2).then(|| heights[0].2)))
}

/// A share as a percentage, as a planner writes it: `10`, `7.5`.
pub(crate) fn percent(share: f64) -> String {
    let p = (share * 1000.0).round() / 10.0;
    format!("{p}")
}

/// How steep a strip's ramp is.
enum Steepness {
    /// The steepest even grade that gets from the top of it down to each bench by the far end of the block it's dug from,
    /// and the tallest step from one block to the next.
    Even { grade: f64, step: f64 },
    /// A block on the way that's back past the one before it, so how far along the ramp it is says nothing.
    DoublesBack { block: usize, past: usize },
    /// The solids don't say, or it doesn't go down.
    Unsaid,
}

impl Steepness {
    /// The steeper of a ramp's two sides; where one doubles back, that.
    fn or_worse(self, other: Steepness) -> Steepness {
        match (self, other) {
            (Steepness::Even { grade: a, step: s }, Steepness::Even { grade: b, step: t }) => Steepness::Even { grade: a.max(b), step: s.max(t) },
            (back @ Steepness::DoublesBack { .. }, _) | (Steepness::Unsaid | Steepness::Even { .. }, back @ Steepness::DoublesBack { .. }) => back,
            (Steepness::Unsaid, some) | (some, Steepness::Unsaid) => some,
        }
    }
}

fn steepest(strip: &Strip, cut: &[Vec<bool>], legs: &[Leg], turn: Option<f64>, g: &StripGround) -> Steepness {
    let mut start: Option<f64> = None;
    let (mut gone, mut grade, mut step) = (0.0, 0.0f64, 0.0f64);
    let mut last = f64::NAN;
    for (k, leg) in legs.iter().enumerate() {
        let along = distances(strip, leg, g);
        let mut before: Option<(usize, [f64; 2])> = None;
        for &(b, d) in &along {
            // Its far end short of the middle of the one before, or of where the ramp starts: skewed ends never are.
            if let Some((past, _)) = before.filter(|(_, e)| d[1] < (e[0] + e[1]) / 2.0 || d[1] <= 0.0) {
                return Steepness::DoublesBack { block: b, past };
            }
            before = Some((b, d));
            let at = strip.blocks.iter().position(|x| x.0 == b).expect("one of the strip's");
            let (leaves, cut) = (&strip.blocks[at].1, &cut[at]);
            let from = *start.get_or_insert(leaves.iter().filter_map(|&r| g.leaves[r]).map(|x| x.top).fold(f64::NEG_INFINITY, f64::max));
            if last.is_nan() {
                last = from;
            }
            // On the first of two legs, only what's dug from the top down: the way back digs lower under what it leaves.
            let lead = cut.iter().take_while(|c| **c).count();
            let above = |i: usize| turn.is_none_or(|z| g.leaves[leaves[i]].is_none_or(|x| x.floor >= z - REACHED));
            let gets = |i: usize| if k + 1 < legs.len() { i < lead && above(i) } else { cut[i] };
            let floor = (0..leaves.len()).filter(|&i| gets(i)).filter_map(|i| g.leaves[leaves[i]]).map(|x| x.floor).fold(f64::INFINITY, f64::min);
            if floor.is_finite() {
                grade = grade.max((from - floor) / (gone + d[1]).max(1e-9));
                step = step.max(last - floor);
                last = floor;
            }
            if cut.iter().all(|c| *c) && k + 1 == legs.len() {
                break;
            }
        }
        let Some(end) = along.last() else { return Steepness::Unsaid };
        gone += end.1[1];
    }
    if step > 0.0 && grade.is_finite() { Steepness::Even { grade, step } } else { Steepness::Unsaid }
}

/// A pit's strips as the way out reads them.
fn stacks(l: &Levels<'_>, strips: &[Strip], held: &[bool], ground: Option<&StripGround>, grade: f64) -> Vec<Vec<Stack>> {
    let below = |r: usize| &l.at[r][l.block + 1..];
    let places: BTreeSet<&[usize]> = strips.iter().flat_map(|s| &s.blocks).flat_map(|b| &b.1).map(|&r| below(r)).collect();
    let place: HashMap<&[usize], i32> = places.into_iter().enumerate().map(|(i, p)| (p, i as i32)).collect();
    strips
        .iter()
        .map(|s| {
            // How far down each block is dug with its strip, by the pit's places: from the top down, and at the lowest.
            let last = |some: &mut dyn Iterator<Item = &usize>| some.map(|&r| place[below(r)]).max().unwrap_or(-1);
            let deep: Vec<[i32; 2]> = s.blocks.iter().map(|b| [last(&mut b.1.iter().take_while(|&&r| !held[r])), last(&mut b.1.iter().filter(|&&r| !held[r]))]).collect();
            s.blocks
                .iter()
                .enumerate()
                .map(|(i, (b, leaves))| {
                    let step = deep.get(i + 1).map_or(1, |d| (d[0] - deep[i][0]).abs().max((d[1] - deep[i][1]).abs()).max(1));
                    let of = |r: usize| ground.and_then(|g| g.leaves[r]);
                    let floors = std::iter::once(of(leaves[0]).map_or(f64::NAN, |x| x.top)).chain(leaves.iter().map(|&r| of(r).map_or(f64::NAN, |x| x.floor))).collect();
                    let climb = ground.and_then(|g| reach(leaves, g)).map_or(0.0, |x| grade * (x[1] - x[0]));
                    Stack { block: *b, leaves: leaves.iter().map(|&r| r as u32).collect(), place: leaves.iter().map(|&r| place[below(r)]).collect(), step, floors, climb }
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_down_reads_by_blocks_by_a_switchback_and_by_a_grade() {
        let d = Down::read("blocks 1 to 7").unwrap();
        assert_eq!((d.from.as_str(), d.to.as_deref(), d.back.clone(), d.grade), ("1", Some("7"), None, None));
        let d = Down::read("Blocks 5 to 2, then back 3 to 5").unwrap();
        assert_eq!(d.back, Some((Some("3".into()), "5".into())));
        assert_eq!(Down::read("blocks 5 to 2, then back to 5").unwrap().back, Some((None, "5".into())));
        let d = Down::read("from block B1 north-east, at 7.5 %").unwrap();
        assert_eq!((d.from.as_str(), d.to.clone(), d.grade), ("B1", None, Some(0.075)));
        assert_eq!(d.way.unwrap().word, "north-east");
        assert_eq!(Down::read("from block 1 to 9, at 10%").unwrap().to.as_deref(), Some("9"));
    }

    #[test]
    fn a_way_down_that_doesnt_read_says_what_to_write() {
        let bad = |t: &str| Down::read(t).unwrap_err();
        assert!(bad("").contains("like blocks 1 to 7"));
        assert!(bad("blocks 1").contains("isn't two blocks"));
        assert!(bad("from block 1 up, at 10 %").contains("isn't a way: north"));
        assert!(bad("from block 1 east").contains("needs its grade"));
        assert!(bad("blocks 1 to 7, at ten").contains("isn't a grade"));
        assert!(bad("blocks 1 to 7, at 80 %").contains("isn't one a truck goes up"));
        assert!(bad("from block 1 east, then back 3 to 1, at 10 %").contains("say the blocks of its first leg"));
        assert!(bad("blocks 1 to 7, sideways").contains("isn't part of a way down"));
    }
}
