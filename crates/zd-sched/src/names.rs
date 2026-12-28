//! Shared names (decision 0134, decision 10): one name for the same bench, seam, strip or pit where the table's own words
//! for it differ from place to place, `Upper` for North's U and South's VU1 and VU2. A part of the scenario, as its
//! groups are, and read by its dependencies.
//!
//! The Names table has a row a place: `name` and `where`, the leaves it stands for as filter words (`pit: South; seam:
//! VU1-VU2`). A name's rows add up. What it names is the lowest level its `where` names, the same on each of its rows, so
//! a name can change part way through a pit (`pit: South; strip: S40-S60; seam: K1`). A leaf two names of a level take is
//! the later row's. A row that takes every word of its level by a column of the table (`seam: *; Common seam: Upper`) is
//! read before the rest, so a place typed for a name wins over the column wherever its row is.
//!
//! The names of a level in the table's order, top row first, are the deposit's order: where a block hasn't the seam a
//! dependency names, it says which of the block's own are above it and which below ([`Levels::stand_in`]).

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};

use zd_core::leaves::rows_fitting;
use zd_core::{AttrValue, Table, list_fits};

use crate::inputs::words_or_empty;

/// The columns a new Names table is made with.
pub const COLUMNS: [&str; 2] = ["name", "where"];

/// Words a line of dependencies reads as its own, so none can be a shared name.
const RESERVED: [&str; 9] = ["same", "before", "after", "pit", "strip", "block", "group", "bench", "seam"];

/// A row of the Names table.
#[derive(Debug, Clone, PartialEq)]
pub struct NameRow {
    /// Its row, from 1.
    pub row: usize,
    pub name: String,
    pub when: BTreeMap<String, String>,
}

/// Why a word can't be a shared name; none where it can.
pub fn shared_name_refused(name: &str) -> Option<String> {
    let n = name.trim();
    let low = n.to_ascii_lowercase();
    if n.is_empty() {
        return Some("give it a name".into());
    }
    if n.contains([',', '/', ';', ':', '>', '<', '*', '#']) || n.contains(" - ") || n.starts_with(['+', '-', '!']) {
        return Some(format!("{n:?} can't be a name: a dependency reads , / ; : > < * # \" - \" and a + - or ! in front as its own"));
    }
    if RESERVED.contains(&low.as_str()) || low.starts_with("to ") {
        return Some(format!("{n:?} can't be a name: a dependency reads it as its own word"));
    }
    if n.parse::<f64>().is_ok() {
        return Some(format!("{n:?} can't be a name: it reads as a number"));
    }
    None
}

/// The Names table read, empty rows passed over; a row with no name, or a name with no place, is refused.
pub fn name_rows_from_table(table: &Table) -> Result<Vec<NameRow>, String> {
    name_rows_each(table).into_iter().map(|r| r.map_err(|(row, e)| format!("names row {row}: {e}"))).collect()
}

/// Each row of the Names table that isn't empty, read by itself: one that can't be with its row, from 1, and why.
pub fn name_rows_each(table: &Table) -> Vec<Result<NameRow, (usize, String)>> {
    let (names, places) = (words_or_empty(table, "name"), words_or_empty(table, "where"));
    let read = |name: &String, place: &str| -> Result<BTreeMap<String, String>, String> {
        if let Some(why) = shared_name_refused(name) {
            return Err(why);
        }
        let when = zd_core::filter_from_words(place).map_err(|e| format!("where: {e}"))?;
        if when.is_empty() {
            return Err(format!("say where {name} is, like pit: South; seam: VU1-VU2"));
        }
        Ok(when)
    };
    let rows = names.iter().zip(&places).enumerate().filter(|(_, (name, place))| !name.is_empty() || !place.is_empty());
    rows.map(|(r, (name, place))| read(name, place).map(|when| NameRow { row: r + 1, name: name.clone(), when }).map_err(|e| (r + 1, e))).collect()
}

/// A shared name worked out on the table.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedName {
    pub name: String,
    /// The level it names.
    pub level: usize,
    /// Its first row, from 1.
    pub row: usize,
    pub leaves: usize,
}

/// The shared names on a table: each, in the table's order, and the one each leaf has at each level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    pub list: Vec<SharedName>,
    /// A level's names a leaf each, by their place in `list`; empty for a level with none.
    of: Vec<Vec<Option<u32>>>,
}

/// The table's levels as the rules read them: each leaf's words and their places, and the shared names.
pub(crate) struct Levels<'a> {
    pub table: &'a Table,
    pub levels: &'a [String],
    pub strip: usize,
    pub block: usize,
    /// Each leaf's word at each level, a row a leaf.
    pub words: &'a [Vec<String>],
    /// Each level's words in the table's order.
    pub place: &'a [BTreeMap<String, usize>],
    /// Each leaf's place at each level.
    pub at: &'a [Vec<usize>],
    pub names: Names,
    /// Each level's words pit by pit: worked out when first asked for.
    in_pits: Vec<OnceCell<InPits>>,
}

/// A level's words pit by pit. A pit is its leaves' places at the levels above the strip.
#[derive(Default)]
struct InPits {
    /// The shared name of each word a pit has: none where it has none or several.
    word: HashMap<(Vec<usize>, usize), Option<u32>>,
    /// The first and last place, in the table's order, of each shared name's words in a pit.
    name: HashMap<(Vec<usize>, u32), (usize, usize)>,
    /// The shared name of each word wherever it has one: none where it has several.
    anywhere: HashMap<usize, Option<u32>>,
}

/// What a dependency names at a level below the block, to be found in each block.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Horizon {
    pub level: usize,
    pub word: String,
    /// The shared name it is, by its place in the list.
    name: Option<u32>,
    /// The table's own word it is, by its place in the table's order.
    place: Option<usize>,
}

/// Which way to look where a block hasn't what's named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stand {
    /// The next one up: for what has to be finished.
    Up,
    /// The next one down: for what has to wait.
    Down,
}

/// What a block has for a horizon.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Found {
    /// Its leaves there, some of those given.
    pub leaves: Vec<usize>,
    /// Another stands for it: the block hasn't the one named.
    pub filled: bool,
    /// The deposit's order says nothing of this block: none of its leaves has a shared name.
    pub unplaced: bool,
}

/// Two words of a level with a dash between, `U-L`, as their places in the level's order, the upper first. None where
/// either isn't one of its words.
pub(crate) fn ends_of(item: &str, is: impl Fn(&str) -> bool) -> Option<(&str, &str)> {
    item.match_indices('-').map(|(i, _)| (item[..i].trim(), item[i + 1..].trim())).find(|(a, b)| is(a) && is(b))
}

impl<'a> Levels<'a> {
    pub fn new(table: &'a Table, levels: &'a [String], (strip, block): (usize, usize), words: &'a [Vec<String>], place: &'a [BTreeMap<String, usize>], at: &'a [Vec<usize>]) -> Levels<'a> {
        Levels { table, levels, strip, block, words, place, at, names: Names::default(), in_pits: levels.iter().map(|_| OnceCell::new()).collect() }
    }

    fn rows(&self) -> usize {
        self.at.len()
    }

    /// A level by name, case aside.
    pub fn level(&self, name: &str) -> Option<usize> {
        self.levels.iter().position(|l| l.eq_ignore_ascii_case(name.trim()))
    }

    /// A word's place at a level, case aside.
    pub fn place_of(&self, k: usize, word: &str) -> Option<usize> {
        self.place[k].get(word).copied().or_else(|| self.place[k].iter().find(|(w, _)| w.eq_ignore_ascii_case(word)).map(|(_, &p)| p))
    }

    /// The shared name a word is at a level.
    pub fn name_at(&self, k: usize, word: &str) -> Option<u32> {
        self.names.list.iter().position(|n| n.level == k && n.name.eq_ignore_ascii_case(word.trim())).map(|i| i as u32)
    }

    /// The shared name a leaf has at a level, by its place in the list.
    pub fn name_of(&self, k: usize, r: usize) -> Option<u32> {
        self.names.name_of(k, r)
    }

    /// Whether each of a level's own words fits an item of a filter's list: as every filter reads it, or between the two
    /// ends of a range in the level's order (`U-L`).
    pub fn words_fitting(&self, k: usize, item: &str) -> Vec<bool> {
        let between = ends_of(item, |w| self.place_of(k, w).is_some()).map(|(a, b)| (self.place_of(k, a).expect("one of its words"), self.place_of(k, b).expect("one of its words")));
        let own = self.place_of(k, item);
        let mut fits = vec![false; self.place[k].len()];
        for (w, &p) in &self.place[k] {
            fits[p] = own == Some(p) || list_fits(item, Some(&AttrValue::Text(w.clone()))) || own.is_none() && between.is_some_and(|(a, b)| a.min(b) <= p && p <= a.max(b));
        }
        fits
    }

    /// The leaves a list of a level keeps, a shared name standing for its places. `!` leaves out, as in every filter.
    pub fn level_keeps(&self, k: usize, list: &str) -> Vec<bool> {
        let items: Vec<&str> = list.split(',').map(str::trim).filter(|i| !i.is_empty()).collect();
        let (not, may): (Vec<&str>, Vec<&str>) = items.into_iter().partition(|i| i.starts_with('!'));
        let mut keep = vec![may.is_empty() || may.contains(&"*"); self.rows()];
        let mut put = |item: &str, to: bool| {
            if let Some(n) = self.name_at(k, item) {
                (0..self.rows()).filter(|&r| self.name_of(k, r) == Some(n)).for_each(|r| keep[r] = to);
            } else {
                let fits = self.words_fitting(k, item);
                (0..self.rows()).filter(|&r| fits[self.at[r][k]]).for_each(|r| keep[r] = to);
            }
        };
        may.iter().filter(|i| **i != "*").for_each(|i| put(i, true));
        not.iter().map(|i| i[1..].trim()).filter(|i| !i.is_empty()).for_each(|i| put(i, false));
        keep
    }

    /// The leaves filter words keep, a level's list read with the shared names; a name the table hasn't is its caller's
    /// to refuse.
    pub fn keeps(&self, when: &BTreeMap<String, String>) -> Vec<bool> {
        if when.is_empty() {
            return vec![true; self.rows()];
        }
        // Only a list with a shared name or a range in the level's order needs more than the table's own filter.
        let more = |k: usize, list: &str| {
            list.split(',').map(|i| i.trim().trim_start_matches('!').trim()).any(|i| self.name_at(k, i).is_some() || self.place_of(k, i).is_none() && ends_of(i, |w| self.place_of(k, w).is_some()).is_some())
        };
        let (own, plain): (Vec<_>, Vec<_>) = when.iter().partition(|(key, list)| self.level(key).is_some_and(|k| more(k, list)));
        let plain: BTreeMap<String, String> = plain.into_iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut keep = vec![plain.is_empty(); self.rows()];
        if !plain.is_empty() {
            rows_fitting(self.table, &plain).into_iter().for_each(|r| keep[r] = true);
        }
        for (key, list) in own {
            let fits = self.level_keeps(self.level(key).expect("a level"), list);
            keep.iter_mut().zip(fits).for_each(|(k, f)| *k &= f);
        }
        keep
    }

    /// Whether a row takes its level by a column of the table: every word of it, with something else said.
    fn by_a_column(&self, row: &NameRow) -> bool {
        let level = row.when.iter().filter_map(|(key, list)| Some((self.level(key)?, list))).max_by_key(|(k, _)| *k);
        level.is_some_and(|(_, list)| list.trim() == "*") && row.when.keys().any(|key| self.level(key).is_none())
    }

    /// The shared names of these rows, put on: refused where one names no level, two levels, no leaf, or a word some
    /// other leaf of its level has as its own.
    pub fn with_names(mut self, rows: &[NameRow]) -> Result<Levels<'a>, String> {
        self.names = self.names_of(rows).map_err(|(row, e)| format!("names row {row}: {e}"))?;
        Ok(self)
    }

    /// The shared names of these rows; why they can't be, with the row it's on.
    pub fn names_of(&self, rows: &[NameRow]) -> Result<Names, (usize, String)> {
        let mut names = Names { list: Vec::new(), of: vec![Vec::new(); self.levels.len()] };
        // Each row's leaves, put on once every row is read: a column's first, then the places typed.
        let mut takes: Vec<(bool, usize, usize, Vec<usize>)> = Vec::with_capacity(rows.len());
        for row in rows {
            let say = |e: String| (row.row, e);
            if let Some(key) = row.when.keys().find(|k| !k.eq_ignore_ascii_case("range") && !self.table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k))) {
                return Err(say(format!("where names {key}, which the table hasn't")));
            }
            let level = row.when.keys().filter_map(|key| self.level(key)).max().ok_or_else(|| say(format!("where names no level, so what {} is can't be told: {}", row.name, self.levels.join(", "))))?;
            let leaves: Vec<usize> = self.keeps(&row.when).iter().enumerate().filter(|(_, k)| **k).map(|(r, _)| r).collect();
            if leaves.is_empty() {
                return Err(say(format!("no leaf is where {} is said to be", row.name)));
            }
            let i = match names.list.iter().position(|n| n.name.eq_ignore_ascii_case(&row.name)) {
                Some(i) if names.list[i].level != level => {
                    return Err(say(format!("{} is a {} here and a {} on row {}: give one of them another name", row.name, self.levels[level], self.levels[names.list[i].level], names.list[i].row)));
                }
                Some(i) => i,
                None => {
                    names.list.push(SharedName { name: row.name.clone(), level, row: row.row, leaves: 0 });
                    names.list.len() - 1
                }
            };
            takes.push((!self.by_a_column(row), i, level, leaves));
        }
        takes.sort_by_key(|t| t.0);
        for (_, i, level, leaves) in takes {
            if names.of[level].is_empty() {
                names.of[level] = vec![None; self.rows()];
            }
            leaves.into_iter().for_each(|r| names.of[level][r] = Some(i as u32));
        }
        for (i, n) in names.list.iter_mut().enumerate() {
            let of = &names.of[n.level];
            n.leaves = of.iter().filter(|x| **x == Some(i as u32)).count();
            if let Some(p) = self.place_of(n.level, &n.name)
                && let Some(r) = (0..self.at.len()).find(|&r| self.at[r][n.level] == p && of[r] != Some(i as u32))
            {
                let on = self.words[r][..=n.level].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
                return Err((n.row, format!("{on} is a {} of its own called {}, and isn't one of this name's places: give the shared name another word", self.levels[n.level], n.name)));
            }
        }
        Ok(names)
    }

    /// The horizon a word names at a level below the block; none where neither the names nor the table have it.
    pub fn horizon(&self, k: usize, word: &str) -> Option<Horizon> {
        let (name, place) = (self.name_at(k, word), self.place_of(k, word.trim()));
        (name.is_some() || place.is_some()).then(|| Horizon { level: k, word: word.trim().to_string(), name, place })
    }

    fn in_pits(&self, k: usize) -> &InPits {
        self.in_pits[k].get_or_init(|| {
            let mut out = InPits::default();
            for r in 0..self.rows() {
                let (pit, p, name) = (self.at[r][..self.strip].to_vec(), self.at[r][k], self.name_of(k, r));
                if let Some(n) = name {
                    out.name.entry((pit.clone(), n)).and_modify(|x| *x = (x.0.min(p), x.1.max(p))).or_insert((p, p));
                    out.anywhere.entry(p).and_modify(|x| *x = x.filter(|&x| x == n)).or_insert(Some(n));
                }
                out.word.entry((pit, p)).and_modify(|x| *x = if *x == name { *x } else { None }).or_insert(name);
            }
            out
        })
    }

    /// Where a block's leaves are in the deposit, by its shared names: a leaf with a name at its name's place, one with
    /// none just under what's above it in the block. None where none has a name.
    fn in_deposit(&self, k: usize, leaves: &[usize]) -> Option<Vec<(i64, usize)>> {
        let mut last: (i64, usize) = (-1, 0);
        let mut word = usize::MAX;
        let mut any = false;
        let out = leaves
            .iter()
            .map(|&r| {
                match self.name_of(k, r) {
                    Some(n) => (last, any) = ((n as i64, 0), true),
                    None if word != self.at[r][k] => last.1 += 1,
                    None => {}
                }
                word = self.at[r][k];
                last
            })
            .collect();
        any.then_some(out)
    }

    /// What a block has for a horizon, of `leaves`, its own from the top down: the one named, else the next one that way
    /// there is. What's above and below is by the table's own order where the block's pit has the one named somewhere;
    /// else by the names' order, where it has a name and the block any; else by the table's own order again.
    pub fn stand_in(&self, h: &Horizon, leaves: &[usize], stand: Stand) -> Found {
        let Some(&first) = leaves.first() else { return Found::default() };
        let own: Vec<usize> = leaves.iter().copied().filter(|&r| if h.name.is_some() { self.name_of(h.level, r) == h.name } else { Some(self.at[r][h.level]) == h.place }).collect();
        if !own.is_empty() {
            return Found { leaves: own, ..Found::default() };
        }
        let mut name = h.name;
        // The places the one named takes in the pit, first and last.
        let mut here = None;
        if self.names.of.get(h.level).is_some_and(|of| !of.is_empty()) {
            let (pits, pit) = (self.in_pits(h.level), self.at[first][..self.strip].to_vec());
            if h.name.is_none()
                && let Some(p) = h.place
            {
                let word = pits.word.get(&(pit.clone(), p));
                here = word.map(|_| (p, p));
                name = word.copied().unwrap_or_else(|| pits.anywhere.get(&p).copied().flatten());
            }
            here = here.or_else(|| name.and_then(|n| pits.name.get(&(pit, n)).copied()));
        }
        let by_table = || leaves.iter().map(|&r| (self.at[r][h.level] as i64, 0)).collect::<Vec<_>>();
        let (seats, from, to) = match (here, name.and_then(|n| Some((n, self.in_deposit(h.level, leaves)?))), h.place) {
            (Some((a, b)), ..) => (by_table(), (a as i64, 0), (b as i64, 0)),
            (None, Some((n, seats)), _) => {
                let at = (n as i64, 0);
                // The one named by its table's word may be here under its name.
                let same: Vec<usize> = leaves.iter().zip(&seats).filter(|(_, s)| **s == at).map(|(&r, _)| r).collect();
                if !same.is_empty() {
                    return Found { leaves: same, ..Found::default() };
                }
                (seats, at, at)
            }
            (None, None, Some(p)) => (by_table(), (p as i64, 0), (p as i64, 0)),
            (None, None, None) => return Found { unplaced: true, ..Found::default() },
        };
        let next = match stand {
            Stand::Up => seats.iter().copied().filter(|s| *s < to).max(),
            Stand::Down => seats.iter().copied().filter(|s| *s > from).min(),
        };
        next.map_or_else(Found::default, |at| Found { leaves: leaves.iter().zip(&seats).filter(|(_, s)| **s == at).map(|(&r, _)| r).collect(), filled: true, unplaced: false })
    }

    /// Shared names above one another on the Names table and the other way round in a block, the first of each pair said:
    /// `Lower is above Upper in North › 1 › B2`. Only the levels below the block are stacked.
    pub fn out_of_order(&self, order_rows: &[usize]) -> Vec<String> {
        let mut said: Vec<((u32, u32), String)> = Vec::new();
        for k in self.block + 1..self.levels.len() {
            if self.names.of.get(k).is_none_or(Vec::is_empty) {
                continue;
            }
            let mut above: Option<(usize, u32)> = None;
            for &r in order_rows {
                let Some(n) = self.name_of(k, r) else { continue };
                if let Some((q, m)) = above
                    && self.at[q][..=self.block] == self.at[r][..=self.block]
                    && m > n
                    && !said.iter().any(|(pair, _)| *pair == (m, n))
                {
                    let on = self.words[r][..=self.block].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
                    said.push(((m, n), format!("{} is above {} in {on}", self.names.list[m as usize].name, self.names.list[n as usize].name)));
                }
                above = Some((r, n));
            }
        }
        said.into_iter().map(|(_, s)| s).collect()
    }
}

impl Names {
    /// The shared name a leaf has at a level, by its place in the list.
    pub fn name_of(&self, k: usize, r: usize) -> Option<u32> {
        self.of.get(k).and_then(|of| of.get(r).copied().flatten())
    }

    /// For the check: `5 names: Upper on 1,200 leaves, …`.
    pub fn said(&self) -> String {
        let each: Vec<String> = self.list.iter().take(8).map(|n| format!("{} on {} lea{}", n.name, crate::setup::amount(n.leaves as f64), if n.leaves == 1 { "f" } else { "ves" })).collect();
        let more = self.list.len().saturating_sub(each.len());
        format!("{} name{}: {}{}", self.list.len(), if self.list.len() == 1 { "" } else { "s" }, each.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
    }
}
