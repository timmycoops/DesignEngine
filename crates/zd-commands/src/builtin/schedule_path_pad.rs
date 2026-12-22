//! What the path pad reads as a path is typed (decision 0133, PP3): the scheduled table's own words, to colour, check and
//! offer the places a line names, and what a line's tasks can be filtered by.

use std::collections::HashMap;

use serde::Serialize;
use zd_core::{Body, ColumnValues, INPUT_COLUMN, ObjectId, Project, Table};

use super::schedule_held::SetupCache;
use super::schedule_setup::checked_setup;

/// The scheduled table's levels as a line's place names them: each level's words, once each in the table's order, and the
/// table's blocks.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PathWordsView {
    pub levels: Vec<String>,
    pub words: Vec<Vec<String>>,
    /// Each block once, in the table's order: its words down to the block, each by its place in its level's `words`.
    pub blocks: Vec<Vec<u32>>,
}

/// The words of the schedule's table, whether or not its check passes, so a path that keeps it from passing still reads.
pub fn schedule_path_words(project: &Project, id: ObjectId) -> Result<PathWordsView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let table = s.table.and_then(|t| project.object(t)).and_then(|t| if let Body::Table(t) = &t.body { Some(t) } else { None });
    let t = table.ok_or_else(|| format!("{} has no table to schedule yet", o.name))?;
    let levels = t.level_names();
    let depth = zd_sched::tasks::strip_and_block(&levels).map_or(levels.len(), |(_, block)| block + 1);
    let words = t.level_words();
    let mut out = PathWordsView { words: vec![Vec::new(); levels.len()], levels, ..PathWordsView::default() };
    let mut place: Vec<HashMap<&str, u32>> = vec![HashMap::new(); words.len()];
    let mut seen = std::collections::HashSet::new();
    let mut last: Vec<u32> = Vec::new();
    for r in 0..t.rows() {
        let at: Vec<u32> = words
            .iter()
            .enumerate()
            .map(|(lv, w)| {
                let w = w[r].trim();
                *place[lv].entry(w).or_insert_with(|| {
                    out.words[lv].push(w.to_string());
                    out.words[lv].len() as u32 - 1
                })
            })
            .collect();
        let block = at[..depth].to_vec();
        // A row is mostly in the block of the row before.
        if block != last && seen.insert(block.clone()) {
            out.blocks.push(block.clone());
        }
        last = block;
    }
    Ok(out)
}

/// What a line's tasks can be filtered by: how many there are, and each field they differ in.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct LineFieldsView {
    /// The process's tasks at the place.
    pub tasks: usize,
    pub fields: Vec<LineFieldView>,
    /// The asked field's value on each of those tasks that has one, low first; empty for a field of words.
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct LineFieldView {
    pub name: String,
    pub unit: String,
    /// A field of numbers: its lowest and highest on those tasks.
    pub range: Option<[f64; 2]>,
    /// A field of words: each with how many tasks have it, in the table's order.
    pub words: Vec<(String, usize)>,
}

/// More different words than this and a field is one a planner types, not picks from.
const MOST_WORDS: usize = 40;

/// What a line at `place` (as the Paths table keeps it) can be filtered by, for a process. Levels are left out: a line
/// names them in its place. Refused while the check doesn't pass.
pub fn schedule_line_fields(held: &SetupCache, project: &Project, id: ObjectId, process: &str, place: &str, field: Option<&str>) -> Result<LineFieldsView, String> {
    let (o, _, t, ready) = checked_setup(held, project, id)?;
    let plan = &ready.plan;
    let p = plan.processes.iter().position(|x| x.name.eq_ignore_ascii_case(process.trim())).ok_or_else(|| format!("{} has no process {process}", o.name))?;
    // The groupings on it, so a line is filtered by a planner's own groups as by any words.
    let t: &Table = &plan.groups.on(&held.worked_out(&t, project));
    let when = zd_core::filter_from_words(place).map_err(|e| format!("place {e}"))?;
    let mut keeps = vec![false; t.rows()];
    for r in zd_core::leaves::rows_fitting(t, &when) {
        keeps[r] = true;
    }
    let rows: Vec<usize> = plan.tasks.iter().filter(|k| k.process == p && keeps[k.row]).map(|k| k.row).collect();
    let mut out = LineFieldsView { tasks: rows.len(), ..LineFieldsView::default() };
    for c in t.columns.iter().filter(|c| c.name != INPUT_COLUMN && !plan.levels.iter().any(|l| l.eq_ignore_ascii_case(&c.name))) {
        let mut view = LineFieldView { name: c.name.clone(), unit: c.unit.clone(), ..LineFieldView::default() };
        match &c.values {
            ColumnValues::Number(v) => {
                let mut mine: Vec<f64> = rows.iter().filter_map(|&r| v[r]).filter(|x| x.is_finite()).collect();
                mine.sort_by(f64::total_cmp);
                let (Some(&low), Some(&high)) = (mine.first(), mine.last()) else { continue };
                if field.is_some_and(|f| f.trim().eq_ignore_ascii_case(&c.name)) {
                    out.values = mine;
                }
                if low == high {
                    continue;
                }
                view.range = Some([low, high]);
            }
            ColumnValues::Text(v) => {
                let mut at: HashMap<&str, usize> = HashMap::new();
                for w in rows.iter().filter_map(|&r| v[r].as_deref()).map(str::trim).filter(|w| !w.is_empty()) {
                    match at.get(w) {
                        Some(&k) => view.words[k].1 += 1,
                        None if view.words.len() > MOST_WORDS => break,
                        None => {
                            at.insert(w, view.words.len());
                            view.words.push((w.to_string(), 1));
                        }
                    }
                }
                if !(2..=MOST_WORDS).contains(&view.words.len()) {
                    continue;
                }
            }
        }
        out.fields.push(view);
    }
    Ok(out)
}
