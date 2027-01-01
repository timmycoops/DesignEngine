//! What a schedule's run leaves of the ground, made as ordinary objects (Schedule side plan, SS6; decision 0123, points
//! 11 and 12): `schedule.surface_at`, the mined-out topography at a date or at every period's end, and
//! `schedule.period_polygons`, the outline in plan of what was dug in each period. What's read is left as it was, and what
//! they make stays as made: a run after them changes nothing until they're made again.
//!
//! A block is dug out once the last of its digging is done: a process that digs nothing (drill, blast) opens no hole and
//! holds none back. One part dug at the date is left standing, whole, and said.

use std::sync::Arc;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Attributes, Body, Change, Grid, ObjectId, ObjectKind, Surface, TriMesh};
use zd_geom::{Dug, ExactGround, MOST_MERGE_NODES, MinedOut, PolygonBoolean, at_most, dug_outline, lattice_over, sample_surface_on_grid, triangulate_grid};
use zd_sched::{Grain, Timeline, amount};

use super::schedule::SCHEDULE_ATTRIBUTE;
use super::schedule_results::{PeriodsView, ScheduleResultsView, schedule_results, solid_leaves_of};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The periods a schedule's output is cut into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EveryPeriod {
    Shift,
    Day,
    Week,
    /// Before 0154 a scenario's reporting periods were one list, and one could be made every `reporting`.
    #[serde(alias = "reporting")]
    Month,
    Quarter,
    Year,
}

impl EveryPeriod {
    /// As the results name them.
    fn words(self) -> &'static str {
        match self {
            EveryPeriod::Shift => Grain::Shift,
            EveryPeriod::Day => Grain::Day,
            EveryPeriod::Week => Grain::Week,
            EveryPeriod::Month => Grain::Month,
            EveryPeriod::Quarter => Grain::Quarter,
            EveryPeriod::Year => Grain::Year,
        }
        .by()
    }

    pub(super) fn of(self, view: &ScheduleResultsView) -> Result<&PeriodsView, CommandError> {
        view.periods.iter().find(|p| p.what == self.words() && !p.edges.is_empty()).ok_or_else(|| CommandError::Invalid(format!("{} isn't reported {}: tick it in its reporting periods", view.name, self.words())))
    }
}

/// What the mined-out topography comes out as, as `surface.merge` does (0094).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundOutput {
    /// A grid at `cell`: fast at any size and any number of dates.
    #[default]
    Grid,
    /// An exact surface: every crest, toe and floor where they are.
    Surface,
}

/// A solid of the run: its leaf, and what it's called.
pub(super) struct RunSolid<'a> {
    pub mesh: &'a TriMesh,
    name: &'a str,
    pub leaf: usize,
}

/// Each leaf's first digging start and last digging finish, in clock hours (infinite, never, for a leaf nothing digs), and which
/// units dug it. The one rule for when a block is dug: a process that digs nothing (drill, blast, rehab) is no part of it.
pub(super) struct DugSpans {
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    units: Vec<Vec<u32>>,
}

impl DugSpans {
    pub fn of(view: &ScheduleResultsView) -> Self {
        let leaves = view.leaves.len();
        let (mut start, mut finish, mut units) = (vec![f64::INFINITY; leaves], vec![f64::NEG_INFINITY; leaves], vec![Vec::new(); leaves]);
        for r in 0..view.tasks.leaf.len() {
            if view.processes[view.tasks.process[r] as usize].digs == Some(false) {
                continue;
            }
            let leaf = view.tasks.leaf[r] as usize;
            start[leaf] = start[leaf].min(view.tasks.start[r]);
            finish[leaf] = finish[leaf].max(view.tasks.finish[r]);
            if !units[leaf].contains(&view.tasks.unit[r]) {
                units[leaf].push(view.tasks.unit[r]);
            }
        }
        for f in &mut finish {
            if !f.is_finite() {
                *f = f64::INFINITY;
            }
        }
        DugSpans { start, finish, units }
    }
}

/// A run's blocks by when they're dug, and the solids that are its blocks.
pub(super) struct RunBlocks<'a> {
    pub view: Arc<ScheduleResultsView>,
    pub dug: DugSpans,
    pub solids: Vec<RunSolid<'a>>,
    /// What a planner should know of them, whatever is made.
    pub said: Vec<String>,
}

impl<'a> RunBlocks<'a> {
    fn read(inputs: &Inputs<'a>, id: ObjectId) -> Result<Self, CommandError> {
        let o = inputs.object(id)?;
        let Body::Schedule(s) = &o.body else { return Err(CommandError::WrongKind { id, expected: ObjectKind::Schedule, found: o.kind() }) };
        let view = schedule_results(inputs.project(), id).map_err(CommandError::Invalid)?.ok_or_else(|| CommandError::Invalid(format!("{} hasn't been run: run it first", o.name)))?;
        // Which processes dig is the scenario's processes', as the results read them.
        if let Some(p) = s.processes {
            inputs.object(p)?;
        }
        Self::of(inputs, id, Arc::new(view))
    }

    /// As [`RunBlocks::read`], by results already read.
    pub fn of(inputs: &Inputs<'a>, id: ObjectId, view: Arc<ScheduleResultsView>) -> Result<Self, CommandError> {
        inputs.object(view.output)?;
        let found = solid_leaves_of(inputs.project(), id, &view).map_err(CommandError::Invalid)?;
        let mut said = Vec::new();
        if view.processes.iter().all(|p| p.digs.is_none()) {
            said.push("the processes table has none of the run's processes down as digging, so each counts as digging: set digs to yes on those that do".to_string());
        }
        for p in view.processes.iter().filter(|p| p.digs != Some(false)) {
            if let Some(all) = p.in_table.filter(|all| *all - p.done > 1e-6 * all.abs()) {
                said.push(format!("{}: the run did {} of the table's {} {}, so a block it left part of counts as dug once the rest is done", p.name, amount(p.done), amount(all), p.unit));
            }
        }

        let (dug, leaves) = (DugSpans::of(&view), view.leaves.len());
        let mut solids = Vec::with_capacity(found.ids.len());
        let mut has_solid = vec![false; leaves];
        for (solid, &leaf) in found.ids.iter().zip(&found.leaf) {
            let solid = ObjectId::parse(solid).ok_or_else(|| CommandError::Invalid(format!("{solid} isn't an object's id")))?;
            let (object, body) = inputs.solid(solid)?;
            has_solid[leaf as usize] = true;
            solids.push(RunSolid { mesh: body.mesh(), name: &object.name, leaf: leaf as usize });
        }
        if solids.is_empty() {
            return Err(CommandError::Invalid(format!("{}: none of its table's blocks has a solid in the project, so there's nothing to dig out", view.name)));
        }
        let bare = (0..leaves).filter(|&l| dug.finish[l].is_finite() && !has_solid[l]).count();
        if bare > 0 {
            said.push(format!("{} dug by the run {} no solid in the project, so {} left out", so_many(bare, "block"), if bare == 1 { "has" } else { "have" }, if bare == 1 { "it's" } else { "they're" }));
        }
        Ok(RunBlocks { view, dug, solids, said })
    }

    fn line(&self) -> Result<Timeline, CommandError> {
        let start = NaiveDate::parse_from_str(&self.view.start, "%Y-%m-%d").map_err(|_| CommandError::Invalid(format!("{}'s output has no start date: run it again", self.view.name)))?;
        Ok(Timeline { start })
    }

    /// The leaves being dug at clock hour `t`: started, not finished.
    fn part_dug(&self, t: f64) -> usize {
        self.dug.start.iter().zip(&self.dug.finish).filter(|(s, f)| **s < t && **f > t).count()
    }

    fn dug_by(&self, t: f64) -> usize {
        self.dug.finish.iter().filter(|f| **f <= t).count()
    }

    /// The period a leaf is of: the one its digging ends in, an end on an edge the earlier one's, as the period tables
    /// count; none for one nothing digs, or dug after they stop.
    fn period_of(&self, leaf: usize, periods: &PeriodsView) -> Option<usize> {
        let finish = self.dug.finish[leaf];
        (finish.is_finite() && finish <= periods.until).then(|| periods.edges.partition_point(|e| *e < finish).max(1) - 1)
    }

    /// Each period's outline in plan of what was finished in it, how many slivers it left out, and its leaves in order;
    /// no outline for a period nothing was finished in.
    pub fn outlines(&self, inputs: &Inputs<'_>, periods: &PeriodsView) -> Result<Vec<PeriodOutline>, CommandError> {
        let count = periods.edges.len();
        let mut solids: Vec<Vec<&TriMesh>> = vec![Vec::new(); count];
        let mut leaves: Vec<Vec<usize>> = vec![Vec::new(); count];
        for s in &self.solids {
            if let Some(k) = self.period_of(s.leaf, periods) {
                solids[k].push(s.mesh);
                leaves[k].push(s.leaf);
            }
        }
        inputs.progress(0, count, "periods");
        // A period to a core: a period's joining is one long job, so the periods go side by side and not its blocks.
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        at_most(count, cores, |k| {
            inputs.stop_if_cancelled()?;
            let made = (!solids[k].is_empty()).then(|| dug_outline(&solids[k], cores.div_ceil(count))).transpose().map_err(|e| CommandError::Invalid(format!("{}: {e}", periods.labels[k])));
            inputs.step();
            made
        })
        .into_iter()
        .zip(leaves)
        .map(|(made, mut leaves)| {
            leaves.sort_unstable();
            leaves.dedup();
            Ok(PeriodOutline { made: made?, leaves })
        })
        .collect()
    }
}

/// What was dug in a period: its outline and the slivers left out of it, and its leaves.
pub(super) struct PeriodOutline {
    pub made: Option<(PolygonBoolean, usize)>,
    pub leaves: Vec<usize>,
}

pub(super) fn so_many(n: usize, what: &str) -> String {
    format!("{} {what}{}", amount(n as f64), if n == 1 { "" } else { "s" })
}

/// A date a planner gives, as clock hours from the schedule's start: a day alone is its end, as a period's last day is,
/// and a time runs to the end of its minute, so a block shown finishing at 20:34 is dug at 20:34.
pub(super) fn hours_of(words: &str, line: &Timeline) -> Result<f64, String> {
    let words = words.trim();
    let to = NaiveDate::parse_from_str(words, "%Y-%m-%d")
        .ok()
        .and_then(|d| (d + Duration::days(1)).and_hms_opt(0, 0, 0))
        .or_else(|| NaiveDateTime::parse_from_str(words, "%Y-%m-%d %H:%M").ok().map(|t| t + Duration::minutes(1) - Duration::milliseconds(1)))
        .ok_or_else(|| format!("{words:?} isn't a date like 2027-03-31, or a date and time like 2027-03-31 14:30"))?;
    let hours = (to - line.start.and_hms_opt(0, 0, 0).expect("midnight")).num_milliseconds() as f64 / 3_600_000.0;
    if hours < 0.0 {
        return Err(format!("{words} is before the schedule starts, {}", line.start));
    }
    Ok(hours)
}

fn named(name: Option<&str>, default: String) -> String {
    name.map(str::trim).filter(|n| !n.is_empty()).map_or(default, str::to_string)
}

fn layer_of(layer: &str) -> Result<String, CommandError> {
    match layer.trim() {
        "" => Err(CommandError::Invalid("no layer for what's made".into())),
        layer => Ok(layer.to_string()),
    }
}

fn text(words: impl Into<String>) -> AttrValue {
    AttrValue::Text(words.into())
}

pub struct SurfaceAt;

fn ground_layer() -> String {
    "Mined-out topography".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceAtParams {
    /// A schedule that has been run and names its starting surface.
    pub schedule: ObjectId,
    /// The date, `2027-03-31` (its end) or `2027-03-31 14:30`. This or `every`.
    #[serde(default)]
    pub at: Option<String>,
    /// A surface at the end of every one of these periods.
    #[serde(default)]
    pub every: Option<EveryPeriod>,
    #[serde(default)]
    pub output: GroundOutput,
    /// The grid's cell (m): 5 unless set, or the starting surface's own where that's a grid.
    #[serde(default)]
    pub cell: Option<f64>,
    #[serde(default = "ground_layer")]
    pub layer: String,
    /// What each is called, its date or period after it: `<schedule> mined out` by default.
    #[serde(default)]
    pub name: Option<String>,
}

/// A surface to make: what it's called after its name, its attributes' period if it's a period's end, its date, and the
/// clock hour it's at.
struct GroundDate {
    label: String,
    period: Option<String>,
    date: String,
    hour: f64,
}

impl Command for SurfaceAt {
    type Params = SurfaceAtParams;
    const NAME: &'static str = "schedule.surface_at";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "A schedule's mined-out topography at a date, or at the end of every period: its starting surface with the blocks dug by then taken out, as a grid or an exact surface",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "A schedule that has been run and names its starting surface")],
            params: vec![
                Field::new("at", FieldType::Text, "The date: 2027-03-31 (the end of that day) or 2027-03-31 14:30. This or `every`"),
                Field::new("every", FieldType::Text, "One at the end of every `month`, `quarter` or `year`, or every `shift`, `day` or `week` the schedule is reported by. This or `at`"),
                Field::new("output", FieldType::Text, "`grid` (the default) or `surface` (exact)"),
                Field::new("cell", FieldType::Number { unit: "m" }, "The grid's cell; 5 m unless set, or the starting grid's own"),
                Field::new("layer", FieldType::Layer, "Layer for what's made"),
                Field::new("name", FieldType::Text, "What each is called, its date or period after it"),
            ],
            outputs: vec![Field::new("surfaces", FieldType::Objects, "A grid or surface a date, `mined out to` its date")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let layer = layer_of(&p.layer)?;
        let object = inputs.object(p.schedule)?;
        let Body::Schedule(schedule) = &object.body else { return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: object.kind() }) };
        let surface = schedule.surface.ok_or_else(|| CommandError::Invalid(format!("{} has no starting surface: set one in its settings", object.name)))?;
        let surface = inputs.object(surface)?;
        let run = RunBlocks::read(inputs, p.schedule)?;
        let line = run.line()?;
        let dates = match (&p.at, p.every) {
            (Some(at), None) => vec![GroundDate { label: at.trim().into(), period: None, date: at.trim().into(), hour: hours_of(at, &line).map_err(CommandError::Invalid)? }],
            (None, Some(every)) => {
                let periods = every.of(&run.view)?;
                (0..periods.edges.len())
                    .map(|k| GroundDate { label: periods.labels[k].clone(), period: Some(periods.labels[k].clone()), date: periods.to[k].clone(), hour: periods.edges.get(k + 1).copied().unwrap_or(if periods.until < run.view.end_hour { periods.until } else { f64::MAX }) })
                    .collect()
            }
            _ => return Err(CommandError::Invalid("give the date (`at`) or a surface every period (`every`), one of the two".into())),
        };

        let last = dates.last().map_or(0.0, |d| d.hour);
        let digging: Vec<&RunSolid> = run.solids.iter().filter(|s| run.dug.finish[s.leaf] <= last).collect();
        inputs.progress(0, dates.len(), "surfaces");
        let mut said = Vec::new();
        let bodies = match p.output {
            GroundOutput::Grid => grids(inputs, surface, &run, &digging, &dates, p.cell, &mut said)?,
            GroundOutput::Surface => exact(inputs, surface, &run, &digging, &dates, &mut said)?,
        };

        let name = named(p.name.as_deref(), format!("{} mined out", run.view.name));
        let mut changes = Vec::with_capacity(dates.len());
        for (d, body) in dates.iter().zip(bodies) {
            let mut attributes = Attributes::new();
            attributes.insert(SCHEDULE_ATTRIBUTE.into(), text(&run.view.name));
            attributes.insert("mined out to".into(), text(&d.date));
            if let Some(period) = &d.period {
                attributes.insert("period".into(), text(period));
            }
            changes.push(Change::Create { name: format!("{name} {}", d.label), layer: layer.clone(), attributes, body });
        }
        let mut out = Outcome::new(changes).message(match dates.as_slice() {
            [d] => format!("{} at {}: {} dug out of {}", run.view.name, d.label, so_many(run.dug_by(d.hour), "block"), surface.name),
            all => format!("{}: {} mined-out surfaces from {} to {}, {} dug out of {} by the last", run.view.name, all.len(), all[0].label, all[all.len() - 1].label, so_many(run.dug_by(last), "block"), surface.name),
        });
        out.said(said);
        // Those part dug: at the date, or at the most of any period's end.
        if let Some((part, d)) = dates.iter().map(|d| (run.part_dug(d.hour), d)).max_by_key(|(n, _)| *n).filter(|(n, _)| *n > 0) {
            out.said([if dates.len() == 1 { format!("{} part dug then, left standing whole", so_many(part, "block")) } else { format!("a block part dug at a period's end is left standing whole: at most {} at once, at the end of {}", part, d.label) }]);
        }
        out.said(run.said);
        Ok(out)
    }
}

/// The plan extent of a starting surface and the solids dug out of it: what a lattice made for them covers.
pub(super) fn plan_extent<'a>(surface: &zd_core::Object, mesh: &TriMesh, solids: impl Iterator<Item = &'a TriMesh>) -> Result<([f64; 2], [f64; 2]), CommandError> {
    let bounds = mesh.bounds().ok_or_else(|| CommandError::Invalid(format!("{} is empty", surface.name)))?;
    let (mut lo, mut hi) = ([bounds.min[0], bounds.min[1]], [bounds.max[0], bounds.max[1]]);
    for b in solids.filter_map(TriMesh::bounds) {
        for k in 0..2 {
            lo[k] = lo[k].min(b.min[k]);
            hi[k] = hi[k].max(b.max[k]);
        }
    }
    Ok((lo, hi))
}

/// The mined-out topography at each date as grids, all on one lattice.
fn grids(inputs: &Inputs<'_>, surface: &zd_core::Object, run: &RunBlocks<'_>, digging: &[&RunSolid<'_>], dates: &[GroundDate], cell: Option<f64>, said: &mut Vec<String>) -> Result<Vec<Body>, CommandError> {
    let started = std::time::Instant::now();
    let invalid = |e: zd_geom::GeomError| CommandError::Invalid(e.to_string());
    let start = match &surface.body {
        Body::Grid(g) if cell.is_none_or(|c| g.cell_size == [c, c]) => (**g).clone(),
        body => {
            let made;
            let mesh = match body {
                Body::Surface(s) => s.mesh(),
                Body::Grid(g) => {
                    made = triangulate_grid(g);
                    &made
                }
                other => return Err(CommandError::WrongKind { id: surface.id, expected: ObjectKind::Surface, found: other.kind() }),
            };
            let (lo, hi) = plan_extent(surface, mesh, digging.iter().map(|s| s.mesh))?;
            sample_surface_on_grid(mesh, &lattice_over(lo, hi, cell.unwrap_or(5.0)).map_err(invalid)?).grid
        }
    };
    let nodes = start.z.len();
    if nodes.saturating_mul(dates.len()) > MOST_MERGE_NODES {
        return Err(CommandError::Invalid(format!(
            "{} grids of {} by {} nodes are {} nodes, more than {}: ask for longer periods, or a cell of {} m or more",
            dates.len(),
            start.cols,
            start.rows,
            amount(nodes as f64 * dates.len() as f64),
            amount(MOST_MERGE_NODES as f64),
            (start.cell_size[0].max(start.cell_size[1]) * (nodes as f64 * dates.len() as f64 / MOST_MERGE_NODES as f64).sqrt()).ceil()
        )));
    }
    // On the starting grid's own lattice a block can lie past its edge, where there's no node to dig.
    let far = [start.origin[0] + (start.cols - 1) as f64 * start.cell_size[0], start.origin[1] + (start.rows - 1) as f64 * start.cell_size[1]];
    let beyond = digging.iter().filter_map(|s| s.mesh.bounds()).filter(|b| (0..2).any(|k| b.min[k] < start.origin[k] - start.cell_size[k] || b.max[k] > far[k] + start.cell_size[k])).count();
    if beyond > 0 {
        said.push(format!("{} past the edge of {}, where its grid has no nodes", so_many(beyond, "solid"), surface.name));
    }
    let dug: Vec<Dug> = digging.iter().map(|s| Dug { solid: s.mesh, when: run.dug.finish[s.leaf] }).collect();
    let (cols, rows, size) = (start.cols, start.rows, start.cell_size[0]);
    let ground = MinedOut::new(start, &dug);
    let mut bodies = Vec::with_capacity(dates.len());
    for d in dates {
        inputs.stop_if_cancelled()?;
        let grid: Grid = ground.at(d.hour);
        bodies.push(Body::Grid(Arc::new(grid)));
        inputs.step();
    }
    if ground.past_start > 0 {
        said.push(format!("{} dug where {} has no height, their floors standing alone", so_many(ground.past_start, "node"), surface.name));
    }
    said.push(format!("as {} at {size} m, {cols} by {rows} nodes, from {} in {:.0} ms", so_many(dates.len(), "grid"), so_many(digging.len(), "solid"), started.elapsed().as_secs_f64() * 1e3));
    Ok(bodies)
}

/// The mined-out topography at each date as exact surfaces, each dug out of the one before.
fn exact(inputs: &Inputs<'_>, surface: &zd_core::Object, run: &RunBlocks<'_>, digging: &[&RunSolid<'_>], dates: &[GroundDate], said: &mut Vec<String>) -> Result<Vec<Body>, CommandError> {
    let started = std::time::Instant::now();
    let made;
    let start = match &surface.body {
        Body::Surface(s) => s.mesh(),
        Body::Grid(g) => {
            made = triangulate_grid(g);
            &made
        }
        other => return Err(CommandError::WrongKind { id: surface.id, expected: ObjectKind::Surface, found: other.kind() }),
    };
    let mut ground = ExactGround::new(start, digging.iter().map(|s| s.mesh)).map_err(|e| CommandError::Invalid(format!("{}: {e}", surface.name)))?;
    let (mut from, mut out) = (f64::NEG_INFINITY, 0);
    let mut bodies = Vec::with_capacity(dates.len());
    for d in dates {
        inputs.stop_if_cancelled()?;
        let step: Vec<&RunSolid> = digging.iter().copied().filter(|s| run.dug.finish[s.leaf] > from && run.dug.finish[s.leaf] <= d.hour).collect();
        ground.dig(&step.iter().map(|s| s.mesh).collect::<Vec<_>>()).map_err(|(k, e)| CommandError::Invalid(format!("{} can't be dug out exactly ({e}); a grid would do", k.map_or_else(|| format!("what was dug by {}", d.label), |k| step[k].name.to_string()))))?;
        let mesh = ground.surface();
        out += mesh.triangles.len();
        bodies.push(Body::Surface(Surface::new(mesh)));
        from = d.hour;
        inputs.step();
    }
    if ground.past_start > 0.0 {
        said.push(format!("{:.1} m² dug past the edge of {}, the floors standing alone there", ground.past_start, surface.name));
    }
    let triangles_in = start.triangles.len() + digging.iter().map(|s| s.mesh.triangles.len()).sum::<usize>();
    said.push(format!("as {}: {} triangles in, {} out, in {:.0} ms", so_many(dates.len(), "exact surface"), amount(triangles_in as f64), amount(out as f64), started.elapsed().as_secs_f64() * 1e3));
    Ok(bodies)
}

pub struct PeriodPolygons;

fn polygons_layer() -> String {
    "Period polygons".into()
}

fn every_month() -> EveryPeriod {
    EveryPeriod::Month
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeriodPolygonsParams {
    /// A schedule that has been run.
    pub schedule: ObjectId,
    #[serde(default = "every_month")]
    pub every: EveryPeriod,
    #[serde(default = "polygons_layer")]
    pub layer: String,
    /// What each is called, its period after it: `<schedule> dug` by default.
    #[serde(default)]
    pub name: Option<String>,
}

impl Command for PeriodPolygons {
    type Params = PeriodPolygonsParams;
    const NAME: &'static str = "schedule.period_polygons";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "The outline in plan of what a schedule dug in each period, as closed strings with the period and its units as attributes",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "A schedule that has been run")],
            params: vec![
                Field::new("every", FieldType::Text, "Every `month` (the default), `quarter` or `year`, or every `shift`, `day` or `week` the schedule is reported by"),
                Field::new("layer", FieldType::Layer, "Layer for the polygons"),
                Field::new("name", FieldType::Text, "What each is called, its period after it"),
            ],
            outputs: vec![Field::new("polygons", FieldType::Objects, "The closed strings, a period's largest part first, each part's outside before its holes")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let started = std::time::Instant::now();
        let layer = layer_of(&p.layer)?;
        let run = RunBlocks::read(inputs, p.schedule)?;
        let periods = p.every.of(&run.view)?;
        let name = named(p.name.as_deref(), format!("{} dug", run.view.name));
        let count = periods.edges.len();
        let outlines = run.outlines(inputs, periods)?;
        let (mut changes, mut empty, mut area, mut holes, mut slivers) = (Vec::new(), 0, 0.0, 0, 0);
        let mut blocks = 0;
        for (k, PeriodOutline { made, leaves }) in outlines.into_iter().enumerate() {
            blocks += leaves.len();
            let Some((outline, left_out)) = made else {
                empty += 1;
                continue;
            };
            slivers += left_out;
            area += outline.area;
            holes += outline.holes;
            let units: Vec<&str> = run.view.units.iter().enumerate().filter(|(u, _)| leaves.iter().any(|&l| run.dug.units[l].contains(&(*u as u32)))).map(|(_, n)| n.as_str()).collect();
            let mut attributes = Attributes::new();
            attributes.insert(SCHEDULE_ATTRIBUTE.into(), text(&run.view.name));
            attributes.insert("period".into(), text(&periods.labels[k]));
            attributes.insert("from".into(), text(&periods.from[k]));
            attributes.insert("to".into(), text(&periods.to[k]));
            attributes.insert("unit".into(), text(units.join(", ")));
            attributes.insert("blocks".into(), AttrValue::Number(leaves.len() as f64));
            let whole = format!("{name} {}", periods.labels[k]);
            let (mut outside, mut hole) = (whole.clone(), 0);
            for ring in outline.rings {
                let called = if ring.hole {
                    hole += 1;
                    format!("{outside} hole {hole}")
                } else {
                    hole = 0;
                    outside = if ring.part == 0 { whole.clone() } else { format!("{whole} part {}", ring.part + 1) };
                    outside.clone()
                };
                changes.push(Change::Create { name: called, layer: layer.clone(), attributes: attributes.clone(), body: Body::String(ring.line) });
            }
        }
        let strings = changes.len();
        let mut out = Outcome::new(changes).message(format!(
            "{}: {} for {}, {}, {:.1} m² in plan, on '{layer}', in {:.0} ms",
            run.view.name,
            so_many(strings, "polygon"),
            so_many(count - empty, "period"),
            so_many(blocks, "block"),
            area,
            started.elapsed().as_secs_f64() * 1e3
        ));
        if holes > 0 {
            out.said([format!("{} round ground left standing", so_many(holes, "hole"))]);
        }
        if slivers > 0 {
            out.said([format!("{} with no width between neighbouring blocks left out: rounding where they share a face", so_many(slivers, "sliver"))]);
        }
        if empty > 0 {
            out.said([format!("{} with no block finished, so no polygon", so_many(empty, "period"))]);
        }
        out.said(run.said);
        Ok(out)
    }
}
