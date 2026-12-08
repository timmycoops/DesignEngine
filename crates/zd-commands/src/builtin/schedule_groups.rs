//! The Groups card's engine side (decision 0122, D2c): [`schedule_groups`] is what its plan draws (each block in plan,
//! each leaf's group in every grouping and the Groups row that set it, the strings the rows name), and
//! `schedule.put_in_group` writes a range row for blocks picked on it, in the fewest words that keep exactly them.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, INPUT_COLUMN, ObjectId, Project, Table};

use super::schedule::{Given, SCHEDULES_LAYER, params_for, places_always, work_out};
use super::schedule_setup::{SETUP_PARTS, rows_written, setup_table, table_object, words_of};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// A string a Groups row names (inside it, split by it), in plan.
#[derive(Debug, Clone, Serialize)]
pub struct PlanStringView {
    pub name: String,
    pub closed: bool,
    pub points: Vec<[f64; 2]>,
}

/// A grouping as the plan colours it: its groups' words, and each leaf's group (an index into them) and the Groups row
/// that put it there (from 1; 0 where no row fits and the leaf is left to its block).
#[derive(Debug, Clone, Serialize)]
pub struct GroupingView {
    pub name: String,
    pub groups: Vec<String>,
    pub leaf_group: Vec<u32>,
    pub leaf_row: Vec<u32>,
    /// Whether its groups are made (every, length, split lines), named by their blocks a strip each.
    pub made: bool,
    /// Groups (a strip each for made ones), leaves in a group, leaves left to their block.
    pub counts: [usize; 3],
}

/// What the Groups card's plan shows (0122, D2c).
#[derive(Debug, Clone, Serialize)]
pub struct ScheduleGroupsView {
    /// The table's levels, top down, and the strip's and block's places among them.
    pub levels: Vec<String>,
    pub strip: usize,
    pub block: usize,
    /// Each block's words down to its block level, and its extent in plan (its leaves' solids'), none with no solid.
    pub blocks: Vec<Vec<String>>,
    pub extents: Vec<Option<[f64; 4]>>,
    /// Each leaf's block, and its horizon (its words below the block, an index into `horizons`).
    pub leaf_block: Vec<u32>,
    pub horizons: Vec<String>,
    pub leaf_horizon: Vec<u32>,
    pub groupings: Vec<GroupingView>,
    /// How many leaves each Groups row put in a group, by its row (from 1, at index row - 1).
    pub row_leaves: Vec<usize>,
    pub strings: Vec<PlanStringView>,
    /// Why the groups couldn't be worked out, where they couldn't: the plan then shows the blocks alone.
    pub refused: Option<String>,
}

/// The Groups card's plan of a schedule: its table's blocks in plan and each leaf's groups, worked out as a run works
/// them out (calculated columns first, the project's parameter tables read).
pub fn schedule_groups(project: &Project, id: ObjectId) -> Result<ScheduleGroupsView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let table_named = |id: Option<ObjectId>| id.and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some((o.clone(), t.clone())) } else { None });
    let (table_object, table) = table_named(s.table).ok_or_else(|| format!("{} has no table picked", o.name))?;
    let levels = table.level_names();
    let (strip, block) = zd_sched::tasks::strip_and_block(&levels)?;
    let words = table.level_words();
    let rows = table.rows();

    // Blocks in the table's order, each leaf's block and horizon.
    let mut block_at: HashMap<Vec<&str>, u32> = HashMap::new();
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut horizon_at: HashMap<String, u32> = HashMap::new();
    let mut horizons: Vec<String> = Vec::new();
    let (mut leaf_block, mut leaf_horizon) = (Vec::with_capacity(rows), Vec::with_capacity(rows));
    #[allow(clippy::needless_range_loop)] // r picks one row across every level's column
    for r in 0..rows {
        let key: Vec<&str> = (0..=block).map(|k| words[k][r].as_str()).collect();
        let b = *block_at.entry(key.clone()).or_insert_with(|| {
            blocks.push(key.iter().map(|w| w.to_string()).collect());
            (blocks.len() - 1) as u32
        });
        leaf_block.push(b);
        let below = (block + 1..levels.len()).map(|k| words[k][r].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" › ");
        let h = *horizon_at.entry(below.clone()).or_insert_with(|| {
            horizons.push(below);
            (horizons.len() - 1) as u32
        });
        leaf_horizon.push(h);
    }

    let layer_of = |o: &zd_core::Object| project.layer(o.layer).map(|l| l.name.clone()).unwrap_or_default();
    let places = places_always(project.objects().map(|o| &**o), &layer_of, &table_object, &table);
    let mut extents: Vec<Option<[f64; 4]>> = vec![None; blocks.len()];
    for (r, e) in places.extents.iter().enumerate() {
        let Some(e) = e else { continue };
        let b = leaf_block[r] as usize;
        extents[b] = Some(match extents[b] {
            None => *e,
            Some(x) => [x[0].min(e[0]), x[1].min(e[1]), x[2].max(e[2]), x[3].max(e[3])],
        });
    }

    let mut view = ScheduleGroupsView { levels: levels.clone(), strip, block, blocks, extents, leaf_block, horizons, leaf_horizon, groupings: Vec::new(), row_leaves: Vec::new(), strings: Vec::new(), refused: None };
    let Some((_, groups_table)) = table_named(s.groups) else { return Ok(view) };

    // The groups worked out as the check works them out: calculated columns first, so a field of the table a Groups row
    // reads is the one the run reads.
    let empty = Table::default();
    let part = |id: Option<ObjectId>| table_named(id).map(|(_, t)| t);
    let (p, r, c) = (part(s.processes), part(s.rates), part(s.calendars));
    let (e, d, k) = (part(s.equipment), part(s.downtime), part(s.dependencies));
    let params = params_for(project.objects().map(|o| &**o));
    let lookup = |id: ObjectId| project.object(id).cloned();
    let given = Given {
        table: &table,
        processes: p.as_deref().unwrap_or(&empty),
        rates: r.as_deref().unwrap_or(&empty),
        equipment: e.as_deref(),
        calendars: c.as_deref().unwrap_or(&empty),
        downtime: d.as_deref(),
        dependencies: k.as_deref(),
        groups: Some(&groups_table),
        places: Some(&places),
        params: Some(&params),
    };
    let worked = match work_out(given, &lookup) {
        Ok(w) => w,
        Err(e) => {
            view.refused = Some(e.replace("{table}", &table_object.name));
            return Ok(view);
        }
    };
    let tables = worked.tables(given);
    let group_rows = match zd_sched::group_rows_from_table(tables.groups.expect("given")) {
        Ok(g) => g,
        Err(e) => {
            view.refused = Some(e);
            return Ok(view);
        }
    };
    for row in &group_rows {
        let names: Vec<&String> = match &row.how {
            zd_sched::How::Inside(n) => vec![n],
            zd_sched::How::Split(ns) => ns.iter().collect(),
            _ => continue,
        };
        for n in names {
            let own: Vec<&zd_sched::PlanString> = places.strings.iter().filter(|s| s.name.eq_ignore_ascii_case(n)).collect();
            let named = if own.is_empty() { places.strings.iter().filter(|s| s.layer.eq_ignore_ascii_case(n)).collect() } else { own };
            for s in named {
                if !view.strings.iter().any(|v| v.name == s.name && v.points == s.points) {
                    view.strings.push(PlanStringView { name: s.name.clone(), closed: s.closed, points: s.points.clone() });
                }
            }
        }
    }
    let groups = match zd_sched::groups::work_out_with(tables.table, &group_rows, &places, &params) {
        Ok(g) => g,
        Err(e) => {
            view.refused = Some(e);
            return Ok(view);
        }
    };
    let strip_of: Vec<String> = (0..rows).map(|r| (0..=strip).map(|k| words[k][r].as_str()).collect::<Vec<_>>().join(" › ")).collect();
    let last_row = group_rows.iter().map(|g| g.row).max().unwrap_or(0);
    view.row_leaves = vec![0; last_row];
    for g in &groups.list {
        let mut at: HashMap<&str, u32> = HashMap::new();
        let mut names: Vec<String> = Vec::new();
        let leaf_group = g
            .words
            .iter()
            .map(|w| {
                *at.entry(w.as_str()).or_insert_with(|| {
                    names.push(w.clone());
                    (names.len() - 1) as u32
                })
            })
            .collect();
        for f in g.from.iter().flatten() {
            if let Some(n) = view.row_leaves.get_mut(f - 1) {
                *n += 1;
            }
        }
        let (groups_n, leaves, left) = g.counts(&strip_of);
        view.groupings.push(GroupingView {
            name: g.name.clone(),
            groups: names,
            leaf_group,
            leaf_row: g.from.iter().map(|f| f.map(|f| f as u32).unwrap_or(0)).collect(),
            made: g.made.iter().any(|m| *m),
            counts: [groups_n, leaves, left],
        });
    }
    Ok(view)
}

/// `schedule.put_in_group` (0122 decision 6): blocks picked on the Groups card's plan put in a group by a range row,
/// written in the fewest words that keep exactly those blocks (`strip: 3-5; block: B04-B09`), ahead of the grouping's
/// other rows so it wins; a row a run of strips that share their blocks. A schedule with no Groups table is given one.
/// One undo takes it back.
pub struct PutInGroup;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PutInGroupParams {
    pub schedule: ObjectId,
    /// The grouping (Area, Mining group); a new one is made by naming it.
    pub grouping: String,
    /// The group the blocks go in (North).
    pub group: String,
    /// The blocks, each its words from the table's top level down to its block level.
    pub blocks: Vec<Vec<String>>,
}

impl Command for PutInGroup {
    type Params = PutInGroupParams;
    const NAME: &'static str = "schedule.put_in_group";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Put picked blocks in a group: a range row in the schedule's Groups table, in the fewest words that keep exactly them, ahead of the grouping's other rows",
            inputs: vec![Field::object("schedule", zd_core::ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("grouping", FieldType::Text, "The grouping (Area, Mining group)"),
                Field::new("group", FieldType::Text, "The group they go in"),
                Field::new("blocks", FieldType::Text, "The blocks, each its words down to its block level"),
            ],
            outputs: vec![Field::object("groups", zd_core::ObjectKind::Table, "The Groups table, a row added")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: zd_core::ObjectKind::Schedule, found: o.kind() });
        };
        let (grouping, group) = (p.grouping.trim(), p.group.trim());
        if grouping.is_empty() || group.is_empty() {
            return Err(CommandError::Invalid("name the grouping and the group the blocks go in".into()));
        }
        if p.blocks.is_empty() {
            return Err(CommandError::Invalid("pick the blocks to put in the group".into()));
        }
        let table_id = s.table.ok_or_else(|| CommandError::Invalid(format!("{} has no table picked", o.name)))?;
        let table_o = table_object(inputs, table_id)?;
        let Body::Table(table) = &table_o.body else { unreachable!("a table") };
        let levels = table.level_names();
        if levels.iter().any(|l| l.eq_ignore_ascii_case(grouping)) {
            return Err(CommandError::Invalid(format!("{grouping} is a level of {}: name the grouping something else", table_o.name)));
        }
        let (strip, block) = zd_sched::tasks::strip_and_block(&levels).map_err(CommandError::Invalid)?;
        let ranges = range_rows(table, &levels, strip, block, &p.blocks).map_err(|e| CommandError::Invalid(format!("{}: {e}", table_o.name)))?;

        // The rows go ahead of the grouping's first row, so they win there; at the end for a new grouping.
        let added: Vec<Vec<(&str, String)>> = ranges.iter().map(|w| vec![("grouping", grouping.to_string()), ("group", group.to_string()), ("how", "range".to_string()), ("value", w.clone())]).collect();
        let picked = p.blocks.len();
        let blocks_said = format!("{} block{}", amount(picked), if picked == 1 { "" } else { "s" });
        let said_rows = ranges.join(" and ");
        match s.groups.and_then(|id| inputs.object(id).ok()) {
            Some(g) => {
                let Body::Table(t) = &g.body else { return Err(CommandError::Invalid(format!("{}'s groups {} isn't a table", o.name, g.name))) };
                let columns: Vec<String> = t.columns.iter().filter(|c| c.name != INPUT_COLUMN && !t.calculated.iter().any(|k| k.name == c.name)).map(|c| c.name.clone()).collect();
                let mut rows: Vec<Vec<String>> = (0..t.rows()).map(|r| columns.iter().map(|c| t.column(c).map(|k| words_of(&k.values, r)).unwrap_or_default()).collect()).collect();
                let gi = columns.iter().position(|c| c.eq_ignore_ascii_case("grouping"));
                let at = gi.and_then(|gi| rows.iter().position(|r| r[gi].trim().eq_ignore_ascii_case(grouping))).unwrap_or(rows.len());
                let mut all_columns = columns.clone();
                for (name, _) in &added[0] {
                    if !all_columns.iter().any(|c| c.eq_ignore_ascii_case(name)) {
                        all_columns.push(name.to_string());
                        for r in rows.iter_mut() {
                            r.push(String::new());
                        }
                    }
                }
                let new_rows: Vec<Vec<String>> = added.iter().map(|cells| all_columns.iter().map(|c| cells.iter().find(|(k, _)| c.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default()).collect()).collect();
                rows.splice(at..at, new_rows);
                let next = rows_written(t, &all_columns, &rows).map_err(|e| CommandError::Invalid(format!("{}: {e}", g.name)))?;
                let said = format!("{}: {grouping} {group} is {said_rows}, {blocks_said} (row {}, ahead of the grouping's other rows, so it wins there)", g.name, at + 1);
                Ok(Outcome::new(vec![Change::revise_body(g, Body::Table(Arc::new(next)))]).message(said))
            }
            None => {
                let columns = SETUP_PARTS.iter().find(|(k, _)| *k == "groups").expect("a groups part").1;
                let cells: Vec<Vec<String>> = added.iter().map(|cells| columns.iter().map(|c| cells.iter().find(|(k, _)| *k == *c).map(|(_, v)| v.clone()).unwrap_or_default()).collect()).collect();
                let rows: Vec<Vec<&str>> = cells.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
                let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
                let base = format!("{} groups", o.name);
                let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name");
                let id = ObjectId::new();
                let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
                let mut next = (**s).clone();
                next.groups = Some(id);
                let changes = vec![
                    Change::CreateAs { id, name: name.clone(), layer, attributes: Default::default(), body: Body::Table(Arc::new(setup_table(columns, &rows))) },
                    Change::revise_body(o, Body::Schedule(Arc::new(next))),
                ];
                Ok(Outcome::new(changes).message(format!("{}: made {name}; {grouping} {group} is {said_rows}, {blocks_said}", o.name)))
            }
        }
    }
}

fn amount(n: usize) -> String {
    zd_sched::amount(n as f64)
}

/// The filter words that keep exactly the picked blocks' leaves: the picked blocks of each strip as a short list, strips
/// whose lists are the same together, a level above the strip said only where the table has more than one word on it.
/// Read back, the words must fit exactly the picked leaves; where a short list would keep another block (a block named
/// out of its number's order), each block is written by name.
fn range_rows(table: &Table, levels: &[String], strip: usize, block: usize, picked: &[Vec<String>]) -> Result<Vec<String>, String> {
    let words = table.level_words();
    let rows = table.rows();
    let key = |r: usize| (0..=block).map(|k| words[k][r].as_str()).collect::<Vec<_>>();
    // Every block in the table's order, so a short list keeps the table's order.
    let mut order: Vec<Vec<&str>> = Vec::new();
    let mut seen: std::collections::HashSet<Vec<&str>> = std::collections::HashSet::new();
    for r in 0..rows {
        let k = key(r);
        if seen.insert(k.clone()) {
            order.push(k);
        }
    }
    let wanted: std::collections::HashSet<Vec<&str>> = picked.iter().map(|b| b.iter().map(|w| w.trim()).collect::<Vec<_>>()).collect();
    for b in &wanted {
        if b.len() != block + 1 {
            return Err(format!("a block is named by its {} words, {}: {} given", block + 1, levels[..=block].join(" › "), b.join(" › ")));
        }
        if !seen.iter().any(|k| k.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))) {
            return Err(format!("it has no block {}", b.join(" › ")));
        }
    }
    let is_picked = |k: &Vec<&str>| wanted.iter().any(|b| b.iter().zip(k).all(|(x, y)| x.eq_ignore_ascii_case(y)));
    let many = |k: usize| (0..rows).map(|r| words[k][r].as_str()).collect::<std::collections::HashSet<_>>().len() > 1;
    let say_level: Vec<bool> = (0..strip).map(many).collect();
    let name = |k: usize| levels[k].to_lowercase();

    // The picked blocks of each strip, in order; then strips sharing their blocks (and what's above them) together.
    let mut by_strip: Vec<(Vec<&str>, Vec<String>)> = Vec::new();
    for k in order.iter().filter(|k| is_picked(k)) {
        let strip_key = k[..=strip].to_vec();
        match by_strip.iter_mut().find(|(s, _)| *s == strip_key) {
            Some((_, bs)) => bs.push(k[block..].join(" › ")),
            None => by_strip.push((strip_key, vec![k[block..].join(" › ")])),
        }
    }
    let written = |short: bool| -> Vec<String> {
        let list = |ws: &[String]| if short { zd_core::table_model::positions_words(ws) } else { ws.join(", ") };
        let mut together: Vec<(Vec<&str>, Vec<String>, Vec<String>)> = Vec::new();
        for (s, bs) in &by_strip {
            let above = s[..strip].to_vec();
            match together.iter_mut().find(|(a, _, b)| *a == above && b == bs) {
                Some((_, strips, _)) => strips.push(s[strip].to_string()),
                None => together.push((above, vec![s[strip].to_string()], bs.clone())),
            }
        }
        together
            .iter()
            .map(|(above, strips, bs)| {
                let mut parts: Vec<String> = (0..strip).filter(|&k| say_level[k]).map(|k| format!("{}: {}", name(k), above[k])).collect();
                parts.push(format!("{}: {}", name(strip), list(strips)));
                parts.push(format!("{}: {}", name(block), list(bs)));
                parts.join("; ")
            })
            .collect()
    };
    let leaves_of = |rows_words: &[String]| -> Result<std::collections::BTreeSet<usize>, String> {
        let mut out = std::collections::BTreeSet::new();
        for w in rows_words {
            let when: BTreeMap<String, String> = zd_core::filter_from_words(w)?;
            out.extend(zd_core::leaves::rows_fitting(table, &when));
        }
        Ok(out)
    };
    let want: std::collections::BTreeSet<usize> = (0..rows).filter(|&r| is_picked(&key(r))).collect();
    for short in [true, false] {
        let rows_words = written(short);
        if leaves_of(&rows_words)? == want {
            return Ok(rows_words);
        }
    }
    Err("the picked blocks can't be said in words that keep only them (two blocks of one name on a strip?)".into())
}

/// Each block solid of a schedule's table with a number its leaf is given (`values`, a leaf a row of the table): the
/// Groups card colours the blocks in the view by their group this way, each group a colour (0122 decision 12).
pub fn leaf_values_by_solid(project: &Project, schedule: ObjectId, values: &[f64]) -> Result<Vec<(ObjectId, f64)>, String> {
    let o = project.object(schedule).ok_or_else(|| format!("no object {schedule}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let t = s.table.and_then(|id| project.object(id)).ok_or_else(|| format!("{} has no table picked", o.name))?;
    let Body::Table(table) = &t.body else { return Err(format!("{} isn't a table", t.name)) };
    if values.len() != table.rows() {
        return Err(format!("{} values for {}'s {} leaves", values.len(), t.name, table.rows()));
    }
    const COLUMN: &str = "schedule group colour";
    let mut with = (**table).clone();
    with.columns.push(zd_core::TableColumn::number(COLUMN, "", values.iter().map(|x| Some(*x)).collect()));
    let solids = project.objects().filter(|o| matches!(o.body, Body::Solid(_))).map(|o| (o.id, &o.attributes));
    Ok(crate::reserves_view::values_by_solid(&with, &t.attributes, COLUMN, false, solids))
}
