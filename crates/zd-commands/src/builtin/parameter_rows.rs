//! What a parameter's rows take in (decision 0157): how many of its table's blocks each row fits, which rows touch a range
//! typed, the value a picked block takes in each column and the row it comes from, and picked blocks written as the
//! range a new row is for. Asked on the rows as edited, saved or not.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;
use zd_core::leaves::{leaf_of, rows_fitting};
use zd_core::ranges::{RANGE_KEY, Ranges};
use zd_core::{Body, Object, ObjectId, ParameterTable, Picked, Project, Table};

use crate::CommandError;

/// A parameter's rows against the table it's read for.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ParameterRows {
    /// The table its rows are counted on; none where none reads it.
    pub table: Option<String>,
    pub table_id: Option<ObjectId>,
    /// What's counted: its block level's name, or `row` where it has none.
    pub counted: String,
    /// Each row's blocks: every one where it has no filter; none where it filters by something the table has no column
    /// for (the material of a piece), which can't be counted there.
    pub blocks: Vec<Option<usize>>,
    /// Whether each row touches the range asked about: some block of the table in both.
    pub touches: Vec<bool>,
    /// What's wrong with a row's range, or the one asked about, in words: a range by a name the table hasn't.
    pub said: Vec<String>,
}

/// The table a parameter is read for: the one it belongs to, else the first that reads it, itself or by its dataflow.
pub fn table_read_for(project: &Project, parameter: ObjectId) -> Option<Arc<Object>> {
    let of = |id: ObjectId| project.object(id).filter(|o| matches!(o.body, Body::Table(_))).cloned();
    if let Some(t) = project.object(parameter).and_then(|o| zd_core::recipe::owner_of(&o.attributes)).and_then(of) {
        return Some(t);
    }
    project
        .objects()
        .find(|o| match &o.body {
            Body::Table(t) => t.has_setup() && zd_core::recipe::recipe_of(project, t).tables.contains(&parameter) || t.calculated.iter().any(|c| c.reads_parameters(parameter)),
            _ => false,
        })
        .cloned()
}

/// A parameter table with its rows' ranges by name, as they're read and typed.
pub fn ranges_by_name(project: &Project, parameter: ObjectId, t: &ParameterTable) -> ParameterTable {
    match table_read_for(project, parameter).as_deref().map(|o| &o.body) {
        Some(Body::Table(of)) if t.names_a_range() => t.with_range_names(&of.ranges),
        _ => t.clone(),
    }
}

/// The filters of a row the table has columns for, and whether that's all of them.
fn known(t: &Table, when: &BTreeMap<String, String>) -> (BTreeMap<String, String>, bool) {
    let said = |v: &String| !v.trim().is_empty();
    let has = |k: &String| k.eq_ignore_ascii_case(RANGE_KEY) || t.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
    let kept: BTreeMap<String, String> = when.iter().filter(|(k, v)| said(v) && has(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let all = when.iter().all(|(k, v)| !said(v) || has(k));
    (kept, all)
}

/// Each row's blocks, and the rows that touch `looked`, on the table the parameter is read for. `content` is the rows as
/// edited.
pub fn parameter_rows(project: &Project, parameter: ObjectId, content: &ParameterTable, looked: &BTreeMap<String, String>) -> Result<ParameterRows, CommandError> {
    let Some(object) = table_read_for(project, parameter) else {
        return Ok(ParameterRows { counted: "row".into(), blocks: vec![None; content.rows.len()], touches: vec![true; content.rows.len()], ..Default::default() });
    };
    let Body::Table(t) = &object.body else { unreachable!("a table") };
    let mut out = ParameterRows { table: Some(object.name.clone()), table_id: Some(object.id), ..Default::default() };
    // A block is a leaf's words down to the level above the seam, where the table has one; each leaf's block by number.
    let levels = t.level_names();
    let place = zd_sched::tasks::strip_and_block(&levels).ok();
    out.counted = place.map_or_else(|| "row".to_string(), |(_, b)| levels[b].to_lowercase());
    let words = t.level_words();
    let mut numbers: BTreeMap<Vec<&str>, usize> = BTreeMap::new();
    let block_of: Vec<usize> = (0..t.rows())
        .map(|r| {
            let Some((_, b)) = place else { return r };
            let next = numbers.len();
            *numbers.entry(words[..=b].iter().map(|w| w[r].as_str()).collect()).or_insert(next)
        })
        .collect();
    let blocks_in = |rows: &[usize]| rows.iter().map(|&r| block_of[r]).collect::<BTreeSet<_>>().len();
    let (looked_by, _) = known(t, looked);
    let inside: Option<BTreeSet<usize>> = match zd_core::ranges::check(&t.ranges, &looked_by, None) {
        Ok(()) if looked.values().all(|v| v.trim().is_empty()) => None,
        Ok(()) => Some(rows_fitting(t, &looked_by).into_iter().collect()),
        Err(e) => {
            out.said.push(e);
            None
        }
    };
    // Words the table has no column for (`material: coal`) are held against the row's own.
    let others: Vec<(&String, &String)> = looked.iter().filter(|(k, v)| !v.trim().is_empty() && !looked_by.contains_key(*k)).collect();
    for (i, row) in content.rows.iter().enumerate() {
        let (when, all) = known(t, &row.when);
        if let Err(e) = zd_core::ranges::check(&t.ranges, &when, None) {
            out.said.push(format!("row {}: {e}", i + 1));
            out.blocks.push(Some(0));
            out.touches.push(false);
            continue;
        }
        let fits = rows_fitting(t, &when);
        out.blocks.push(all.then(|| blocks_in(&fits)));
        let same_words = others.iter().all(|(k, v)| row.when.iter().find(|(w, _)| w.eq_ignore_ascii_case(k)).is_none_or(|(_, w)| w.trim().is_empty() || w.trim().eq_ignore_ascii_case(v.trim())));
        out.touches.push(same_words && inside.as_ref().is_none_or(|i| fits.iter().any(|r| i.contains(r))));
    }
    Ok(out)
}

/// The value a picked solid takes in each column of the tables `ids`, and the row it comes from, with the ranges it's in
/// (0157); `edited` a table's rows as they stand unsaved.
pub fn parameters_for_solid(project: &Project, ids: &[ObjectId], edited: Option<(ObjectId, &ParameterTable)>, solid: ObjectId) -> Option<Picked> {
    let object = project.object(solid).filter(|o| matches!(o.body, Body::Solid(_)))?;
    let bodies: Vec<&ParameterTable> = ids
        .iter()
        .filter_map(|id| match edited {
            Some((e, t)) if e == *id => Some(t),
            _ => project.object(*id).and_then(|o| if let Body::ParameterTable(t) = &o.body { Some(t.as_ref()) } else { None }),
        })
        .collect();
    let table = ids.iter().find_map(|&id| table_read_for(project, id));
    let attributes = match table.as_deref().map(|o| &o.body) {
        Some(Body::Table(t)) if bodies.iter().any(|t| t.names_a_range()) => Ranges::of(t).carrying(&object.attributes),
        _ => object.attributes.clone(),
    };
    Some(ParameterTable::picked(&bodies, &attributes))
}

/// A picked solid by its place in the table that reads these parameters, in words: `Strip 5, block B2, seam L`, a level
/// every leaf shares (the pit) left out. Its name where no table reads them or it's on none of its levels.
pub fn solid_in_words(project: &Project, ids: &[ObjectId], solid: ObjectId) -> Option<String> {
    let object = project.object(solid)?;
    let table = ids.iter().find_map(|&id| table_read_for(project, id));
    let Some(Body::Table(t)) = table.as_deref().map(|o| &o.body) else { return Some(object.name.clone()) };
    let levels = t.level_names();
    let words = t.level_words();
    let leaf = leaf_of(&levels, &t.level_defaults(), &object.attributes);
    let said: Vec<String> = (0..levels.len())
        .filter(|&k| !leaf[k].is_empty() && words[k].iter().any(|w| *w != words[k][0]))
        .map(|k| format!("{} {}", levels[k].to_lowercase(), leaf[k]))
        .collect();
    let Some(first) = said.first().and_then(|s| s.chars().next()) else { return Some(object.name.clone()) };
    Some(format!("{}{}", first.to_uppercase(), &said.join(", ")[first.len_utf8()..]))
}

/// Picked solids as the ranges a new row is for, in the fewest words that keep exactly them (`strip: 4-6; seam: L`): one
/// for each run of strips that share their blocks.
pub fn range_of_solids(project: &Project, parameter: ObjectId, solids: &[ObjectId]) -> Result<Vec<String>, CommandError> {
    let said = CommandError::Invalid;
    let object = table_read_for(project, parameter).ok_or_else(|| said("no table reads this parameter, so there are no blocks to name: type the range".into()))?;
    let Body::Table(t) = &object.body else { unreachable!("a table") };
    let levels = t.level_names();
    let (strip, block) = zd_sched::tasks::strip_and_block(&levels).map_err(|e| said(format!("{}: {e}", object.name)))?;
    let (words, defaults) = (t.level_words(), t.level_defaults());
    let lower = |leaf: &[String]| leaf.iter().map(|w| w.trim().to_lowercase()).collect::<Vec<_>>();
    let mut leaves_by_block: BTreeMap<Vec<String>, Vec<Vec<String>>> = BTreeMap::new();
    for r in 0..t.rows() {
        let leaf: Vec<String> = words.iter().map(|w| w[r].clone()).collect();
        leaves_by_block.entry(lower(&leaf[..=block])).or_default().push(leaf);
    }
    let mut picked: Vec<Vec<String>> = Vec::new();
    let mut outside = 0usize;
    for o in solids.iter().filter_map(|&id| project.object(id)).filter(|o| matches!(o.body, Body::Solid(_))) {
        let leaf = leaf_of(&levels, &defaults, &o.attributes);
        let found = leaves_by_block.get(&lower(&leaf[..=block]));
        // A solid of one seam is that leaf; one that says no seam is its whole block.
        let whole = leaf[block + 1..].iter().all(|w| w.is_empty());
        let mine: Vec<&Vec<String>> = found.into_iter().flatten().filter(|l| whole || lower(l) == lower(&leaf)).collect();
        outside += usize::from(mine.is_empty());
        for l in mine {
            if !picked.contains(l) {
                picked.push(l.clone());
            }
        }
    }
    if picked.is_empty() {
        return Err(said(if outside == 0 { "pick the blocks the row is for".into() } else { format!("none of the {outside} solids picked is a block of {}", object.name) }));
    }
    if outside > 0 {
        return Err(said(format!("{outside} of the solids picked {} no block of {}: leave {} out", if outside == 1 { "is" } else { "are" }, object.name, if outside == 1 { "it" } else { "them" })));
    }
    if levels.len() == block + 1 {
        return zd_sched::paths::blocks_in_words(t, &levels, strip, block, &picked).map_err(|e| said(format!("{}: {e}", object.name)));
    }
    zd_sched::paths::leaves_in_words(t, &levels, strip, block, &picked).map_err(|e| said(format!("{}: {e}", object.name)))
}
