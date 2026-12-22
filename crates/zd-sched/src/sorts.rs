//! A planner's own sorts (decision 0133, decision 6): what comes first on a path line and what breaks a tie, kept under a
//! name any line's `order` may use. A part of the scenario, as its groups are.
//!
//! The Sorts table has a row a sort: `sort`, its name, and `by`, what it goes by as a line's `order` writes it, a comma
//! list with a way round for each: `waste / coal_t down, strip`. A line naming it down goes by all of it the other way
//! round. A sort can't go by another sort.

use zd_core::Table;

use crate::inputs::words_or_empty;
use crate::paths::directed;

/// The columns a new Sorts table is made with.
pub const COLUMNS: [&str; 2] = ["sort", "by"];

/// A row of the Sorts table.
#[derive(Debug, Clone, PartialEq)]
pub struct Sort {
    /// Its row in the Sorts table, from 1.
    pub row: usize,
    pub name: String,
    /// What it goes by, first to last, each with its way round as written: `ash up`.
    pub by: Vec<String>,
}

/// Why a name can't be a sort's (or a grouping's a line goes by); none where it can. A line's `order` is a comma list
/// whose names may be one over another or end in a way round, so a name that reads as any of those would be misread.
pub fn name_refused(name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("give it a name".into());
    }
    if n.contains(',') || n.contains(';') || n.contains(':') || n.contains(" / ") {
        return Some(format!("{n:?} can't be a name: a path line reads commas, colons, semicolons and \" / \" as its own"));
    }
    if directed(n).0 != n {
        return Some(format!("{n:?} can't be a name: its end reads as a way round (up or down)"));
    }
    None
}

/// The sorts, refused where one has the name of a level, a field or a grouping of the scheduled table (its groupings on
/// it as columns): a line naming it couldn't say which it meant.
pub fn named_apart(sorts: Vec<Sort>, table: &Table) -> Result<Vec<Sort>, String> {
    match sorts.iter().find(|s| table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(&s.name))) {
        Some(s) => Err(format!("sorts row {}: {} is the name of a level, field or grouping too: name the sort something else", s.row, s.name)),
        None => Ok(sorts),
    }
}

/// The Sorts table read, empty rows passed over. A sort with no name, nothing to go by, another's name, or going by
/// another sort is refused, naming its row.
pub fn sorts_from_table(table: &Table) -> Result<Vec<Sort>, String> {
    let (names, bys) = (words_or_empty(table, "sort"), words_or_empty(table, "by"));
    let mut out: Vec<Sort> = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        if names[r].is_empty() && bys[r].is_empty() {
            continue;
        }
        if let Some(why) = name_refused(&names[r]) {
            return Err(format!("sorts row {row}: {why}"));
        }
        let by: Vec<String> = bys[r].split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect();
        if by.is_empty() {
            return Err(format!("sorts row {row}: {} says nothing to go by", names[r]));
        }
        if let Some(same) = out.iter().find(|s| s.name.eq_ignore_ascii_case(&names[r])) {
            return Err(format!("sorts row {row}: {} is the name of row {} too", names[r], same.row));
        }
        out.push(Sort { row, name: names[r].clone(), by });
    }
    for s in &out {
        if let Some(other) = s.by.iter().map(|b| directed(b).0).find(|b| out.iter().any(|o| o.name.eq_ignore_ascii_case(b))) {
            return Err(format!("sorts row {}: {} goes by {other}, which is a sort itself: write out what that one goes by", s.row, s.name));
        }
    }
    Ok(out)
}
