//! Rolling ramps up the dumps (decision 0142, RR5): the pit's ramp turned over.
//!
//! A row of the releases with its name in `ramp` and its way in `up`, written as the pit's is: `blocks 1 to 7`, a lift a
//! block; `blocks 5 to 2, then back 3 to 5`; `from block 1 east, at 10 %`. `dump` keeps it to dumps and strips. Each strip
//! is filled a lift higher at each block, and the room that leaves over the ramp opens once the next strip, in the dumps
//! table's order, is filled as far as it is to the same lift. The last strip's stays open, and what it would hold with it.
//!
//! The room over a ramp goes by its ramp alone: a release that waits for a dump to be full leaves it out, or two strips
//! would wait for each other.

use std::collections::BTreeMap;

use zd_core::Table;

use super::{Dumps, Fill, Gate, fitting};
use crate::deps::Order;
use crate::inputs::words_or_empty;
use crate::names::Levels;
use crate::ramps::{Asked, Down, Ramps, Side, StripGround, percent, work_out};
use crate::setup::amount;
use crate::tasks::Placed;
use crate::way_out::no_way_out;

/// The cells of a releases row that say what a dump waits for, which a ramp's row has no use for.
const WAITS: [&str; 5] = ["after", "process", "after dump", "lag", "from"];

impl Down {
    /// The way up a dump, read as the way down a pit is.
    pub fn read_up(text: &str) -> Result<Down, String> {
        Down::read(text).map_err(|e| e.replace("the blocks it goes down", "the blocks it goes up").replace("isn't a way down", "isn't a way up").replace("part of a way down", "part of a way up"))
    }
}

/// The strip, block and lift levels a ramp goes by, where a dumps table has them.
fn ramp_levels(levels: &[String]) -> Option<[usize; 3]> {
    super::lift_level(levels).filter(|&k| k >= 2).map(|k| [k - 2, k - 1, k])
}

/// A way up that fits a dumps table: from its first block, a lift a block. None where it hasn't the levels or the blocks.
pub fn ramp_that_fits(dumps: &Table) -> Option<String> {
    let levels = dumps.level_names();
    let [_, block, lift] = ramp_levels(&levels)?;
    let words = dumps.level_words();
    let in_order = |k: usize| {
        let mut w: Vec<&str> = words[k].iter().map(String::as_str).filter(|w| !w.is_empty()).collect();
        w.sort_by(|a, b| dumps.level_order(&levels[k], a, b));
        w.dedup();
        w
    };
    let (blocks, lifts) = (in_order(block), in_order(lift).len());
    Some(format!("blocks {} to {}", blocks.first()?, blocks.get(lifts.checked_sub(1)?)?))
}

impl Dumps {
    /// Works out the ramps of a releases table: the room each leaves open, and what that waits for. `ground` is where the dump
    /// blocks' solids are along their strips.
    pub(super) fn roll_ramps(&mut self, releases: &Table, dumps: &Table, ground: Option<&StripGround>) -> Result<(), String> {
        let [names, ways, places] = ["ramp", "up", "dump"].map(|n| words_or_empty(releases, n));
        let rows: Vec<usize> = (0..releases.rows()).filter(|&r| !names[r].is_empty() || !ways[r].is_empty()).collect();
        if rows.is_empty() {
            return Ok(());
        }
        let said = |r: usize| format!("releases row {}", r + 1);
        let waits = WAITS.map(|n| words_or_empty(releases, n));
        let mut downs: Vec<Down> = Vec::with_capacity(rows.len());
        for &r in &rows {
            let what = said(r);
            if names[r].is_empty() {
                return Err(format!("{what} has a ramp's way up and no name: name it in ramp"));
            }
            if ways[r].is_empty() {
                return Err(format!("{what}: ramp {}: say its way up in up, like blocks 1 to 7", names[r]));
            }
            if let Some(k) = (0..WAITS.len()).find(|&k| !waits[k][r].is_empty()) {
                return Err(format!("{what}: {} is a ramp, so it goes by its strips alone: put its {} on a row of its own", names[r], WAITS[k]));
            }
            downs.push(Down::read_up(&ways[r]).map_err(|e| format!("{what}: ramp {}: {e}", names[r]))?);
        }
        let Some([strip, block, _]) = ramp_levels(&self.levels) else {
            let why = "a ramp goes up a lift at a time along a strip's blocks, so the dumps table needs a strip, a block and a lift level, in that order";
            return Err(format!("{}: {why}. It has {}", said(rows[0]), self.levels.join(" › ")));
        };
        let placed = Placed::of(dumps, &self.levels);
        let l = Levels::new(dumps, &self.levels, (strip, block), &placed.words, &placed.place, &placed.at);
        let n = self.words.len();
        let has_room: Vec<bool> = self.room.iter().map(|&x| x > 0.0).collect();
        let mut order_rows: Vec<usize> = (0..n).collect();
        order_rows.sort_by(|&a, &b| placed.at[a].cmp(&placed.at[b]).then(a.cmp(&b)));

        let mut asked: Vec<Asked<'_>> = Vec::with_capacity(rows.len());
        for (&r, way) in rows.iter().zip(&downs) {
            let what = format!("{}: ramp {}: dump", said(r), names[r]);
            let when = zd_core::filter_from_words(&places[r]).map_err(|e| format!("{what} {e}"))?;
            let fits = |when: &BTreeMap<String, String>| -> Result<Vec<bool>, String> {
                let mut keep = vec![false; n];
                fitting(dumps, when, &what)?.into_iter().for_each(|b| keep[b] = true);
                Ok(keep)
            };
            // The strips after the last one it's kept to are the dump's own, so its dumps are by all its words but the strips'.
            let whole: BTreeMap<String, String> = when.iter().filter(|(k, _)| !k.eq_ignore_ascii_case(&self.levels[strip])).map(|(k, v)| (k.clone(), v.clone())).collect();
            if let Some(k) = whole.keys().find(|k| self.levels[block..].iter().any(|l| l.eq_ignore_ascii_case(k))) {
                return Err(format!("{}: ramp {}: a rolling ramp is for whole strips: name dumps and strips in dump, not a {}", said(r), names[r], k.to_lowercase()));
            }
            asked.push(Asked { rule: r + 1, name: &names[r], way: Some(way), side: Side::Dump, pits: fits(&whole)?, keep: fits(&when)?, within: vec![String::new(); n], order: &Order::Forward });
        }
        let over = ground.map(StripGround::turned_over);
        let (ramps, rolls) = work_out(&l, &asked, &has_room, &order_rows, over.as_ref()).map_err(|(row, e)| format!("releases row {row}: ramp {}: {e}", names[row - 1]))?;
        for w in rolls {
            let of = |rows: Vec<usize>| rows.into_iter().map(|b| b as u32).collect::<Vec<u32>>();
            self.add_gate(Gate { tasks: Vec::new(), blocks: of(w.from), lag: 0.0, row: Some(w.rule) }, of(w.to));
        }
        self.ramps = ramps;
        Ok(())
    }

    /// The ramps up the dumps, their lifts from the bottom as a pit's benches are from the top and their heights turned over.
    pub fn ramps(&self) -> &Ramps {
        &self.ramps
    }

    /// The releases row of the ramp a dump block is left open over, and its name; none for one that isn't.
    pub fn ramp_over(&self, b: usize) -> Option<(usize, &str)> {
        let line = self.ramps.holds(b).then(|| &self.ramps.lines[self.ramps.line[b] as usize])?;
        Some((line.rule, &line.name))
    }

    /// The cubes a dump block may ever hold: none over a ramp that stays.
    pub(super) fn holds_ever(&self, b: usize) -> f64 {
        if self.ramps.keeps(b) { 0.0 } else { self.room[b] }
    }

    /// The cubes of room over the ramps that stay.
    pub fn over_ramps(&self) -> f64 {
        (0..self.room.len()).filter(|&b| self.ramps.keeps(b)).map(|b| self.room[b]).sum()
    }

    /// The dump blocks loads were tipped in with no way up to them for trucks, along a strip or up a ramp, the first tipped
    /// first. Only dumps with a ramp are looked at.
    pub fn no_way_up(&self, fills: &[Fill]) -> Vec<usize> {
        let times: Vec<_> = fills.iter().map(|f| f.first.map(|from| [from, f.full.unwrap_or(f64::INFINITY)])).collect();
        no_way_out(&self.ramps, &times)
    }

    /// What [`Dumps::no_way_up`] came to, in a sentence.
    pub fn no_way_up_said(&self, stuck: &[usize]) -> String {
        const SHOWN: usize = 5;
        if stuck.is_empty() {
            return "every dump block tipped in had a way up.".into();
        }
        let mut first: Vec<String> = stuck.iter().take(SHOWN).map(|&b| self.block_words(b)).collect();
        if stuck.len() > SHOWN {
            first.push(format!("{} more", amount((stuck.len() - SHOWN) as f64)));
        }
        format!("{} dump block{} tipped in with no way up for trucks along the strips or up a ramp: {}.{}", amount(stuck.len() as f64), if stuck.len() == 1 { " was" } else { "s were" }, crate::setup::and(&first), self.level_hint())
    }

    /// Neighbours more than a lift apart are what leaves a truck stuck, and the release that keeps them level.
    fn level_hint(&self) -> String {
        let Some([strip, _, lift]) = ramp_levels(&self.levels).map(|l| l.map(|k| self.levels[k].to_lowercase())) else { return String::new() };
        format!(" Blocks side by side more than a {lift} apart do that: a release with after dump {strip}: same; {lift}: -1 fills each {strip} a {lift} at a time.")
    }

    /// For the check: a sentence a ramp, then the room the last ones keep open and what the releases leave out.
    pub(super) fn ramps_said(&self) -> Vec<String> {
        let count = |n: usize, one: &str| format!("{} {one}{}", amount(n as f64), if n == 1 { "" } else { "s" });
        let mut out: Vec<String> = Vec::new();
        for l in &self.ramps.lines {
            let mut s = format!("Ramp {}: {} left open over it in {}", l.name, count(l.pieces, "dump block"), count(l.strips, "strip"));
            if let Some((grade, on)) = &l.grade {
                s.push_str(&format!(", {} % at its steepest, on {on}", percent(*grade)));
            }
            if let Some(step) = l.step {
                s.push_str(&format!(", its tallest step {} m", (step * 10.0).round() / 10.0));
            }
            if l.filled > 0 {
                s.push_str(&format!("; {} without a block it names, so the nearest stands for it", count(l.filled, "strip")));
            }
            if let Some(d) = &l.doubled {
                s.push_str(&format!("; {}", d.said()));
            }
            out.push(format!("{s}."));
        }
        let lost = self.over_ramps();
        if lost > 0.0 {
            out.push(format!("Over the last ramps {} m³ of room stays open, with no strip after them to bury them.", amount(lost)));
        }
        if self.ramps_left_out > 0 {
            out.push(format!("Room over a ramp goes by its ramp alone, so the other releases leave out {}.", count(self.ramps_left_out, "dump block")));
        }
        out
    }
}
