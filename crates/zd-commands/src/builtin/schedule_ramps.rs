//! A schedule's rolling ramps on its table's solids (decision 0142): what each leaves standing and from when, and the way
//! out trucks have at a moment. Either by the steps of the release logic or by the hours of a run. Views: nothing is
//! written, and no solid is cut.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use zd_core::{ObjectId, Project};
use zd_sched::{Dug, Plan, Stop};

use super::schedule_held::{SetupCache, middles};
use super::schedule_release::logic;
use super::schedule_results::{ProcessDoneView, ScheduleResultsView, TasksView};
use super::schedule_setup::checked_plan;
use super::solid_values::material_of;

/// When each block is dug: by the steps of the release logic with the rules at these places left out, or by a run's hours.
#[derive(Clone, Copy)]
pub enum DugIn<'a> {
    Steps(&'a [usize]),
    Run(&'a Arc<ScheduleResultsView>),
}

/// A strip with a ramp standing in it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StripRampView {
    pub strip: String,
    /// From the first digging on the strip to the last of its ramp dug, in steps or hours; no end where some of it stays.
    pub from: f64,
    pub until: Option<f64>,
}

/// The ramp ground on a schedule's solids.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RampGroundView {
    /// The solids left standing as ramp, and when each strip's digging starts, so when it is one.
    pub ids: Vec<String>,
    pub from: Vec<f64>,
    /// Whether each is coal, by its solid's material.
    pub coal: Vec<bool>,
    pub strips: Vec<StripRampView>,
}

/// The ways out for trucks at a moment, in the project's coordinates.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WayOutView {
    /// Where each block being dug is, on the floor it's dug from, and whether there's a way out of there.
    pub digging: Vec<([f64; 3], bool)>,
    /// The way out, block to block toward the surface, each stretch once.
    pub legs: Vec<[[f64; 3]; 2]>,
}

/// A kept run's tasks and what they're of.
pub(super) struct RunTasks<'a> {
    pub levels: &'a [String],
    pub leaves: &'a [Vec<String>],
    pub processes: &'a [ProcessDoneView],
    pub tasks: &'a TasksView,
}

/// When each leaf is dug in a run, by the plan's rows: the run's leaves are its own, matched by their words.
pub(super) fn dug_in_run(plan: &Plan, run: RunTasks<'_>) -> Vec<Dug> {
    let low = |w: &String| w.trim().to_lowercase();
    let order: Vec<Option<usize>> = plan.levels.iter().map(|l| run.levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let rows: HashMap<Vec<String>, usize> = plan.words.iter().enumerate().map(|(r, w)| (w.iter().map(low).collect(), r)).collect();
    let row: Vec<Option<usize>> = run.leaves.iter().map(|leaf| rows.get(&order.iter().map(|k| k.and_then(|k| leaf.get(k)).map(low).unwrap_or_default()).collect::<Vec<_>>()).copied()).collect();
    let mut out: Vec<Dug> = vec![None; plan.words.len()];
    let t = run.tasks;
    for k in 0..t.leaf.len() {
        // The runs of an earlier version don't say which processes dig, so there all of them count.
        let digs = run.processes.get(t.process[k] as usize).is_none_or(|p| p.digs != Some(false));
        let Some(r) = row[t.leaf[k] as usize].filter(|_| digs) else { continue };
        out[r] = Some(out[r].map_or([t.start[k], t.finish[k]], |d| [d[0].min(t.start[k]), d[1].max(t.finish[k])]));
    }
    out
}

fn dug(held: &SetupCache, plan: &Arc<Plan>, by: DugIn<'_>) -> Result<Arc<Vec<Dug>>, String> {
    held.dug(plan, by, || match by {
        DugIn::Steps(off) => {
            let step = logic(held, plan, off)?.logic;
            Ok(plan.dug(|t| Some([step.step[t] as f64, step.step[t] as f64 + 1.0])))
        }
        DugIn::Run(run) => Ok(dug_in_run(plan, RunTasks { levels: &run.levels, leaves: &run.leaves, processes: &run.processes, tasks: &run.tasks })),
    })
}

/// What a schedule's rolling ramps leave standing, on its solids; none for a schedule with no ramp.
pub fn schedule_ramp_ground(held: &SetupCache, project: &Project, id: ObjectId, by: DugIn<'_>) -> Result<Option<RampGroundView>, String> {
    let (table_object, t, plan) = checked_plan(held, project, id)?;
    if !plan.ramps.any() {
        return Ok(None);
    }
    let dug = dug(held, &plan, by)?;
    let mut out = RampGroundView::default();
    let mut from = vec![f64::NAN; plan.words.len()];
    for s in plan.ramps.standing(&dug) {
        s.ground.iter().for_each(|&r| from[r as usize] = s.from);
        out.strips.push(StripRampView { strip: plan.words[s.ground[0] as usize][plan.strip].clone(), from: s.from, until: Some(s.until).filter(|u| u.is_finite()) });
    }
    for s in held.solid_leaves(project, table_object, &t, &plan).iter().filter(|s| from[s.leaf].is_finite()) {
        out.ids.push(s.id.clone());
        out.from.push(from[s.leaf]);
        out.coal.push(project.object(s.solid).and_then(|o| material_of(o)) == Some(zd_core::Material::Coal));
    }
    Ok(Some(out))
}

/// The way out trucks have from every block being dug at a moment, in the pits with a ramp: a step's own number, or an hour
/// of the run. None for a schedule with no ramp.
pub fn schedule_way_out(held: &SetupCache, project: &Project, id: ObjectId, by: DugIn<'_>, at: f64) -> Result<Option<WayOutView>, String> {
    let (table_object, t, plan) = checked_plan(held, project, id)?;
    if !plan.ramps.any() {
        return Ok(None);
    }
    let ways = zd_sched::ways_out(&plan.ramps, &dug(held, &plan, by)?, at);
    let middle = middles(&held.solid_leaves(project, table_object, &t, &plan), plan.words.len(), true);
    // On the floor its block is dug to; on top of the piece where its solids don't say.
    let on = |s: &Stop| middle[s.leaf as usize].map(|m| [m[0], m[1], if s.floor.is_finite() { s.floor } else { m[2] }]);
    let mut out = WayOutView {
        digging: ways.digging.iter().filter_map(|(_, s, way)| Some((on(s)?, *way))).collect(),
        legs: ways.legs.iter().filter_map(|[a, b]| Some([on(a)?, on(b)?])).collect(),
    };
    // Off the end of a strip it goes on a block's length as it was going, up to the surface there.
    for (before, last, top) in &ways.ends {
        let (Some(before), Some(last)) = (before.as_ref().and_then(on), on(last)) else { continue };
        out.legs.push([last, [2.0 * last[0] - before[0], 2.0 * last[1] - before[1], if top.is_finite() { *top } else { last[2] }]]);
    }
    Ok(Some(out))
}
