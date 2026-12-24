//! Sets of dependencies (decision 0134, decisions 8 and 9): a named page of rules, each pit using one, so a dragline pit
//! and a truck and shovel pit can go by different rules in one schedule. A rule in no set is for every pit: what ties
//! pits together, and every rule of a schedule with no sets.
//!
//! The Sets table has a row a set: `set`, its name, and `pits`, the pits that use it: their words at the level above the
//! strip (`North, East`), or filter words where a pit is a grouping (`Area: North, East`). A set no pit uses links
//! nothing.

use std::collections::BTreeMap;

use zd_core::Table;

use crate::inputs::words_or_empty;
use crate::names::Levels;

/// The columns a new Sets table is made with.
pub const COLUMNS: [&str; 2] = ["set", "pits"];

/// A row of the Sets table.
#[derive(Debug, Clone, PartialEq)]
pub struct SetRow {
    /// Its row, from 1.
    pub row: usize,
    pub name: String,
    pub pits: String,
}

/// Why a word can't be a set's name; none where it can.
pub fn set_name_refused(name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("give it a name".into());
    }
    if n.eq_ignore_ascii_case("between pits") {
        return Some(format!("{n:?} can't be a set's name: it's where the rules in no set are"));
    }
    None
}

/// The Sets table read, empty rows passed over; a set with no name or another's is refused.
pub fn set_rows_from_table(table: &Table) -> Result<Vec<SetRow>, String> {
    let (names, pits) = (words_or_empty(table, "set"), words_or_empty(table, "pits"));
    let mut out: Vec<SetRow> = Vec::new();
    for (r, (name, pits)) in names.iter().zip(&pits).enumerate() {
        let row = r + 1;
        if name.is_empty() && pits.is_empty() {
            continue;
        }
        if let Some(why) = set_name_refused(name) {
            return Err(format!("sets row {row}: {why}"));
        }
        if let Some(same) = out.iter().find(|s| s.name.eq_ignore_ascii_case(name)) {
            return Err(format!("sets row {row}: {name} is the name of row {} too", same.row));
        }
        out.push(SetRow { row, name: name.clone(), pits: pits.clone() });
    }
    Ok(out)
}

/// A set worked out on the table: the leaves of the pits that use it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuleSet {
    pub name: String,
    pub pits: String,
    pub leaves: Vec<bool>,
}

/// The sets on a table, and the groupings their pits are named by.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Sets {
    pub list: Vec<RuleSet>,
    pub pit_groupings: Vec<String>,
}

/// A set's pits as filter words: plain words are the level above the strip.
fn pits_when(row: &SetRow, l: &Levels<'_>) -> Result<BTreeMap<String, String>, String> {
    if row.pits.contains(':') {
        return zd_core::filter_from_words(&row.pits).map_err(|e| format!("pits: {e}"));
    }
    match l.strip.checked_sub(1) {
        _ if row.pits.trim().is_empty() => Ok(BTreeMap::new()),
        Some(k) => Ok([(l.levels[k].clone(), row.pits.clone())].into()),
        None => Err(format!("the table has no level above {}, so name the grouping its pits are, like Area: {}", l.levels[l.strip], row.pits)),
    }
}

impl Sets {
    /// Refused where a set's pits are none of the table's, or two sets take one pit.
    pub fn work_out(rows: &[SetRow], l: &Levels<'_>) -> Result<Sets, String> {
        let mut out = Sets::default();
        for row in rows {
            let say = |e: String| format!("sets row {}: {e}", row.row);
            let when = pits_when(row, l).map_err(say)?;
            for (key, list) in &when {
                match l.level(key) {
                    Some(k) if k < l.strip => {
                        for item in list.split(',').map(str::trim).filter(|i| !i.is_empty()) {
                            if !l.level_keeps(k, item).contains(&true) {
                                return Err(say(format!("no {} is {item}: they are {}", l.levels[k], few_words(l, k))));
                            }
                        }
                    }
                    Some(k) => return Err(say(format!("a set is used by whole pits, not by a {}", l.levels[k]))),
                    None if !l.table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(key)) => return Err(say(format!("pits names {key}, which the table hasn't"))),
                    None => {
                        if !out.pit_groupings.iter().any(|g| g.eq_ignore_ascii_case(key)) {
                            out.pit_groupings.push(key.clone());
                        }
                    }
                }
            }
            let leaves = if when.is_empty() { vec![false; l.at.len()] } else { l.keeps(&when) };
            if !when.is_empty() && !leaves.contains(&true) {
                return Err(say(format!("no pit is {}", row.pits)));
            }
            if let Some((other, r)) = out.list.iter().find_map(|s| (0..leaves.len()).find(|&r| leaves[r] && s.leaves[r]).map(|r| (s, r))) {
                return Err(say(format!("{} uses {} already: a pit uses one set", l.words[r][..l.strip].join(" › "), other.name)));
            }
            out.list.push(RuleSet { name: row.name.clone(), pits: row.pits.clone(), leaves });
        }
        Ok(out)
    }

    pub fn named(&self, name: &str) -> Option<&RuleSet> {
        self.list.iter().find(|s| s.name.eq_ignore_ascii_case(name.trim()))
    }
}

/// A level's words in order, the first dozen: `1, 2, 3, 5`.
pub(crate) fn few_words(l: &Levels<'_>, k: usize) -> String {
    let mut all: Vec<(&String, usize)> = l.place[k].iter().map(|(w, &p)| (w, p)).collect();
    all.sort_by_key(|x| x.1);
    let said: Vec<&str> = all.iter().take(12).map(|x| x.0.as_str()).collect();
    format!("{}{}", said.join(", "), if all.len() > 12 { format!(" and {} more", all.len() - 12) } else { String::new() })
}
