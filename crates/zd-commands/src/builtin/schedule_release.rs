//! A schedule's release logic on its table's solids (decision 0134): every dependency read together, before any equipment
//! and with no run. The step each task is released on, how many links the rules made and how many are needed, and what a
//! picked block waits for. A rule can be left out to see what the pit does without it; nothing is written.

use std::sync::Arc;

use serde::Serialize;
use zd_core::{LayerId, ObjectId, Project};
use zd_sched::{Plan, Rule, RuleKind};

use super::schedule_held::{Released, SetupCache};
use super::schedule_setup::{GapsView, checked_plan};

/// A dependency and what it adds, read with the rest.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReleaseLineView {
    /// Its row in the dependencies table; none for the rules a schedule has with no table.
    pub row: Option<usize>,
    pub name: String,
    /// What it asks for, in words.
    pub says: String,
    /// Switched on in its table.
    pub on: bool,
    /// Whether it makes links, so leaving it out can change a step: a hold has only a date, a blast unit only makes tasks.
    pub links: bool,
    /// Left out here, to try.
    pub left_out: bool,
    pub made: usize,
    pub needed: usize,
    /// The gaps it filled: blocks without the seam it names, strips without the group.
    pub gaps: GapsView,
    /// The set of pits it's for; empty is every pit.
    pub set: String,
    /// The rules whose needed links cover the rest of its own, by their place in the list, the most first.
    pub by: Vec<usize>,
}

/// A schedule's release logic. The lists a number a solid or a task cross to the view as binary ([`ReleaseView::packed`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReleaseView {
    /// The project's generation the solids are of: asked again of the same one, they needn't be sent again.
    pub generation: u64,
    /// The table's solids; none where the asker has them.
    pub ids: Option<Vec<String>>,
    /// The layers they're on, each once.
    pub layers: Vec<LayerId>,
    pub processes: Vec<String>,
    /// Tasks released on each step, a list a process.
    pub released: Vec<Vec<u32>>,
    pub tasks: usize,
    pub steps: usize,
    pub made: usize,
    pub needed: usize,
    pub lines: Vec<ReleaseLineView>,
    /// Tasks whose look back stopped at its limit, so a covered link may be among those needed.
    pub stopped: usize,
    /// How long it all took here (ms).
    pub ms: f64,
    /// Each solid's leaf, as many as the ids.
    #[serde(skip)]
    pub leaf: Vec<u32>,
    /// Each leaf's tasks are those from `leaf_from[k]` to `leaf_from[k + 1]`, by step.
    #[serde(skip)]
    pub leaf_from: Vec<u32>,
    /// The step and the process of each.
    #[serde(skip)]
    pub step: Vec<u32>,
    #[serde(skip)]
    pub process: Vec<u32>,
}

impl ReleaseView {
    /// The view as bytes, little-endian: the four lists (`leaf`, `leaf_from`, `step`, `process`) as u32s, the rest as
    /// JSON, then five u32s, the length of each list and of the JSON.
    pub fn packed(&self) -> Result<Vec<u8>, String> {
        let json = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        let lists = [&self.leaf, &self.leaf_from, &self.step, &self.process];
        let mut out = Vec::with_capacity(4 * lists.iter().map(|l| l.len()).sum::<usize>() + json.len() + 20);
        for x in lists.into_iter().flatten() {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out.extend_from_slice(&json);
        for n in lists.map(|l| l.len()).into_iter().chain([json.len()]) {
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
        Ok(out)
    }
}

/// A link a task needs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleaseWaitView {
    /// The task waited for and the step it's released on, from 0.
    pub task: String,
    pub step: u32,
    /// The rule that made the link, and its lag in words.
    pub rule: String,
    pub lag: String,
}

/// What one task of a picked block waits for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleaseWhyView {
    pub task: String,
    pub step: u32,
    /// By its needed links, the last released first.
    pub waits: Vec<ReleaseWaitView>,
    /// Links covered by those.
    pub covered: usize,
    /// How many tasks wait for this one, by needed links.
    pub lets_go: usize,
    /// The rolling ramp that leaves it standing for good, so there's no task to wait (0142).
    pub stays: Option<String>,
}

fn makes_links(rule: &Rule) -> bool {
    // A rolling ramp's other half is what it leaves the other rules out of, so it's tried by switching its line off.
    !matches!(rule.kind, RuleKind::Hold | RuleKind::BlastUnit | RuleKind::RollingRamp)
}

/// A rule in a planner's words.
fn says(rule: &Rule, levels: &[String]) -> String {
    let group = if rule.group.is_empty() { "block" } else { rule.group.as_str() };
    // The table's levels from the top down, then whatever else it names.
    let filter = |f: &std::collections::BTreeMap<String, String>| {
        let mut words: Vec<_> = f.iter().collect();
        words.sort_by_key(|(k, _)| levels.iter().position(|l| l.eq_ignore_ascii_case(k)).unwrap_or(levels.len()));
        words.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")
    };
    let place = |f: &std::collections::BTreeMap<String, String>, processes: &[String]| if processes.is_empty() { filter(f) } else { format!("{} of {}", processes.join(", "), filter(f)) };
    let mut said = match rule.kind {
        RuleKind::ProcessOrder => "In each block, each process after the one before it".into(),
        RuleKind::DownTheStack => "In each block, the seam above before the seam below".into(),
        RuleKind::AlongTheStrip => format!("Along each strip, {group} by {group}"),
        RuleKind::BlocksLevel => {
            let within = if rule.within.is_empty() { "1 bench".into() } else { rule.within.join(", ") };
            format!("Along each strip, no block more than {within} below the ones beside it")
        },
        RuleKind::AcrossStrips if rule.at.is_empty() => format!("{group}: all of it on a strip before the same on the next strip starts"),
        RuleKind::AcrossStrips => format!("{group}: finished to {} on a strip before the same on the next strip starts", rule.at),
        RuleKind::BlastUnit => format!("Blasted together: {}, by {}", if rule.group.is_empty() { "a block" } else { group }, if rule.horizon.is_empty() { "seam" } else { &rule.horizon }),
        RuleKind::Hold => format!("Held back: {}", if rule.when.is_empty() { "everything".into() } else { filter(&rule.when) }),
        RuleKind::Link => format!("{} before {}", filter(&rule.from), filter(&rule.to)),
        RuleKind::RollingRamp => format!("{}: what it leaves standing in each strip waits for the next strip dug down to there", rule.name),
        RuleKind::Before => format!("{} finished before {} starts", place(&rule.from, if rule.from_processes.is_empty() { &rule.processes } else { &rule.from_processes }), place(&rule.to, if rule.to_processes.is_empty() { &rule.processes } else { &rule.to_processes })),
    };
    if !rule.within.is_empty() && rule.kind != RuleKind::BlocksLevel {
        said.push_str(&format!(", within {}", rule.within.join(", ")));
    }
    if rule.kind != RuleKind::Hold && !rule.when.is_empty() {
        said.push_str(&format!(", where {}", filter(&rule.when)));
    }
    said
}

/// The plan's release logic with the rules at `off` left out: the plan's own with none.
pub(super) fn logic(held: &SetupCache, plan: &Arc<Plan>, off: &[usize]) -> Result<Released, String> {
    if let Some(i) = off.iter().find(|&&i| plan.rules.get(i).is_none_or(|r| !makes_links(r))) {
        return Err(format!("dependency {} can't be left out to try", i + 1));
    }
    held.released(plan, off)
}

/// The release logic of a schedule's tasks with the rules at `off` (their places in the list, from 0) left out. The
/// solids are sent only where `have`, the generation the asker has them of, isn't the project's.
pub fn schedule_release(held: &SetupCache, project: &Project, id: ObjectId, off: &[usize], have: Option<u64>) -> Result<ReleaseView, String> {
    let started = std::time::Instant::now();
    let (table_object, t, plan) = checked_plan(held, project, id)?;
    let logic = logic(held, &plan, off)?.logic;
    // Each leaf's tasks: counted, then put in their places in the order of their steps.
    let mut released = vec![vec![0u32; logic.released.len()]; plan.processes.len()];
    let mut leaf_from = vec![0u32; plan.words.len() + 1];
    for (task, &s) in plan.tasks.iter().zip(&logic.step) {
        released[task.process][s as usize] += 1;
        for &(leaf, _) in &task.parts {
            leaf_from[leaf + 1] += 1;
        }
    }
    for k in 1..leaf_from.len() {
        leaf_from[k] += leaf_from[k - 1];
    }
    let mut tasks = vec![(0u32, 0u32); leaf_from[plan.words.len()] as usize];
    let mut next = leaf_from.clone();
    for (task, &s) in plan.tasks.iter().zip(&logic.step) {
        for &(leaf, _) in &task.parts {
            tasks[next[leaf] as usize] = (s, task.process as u32);
            next[leaf] += 1;
        }
    }
    for w in leaf_from.windows(2) {
        tasks[w[0] as usize..w[1] as usize].sort_unstable();
    }
    let lines = plan
        .rules
        .iter()
        .zip(&logic.rules)
        .enumerate()
        .map(|(i, (rule, x))| ReleaseLineView {
            row: rule.row,
            name: rule.name.clone(),
            says: says(rule, &plan.levels),
            on: rule.on,
            links: makes_links(rule),
            left_out: off.contains(&i),
            made: x.made,
            needed: x.needed,
            gaps: if off.contains(&i) { GapsView::default() } else { plan.gaps[i].into() },
            set: rule.set.clone(),
            by: x.by.iter().map(|b| b.0).collect(),
        })
        .collect();
    let mut out = ReleaseView {
        generation: project.generation(),
        processes: plan.processes.iter().map(|p| p.name.clone()).collect(),
        released,
        tasks: plan.tasks.len(),
        steps: logic.released.len(),
        made: logic.made,
        needed: logic.kept,
        lines,
        stopped: logic.stopped,
        leaf_from,
        step: tasks.iter().map(|x| x.0).collect(),
        process: tasks.iter().map(|x| x.1).collect(),
        ..ReleaseView::default()
    };
    if have != Some(out.generation) {
        let solids = held.solid_leaves(project, table_object, &t, &plan);
        out.leaf = solids.iter().map(|s| s.leaf as u32).collect();
        let mut layers = std::collections::BTreeSet::new();
        for s in solids.iter() {
            if let Some(o) = ObjectId::parse(&s.id).and_then(|id| project.object(id))
                && layers.insert(o.layer)
            {
                out.layers.push(o.layer);
            }
        }
        out.ids = Some(solids.iter().map(|s| s.id.clone()).collect());
    }
    out.ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(out)
}

/// What a picked solid's tasks wait for, by the needed links only, with the rules at `off` left out. Empty for a solid not
/// of the schedule's table.
pub fn schedule_release_why(held: &SetupCache, project: &Project, id: ObjectId, solid: ObjectId, off: &[usize]) -> Result<Vec<ReleaseWhyView>, String> {
    let (table_object, t, plan) = checked_plan(held, project, id)?;
    let released = logic(held, &plan, off)?;
    let (logic, tasks) = (&released.logic, released.tasks(&plan));
    let name = solid.to_string();
    let Some(leaf) = held.solid_leaves(project, table_object, &t, &plan).iter().find(|s| s.id == name).map(|s| s.leaf) else { return Ok(Vec::new()) };
    let mine: Vec<usize> = (0..plan.tasks.len()).filter(|&k| plan.tasks[k].parts.iter().any(|p| p.0 == leaf)).collect();
    let needed = |k: usize| tasks[k].waits_on.iter().zip(logic.needed.of(k)).filter(|x| *x.1).map(|(w, _)| w);
    let mut lets_go = vec![0usize; mine.len()];
    for w in (0..plan.tasks.len()).flat_map(needed) {
        if let Some(i) = mine.iter().position(|&m| m == w.on) {
            lets_go[i] += 1;
        }
    }
    let mut out: Vec<ReleaseWhyView> = mine
        .iter()
        .zip(lets_go)
        .map(|(&k, lets_go)| {
            let mut waits: Vec<ReleaseWaitView> = needed(k).map(|w| ReleaseWaitView { task: plan.task_words(w.on), step: logic.step[w.on], rule: plan.rules[w.rule].name.clone(), lag: w.lag.words() }).collect();
            waits.sort_by_key(|w| std::cmp::Reverse(w.step));
            let made = tasks[k].waits_on.iter().filter(|w| !off.contains(&w.rule)).count();
            ReleaseWhyView { task: plan.task_words(k), step: logic.step[k], covered: made - waits.len(), waits, lets_go, stays: None }
        })
        .collect();
    out.sort_by_key(|w| w.step);
    if plan.ramps.keeps(leaf) {
        let name = plan.ramps.lines.get(plan.ramps.line[leaf] as usize).map(|l| l.name.clone());
        let words = plan.words[leaf].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
        out.insert(0, ReleaseWhyView { task: words, step: 0, waits: Vec::new(), covered: 0, lets_go: 0, stays: name });
    }
    Ok(out)
}
