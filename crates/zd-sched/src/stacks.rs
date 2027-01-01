//! What each pit stacks and what it's called (decision 0134, DP4): the picture the Names page draws, the places with no
//! shared name yet, names matched by their order in the stack for a planner to accept, and names started from a column
//! of the reserves.
//!
//! A pit is cut into stretches that use the same words. Two blocks are of one stretch where they share a word and
//! neither has a word of its own just where the other has a different one: a seam pinching out is no change of names, and
//! `VU1` where the next strips have `K1` is. Only what's stacked is read this way, the seams and the benches; a name of a
//! strip, a block or a pit is a planner's to type.
//!
//! Nothing here looks at where a seam lies: a match is by the words, then by the count of seams with the same partings
//! between them, and one that can't be told that way is said to be so.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use zd_core::{ColumnValues, INPUT_COLUMN, Table};

use crate::names::{Levels, NameRow, Names, shared_name_refused};
use crate::tasks::{Placed, strip_and_block};

/// Fewer different words than this in a column and it names nothing worth matching; more and it isn't common names.
const VALUES: std::ops::RangeInclusive<usize> = 2..=60;

/// The names on a table, what each level stacks and what its places are called.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stacks {
    pub names: Names,
    /// Rows of the Names table left out as they can't be read, each with why.
    pub refused: Vec<(usize, String)>,
    pub levels: Vec<StackLevel>,
}

/// A level that's stacked down a block: the seams, or the benches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StackLevel {
    /// Its place in the table's levels.
    pub level: usize,
    /// Whether it's only the seams that want a name, the partings between them left as they are.
    pub seams: bool,
    /// Whether every stretch goes by the same words, so it needs no names.
    pub agree: bool,
    pub stretches: Vec<Stretch>,
    /// Names for the places without one, to accept.
    pub suggested: Vec<Suggested>,
    /// The level's names top down with the suggested ones where they'd go.
    pub order: Vec<String>,
    /// What couldn't be matched, each in words.
    pub unmatched: Vec<String>,
    /// The table's columns that could name it.
    pub columns: Vec<NameColumn>,
    /// The leaves that want a name and have none.
    pub unnamed: Vec<usize>,
}

/// Part of a pit that goes by the same words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stretch {
    /// Where it is: `South, strip S10 to S60`.
    pub at: String,
    pub blocks: usize,
    /// What it stacks, top down.
    pub words: Vec<StackWord>,
    /// Its rows of the table.
    rows: Vec<usize>,
    /// The filter words that keep it: its pit's, and its own where the pit has another.
    pit: String,
    own: Vec<String>,
    pit_key: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StackWord {
    pub word: String,
    pub coal: bool,
    /// Its shared name, by its place in the names' list; none where it has none or several.
    pub name: Option<u32>,
    pub leaves: usize,
    /// How many of its leaves want a name and have none.
    pub unnamed: usize,
    /// Its place in the level's order.
    place: usize,
}

/// A name for a place without one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Suggested {
    pub name: String,
    /// Whether it's a new name rather than one there is.
    pub new: bool,
    /// The place in filter words, as the Names table has it.
    pub place: String,
    /// Where it is and what it's called there: `South, strip S70 to S100: K1`.
    pub at: String,
    /// By the same word elsewhere, or else by its order in the stack.
    pub by_word: bool,
    pub leaves: usize,
}

/// A column that could name a level: a word a seam, once down each block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NameColumn {
    pub column: String,
    /// Its words top down as the stacks have them, each the name and the place it gives.
    pub names: Vec<(String, String)>,
    /// Leaves it names, and leaves that want a name it has none for.
    pub leaves: usize,
    pub without: usize,
    /// Whether the names use it already.
    pub used: bool,
}

/// Whether two stretches go by the same words: they share one, and nowhere does one have a word of its own next to the
/// other's own.
fn same_words(a: &BTreeSet<usize>, b: &BTreeSet<usize>) -> bool {
    if a.is_disjoint(b) {
        return false;
    }
    let side: Vec<u8> = a.union(b).map(|w| a.contains(w) as u8 + 2 * b.contains(w) as u8).collect();
    !side.windows(2).any(|s| matches!(s, [1, 2] | [2, 1]))
}

/// A level that's stacked: the seams and what's below the block, and the benches wherever they are.
fn stacked(table: &Table, levels: &[String], block: usize, k: usize) -> bool {
    k > block || table.seam_level() == Some(k) || levels[k].eq_ignore_ascii_case("bench")
}

/// The leaves with coal: a tonnage that isn't of waste.
fn coal_leaves(table: &Table) -> Vec<bool> {
    let mut coal = vec![false; table.rows()];
    for c in table.columns.iter().filter(|c| matches!(c.unit.trim(), "t" | "kt" | "Mt") && !c.name.to_lowercase().contains("waste")) {
        if let ColumnValues::Number(v) = &c.values {
            coal.iter_mut().zip(v).for_each(|(coal, x)| *coal |= x.is_some_and(|x| x > 0.0));
        }
    }
    coal
}

/// Words with commas and an `and`: `VU1, VU2 and VL`.
fn list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Whether a word can stand in a filter's list as it is.
fn can_be_listed(word: &str) -> bool {
    !word.is_empty() && !word.contains([',', ';', ':']) && !word.starts_with('!') && word != "*"
}

/// The stacks of a table with these rows of names; `table` has its groupings on it. A row that can't be read is left out
/// and said, so the rest still draw. Refused where the table has no strip and block.
pub fn stacks(table: &Table, rows: &[NameRow]) -> Result<Stacks, String> {
    let levels = table.level_names();
    let (strip, block) = strip_and_block(table)?;
    let Placed { words, place, at } = Placed::of(table, &levels);
    let mut lv = Levels::new(table, &levels, (strip, block), &words, &place, &at);
    let mut rows: Vec<NameRow> = rows.to_vec();
    let mut refused = Vec::new();
    lv.names = loop {
        match lv.names_of(&rows) {
            Ok(names) => break names,
            Err((row, why)) => {
                rows.retain(|r| r.row != row);
                refused.push((row, why));
            }
        }
    };
    // A strip is the level of that name where there is one: with benches above the seams, the schedule's own reading of
    // the strip is a level further down.
    let strip = levels.iter().position(|l| l.eq_ignore_ascii_case("strip")).unwrap_or(strip);
    let coal = coal_leaves(table);
    let of = Of { lv: &lv, strip, coal: &coal, rows: &rows };
    let out = (strip + 1..levels.len()).filter(|&k| stacked(table, &levels, block, k)).map(|k| of.level(k, block)).collect();
    Ok(Stacks { names: lv.names.clone(), refused, levels: out })
}

struct Of<'a> {
    lv: &'a Levels<'a>,
    strip: usize,
    coal: &'a [bool],
    rows: &'a [NameRow],
}

/// A seam of a stretch that wants a name, or has one.
struct Seat {
    word: usize,
    place: usize,
    name: Option<String>,
    /// Whether there's waste between it and the one above.
    parted: bool,
}

impl Stretch {
    /// The filter words that name one of its words here: its pit, its strips where the pit has the word in another
    /// stretch too, and the word. The first of them where it takes more than one.
    pub fn place_of(&self, level: &str, word: &StackWord, all: &[Stretch]) -> String {
        let again = all.iter().filter(|s| s.pit_key == self.pit_key && s.at != self.at).any(|s| s.words.iter().any(|w| w.place == word.place));
        let own = self.own.first().filter(|_| again).map(String::as_str).unwrap_or_default();
        [self.pit.as_str(), own, &format!("{}: {}", level.to_lowercase(), word.word)].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("; ")
    }
}

impl Of<'_> {
    fn levels(&self) -> &[String] {
        self.lv.levels
    }

    fn level(&self, k: usize, block: usize) -> StackLevel {
        let n = self.lv.place[k].len();
        let mut coal = vec![false; n];
        self.lv.at.iter().zip(self.coal).for_each(|(at, c)| coal[at[k]] |= c);
        // Seams want a name and the partings between them don't; every bench does.
        let seams = self.lv.table.seam_level() == Some(k) && coal.contains(&true);
        let wants: Vec<bool> = coal.iter().map(|c| *c || !seams).collect();
        let mut stretches = self.stretches(k, block, &wants);
        let sets: Vec<BTreeSet<usize>> = stretches.iter().map(|s| self.lv_words(s, k, &wants)).collect();
        let agree = merged(&sets).len() <= 1;
        // Where every pit goes by the same words, a name is only ever a planner's choice: nothing else wants one.
        let unnamed: Vec<usize> = if agree { Vec::new() } else { (0..self.lv.at.len()).filter(|&r| wants[self.lv.at[r][k]] && self.lv.name_of(k, r).is_none()).collect() };
        for s in &mut stretches {
            s.words = self.stack(s, k, &coal, &wants, !agree);
        }
        let mut out = StackLevel { level: k, seams, agree, stretches, unnamed, order: self.lv.names.list.iter().filter(|x| x.level == k).map(|x| x.name.clone()).collect(), ..StackLevel::default() };
        if !out.unnamed.is_empty() {
            self.suggest(&mut out, &sets, &coal, &wants);
        }
        out.columns = self.columns(k, block, &wants);
        out
    }

    fn lv_words(&self, s: &Stretch, k: usize, wants: &[bool]) -> BTreeSet<usize> {
        s.rows.iter().map(|&r| self.lv.at[r][k]).filter(|&p| wants[p]).collect()
    }

    /// The stretches of each pit, in the table's order.
    fn stretches(&self, k: usize, block: usize, wants: &[bool]) -> Vec<Stretch> {
        // A block here is what the level is stacked down: a bench above the seams isn't one of its own.
        let above: Vec<usize> = (0..k).filter(|&j| j <= self.strip || !stacked(self.lv.table, self.levels(), block, j)).collect();
        let mut pits: BTreeMap<Vec<usize>, BTreeMap<Vec<usize>, Vec<usize>>> = BTreeMap::new();
        for (r, at) in self.lv.at.iter().enumerate() {
            pits.entry(at[..self.strip].to_vec()).or_default().entry(above.iter().map(|&j| at[j]).collect()).or_default().push(r);
        }
        let mut out = Vec::new();
        for (pit, blocks) in pits {
            let sets: Vec<BTreeSet<usize>> = blocks.values().map(|rows| rows.iter().map(|&r| self.lv.at[r][k]).filter(|&p| wants[p]).collect()).collect();
            let mut clusters = merged(&sets);
            // Blocks of waste alone go with the first stretch on their strip, else the pit's first.
            let strips: Vec<usize> = blocks.keys().map(|b| b[self.strip]).collect();
            for b in (0..sets.len()).filter(|&b| sets[b].is_empty()) {
                match clusters.iter().position(|c| c.iter().any(|&o| strips[o] == strips[b])) {
                    Some(c) => clusters[c].push(b),
                    None if clusters.is_empty() => clusters.push(vec![b]),
                    None => clusters[0].push(b),
                }
            }
            clusters.iter_mut().for_each(|c| c.sort_unstable());
            clusters.sort();
            let own_rows: Vec<&Vec<usize>> = blocks.values().collect();
            let all: BTreeSet<usize> = strips.iter().copied().collect();
            let many = clusters.len() > 1;
            let theirs: Vec<BTreeSet<usize>> = clusters.iter().map(|c| c.iter().map(|&b| strips[b]).collect()).collect();
            for (i, c) in clusters.iter().enumerate() {
                let rows: Vec<usize> = c.iter().flat_map(|&b| own_rows[b].iter().copied()).collect();
                let alone = theirs.iter().enumerate().all(|(j, t)| j == i || t.is_disjoint(&theirs[i]));
                out.push(self.stretch(&pit, rows, c.len(), &all, &theirs[i], many, alone));
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn stretch(&self, pit: &[usize], rows: Vec<usize>, blocks: usize, all: &BTreeSet<usize>, mine: &BTreeSet<usize>, many: bool, alone: bool) -> Stretch {
        let first = &self.lv.words[rows[0]];
        let name = |j: usize| self.levels()[j].to_lowercase();
        let pit_words = (0..self.strip).filter(|&j| self.lv.place[j].len() > 1 && !first[j].is_empty()).map(|j| format!("{}: {}", name(j), first[j])).collect::<Vec<_>>().join("; ");
        let mut at = (0..self.strip).map(|j| first[j].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" › ");
        let mut own = Vec::new();
        if many || at.is_empty() {
            let words: BTreeMap<usize, &str> = self.lv.place[self.strip].iter().map(|(w, &p)| (p, w.as_str())).collect();
            let (from, to) = (*mine.first().expect("a block has a strip"), *mine.last().expect("a block has a strip"));
            let run = all.range(from..=to).count() == mine.len();
            let strips = match mine.len() {
                1 => words[&from].to_string(),
                _ if run => format!("{} to {}", words[&from], words[&to]),
                n if n <= 4 => list(&mine.iter().map(|p| words[p]).collect::<Vec<_>>()),
                n => format!("{} to {}, {n} of them", words[&from], words[&to]),
            };
            at = format!("{at}{}{} {strips}", if at.is_empty() { "" } else { ", " }, name(self.strip));
            if many && alone {
                let plain = mine.iter().map(|p| words[p]).collect::<Vec<_>>().join(", ");
                let short = format!("{}-{}", words[&from], words[&to]);
                // The two ends where, read back in this pit, they keep these strips and no other.
                let keeps = |w: &str| {
                    let fits = self.lv.words_fitting(self.strip, w);
                    all.iter().all(|p| fits[*p] == mine.contains(p))
                };
                own = vec![format!("{}: {}", name(self.strip), if mine.len() > 2 && keeps(&short) { short } else { plain })];
            } else if many {
                let block = self.strip + 1;
                let picked: BTreeSet<Vec<String>> = rows.iter().map(|&r| self.lv.words[r][..=block].to_vec()).collect();
                let picked: Vec<Vec<String>> = picked.into_iter().collect();
                own = crate::paths::blocks_in_words(self.lv.table, self.levels(), self.strip, block, &picked).unwrap_or_default();
                // Its pit is said by the stretch.
                own.iter_mut().for_each(|w| *w = w.split("; ").skip((0..self.strip).filter(|&j| self.lv.place[j].len() > 1).count()).collect::<Vec<_>>().join("; "));
            }
        }
        Stretch { at, blocks, words: Vec::new(), rows, pit: pit_words, own, pit_key: pit.to_vec() }
    }

    /// What a stretch stacks, top down.
    fn stack(&self, s: &Stretch, k: usize, coal: &[bool], wants: &[bool], flag: bool) -> Vec<StackWord> {
        let mut words: BTreeMap<usize, (StackWord, bool)> = BTreeMap::new();
        for &r in &s.rows {
            let (p, name) = (self.lv.at[r][k], self.lv.name_of(k, r));
            let (w, mixed) = words.entry(p).or_insert_with(|| (StackWord { word: self.lv.words[r][k].clone(), coal: coal[p], name, place: p, ..StackWord::default() }, false));
            w.leaves += 1;
            w.unnamed += (flag && wants[p] && name.is_none()) as usize;
            *mixed |= w.name != name;
        }
        words
            .into_values()
            .map(|(mut w, mixed)| {
                if mixed {
                    w.name = None;
                }
                w
            })
            .filter(|w| !w.word.is_empty())
            .collect()
    }

    /// Names for the places without one: the word's own name in another stretch that goes by the same words; new names,
    /// the words of the fullest stretch, where there are none to match; then by the count and the partings.
    fn suggest(&self, l: &mut StackLevel, sets: &[BTreeSet<usize>], coal: &[bool], wants: &[bool]) {
        let k = l.level;
        let known: Vec<String> = self.lv.names.list.iter().map(|n| n.name.clone()).collect();
        let seats: Vec<Vec<Seat>> = l
            .stretches
            .iter()
            .map(|s| {
                let mut parted = false;
                let mut out = Vec::new();
                for (i, w) in s.words.iter().enumerate() {
                    if wants[w.place] {
                        out.push(Seat { word: i, place: w.place, name: w.name.map(|n| known[n as usize].clone()), parted });
                    }
                    parted = l.seams && !coal[w.place];
                }
                out
            })
            .collect();
        let open = |s: usize, seat: &Seat| l.stretches[s].words[seat.word].unnamed > 0 && seat.name.is_none();
        // Each stretch's names: as they are, then as they'd be.
        let mut would: Vec<Vec<Option<(String, bool)>>> = seats.iter().map(|x| x.iter().map(|s| s.name.clone().map(|n| (n, false))).collect()).collect();
        let by_word = |would: &mut Vec<Vec<Option<(String, bool)>>>| {
            for s in 0..seats.len() {
                for i in 0..seats[s].len() {
                    if would[s][i].is_some() || !open(s, &seats[s][i]) {
                        continue;
                    }
                    let of: BTreeSet<String> = (0..seats.len())
                        .filter(|&d| d != s && same_words(&sets[d], &sets[s]))
                        .filter_map(|d| seats[d].iter().position(|x| x.place == seats[s][i].place).and_then(|j| would[d][j].as_ref().map(|n| n.0.clone())))
                        .collect();
                    if of.len() == 1 {
                        would[s][i] = of.into_iter().next().map(|n| (n, true));
                    }
                }
            }
        };
        by_word(&mut would);

        // New names where the fullest stretch has a run of places no name could be for.
        let fullest = (0..seats.len()).max_by_key(|&s| (seats[s].len(), l.stretches[s].rows.len(), usize::MAX - s)).filter(|&s| (0..seats[s].len()).any(|i| would[s][i].is_none() && open(s, &seats[s][i])));
        let mut new: BTreeSet<String> = BTreeSet::new();
        if let Some(s) = fullest {
            for (from, to) in gaps(&would[s]) {
                let place = |i: Option<usize>| i.and_then(|i| would[s][i].as_ref()).and_then(|(n, _)| l.order.iter().position(|o| o == n));
                let (above, below) = (place(from.checked_sub(1)), place(Some(to).filter(|t| *t < seats[s].len())));
                let start = above.map_or(0, |a| a + 1);
                let between = below.unwrap_or(l.order.len()).saturating_sub(start);
                let free = (start..start + between).any(|o| !would[s].iter().flatten().any(|(n, _)| *n == l.order[o]));
                if free || below.is_some_and(|b| b < start) || !(from..to).all(|i| open(s, &seats[s][i])) {
                    continue;
                }
                for (put, i) in (from..to).enumerate() {
                    let own = &l.stretches[s].words[seats[s][i].word].word;
                    let taken = |n: &str| known.iter().chain(&new).any(|x| x.eq_ignore_ascii_case(n));
                    // Its own word, unless the word is something else where the names differ.
                    let elsewhere = |n: &str| self.lv.place_of(k, n).is_some_and(|p| p != seats[s][i].place || (0..sets.len()).any(|d| sets[d].contains(&p) && !same_words(&sets[d], &sets[s])));
                    let level = &self.levels()[k];
                    let name = std::iter::once(own.clone()).chain(std::iter::once(format!("{level} {own}"))).chain((2..).map(|n| format!("{level} {own} no {n}"))).find(|n| shared_name_refused(n).is_none() && !taken(n) && !elsewhere(n));
                    let Some(name) = name.filter(|_| can_be_listed(own)) else { continue };
                    l.order.insert(start + put, name.clone());
                    new.insert(name.clone());
                    would[s][i] = Some((name, true));
                }
            }
            by_word(&mut would);
        }

        // By the order in the stack, against stretches named so far, never one matched this way.
        let named = would.clone();
        for s in 0..seats.len() {
            for (from, to) in gaps(&named[s]) {
                let words: Vec<&str> = (from..to).map(|i| l.stretches[s].words[seats[s][i].word].word.as_str()).collect();
                let part = partings(&seats[s], from, to);
                let end = |i: Option<usize>| i.and_then(|i| named[s].get(i)).and_then(|n| n.as_ref()).map(|n| n.0.as_str());
                let (above, below) = (end(from.checked_sub(1)), end(Some(to)));
                let mut fits: BTreeSet<Vec<String>> = BTreeSet::new();
                for d in (0..seats.len()).filter(|&d| d != s) {
                    let is = |n: &Option<(String, bool)>, a: &str| n.as_ref().is_some_and(|n| n.0 == a);
                    let Some(a) = above.map_or(Some(0), |a| named[d].iter().rposition(|n| is(n, a)).map(|i| i + 1)) else { continue };
                    let Some(b) = below.map_or(Some(named[d].len()), |b| named[d].iter().position(|n| is(n, b))) else { continue };
                    if b < a || b - a != to - from || partings(&seats[d], a, b) != part {
                        continue;
                    }
                    if let Some(names) = named[d][a..b].iter().map(|n| n.as_ref().map(|n| n.0.clone())).collect::<Option<Vec<_>>>() {
                        fits.insert(names);
                    }
                }
                let fits = if (from..to).all(|i| open(s, &seats[s][i])) { fits } else { BTreeSet::new() };
                match fits.len() {
                    1 => fits.into_iter().next().expect("one").into_iter().zip(from..to).for_each(|(n, i)| would[s][i] = Some((n, false))),
                    n => l.unmatched.push(format!(
                        "{}: {}{}",
                        l.stretches[s].at,
                        list(&words),
                        match (n, l.seams) {
                            (0, true) => ", as no stretch with names has as many seams there with the same partings",
                            (0, false) => ", as no stretch with names has as many there",
                            _ => ", as more than one order of names fits",
                        }
                    )),
                }
            }
        }

        // What each adds, the places of a word that has one name everywhere said once.
        let mut out: Vec<(Suggested, usize)> = Vec::new();
        let mut everywhere: HashMap<usize, BTreeSet<Option<&str>>> = HashMap::new();
        for (s, x) in seats.iter().enumerate() {
            x.iter().zip(&would[s]).for_each(|(seat, n)| {
                everywhere.entry(seat.place).or_default().insert(n.as_ref().map(|n| n.0.as_str()));
            });
        }
        for (s, x) in seats.iter().enumerate() {
            for (i, seat) in x.iter().enumerate() {
                let Some((name, by_word)) = would[s][i].as_ref().filter(|_| open(s, seat)) else { continue };
                let (stretch, w) = (&l.stretches[s], &l.stretches[s].words[seat.word]);
                if !can_be_listed(&w.word) {
                    continue;
                }
                let own = format!("{}: {}", self.levels()[k].to_lowercase(), w.word);
                // Several pits with the word under one name: said once for them all. A word only one pit has names its pit.
                let shared = (0..seats.len()).any(|d| l.stretches[d].pit_key != stretch.pit_key && seats[d].iter().any(|o| o.place == seat.place));
                let alike = shared && everywhere[&seat.place].len() == 1;
                // The strips are said only where the pit has the word somewhere under another name.
                let in_pit = (0..seats.len()).filter(|&d| l.stretches[d].pit_key == stretch.pit_key).all(|d| seats[d].iter().zip(&would[d]).all(|(o, n)| o.place != seat.place || n.as_ref().is_some_and(|n| n.0 == *name)));
                let both = |own_of: &str| [stretch.pit.as_str(), own_of, own.as_str()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("; ");
                let places: Vec<String> = match () {
                    _ if alike => vec![own.clone()],
                    _ if in_pit || stretch.own.is_empty() => vec![both("")],
                    _ => stretch.own.iter().map(|o| both(o)).collect(),
                };
                let at = format!("{}: {}", stretch.at, w.word);
                for place in places {
                    match out.iter_mut().find(|(o, _)| o.name == *name && o.place == place) {
                        Some((o, _)) => {
                            if !o.at.split("; ").any(|a| a == at) {
                                o.at = format!("{}; {at}", o.at);
                                o.leaves += w.unnamed;
                            }
                        }
                        None => out.push((Suggested { name: name.clone(), new: new.contains(name), place, at: at.clone(), by_word: *by_word, leaves: w.unnamed }, l.order.iter().position(|o| o == name).unwrap_or(usize::MAX))),
                    }
                }
            }
        }
        out.sort_by_key(|(_, at)| *at);
        l.suggested = out.into_iter().map(|(s, _)| s).collect();
    }

    /// The table's columns of words that could name a level: from two words to sixty, each once at most down a block, and
    /// more than one down some.
    fn columns(&self, k: usize, block: usize, wants: &[bool]) -> Vec<NameColumn> {
        let above: Vec<usize> = (0..k).filter(|&j| j <= self.strip || !stacked(self.lv.table, self.levels(), block, j)).collect();
        let mut rows: Vec<usize> = (0..self.lv.at.len()).collect();
        let key = |r: usize| (above.iter().map(|&j| self.lv.at[r][j]).collect::<Vec<_>>(), self.lv.at[r][k]);
        rows.sort_by_cached_key(|&r| key(r));
        let same_block = |a: usize, b: usize| above.iter().all(|&j| self.lv.at[a][j] == self.lv.at[b][j]);
        let mut out = Vec::new();
        for c in self.lv.table.columns.iter().filter(|c| c.name != INPUT_COLUMN && self.lv.level(&c.name).is_none() && can_be_listed(&c.name)) {
            let ColumnValues::Text(v) = &c.values else { continue };
            let mut at: HashMap<&str, usize> = HashMap::new();
            let mut words: Vec<&str> = Vec::new();
            for w in rows.iter().filter_map(|&r| v[r].as_deref()).map(str::trim).filter(|w| !w.is_empty()) {
                if !at.contains_key(w) {
                    at.insert(w, words.len());
                    words.push(w);
                }
                if words.len() > *VALUES.end() {
                    break;
                }
            }
            if !VALUES.contains(&words.len()) || !words.iter().all(|w| can_be_listed(w)) {
                continue;
            }
            // Down each block, which words are above which; a block where one comes back isn't one of common names.
            let n = words.len();
            let mut above_of = vec![0usize; n * n];
            let (mut blocks, mut broken, mut stacked) = (0usize, 0usize, 0usize);
            let mut i = 0;
            while i < rows.len() {
                let mut j = i;
                let mut runs: Vec<usize> = Vec::new();
                while j < rows.len() && same_block(rows[i], rows[j]) {
                    if let Some(&w) = v[rows[j]].as_deref().map(str::trim).and_then(|w| at.get(w))
                        && runs.last() != Some(&w)
                    {
                        runs.push(w);
                    }
                    j += 1;
                }
                blocks += !runs.is_empty() as usize;
                stacked += (runs.len() > 1) as usize;
                let once = runs.iter().collect::<BTreeSet<_>>().len() == runs.len();
                broken += !once as usize;
                if once {
                    for (x, &a) in runs.iter().enumerate() {
                        runs[x + 1..].iter().for_each(|&b| above_of[a * n + b] += 1);
                    }
                }
                i = j;
            }
            if stacked == 0 || broken * 20 > blocks {
                continue;
            }
            // A word is above another where more blocks have it so.
            let over = |a: usize| (0..n).filter(|&b| above_of[a * n + b] > above_of[b * n + a]).count();
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|&a| (std::cmp::Reverse(over(a)), a));
            let level = &self.levels()[k];
            let named: Vec<Option<usize>> = v.iter().map(|w| w.as_deref().map(str::trim).and_then(|w| at.get(w).copied())).collect();
            let names = order
                .iter()
                .map(|&w| {
                    // The table's own word where its leaves elsewhere would be called by it too.
                    let clash = |n: &str| self.lv.place_of(k, n).is_some_and(|p| (0..named.len()).any(|r| self.lv.at[r][k] == p && named[r] != Some(w)));
                    let own = words[w].to_string();
                    let name = if shared_name_refused(&own).is_none() && !clash(&own) { own.clone() } else { format!("{level} {own}") };
                    (name, format!("{}: *; {}: {own}", level.to_lowercase(), c.name))
                })
                .collect::<Vec<_>>();
            if names.iter().any(|(n, _)| shared_name_refused(n).is_some()) {
                continue;
            }
            let without = (0..named.len()).filter(|&r| wants[self.lv.at[r][k]] && named[r].is_none()).count();
            let used = self.rows.iter().any(|r| r.when.keys().any(|key| key.eq_ignore_ascii_case(&c.name)));
            out.push(NameColumn { column: c.name.clone(), names, leaves: named.iter().flatten().count(), without, used });
        }
        // The one that names the most first.
        out.sort_by_key(|c| (c.without, std::cmp::Reverse(c.leaves)));
        out
    }
}

/// Which sets go by the same words, each group by its members' places; the empty ones in none.
fn merged(sets: &[BTreeSet<usize>]) -> Vec<Vec<usize>> {
    // Every set once: a large mine has thousands of blocks of a few dozen.
    let mut each: HashMap<&BTreeSet<usize>, Vec<usize>> = HashMap::new();
    sets.iter().enumerate().filter(|(_, s)| !s.is_empty()).for_each(|(i, s)| each.entry(s).or_default().push(i));
    let mut each: Vec<(&BTreeSet<usize>, Vec<usize>)> = each.into_iter().collect();
    each.sort_by(|(a, x), (b, y)| b.len().cmp(&a.len()).then(y.len().cmp(&x.len())).then(a.cmp(b)));
    let mut groups: Vec<(BTreeSet<usize>, Vec<usize>)> = Vec::new();
    for (s, members) in each {
        let best = (0..groups.len()).filter(|&g| same_words(&groups[g].0, s)).max_by_key(|&g| (groups[g].0.intersection(s).count(), usize::MAX - g));
        match best {
            Some(g) => {
                groups[g].0.extend(s);
                groups[g].1.extend(members);
            }
            None => groups.push((s.clone(), members)),
        }
    }
    // Two groups a later set joined up.
    while let Some((a, b)) = (0..groups.len()).flat_map(|a| (a + 1..groups.len()).map(move |b| (a, b))).find(|&(a, b)| same_words(&groups[a].0, &groups[b].0)) {
        let (s, members) = groups.remove(b);
        groups[a].0.extend(s);
        groups[a].1.extend(members);
    }
    groups.into_iter().map(|g| g.1).collect()
}

/// The runs of places with no name.
fn gaps(names: &[Option<(String, bool)>]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, _) in names.iter().enumerate().filter(|(_, n)| n.is_none()) {
        match out.last_mut() {
            Some((_, to)) if *to == i => *to += 1,
            _ => out.push((i, i + 1)),
        }
    }
    out
}

/// The partings down a run of seams, from the one above it to the one below where there are such.
fn partings(seats: &[Seat], from: usize, to: usize) -> Vec<bool> {
    let first = if from == 0 { 1 } else { from };
    (first..=to.min(seats.len().saturating_sub(1))).filter(|&i| i < to || to < seats.len()).map(|i| seats[i].parted).collect()
}
