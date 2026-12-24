//! What the dependencies pad works by (decision 0134, DP3): one page's lines written at once, a set's or those in no set,
//! the other pages' as they were; the loop its lines make, on the pit; and picked solids as places in the table.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use zd_core::{Body, ObjectId, ObjectKind, Project};
use zd_sched::deps;

use super::schedule_names::{Setup, invalid};
use super::schedule_held::SetupCache;
use super::schedule_path_edits::cells_as_words;
use super::schedule_setup::{ReachView, checked_as_is, reach_on_solids};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// `schedule.set_dependencies` (0134, decisions 7, 12 and 13): every dependency of a set written in place of those it had,
/// or with no set named, those that are for every pit. A line is its cells by the Dependencies table's column names. A
/// scenario still on the three rules it has without a table keeps them, written out, when a set's lines are its first.
/// One undo.
pub struct SetDependencies;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetDependenciesParams {
    pub schedule: ObjectId,
    /// The set the lines are of; empty for those in no set, which every pit goes by.
    #[serde(default)]
    pub set: String,
    /// Its lines top to bottom; none leaves it with none.
    #[serde(deserialize_with = "cells_as_words")]
    pub lines: Vec<BTreeMap<String, String>>,
}

impl Command for SetDependencies {
    type Params = SetDependenciesParams;
    const NAME: &'static str = "schedule.set_dependencies";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Write every dependency of a set at once, in place of those it had; or with no set, those for every pit. The other sets' stay as they are",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("set", FieldType::Text, "The set the lines are of; empty for those every pit goes by, which is where what ties pits together goes"),
                Field::new("lines", FieldType::Text, "Its lines top to bottom, each its cells by name: rule, on, processes, where, group, horizon, order, within, at, lag, until, from, to, note"),
            ],
            outputs: vec![Field::object("dependencies", ObjectKind::Table, "The Dependencies table, the set's lines written")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let asked = p.set.trim();
        let sets = setup.part("sets");
        // As the Sets table writes it.
        let set = match sets.named("set", asked).first() {
            _ if asked.is_empty() => String::new(),
            Some(&r) => sets.cell(r, "set").to_string(),
            None => return Err(invalid(format!("{} has no set named {asked}: make it first", setup.o.name))),
        };
        let page = if set.is_empty() { "the dependencies for every pit".to_string() } else { format!("{set}'s dependencies") };
        let rules = setup.part("dependencies");
        let known: Vec<String> = deps::COLUMNS.iter().chain(&deps::LINE_COLUMNS).map(|c| c.to_string()).chain(rules.columns.iter().cloned()).collect();
        let mut lines = Vec::with_capacity(p.lines.len());
        for (i, given) in p.lines.iter().enumerate() {
            let bad = |e: String| invalid(format!("{page}, line {}: {e}", i + 1));
            let mut cells: BTreeMap<String, String> = BTreeMap::new();
            for (name, value) in given {
                let column = known.iter().find(|c| c.eq_ignore_ascii_case(name.trim())).ok_or_else(|| bad(format!("{name} isn't a column of the dependencies")))?;
                let value = value.trim();
                if column.eq_ignore_ascii_case("set") {
                    if !value.is_empty() && !value.eq_ignore_ascii_case(&set) {
                        return Err(bad(format!("it's of the set {value}")));
                    }
                } else {
                    cells.insert(column.clone(), value.to_string());
                }
            }
            if !set.is_empty() {
                cells.insert("set".into(), set.clone());
            }
            lines.push(cells);
        }
        if rules.o.is_none() && !set.is_empty() {
            let usual: Vec<BTreeMap<String, String>> = deps::default_rules().iter().map(|r| [("rule".to_string(), r.kind.words().to_string())].into()).collect();
            rules.replace(&[], &usual);
        }
        let had: Vec<usize> = (0..rules.rows.len()).filter(|&r| rules.cell(r, "set").eq_ignore_ascii_case(&set)).collect();
        if lines.is_empty() && had.is_empty() && rules.o.is_some() {
            return Err(invalid(format!("{} has none of {page} to take away", setup.o.name)));
        }
        let so_many = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
        let said = match (lines.len(), had.len()) {
            (0, n) => format!("{page} taken away, {}", so_many(n)),
            (n, 0) => format!("{page} written, {}", so_many(n)),
            (n, m) => format!("{page} written, {} in place of {m}", so_many(n)),
        };
        rules.replace(&had, &lines);
        setup.written(inputs, said)
    }
}

/// A loop the dependencies make (0134, decision 14): the rows of the Dependencies table in it, and its blocks.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LoopView {
    /// From 1; none for one of the three rules a schedule has with no table.
    pub rows: Vec<usize>,
    pub reach: ReachView,
}

/// The loop a schedule's dependencies make, its blocks strong on the scheduled table's solids; none where they make none,
/// or aren't linked for another reason.
pub fn schedule_loop(held: &SetupCache, project: &Project, id: ObjectId) -> Result<Option<LoopView>, String> {
    let (_, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let Some(l) = &checked.check.looped else { return Ok(None) };
    let mut level = vec![0u8; l.plan.words.len()];
    l.tasks.iter().flat_map(|&k| &l.plan.tasks[k].parts).for_each(|&(leaf, _)| level[leaf] = 2);
    let mut reach = reach_on_solids(held, project, table_object, &t, &l.plan, &level);
    let n = l.tasks.len();
    reach.said = format!("{n} task{} each waiting for the next, round to the first; {} solids shown", if n == 1 { "" } else { "s" }, reach.ids.len());
    Ok(Some(LoopView { rows: l.rules.iter().filter_map(|&r| l.plan.rules[r].row).collect(), reach }))
}

/// Each solid's place in the scheduled table, its words from the top level down as the table has them; empty for one that
/// isn't in it. Read whether or not the check passes.
pub fn schedule_places(project: &Project, id: ObjectId, solids: &[ObjectId]) -> Result<Vec<Vec<String>>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let table_object = s.table.and_then(|t| project.object(t)).ok_or_else(|| format!("{} has no table to schedule yet", o.name))?;
    let Body::Table(t) = &table_object.body else { return Err(format!("{} isn't a table", table_object.name)) };
    let (levels, defaults, case) = (zd_core::leaves::levels(t), zd_core::leaves::level_defaults(t), zd_core::leaves::case_of(&table_object.attributes));
    let names = t.level_names();
    let order: Vec<Option<usize>> = names.iter().map(|l| levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let low = |w: &str| w.trim().to_lowercase();
    let words = t.level_words();
    let at: HashMap<Vec<String>, usize> = (0..t.rows()).map(|r| (words.iter().map(|w| low(&w[r])).collect(), r)).collect();
    Ok(solids
        .iter()
        .map(|&id| {
            let Some(solid) = project.object(id).filter(|x| matches!(x.body, Body::Solid(_)) && zd_core::leaves::case_of(&x.attributes) == case) else { return Vec::new() };
            let leaf = zd_core::leaves::leaf_of(&levels, &defaults, &solid.attributes);
            let key: Vec<String> = order.iter().map(|k| k.map(|k| low(&leaf[k])).unwrap_or_default()).collect();
            at.get(&key).map(|&r| words.iter().map(|w| w[r].trim().to_string()).collect()).unwrap_or_default()
        })
        .collect())
}
