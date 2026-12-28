//! A schedule's ground as the Schedule side draws it while the run plays (Schedule side plan, SS6; decision 0123, point
//! 11): the mined-out topography on a grid with every drop it takes and when, and each period's outline. Live views:
//! read, never written, by the same code as the commands that save them ([`super::schedule_ground`]).
//!
//! The ground here drops to a block's floor as its digging starts, not once it's done: the block itself is drawn being
//! cut down, on its own floor, and would be buried in the ground otherwise. A saved surface leaves a part-dug block
//! whole.

use std::sync::Arc;
use std::time::Instant;

use zd_core::{Body, Grid, Object, ObjectId, ObjectKind, Polyline, Project};
use zd_geom::{Dug, MinedOut, filter_string, lattice_over, sample_surface_on_grid};

use super::schedule_ground::{DugSpans, EveryPeriod, RunBlocks, plan_extent, so_many};
use super::schedule_results::{ScheduleResultsView, solid_leaves_of};
use crate::control::RunControl;
use crate::{CommandError, Inputs};

/// The most drops the ground is drawn with: the view counts them in `f32`, exact to 16.7 million.
const MOST_DROPS: usize = 16_000_000;

/// A run's mined-out topography, for the view.
pub struct GroundView {
    /// The starting surface it's dug out of, which it stands in for on show.
    pub surface: ObjectId,
    pub name: String,
    /// The starting ground on its nodes, and each node's drops: when digging starts on the block over it, clock hours.
    pub ground: MinedOut,
    pub solids: usize,
    /// What a planner should know of it.
    pub said: Vec<String>,
    pub ms: f64,
}

/// The mined-out topography a run leaves, on the starting surface's own nodes where it's a grid, 5 m else, never more
/// than `most` nodes; none for a schedule with no starting surface.
pub fn schedule_ground_view(project: &Project, id: ObjectId, view: Arc<ScheduleResultsView>, most: usize) -> Result<Option<GroundView>, String> {
    let started = Instant::now();
    let inputs = Inputs::of(project);
    let Body::Schedule(schedule) = &inputs.object(id).map_err(|e| e.to_string())?.body else { return Err("not a schedule".into()) };
    let Some(surface) = schedule.surface else { return Ok(None) };
    let surface = inputs.object(surface).map_err(|e| e.to_string())?;
    let run = RunBlocks::of(&inputs, id, view).map_err(|e| e.to_string())?;
    let digging: Vec<Dug> = run.solids.iter().map(|s| Dug { solid: s.mesh, when: run.dug.start[s.leaf] }).filter(|d| d.when.is_finite()).collect();
    let (mut most, mut said) = (most, Vec::new());
    let ground = loop {
        said.clear();
        let ground = MinedOut::new(starting_nodes(surface, &digging, most, &mut said).map_err(|e| e.to_string())?, &digging);
        if ground.when.len() <= MOST_DROPS || most < 1_000 {
            break ground;
        }
        most = ground.start.z.len() / 2;
    };
    if ground.past_start > 0 {
        said.push(format!("{} dug where {} has no height, so no ground is drawn there", so_many(ground.past_start, "node"), surface.name));
    }
    said.extend(run.said);
    Ok(Some(GroundView { surface: surface.id, name: surface.name.clone(), solids: digging.len(), ground, said, ms: started.elapsed().as_secs_f64() * 1e3 }))
}

/// The starting surface on the nodes it's drawn on.
fn starting_nodes(surface: &Object, digging: &[Dug<'_>], most: usize, said: &mut Vec<String>) -> Result<Grid, CommandError> {
    let grid = match &surface.body {
        Body::Grid(g) => every_nth_node(g, most),
        Body::Surface(s) => {
            let (lo, hi) = plan_extent(surface, s.mesh(), digging.iter().map(|d| d.solid))?;
            // 5 m, or the whole metre that keeps it to `most`.
            let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
            let cell = (area / most as f64).sqrt().ceil().max(5.0);
            sample_surface_on_grid(s.mesh(), &lattice_over(lo, hi, cell).map_err(|e| CommandError::Invalid(e.to_string()))?).grid
        }
        other => return Err(CommandError::WrongKind { id: surface.id, expected: ObjectKind::Surface, found: other.kind() }),
    };
    let own = match &surface.body {
        Body::Grid(g) => g.cell_size[0],
        _ => 5.0,
    };
    if grid.cell_size[0] > own {
        said.push(format!("drawn at {} m, not {own} m: finer is more than the view takes", grid.cell_size[0]));
    }
    Ok(grid)
}

/// A grid, or every second, third, ... node of it where it has more than `most`: heights as they are, nothing worked out.
fn every_nth_node(g: &Grid, most: usize) -> Grid {
    let count = |n: usize| ((g.cols - 1) / n + 1) * ((g.rows - 1) / n + 1);
    let n = (1..).find(|&n| count(n) <= most.max(4)).expect("a wide enough step leaves few nodes");
    if n == 1 {
        return g.clone();
    }
    let (cols, rows) = ((g.cols - 1) / n + 1, (g.rows - 1) / n + 1);
    let z = (0..rows).flat_map(|r| (0..cols).map(move |c| (c, r))).map(|(c, r)| g.z_at(c * n, r * n)).collect();
    Grid::new(g.origin, g.cell_size.map(|d| d * n as f64), cols, rows, z)
}

/// Each of a run's solids and the clock hour the last of its digging is done, for a snap or a click to pass over what
/// the view no longer shows. A solid nothing digs isn't listed.
pub fn schedule_dug_hours(project: &Project, id: ObjectId, view: &ScheduleResultsView) -> Result<Vec<(ObjectId, f64)>, String> {
    let dug = DugSpans::of(view);
    let found = solid_leaves_of(project, id, view)?;
    Ok(found.ids.iter().zip(&found.leaf).filter_map(|(solid, &leaf)| Some((ObjectId::parse(solid)?, dug.finish[leaf as usize]))).filter(|(_, at)| at.is_finite()).collect())
}

/// How near a drawn outline keeps to its polygon (m): a corner on a line between its neighbours to within this is left
/// out, as block solids have one every few metres and a hundred years of them slow the view. A polygon made keeps them all.
const OUTLINE_WITHIN: f64 = 0.5;

/// A run's period outlines, for the view.
pub struct OutlinesView {
    /// The periods something was finished in, in order.
    pub periods: Vec<OutlinePeriodView>,
    pub said: Vec<String>,
    pub ms: f64,
}

pub struct OutlinePeriodView {
    pub label: String,
    /// The clock hour it ends, or the schedule does if that's first: it's on show from then.
    pub end: f64,
    /// To within [`OUTLINE_WITHIN`] of the polygon's.
    pub rings: Vec<Polyline>,
    /// Where its name goes: the middle of its largest part.
    pub middle: [f64; 3],
    pub area: f64,
    pub blocks: usize,
}

/// What was dug in each period, outlined in plan at the floors of what was dug: `schedule.period_polygons`, not saved.
pub fn schedule_outlines_view(project: &Project, id: ObjectId, view: Arc<ScheduleResultsView>, every: EveryPeriod, control: Arc<RunControl>) -> Result<OutlinesView, CommandError> {
    let started = Instant::now();
    let inputs = Inputs::new(project, control);
    let run = RunBlocks::of(&inputs, id, view)?;
    let cut = every.of(&run.view)?;
    let mut periods = Vec::new();
    for (k, outline) in run.outlines(&inputs, cut)?.into_iter().enumerate() {
        let Some((made, _)) = outline.made else { continue };
        periods.push(OutlinePeriodView {
            label: cut.labels[k].clone(),
            end: cut.edges.get(k + 1).map_or(run.view.end_hour, |e| e.min(run.view.end_hour)),
            area: made.area,
            middle: made.rings.iter().filter(|r| !r.hole).map(|r| area_and_middle(&r.line)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or([0.0; 3], |(_, middle)| middle),
            rings: made.rings.iter().map(|r| filter_string(&r.line, OUTLINE_WITHIN).map_err(|e| CommandError::Invalid(e.to_string()))).collect::<Result<_, _>>()?,
            blocks: outline.leaves.len(),
        });
    }
    Ok(OutlinesView { periods, said: run.said, ms: started.elapsed().as_secs_f64() * 1e3 })
}

/// A ring's area in plan and its middle (its centroid), at its first vertex's RL.
fn area_and_middle(ring: &Polyline) -> (f64, [f64; 3]) {
    let v = &ring.vertices;
    let Some(&at) = v.first() else { return (0.0, [0.0; 3]) };
    let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
    for (a, b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let (a, b) = ([a[0] - at[0], a[1] - at[1]], [b[0] - at[0], b[1] - at[1]]);
        let twice = a[0] * b[1] - b[0] * a[1];
        area += twice / 2.0;
        x += twice * (a[0] + b[0]) / 6.0;
        y += twice * (a[1] + b[1]) / 6.0;
    }
    if area == 0.0 { (0.0, at) } else { (area.abs(), [at[0] + x / area, at[1] + y / area, at[2]]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_finer_than_the_view_takes_is_thinned_to_whole_nodes_with_their_own_heights() {
        let g = Grid::new([100.0, 200.0], [2.0, 2.0], 7, 5, (0..35).map(f64::from).collect());
        assert_eq!(every_nth_node(&g, 35).z, g.z);
        let thin = every_nth_node(&g, 12);
        // Every second node: 4 by 3, node (1, 1) of it the grid's (2, 2).
        assert_eq!((thin.cols, thin.rows, thin.cell_size, thin.origin), (4, 3, [4.0, 4.0], [100.0, 200.0]));
        assert_eq!(thin.z_at(1, 1), g.z_at(2, 2));
        assert_eq!(thin.z_at(3, 2), g.z_at(6, 4));
    }
}
