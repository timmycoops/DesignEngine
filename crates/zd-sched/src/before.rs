//! Dependencies written as one place before another (decision 0134): everything in the first place finished before
//! anything in the second starts. This finds the leaves of the two places a row's `from` and `to` name, pair by pair, and
//! then the fewest links that hold one place's tasks behind the other's.
//!
//! The places are filter words, `pit: North; strip: 1; seam: Upper`, a level's shared names among them, and four words of
//! their own:
//! - `strip: +1` in `to`: the next strip there is, from each strip of the first place; `-1` the one before. Strips are
//!   counted in their pit's own order, so with no strip 4 the next after 3 is 5, and between pits the fourth strip of one
//!   goes with the fourth of the other.
//! - `same` in `to`: the first place's own block or group. A strip that hasn't it uses the nearest it has, both ways, so
//!   the last group of a longer strip still goes before something.
//! - `seam: to Upper`: everything down to and including it.
//! - `process: Coal dig`: only those processes of that place.
//!
//! What a place leaves out: a level above the first it names is the other place's own, each with itself (`seam: 2` before
//! `seam: 1` is in each block); one below is all of it. `*` is all of a level, whatever the other place says.
//!
//! Where a block hasn't the seam (or bench) named, the next one up it has is finished in its place, and the next one down
//! waits in its place ([`crate::names`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use zd_core::{AttrValue, ColumnValues, list_fits};

use crate::deps::{Lag, Rule};
use crate::groups::{Grouping, Groups};
use crate::names::{Horizon, Levels, Stand, ends_of};
use crate::sets::{RuleSet, Sets, few_words};
use crate::tasks::{Plan, Task, Wait};

/// What a rule filled in for: blocks without the seam it names, the next one up or down standing for it; groups a strip
/// hasn't, the nearest standing; and blocks the shared names' order couldn't place it in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gaps {
    pub up: usize,
    pub down: usize,
    pub groups: usize,
    pub unplaced: usize,
    /// Pieces of ramp ground it leaves out, as a rolling ramp says when they go (0142).
    pub ramp: usize,
    /// For blocks level: links left out as they'd make a loop with the other rules, and pieces with no bench, held by none.
    pub loops: usize,
    pub bare: usize,
}

/// The leaves finished first, and those that wait for them.
pub(crate) type Pair = (Vec<usize>, Vec<usize>);

/// Tasks that all wait for all of some others, by one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Tie {
    pub rule: usize,
    pub from: Vec<u32>,
    pub to: Vec<u32>,
    /// Each waiting task's lag and the parameter row it's from; empty where the rule has one lag for all.
    pub lags: Vec<(Lag, Option<u32>)>,
}

/// The most links one rule of places may make: past it nothing orders the tasks inside its places, and the links would
/// be every task against every other.
pub(crate) const MOST_LINKS: usize = 5_000_000;

/// A level or a grouping in a place's words.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Word {
    All,
    Same,
    Count(i64),
    List(String),
}

pub(crate) fn word_of(w: &str) -> Word {
    let w = w.trim();
    let count = w.strip_prefix('+').map(|n| (1, n)).or_else(|| w.strip_prefix('-').map(|n| (-1, n)));
    match count.and_then(|(sign, n)| n.trim().parse::<u32>().ok().map(|n| sign * i64::from(n))) {
        Some(n) => Word::Count(n),
        None if w == "*" || w.is_empty() => Word::All,
        None if w.eq_ignore_ascii_case("same") => Word::Same,
        None => Word::List(w.to_string()),
    }
}

/// One place of a rule, read against the table.
struct End {
    level: Vec<Option<Word>>,
    /// Groupings its pits are named by, and those along the strip.
    pit: Vec<(String, Word)>,
    group: Vec<(String, Word)>,
    /// Fields that only keep leaves.
    rest: BTreeMap<String, String>,
    /// The first thing it names from the top: twice a level's place, a grouping along the strip between the strip and
    /// the block.
    first: usize,
}

/// What a level (or a grouping) of a place is.
#[derive(Clone, Copy, PartialEq)]
enum Said {
    /// Named by its words.
    Words,
    /// Left out above the first it names: the other place's own.
    Lead,
    /// Left out below it: all of it.
    Rest,
}

impl End {
    fn said(&self, k: usize) -> Said {
        match &self.level[k] {
            Some(_) => Said::Words,
            None if 2 * k < self.first => Said::Lead,
            None => Said::Rest,
        }
    }

    fn group(&self, key: &str) -> Option<&Word> {
        self.group.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, w)| w)
    }
}

/// Whether a level goes each with itself: one place leaves it out above what it names, or says `same`.
fn each_with_itself(from: &End, to: &End, k: usize) -> bool {
    let (a, b) = (from.said(k), to.said(k));
    to.level[k] == Some(Word::Same) || a == Said::Lead && b != Said::Rest || b == Said::Lead && a != Said::Rest
}

/// Groups in order along their pit, a place a leaf.
pub(crate) struct Seats(pub Vec<usize>);

impl Seats {
    /// Each leaf's group's place among its pit's (`pit`, a number a leaf): by the grouping's order where it gives one, else
    /// by its first block. A group made along the strip (every, length, split lines) is its place along its strip, so the
    /// first on one strip is the first on the next. Only `rows`, those with tasks, are given a place.
    pub fn new(l: &Levels<'_>, words: &[String], grouping: Option<&Grouping>, pit: &[usize], rows: &[usize]) -> Seats {
        let word = |r: usize| if words[r].is_empty() { l.words[r][l.block].as_str() } else { words[r].as_str() };
        let made = |r: usize| grouping.is_some_and(|g| g.made[r]);
        // A made group's place along its strip, from its first block.
        let mut firsts: BTreeMap<(usize, usize), Vec<(usize, &str)>> = BTreeMap::new();
        for &r in rows.iter().filter(|&&r| made(r)) {
            let along = firsts.entry((pit[r], l.at[r][l.strip])).or_default();
            match along.iter_mut().find(|x| x.1 == word(r)) {
                Some(x) => x.0 = x.0.min(l.at[r][l.block]),
                None => along.push((l.at[r][l.block], word(r))),
            }
        }
        firsts.values_mut().for_each(|along| along.sort_unstable());
        #[derive(PartialEq, Eq, Hash, Clone, Copy)]
        enum Key<'k> {
            Made(usize),
            Named(&'k str),
        }
        let key = |r: usize| match made(r) {
            true => Key::Made(firsts[&(pit[r], l.at[r][l.strip])].iter().position(|x| x.1 == word(r)).expect("put there")),
            false => Key::Named(word(r)),
        };
        let mut groups: HashMap<(usize, Key<'_>), (f64, usize)> = HashMap::new();
        for &r in rows {
            let order = grouping.and_then(|g| g.order[r]).unwrap_or(f64::INFINITY);
            let x = groups.entry((pit[r], key(r))).or_insert((order, usize::MAX));
            *x = (x.0.min(order), x.1.min(l.at[r][l.block]));
        }
        let mut by_pit: HashMap<usize, Vec<(f64, usize, Key<'_>)>> = HashMap::new();
        for (&(p, k), &(order, block)) in &groups {
            by_pit.entry(p).or_default().push((order, block, k));
        }
        let mut seat: HashMap<(usize, Key<'_>), usize> = HashMap::new();
        for (p, mut all) in by_pit {
            let tie = |k: &Key<'_>| match k {
                Key::Made(i) => (*i, String::new()),
                Key::Named(w) => (0, w.to_string()),
            };
            all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| tie(&a.2).cmp(&tie(&b.2))));
            all.into_iter().enumerate().for_each(|(i, (_, _, k))| {
                seat.insert((p, k), i);
            });
        }
        let mut out = vec![usize::MAX; l.at.len()];
        rows.iter().for_each(|&r| out[r] = seat[&(pit[r], key(r))]);
        Seats(out)
    }
}

/// The nearest of some places to one, the lower of two as near.
fn nearest(to: usize, of: &[usize]) -> Option<usize> {
    of.iter().copied().min_by_key(|&x| (x.abs_diff(to), x))
}

/// Each group of a strip that waits with the groups of the strip before it waits for: its own there, else the nearest
/// there is; and a group nothing on the later strip matches goes before the nearest to it. Beside them, how many groups
/// another stood for.
pub(crate) fn matched(before: &[usize], now: &[usize]) -> (Vec<(usize, Vec<usize>)>, usize) {
    let mut filled = 0;
    let mut out: Vec<(usize, Vec<usize>)> = now
        .iter()
        .map(|&g| {
            let on = if before.contains(&g) { Some(g) } else { nearest(g, before).inspect(|_| filled += 1) };
            (g, on.into_iter().collect())
        })
        .collect();
    for &g in before.iter().filter(|g| !now.contains(g)) {
        let Some(t) = nearest(g, now) else { continue };
        filled += 1;
        let on = &mut out.iter_mut().find(|x| x.0 == t).expect("one of them").1;
        if !on.contains(&g) {
            on.push(g);
        }
    }
    (out, filled)
}

/// Where a place filled a gap: a leaf of the block or strip it's in, and which gap.
type Filled = (usize, Gap);

#[derive(Clone, Copy, PartialEq)]
enum Gap {
    Up,
    Down,
    Group,
    Unplaced,
}

/// What the places are found in: the levels with their shared names, the groups, the set the rule is of, and which leaves
/// have tasks.
pub(crate) struct Ground<'a, 'l> {
    pub l: &'a Levels<'l>,
    pub groups: &'a Groups,
    pub sets: &'a Sets,
    pub set: Option<&'a RuleSet>,
    /// The leaves in the table's order, and what the rule keeps each within.
    pub order_rows: &'a [usize],
    pub within: &'a [String],
    /// Whether a leaf has any task, and one of each place's processes.
    pub any: &'a [bool],
    pub from: &'a [bool],
    pub to: &'a [bool],
}

/// The items of a place's list at a level below the block.
enum Item {
    One(Horizon),
    DownTo(Horizon),
    Between(Horizon, Horizon),
    /// Whatever its words fit, with nothing to stand in: a comparison, a range of numbers, a left out.
    Kept(Vec<bool>),
}

impl Ground<'_, '_> {
    fn column(&self, key: &str) -> Option<&zd_core::TableColumn> {
        self.l.table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(key))
    }

    fn words(&self, key: &str) -> Vec<String> {
        match self.column(key).map(|c| &c.values) {
            Some(ColumnValues::Text(v)) => v.iter().map(|w| w.as_deref().unwrap_or_default().trim().to_string()).collect(),
            Some(ColumnValues::Number(v)) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
            None => vec![String::new(); self.l.at.len()],
        }
    }

    /// Whether a grouping holds whole strips, so names pits rather than groups along a strip.
    fn holds_strips(&self, key: &str) -> bool {
        let words = self.words(key);
        let mut of: HashMap<&[usize], &str> = HashMap::new();
        (0..words.len()).filter(|&r| self.any[r]).all(|r| *of.entry(&self.l.at[r][..=self.l.strip]).or_insert(&words[r]) == words[r])
    }

    /// A place's words read, `what` naming it.
    fn end(&self, rule: &Rule, words: &BTreeMap<String, String>, what: &str) -> Result<End, String> {
        let (l, waits) = (self.l, what == "to");
        let mut e = End { level: vec![None; l.levels.len()], pit: Vec::new(), group: Vec::new(), rest: BTreeMap::new(), first: usize::MAX };
        for (key, list) in words {
            let word = word_of(list);
            let counted = matches!(word, Word::Count(_));
            if !waits && (counted || word == Word::Same) {
                return Err(format!("{key} {list} is counted from the first place, so it goes in to"));
            }
            if let Some(k) = l.level(key) {
                if counted && k != l.strip {
                    return Err(format!("{key} {list}: only the {} is counted on; for the same block or group, say same", l.levels[l.strip]));
                }
                if word == Word::Same && k > l.block {
                    return Err(format!("{key} same: name the {}, or leave it out for all of them", l.levels[k]));
                }
                e.first = e.first.min(2 * k);
                e.level[k] = Some(word);
                continue;
            }
            let Some(c) = self.column(key) else { return Err(format!("{what} names {key}, which the table hasn't")) };
            if counted {
                return Err(format!("{key} {list}: only the {} is counted on; for the same group, say same", l.levels[l.strip]));
            }
            let pits = self.sets.pit_groupings.iter().chain(&rule.within).any(|g| g.eq_ignore_ascii_case(key));
            if matches!(c.values, ColumnValues::Number(_)) && self.groups.named(key).is_none() {
                e.rest.insert(key.clone(), list.clone());
            } else if pits || self.holds_strips(key) {
                e.first = 0;
                e.pit.push((key.clone(), word));
            } else {
                e.first = e.first.min(2 * l.strip + 1);
                e.group.push((key.clone(), word));
            }
        }
        if e.first == usize::MAX {
            return Err(format!("{what} names no place: say the {}", l.levels.join(", the ")));
        }
        Ok(e)
    }

    /// Refuses a word that's nowhere: a level's in the pits its place names, a grouping's anywhere.
    fn known(&self, e: &End, what: &str) -> Result<(), String> {
        let l = self.l;
        let mut pits = vec![true; l.at.len()];
        for k in 0..l.levels.len() {
            let Some(Word::List(list)) = &e.level[k] else { continue };
            for item in list.split(',').map(|i| i.trim().trim_start_matches('!').trim()).filter(|i| !i.is_empty() && *i != "*") {
                let one = if k > l.block { down_to(item).unwrap_or(item) } else { item };
                let fits = l.level_keeps(k, one);
                let between = k > l.block && ends_of(one, |w| l.horizon(k, w).is_some()).is_some();
                if between || (0..fits.len()).any(|r| fits[r] && (k > l.block || pits[r])) {
                    continue;
                }
                if k == l.strip && l.strip > 0 {
                    let whose: BTreeSet<&str> = (0..pits.len()).filter(|&r| pits[r]).map(|r| l.words[r][l.strip - 1].as_str()).collect();
                    if whose.len() == 1 {
                        let mut own: Vec<(usize, &str)> = (0..pits.len()).filter(|&r| pits[r]).map(|r| (l.at[r][k], l.words[r][k].as_str())).collect();
                        own.sort_unstable();
                        own.dedup();
                        let few: Vec<&str> = own.iter().take(12).map(|x| x.1).collect();
                        return Err(format!("{what}: {} has no {} {one}. In order they are {}{}", whose.first().expect("one"), l.levels[k], few.join(", "), if own.len() > 12 { format!(" and {} more", own.len() - 12) } else { String::new() }));
                    }
                }
                return Err(format!("{what}: no {} is {one}, and it isn't a shared name of one. They are {}", l.levels[k], few_words(l, k)));
            }
            if k < l.strip {
                let fits = l.level_keeps(k, list);
                and(&mut pits, &fits);
            }
        }
        for (key, word) in e.pit.iter().chain(&e.group) {
            let Word::List(list) = word else { continue };
            let words = self.words(key);
            let fits = group_fits(list, &(0..words.len()).collect::<Vec<_>>(), &words, &vec![0; words.len()]);
            if fits.is_empty() {
                let mut all: Vec<&str> = words.iter().map(String::as_str).filter(|w| !w.is_empty()).collect();
                all.sort_unstable();
                all.dedup();
                return Err(format!("{what}: no {key} is {list}. They are {}{}", all.iter().take(12).copied().collect::<Vec<_>>().join(", "), if all.len() > 12 { format!(" and {} more", all.len() - 12) } else { String::new() }));
            }
        }
        Ok(())
    }

    /// The items of a list at a level below the block.
    fn items(&self, k: usize, list: &str) -> Vec<Item> {
        let l = self.l;
        if list.contains('!') {
            return vec![Item::Kept(l.level_keeps(k, list))];
        }
        list.split(',')
            .map(str::trim)
            .filter(|i| !i.is_empty())
            .map(|item| {
                if let Some(h) = l.horizon(k, item) {
                    return Item::One(h);
                }
                if let Some(h) = down_to(item).and_then(|w| l.horizon(k, w)) {
                    return Item::DownTo(h);
                }
                match ends_of(item, |w| l.horizon(k, w).is_some()) {
                    Some((a, b)) => Item::Between(l.horizon(k, a).expect("one of them"), l.horizon(k, b).expect("one of them")),
                    None => Item::Kept(l.level_keeps(k, item)),
                }
            })
            .collect()
    }

    /// The leaves of a place, filled in where a block hasn't what's named: `counted` where its strips are counted, so a
    /// strip without the group named uses the nearest it has.
    fn leaves(&self, e: &End, what: &str, counted: bool, pit: &[usize]) -> Result<(Vec<usize>, Vec<Filled>), String> {
        let mut gaps: Vec<Filled> = Vec::new();
        let l = self.l;
        let (mine, stand) = if what == "to" { (self.to, Stand::Down) } else { (self.from, Stand::Up) };
        let mut keep: Vec<bool> = if e.rest.is_empty() { vec![true; mine.len()] } else { l.keeps(&e.rest) };
        for (k, word) in e.level.iter().enumerate().take(l.block + 1) {
            if let Some(Word::List(list)) = word {
                and(&mut keep, &l.level_keeps(k, list));
            }
        }
        for (key, word) in &e.pit {
            if let Word::List(list) = word {
                and(&mut keep, &l.keeps(&[(key.clone(), list.clone())].into()));
            }
        }
        if let Some(set) = self.set {
            let before = keep.iter().zip(mine).any(|(k, m)| *k && *m);
            and(&mut keep, &set.leaves);
            if before && set.leaves.contains(&true) && !keep.contains(&true) {
                return Err(format!("{what} is outside the set {}, which {} uses. What ties pits together goes in no set", set.name, set.pits));
            }
        }
        and(&mut keep, mine);
        // The groups named along the strip, the nearest where a counted strip hasn't one of them.
        for (key, word) in &e.group {
            let Word::List(list) = word else { continue };
            let words = self.words(key);
            let rows: Vec<usize> = self.order_rows.iter().copied().filter(|&r| self.any[r]).collect();
            let seats = Seats::new(l, &words, self.groups.named(key), pit, &rows).0;
            let fits = group_fits(list, &rows, &words, &seats);
            let mut strips: BTreeMap<&[usize], Vec<usize>> = BTreeMap::new();
            for r in (0..keep.len()).filter(|&r| keep[r]) {
                strips.entry(&l.at[r][..=l.strip]).or_default().push(r);
            }
            let mut stays = vec![false; keep.len()];
            for rows in strips.values() {
                let own: Vec<usize> = rows.iter().copied().filter(|&r| fits.contains(&r)).collect();
                if !own.is_empty() {
                    own.into_iter().for_each(|r| stays[r] = true);
                } else if counted {
                    let sought: Vec<usize> = fits.iter().filter(|&&r| rows.iter().any(|&q| pit[q] == pit[r])).map(|&r| seats[r]).collect();
                    let near = rows.iter().filter_map(|&r| Some((sought.iter().map(|s| s.abs_diff(seats[r])).min()?, seats[r]))).min();
                    if let Some((_, seat)) = near {
                        rows.iter().filter(|&&r| seats[r] == seat).for_each(|&r| stays[r] = true);
                        gaps.push((rows[0], Gap::Group));
                    }
                }
            }
            keep = stays;
        }
        // Down each block, what's named of its seams and benches.
        let named: Vec<Vec<Item>> = (l.block + 1..l.levels.len())
            .filter_map(|k| match &e.level[k] {
                Some(Word::List(list)) => Some(self.items(k, list)),
                _ => None,
            })
            .collect();
        let rows: Vec<usize> = self.order_rows.iter().copied().filter(|&r| keep[r]).collect();
        if named.is_empty() {
            return Ok((rows, gaps));
        }
        let mut out = Vec::new();
        for block in rows.chunk_by(|&a, &b| l.at[a][..=l.block] == l.at[b][..=l.block]) {
            let mut left = block.to_vec();
            let (mut up, mut down, mut unplaced) = (false, false, false);
            for items in &named {
                let mut stays = vec![false; left.len()];
                for item in items {
                    let mut find = |h: &Horizon, stand: Stand| {
                        let f = l.stand_in(h, &left, stand);
                        unplaced |= f.unplaced;
                        let at = |r: &usize| left.iter().position(|x| x == r).expect("one of them");
                        Some((at(f.leaves.first()?), at(f.leaves.last()?), f))
                    };
                    match item {
                        Item::Kept(fits) => left.iter().zip(stays.iter_mut()).for_each(|(&r, s)| *s |= fits[r]),
                        Item::One(h) => {
                            let Some((_, _, f)) = find(h, stand) else { continue };
                            up |= f.filled && stand == Stand::Up;
                            down |= f.filled && stand == Stand::Down;
                            left.iter().zip(stays.iter_mut()).for_each(|(r, s)| *s |= f.leaves.contains(r));
                        }
                        Item::DownTo(h) => {
                            let Some((_, last, f)) = find(h, Stand::Up) else { continue };
                            up |= f.filled;
                            stays[..=last].fill(true);
                        }
                        Item::Between(a, b) => {
                            let (Some((first, ..)), Some((_, last, _))) = (find(a, Stand::Down), find(b, Stand::Up)) else { continue };
                            if first <= last {
                                stays[first..=last].fill(true);
                            }
                        }
                    }
                }
                left = left.into_iter().zip(stays).filter(|(_, s)| *s).map(|(r, _)| r).collect();
            }
            gaps.extend([(up, Gap::Up), (down, Gap::Down), (unplaced, Gap::Unplaced)].iter().filter(|x| x.0).map(|x| (block[0], x.1)));
            out.extend(left);
        }
        Ok((out, gaps))
    }

    /// The two places of a rule, pair by pair: the leaves finished and the leaves that wait for them.
    pub fn pairs(&self, rule: &Rule) -> Result<(Vec<Pair>, Gaps), String> {
        let l = self.l;
        let mut from = self.end(rule, &rule.from, "from")?;
        let to = self.end(rule, &rule.to, "to")?;
        self.known(&from, "from")?;
        self.known(&to, "to")?;
        let count = match to.level[l.strip] {
            Some(Word::Count(n)) => {
                // Counted from each strip of the first place, all of them where it says none.
                from.level[l.strip].get_or_insert(Word::All);
                Some(n)
            }
            _ => None,
        };

        // What the leaves are told apart by, each a number a leaf: the pits, then the levels and groupings that go each
        // with itself.
        let mut number = Numbers::default();
        let mut pit_keys: Vec<&str> = self.sets.pit_groupings.iter().map(String::as_str).collect();
        for (key, _) in from.pit.iter().chain(&to.pit) {
            if !pit_keys.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                pit_keys.push(key);
            }
        }
        let pit_words: Vec<Vec<usize>> = pit_keys.iter().map(|k| number.of_words(&self.words(k))).collect();
        let within = number.of_words(self.within);
        let pit: Vec<usize> = {
            let mut ids: HashMap<Vec<usize>, usize> = HashMap::new();
            (0..l.at.len())
                .map(|r| {
                    let key: Vec<usize> = l.at[r][..l.strip].iter().copied().chain(pit_words.iter().map(|w| w[r])).chain([within[r]]).collect();
                    let next = ids.len();
                    *ids.entry(key).or_insert(next)
                })
                .collect()
        };
        let mut apart: Vec<Vec<usize>> = vec![within];
        for k in (0..=l.block).filter(|&k| k != l.strip || count.is_none()) {
            if each_with_itself(&from, &to, k) && !(k == l.block && to.level[k] == Some(Word::Same)) {
                apart.push(l.at.iter().map(|a| a[k]).collect());
            }
        }
        for (key, words) in pit_keys.iter().zip(&pit_words) {
            let named = |e: &End| e.pit.iter().any(|(k, w)| k.eq_ignore_ascii_case(key) && *w != Word::Same);
            if !(named(&from) && named(&to)) {
                apart.push(words.clone());
            }
        }
        // The groups: said the same, matched along the strip; left out by a place that names only what's under them, each
        // with itself.
        let mut along: Option<Vec<usize>> = None;
        let rows: Vec<usize> = self.order_rows.iter().copied().filter(|&r| self.any[r]).collect();
        if to.level[l.block] == Some(Word::Same) {
            along = Some(Seats::new(l, &vec![String::new(); l.at.len()], None, &pit, &rows).0);
        }
        let mut keys: Vec<&str> = Vec::new();
        for (key, _) in from.group.iter().chain(&to.group) {
            if !keys.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                keys.push(key);
            }
        }
        for key in keys {
            let lead = |e: &End| e.group(key).is_none() && e.first > 2 * l.strip + 1;
            if to.group(key) == Some(&Word::Same) {
                if along.is_some() {
                    return Err("to says same twice: one of the block and the groups along the strip".into());
                }
                along = Some(Seats::new(l, &self.words(key), self.groups.named(key), &pit, &rows).0);
            } else if lead(&from) || lead(&to) {
                apart.push(number.of_words(&self.words(key)));
            }
        }

        let (first, first_gaps) = self.leaves(&from, "from", count.is_some(), &pit)?;
        let (second, second_gaps) = self.leaves(&to, "to", count.is_some(), &pit)?;

        // Each strip's place in its pit, counting the strips there are.
        let mut strips: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        if count.is_some() {
            rows.iter().for_each(|&r| {
                strips.entry(pit[r]).or_default().insert(l.at[r][l.strip]);
            });
        }
        let nth: HashMap<(usize, usize), i64> = strips.iter().flat_map(|(&p, s)| s.iter().enumerate().map(move |(i, &s)| ((p, s), i as i64))).collect();
        let mut pairs: BTreeMap<Vec<i64>, [Vec<usize>; 2]> = BTreeMap::new();
        let key = |r: usize, side: usize| {
            let mut key: Vec<i64> = apart.iter().map(|w| w[r] as i64).collect();
            key.extend(count.map(|n| nth[&(pit[r], l.at[r][l.strip])] - if side == 1 { n } else { 0 }));
            key
        };
        for (leaves, side) in [(&first, 0), (&second, 1)] {
            leaves.iter().for_each(|&r| pairs.entry(key(r, side)).or_default()[side].push(r));
        }
        // Only the gaps of places that go with another: a block the rule links nothing on hasn't one worth saying.
        let mut gaps = Gaps::default();
        for (filled, side) in [(first_gaps, 0), (second_gaps, 1)] {
            for (_, gap) in filled.into_iter().filter(|(r, _)| pairs.get(&key(*r, side)).is_some_and(|p| !p[1 - side].is_empty())) {
                match gap {
                    Gap::Up => gaps.up += 1,
                    Gap::Down => gaps.down += 1,
                    Gap::Group => gaps.groups += 1,
                    Gap::Unplaced => gaps.unplaced += 1,
                }
            }
        }
        let mut out = Vec::new();
        for [first, second] in pairs.into_values().filter(|[a, b]| !a.is_empty() && !b.is_empty()) {
            let Some(seats) = &along else {
                out.push((first, second));
                continue;
            };
            let of = |rows: &[usize]| rows.iter().map(|&r| seats[r]).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
            let (groups, filled) = matched(&of(&first), &of(&second));
            gaps.groups += filled;
            for (g, on) in groups {
                out.push((first.iter().copied().filter(|&r| on.contains(&seats[r])).collect(), second.iter().copied().filter(|&r| seats[r] == g).collect()));
            }
        }
        Ok((out, gaps))
    }
}

/// Keeps only what another list keeps too.
fn and(keep: &mut [bool], other: &[bool]) {
    keep.iter_mut().zip(other).for_each(|(k, o)| *k &= o);
}

/// `to Upper` as the word it goes down to.
fn down_to(item: &str) -> Option<&str> {
    item.get(..3).filter(|t| t.eq_ignore_ascii_case("to ")).map(|_| item[3..].trim())
}

/// The leaves of `rows` whose group fits a list: its word, as a filter reads it, or between two groups in their order.
fn group_fits(list: &str, rows: &[usize], words: &[String], seats: &[usize]) -> BTreeSet<usize> {
    let seat = |w: &str| rows.iter().find(|&&r| words[r].eq_ignore_ascii_case(w)).map(|&r| seats[r]);
    let between: Vec<(usize, usize)> = list.split(',').map(str::trim).filter(|i| seat(i).is_none()).filter_map(|i| ends_of(i, |w| seat(w).is_some())).map(|(a, b)| (seat(a).expect("found"), seat(b).expect("found"))).collect();
    // One look a word: a mine has a few hundred groups on hundreds of thousands of leaves.
    let mut said: HashMap<&str, bool> = HashMap::new();
    rows.iter()
        .copied()
        .filter(|&r| *said.entry(words[r].as_str()).or_insert_with(|| list_fits(list, Some(&AttrValue::Text(words[r].clone())))) || between.iter().any(|&(a, b)| a.min(b) <= seats[r] && seats[r] <= a.max(b)))
        .collect()
}

/// Words as numbers, the same word the same number, case aside.
#[derive(Default)]
struct Numbers(HashMap<String, usize>);

impl Numbers {
    fn of_words(&mut self, words: &[String]) -> Vec<usize> {
        words
            .iter()
            .map(|w| {
                let next = self.0.len();
                *self.0.entry(w.to_lowercase()).or_insert(next)
            })
            .collect()
    }
}

/// The links that hold each tie's second tasks behind its first, given the waits the other rules made: only the tasks of
/// the first place that nothing else in it waits for, and those of the second that wait for nothing else in it. The rest
/// follow, as the other rules hold them inside their places. Rules `off` hold nothing. Refused where a rule would still
/// make more than [`MOST_LINKS`].
pub(crate) fn tied<'w>(ties: &[Tie], rules: &[Rule], off: &[usize], tasks: usize, waits: &dyn Fn(usize) -> &'w [Wait], said: &dyn Fn(usize) -> String) -> Result<Vec<(usize, Wait)>, String> {
    let holds = |w: &Wait| !rules[w.rule].kind.ties() && !off.contains(&w.rule) && !matches!(w.lag, Lag::Share(s) if s < 1.0);
    let mut out: Vec<(usize, Wait)> = Vec::new();
    let mut made = vec![0usize; rules.len()];
    // Which tie a task was last marked by, on each side, and whether another covers it there.
    let mut inside = vec![u32::MAX; tasks];
    let mut covered = vec![u32::MAX; tasks];
    let mut mark = 0u32;
    for tie in ties.iter().filter(|t| !off.contains(&t.rule)) {
        tie.from.iter().for_each(|&u| inside[u as usize] = mark);
        for &u in &tie.from {
            waits(u as usize).iter().filter(|w| holds(w) && inside[w.on] == mark).for_each(|w| covered[w.on] = mark);
        }
        let last: Vec<u32> = tie.from.iter().copied().filter(|&u| covered[u as usize] != mark).collect();
        mark += 1;
        tie.to.iter().for_each(|&t| inside[t as usize] = mark);
        let first: Vec<usize> = (0..tie.to.len()).filter(|&i| !tie.lags.is_empty() || !waits(tie.to[i] as usize).iter().any(|w| holds(w) && inside[w.on] == mark)).collect();
        mark += 1;
        made[tie.rule] += last.len() * first.len();
        if made[tie.rule] > MOST_LINKS {
            return Err(format!(
                "{} would make more than {} links, as nothing orders the tasks inside its places: have process order, down the stack or along the strip on for them, or name smaller places",
                said(tie.rule),
                crate::setup::amount(MOST_LINKS as f64)
            ));
        }
        for &i in &first {
            let (lag, given) = tie.lags.get(i).copied().unwrap_or((rules[tie.rule].lag, None));
            out.extend(last.iter().map(|&u| (tie.to[i] as usize, Wait { on: u as usize, rule: tie.rule, lag, given })));
        }
    }
    Ok(out)
}

/// A plan's tasks with some rules left out to try. The rules of places are linked again, as what one leaves out another
/// may have been holding; the plan's own tasks serve where there are none.
pub fn tasks_without(plan: &Plan, off: &[usize]) -> Result<Option<Vec<Task>>, String> {
    if plan.ties.iter().all(|t| off.contains(&t.rule)) || off.iter().all(|&i| plan.rules[i].kind.ties()) {
        return Ok(None);
    }
    let mut tasks = plan.tasks.clone();
    tasks.iter_mut().for_each(|t| t.waits_on.retain(|w| !plan.rules[w.rule].kind.ties()));
    let links = tied(&plan.ties, &plan.rules, off, tasks.len(), &|t| tasks[t].waits_on.as_slice(), &|i| plan.rules[i].name.clone())?;
    let mut touched: BTreeSet<usize> = BTreeSet::new();
    for (t, w) in links {
        tasks[t].waits_on.push(w);
        touched.insert(t);
    }
    touched.into_iter().for_each(|t| sorted(&mut tasks[t].waits_on));
    Ok(Some(tasks))
}

/// A task's waits in their order, each task once a rule.
pub(crate) fn sorted(waits: &mut Vec<Wait>) {
    waits.sort_by_key(|x| (x.on, x.rule));
    waits.dedup_by_key(|x| (x.on, x.rule));
}
