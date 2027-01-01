//! Commands the viewport calls. Every edit to the project goes through the engine session as a
//! typed command (`run_command`); the viewport is sent what changed in the project after each
//! change (`changes.rs`), and fetches geometry as binary render buffers (WebGPU shared buffer or raw IPC
//! bytes), never as JSON.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Response;
use tauri::{AppHandle, State, Webview};
use zd_commands::builtin::ModelLinks;
use zd_commands::{LogEntry, RunRecord, Session};
use zd_core::{Attributes, Body, Colouring, Contours, Crossings, Display, FaceDesign, LayerId, MeshValidity, ObjectId, RunId, SeamModel, TriMesh};
use zd_geom::{SectionPlane, StackHorizon, SurfaceRayCaster, stack_issue_nodes, triangulate_grid};
use zd_io::{check_links as check_grid_links, list_deswik_layers, list_spry, read_stack_grids};

use crate::changes::{ProjectChanges, changes, changes_after_hiding};
use crate::render::{NodeValues, encode_grid, encode_grid_with, encode_levels, encode_section, encode_solid_levels, encode_solids, encode_triangulation};
use crate::selection;
use crate::section::{SectionCut, add_selected, pick_on_section, section_groups, snap_on_section};
use crate::shared::post_shared_buffer;
use crate::state::{AppInner, AppState, GoneAt, KeptPlay, Locked, RunGoing, Running, SolidCaster, TileId, bounds, geometry_key, is_drawn_surface, tile_solids};
use crate::synthetic::synthetic_topography;

/// The whole project, in place of what the app holds: after a reload, or when a change didn't follow on from what the
/// app holds.
#[tauri::command]
pub async fn project_summary(state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    Ok(changes(&mut state.app.lock(), true))
}

/// Every solid's colour and the legends (decision 0140), worked out with the session let go: each solid's id (16 bytes, the
/// way it's written), its row counted through every legend in turn (`u32`), then a JSON header and its length. The header
/// carries the colouring as it stands once the words met are given their colours, for a legend edited to go back whole.
#[tauri::command]
pub async fn solid_colours(state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let (setups, project) = {
            let app = app.lock();
            (app.session.shared_setups(), app.session.shared())
        };
        let started = Instant::now();
        let worked = zd_commands::builtin::solid_colours(&setups, &project);
        // Let go of first: a project still being read is copied whole to keep a word's colour in it.
        drop(project);
        let mut app = app.lock();
        // Words met while a command runs are kept the next time they're asked for: the run's project takes this one's place.
        if app.idle().is_ok() {
            app.session.settle_colours(&worked);
        }
        app.painted = Arc::new(painted_by(&worked));
        Ok(Response::new(encode_colours(&worked, &app.session.project().display().colours, started.elapsed().as_millis())))
    })
    .await?
}

/// Every solid's colour as a saved look has it, sent as [`solid_colours`] sends them, for the report's pictures; nothing on show
/// changes.
#[tauri::command]
pub async fn look_colours(look: String, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let (setups, project) = {
            let app = app.lock();
            (app.session.shared_setups(), app.session.shared())
        };
        let started = Instant::now();
        let worked = zd_commands::builtin::colours_of_look(&setups, &project, &look)?;
        drop(project);
        let mut app = app.lock();
        if app.idle().is_ok() {
            app.session.settle_colours(&worked);
        }
        Ok(Response::new(encode_colours(&worked, &app.session.project().display().colours, started.elapsed().as_millis())))
    })
    .await?
}

/// Each solid's colour on its legend; one on no legend is its layer's.
fn painted_by(c: &zd_commands::builtin::SolidColours) -> std::collections::HashMap<ObjectId, zd_core::Rgb> {
    c.ids.iter().zip(c.legend.iter().zip(&c.row)).filter_map(|(id, (l, r))| Some((*id, c.legends[*l as usize].rows[*r as usize].colour?))).collect()
}

fn encode_colours(c: &zd_commands::builtin::SolidColours, colours: &zd_core::Colours, ms: u128) -> Vec<u8> {
    let first: Vec<u32> = c
        .legends
        .iter()
        .scan(0, |at, l| {
            let from = *at;
            *at += l.rows.len() as u32;
            Some(from)
        })
        .collect();
    let mut out: Vec<u8> = Vec::with_capacity(20 * c.ids.len() + 16_384);
    out.extend(c.ids.iter().flat_map(|id| id.as_u128().to_be_bytes()));
    out.extend(c.legend.iter().zip(&c.row).flat_map(|(l, r)| (first[*l as usize] + r).to_le_bytes()));
    end_with_header(out, &serde_json::json!({ "solids": c.ids.len(), "legends": c.legends, "said": c.said, "colours": colours, "ms": ms as u64 }))
}

/// The colours names have on their fields' legends (decision 0140): a run's diggers, a Gantt's strips.
#[derive(Serialize)]
pub struct NameColours {
    /// A colour a name, a list an ask.
    each: Vec<Vec<zd_core::Rgb>>,
    /// The colouring as it stands once the new names are given theirs, for a legend edited to go back whole.
    colours: zd_core::Colours,
}

#[tauri::command]
pub async fn name_colours(asked: Vec<zd_commands::builtin::NamesAsked>, state: State<'_, AppState>) -> Result<NameColours, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        // While a command runs they're only read: the run's project takes this one's place.
        let each = if app.idle().is_ok() { app.session.name_colours(&asked) } else { zd_commands::builtin::name_colours(&app.session.project().display().colours, &asked).0 };
        Ok(NameColours { each, colours: app.session.project().display().colours.clone() })
    })
    .await?
}

/// Everything the solids can be coloured by, for the Colour by list (decision 0140).
#[tauri::command]
pub async fn colour_choices(state: State<'_, AppState>) -> Result<zd_commands::builtin::ColourChoices, String> {
    let app = state.app.clone();
    blocking(move || {
        let (setups, project) = {
            let app = app.lock();
            (app.session.shared_setups(), app.session.shared())
        };
        let choices = zd_commands::builtin::colour_choices(&setups, &project);
        // Whatever's picked from the list counts its BCM: added up while the planner looks for it.
        std::thread::spawn(move || setups.measured(&project));
        Ok(choices)
    })
    .await?
}

/// Sets something of the colours and sends back what it hides or shows: display state, as hiding is, but off the main
/// thread, as a hidden row's solids are found again.
async fn set_colours(state: State<'_, AppState>, set: impl FnOnce(&mut zd_commands::Session) -> Result<bool, String> + Send + 'static) -> Result<ProjectChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        set(&mut app.session)?;
        Ok(changes_after_hiding(&mut app))
    })
    .await?
}

/// What the solids are coloured by, a line a layer and material (decision 0140); none is each layer's own colour.
#[tauri::command]
pub async fn set_colouring(rules: Vec<zd_core::ColourRule>, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    set_colours(state, move |s| s.set_colouring(rules)).await
}

/// A field's legend: its colours, cut-offs and date step.
#[tauri::command]
pub async fn set_legend(legend: zd_core::FieldLegend, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    set_colours(state, move |s| s.set_legend(legend)).await
}

/// The legends' rows whose solids are hidden.
#[tauri::command]
pub async fn set_hidden_rows(rows: Vec<zd_core::HiddenRow>, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    set_colours(state, move |s| Ok(s.set_hidden_rows(rows))).await
}

/// The looks saved with the project.
#[tauri::command]
pub async fn set_colour_looks(looks: Vec<zd_core::ColourLook>, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    set_colours(state, move |s| s.set_colour_looks(looks)).await
}

/// Colours the solids by a saved look.
#[tauri::command]
pub async fn show_colour_look(name: String, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    set_colours(state, move |s| s.show_colour_look(&name)).await
}

/// One revision of an object and the run that wrote it.
#[derive(Serialize)]
pub struct RevisionSummary {
    revision: u32,
    run: RunId,
    /// `None` when the run is not in this session's log (a project saved before run logs).
    command: Option<String>,
    at_unix_ms: Option<u64>,
}

/// What the properties panel shows for one object, in world coordinates.
#[derive(Serialize)]
pub struct ObjectDetails {
    id: ObjectId,
    name: String,
    layer: String,
    attributes: Attributes,
    bounds: Option<[[f64; 3]; 2]>,
    /// Oldest first; the last entry is the current revision.
    history: Vec<RevisionSummary>,
    measures: Measures,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Measures {
    String { points: Vec<[f64; 3]>, closed: bool, length: f64, plan_length: f64, plan_area: Option<f64> },
    /// `crossings`: the crossing check, in world coordinates; `None` if none has run.
    Surface { vertices: usize, triangles: usize, area: f64, validity: MeshValidity, crossings: Option<Crossings> },
    Solid { vertices: usize, triangles: usize, area: f64, volume: f64, pieces: zd_core::Pieces, validity: MeshValidity, crossings: Option<Crossings> },
    Grid { origin: [f64; 2], cell_size: [f64; 2], cols: usize, rows: usize, nulls: usize, z_range: Option<[f64; 2]> },
    SeamModel { model: SeamModel },
    FaceDesign { design: FaceDesign },
    Workflow { workflow: zd_core::Workflow },
    /// A parameter table and the same as CSV (decision 0072).
    ParameterTable { parameters: zd_core::ParameterTable, csv: String },
    Dataflow { dataflow: zd_core::Dataflow },
    /// A script's Starlark (Tables and scripts plan, decision 9).
    Script { script: zd_core::Script },
    /// What a schedule reads, by id (decision 0120).
    Schedule { schedule: Box<zd_core::Schedule> },
    /// A results table's size, its columns, and its rows added up by write point, horizon and bench (decision 0072).
    Table { rows: usize, columns: Vec<zd_core::ColumnHeader>, figures: zd_commands::report::ReservesFigures },
}

fn measure(body: &Body) -> Measures {
    match body {
        Body::String(line) => Measures::String {
            points: line.vertices.clone(),
            closed: line.closed,
            length: line.length(),
            plan_length: line.plan_length(),
            plan_area: line.plan_area(),
        },
        Body::Surface(s) => Measures::Surface {
            vertices: s.mesh().vertices.len(),
            triangles: s.mesh().triangle_count(),
            area: s.mesh().area(),
            validity: s.validity(),
            crossings: s.crossings().cloned(),
        },
        Body::Solid(s) => Measures::Solid {
            vertices: s.mesh().vertices.len(),
            triangles: s.mesh().triangle_count(),
            area: s.mesh().area(),
            volume: s.volume(),
            pieces: s.pieces(),
            validity: s.validity(),
            crossings: s.crossings().cloned(),
        },
        Body::Grid(g) => Measures::Grid {
            origin: g.origin,
            cell_size: g.cell_size,
            cols: g.cols,
            rows: g.rows,
            nulls: g.null_count(),
            z_range: g.z_range(),
        },
        Body::SeamModel(m) => Measures::SeamModel { model: (**m).clone() },
        Body::FaceDesign(d) => Measures::FaceDesign { design: (**d).clone() },
        Body::Workflow(w) => Measures::Workflow { workflow: (**w).clone() },
        Body::ParameterTable(t) => Measures::ParameterTable { parameters: (**t).clone(), csv: t.to_csv() },
        Body::Dataflow(d) => Measures::Dataflow { dataflow: (**d).clone() },
        Body::Script(s) => Measures::Script { script: (**s).clone() },
        Body::Schedule(s) => Measures::Schedule { schedule: Box::new((**s).clone()) },
        Body::Table(t) => Measures::Table { rows: t.rows(), columns: t.headers(), figures: zd_commands::report::reserves_figures("", t) },
    }
}

/// Details of the current revision of `id`; areas and ranges are computed off the main thread
/// because surfaces can run to millions of triangles.
#[tauri::command]
pub async fn object_details(id: ObjectId, state: State<'_, AppState>) -> Result<ObjectDetails, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let object = live(&app.session, id)?.clone();
        let layer = project.layer(object.layer).map(|l| l.name.clone()).unwrap_or_default();
        let runs: HashMap<RunId, (&str, u64)> = app
            .session
            .log()
            .iter()
            .filter_map(|entry| match entry {
                LogEntry::Run(r) => Some((r.run, (r.command.as_str(), r.started_unix_ms))),
                _ => None,
            })
            .collect();
        let history = (1..=object.revision)
            .filter_map(|r| project.revision(id, r))
            .map(|rev| {
                let run = runs.get(&rev.provenance);
                RevisionSummary {
                    revision: rev.revision,
                    run: rev.provenance,
                    command: run.map(|(c, _)| c.to_string()),
                    at_unix_ms: run.map(|&(_, t)| t),
                }
            })
            .collect();
        Ok(ObjectDetails {
            id,
            name: object.name.clone(),
            layer,
            // All but how a run's trucks were shared, hour by hour (0136): megabytes on a large mine, read by the engine alone.
            attributes: object.attributes.iter().filter(|(name, _)| *name != zd_commands::builtin::TRUCKS_RAN_ATTRIBUTE).map(|(name, value)| (name, value.clone())).collect(),
            bounds: bounds(&object).map(|b| [b.min, b.max]),
            history,
            measures: match &object.body {
                // Its rows' ranges by name, as they're typed; `parameters.save` puts the ids back.
                Body::ParameterTable(t) => {
                    let parameters = zd_commands::builtin::ranges_by_name(project, id, t);
                    Measures::ParameterTable { csv: parameters.to_csv(), parameters }
                }
                body => measure(body),
            },
        })
    })
    .await?
}

/// The name of each object a saved thing still names that's gone, "Factors (deleted since)"; none for one that's there or
/// that the run log doesn't know (decision 0059).
#[tauri::command]
pub async fn names_since(ids: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<Option<String>>, String> {
    let app = state.app.clone();
    blocking(move || app.lock().session.names_since(&ids)).await
}

#[derive(Serialize)]
pub struct RunReply {
    record: RunRecord,
    changes: ProjectChanges,
}

/// Runs an engine command by name with JSON parameters. A failure comes back as the error text
/// (and is in the run log either way). The run reads the project off the lock and takes it again only to apply what it
/// made, so the view carries on while it goes; one runs at a time (decision 0060).
#[tauri::command]
pub async fn run_command(name: String, params: Value, state: State<'_, AppState>) -> Result<RunReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let _going = RunGoing(&app);
        let job = {
            let mut app = app.lock();
            app.idle()?;
            let job = app.session.begin_run(&name, params);
            app.running = Some(Running { command: name.clone(), started: Instant::now(), control: job.control() });
            job
        };
        let done = job.run();
        let mut app = app.lock();
        app.running = None;
        let record = app.session.end_run(done).map_err(|e| e.to_string())?;
        Ok(RunReply { record, changes: changes(&mut app, false) })
    })
    .await?
}

/// A table's inputs and steps for its Build tab, names filled in (decision 0117, decision 2).
#[tauri::command]
pub async fn table_build_view(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::BuildView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::table_build_view(app.session.project(), app.session.log(), table).map_err(named(&app.session))
    })
    .await?
}

/// What Run on a table will run, in order (decision 0117, decision 8), so the app runs them a step at a time with its
/// progress and Cancel between them, then joins them as one undo.
#[tauri::command]
pub async fn table_run_steps(table: ObjectId, only: Vec<String>, state: State<'_, AppState>) -> Result<Vec<zd_commands::PlannedRun>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::table_run_steps(app.session.project(), app.session.log(), table, &only).map_err(named(&app.session))
    })
    .await?
}

/// Every table for the Tables front screen (decision 0117, decision 3): name, levels, rows, inputs, steps, last run.
#[tauri::command]
pub async fn tables_list(state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::TableListed>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        Ok(zd_commands::builtin::tables_list(app.session.project(), app.session.log()))
    })
    .await?
}

/// The Schedule side's tree (decision 0130, S2): every scenario with its parts, every input with who reads it.
#[tauri::command]
pub async fn schedule_tree(state: State<'_, AppState>) -> Result<zd_commands::builtin::ScheduleTreeView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_tree(app.session.setups(), app.session.project())
    })
    .await
}

/// A schedule's setup page (decision 0120, workstream 2): its tables' rows, the scheduled table's fields, and the check
/// before a run, worked out each time it's asked.
#[tauri::command]
pub async fn schedule_setup(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::ScheduleSetupView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_setup_logged(app.session.setups(), app.session.project(), app.session.log(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// The schedule's table out of date since it ran (0123, SS5), in words: its solids edited on Design, say; none if not.
#[tauri::command]
pub async fn schedule_table_state(schedule: ObjectId, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        Ok(zd_commands::builtin::schedule_table_state(app.session.project(), app.session.log(), schedule))
    })
    .await?
}

/// A calendars or downtime table as the plain grid it opens as (decision 0147), or none for any other table.
#[tauri::command]
pub async fn plain_table(table: ObjectId, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::PlainTableView>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        Ok(zd_commands::builtin::plain_table(app.session.project(), table))
    })
    .await?
}

/// The Groups card's plan (0122, D2c): the scheduled table's blocks in plan and each leaf's groups, worked out each time
/// it's asked.
#[tauri::command]
pub async fn schedule_groups(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::ScheduleGroupsView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_groups(app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// Each block solid of a schedule's table with the number its leaf is given, to colour the blocks by their group.
#[tauri::command]
pub async fn schedule_leaf_values(schedule: ObjectId, values: Vec<f64>, state: State<'_, AppState>) -> Result<Vec<(ObjectId, f64)>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::leaf_values_by_solid(app.session.project(), schedule, &values).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A schedule's Results tab (S2): read from the tables its last run wrote; none until it's run.
#[tauri::command]
pub async fn schedule_results(schedule: ObjectId, case: Option<String>, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::ScheduleResultsView>, String> {
    let app = state.app.clone();
    blocking(move || Ok(run_off_the_lock(&app, schedule, case.as_deref())?.1.map(|v| (*v).clone()))).await?
}

/// A scenario's blend for its Blend page (decision 0135, CB2): its state, and each period's products and coal.
#[tauri::command]
pub async fn schedule_blend(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::BlendView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_blend_view(app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// One source's coal by density in a scenario's blend, in one period or over the run (CB2).
#[tauri::command]
pub async fn schedule_blend_fractions(schedule: ObjectId, source: String, period: Option<String>, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::BlendFraction>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_blend_fractions(app.session.project(), schedule, &source, period.as_deref()).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A scenario's coal blended at several prices of one product (decision 0135, PC3): nothing is written, and the project isn't
/// held while it's worked, so the app goes on as it was.
#[tauri::command]
pub async fn schedule_try_prices(schedule: ObjectId, by: String, product: String, prices: Vec<f64>, state: State<'_, AppState>) -> Result<zd_commands::builtin::BlendTries, String> {
    let app = state.app.clone();
    blocking(move || {
        let project = app.lock().session.shared();
        let tried = zd_commands::builtin::schedule_try_prices(&project, schedule, &by, &product, &prices);
        tried.map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// What the Trucks page shows beside its tables and its run (0136, TH2): worked out on the project as it is, the app not held.
#[tauri::command]
pub async fn schedule_trucks_page(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::TrucksPageView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_trucks_page(setups, project, schedule)).await
}

/// What the Dumps page shows beside its tables (0139, DH2): what each line sends, what each release opens, and what the
/// last run put where; worked out on the project as it is, the app not held.
#[tauri::command]
pub async fn schedule_dumps_page(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::DumpsPageView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_dumps_page(setups, project, schedule)).await
}

/// Every dump a digger could have used at a clock hour of the last run, and why each of the rest was shut (0139, DH2).
#[tauri::command]
pub async fn schedule_dump_choices(schedule: ObjectId, unit: String, hour: f64, most: usize, state: State<'_, AppState>) -> Result<zd_commands::builtin::DumpChoicesView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_dump_choices(setups, project, schedule, &unit, hour, most)).await
}

/// What the Hauls page shows beside its tables (0139, DH4): each road as it's drawn, and what the last run hauled by period;
/// worked out on the project as it is, the app not held.
#[tauri::command]
pub async fn schedule_hauls_page(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::HaulsPageView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_hauls_page(setups, project, schedule)).await
}

/// The last run's hauls against the best its own loads could have done (0139, DH6): seconds on a large mine, the app not held.
#[tauri::command]
pub async fn schedule_hauls_best(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::HaulsBestView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_hauls_best(setups, project, schedule)).await
}

/// What a scenario costs by its Costs table, read from its last run (0139, DH5).
#[tauri::command]
pub async fn schedule_costs_page(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::CostsPageView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_costs_page(setups, project, schedule)).await
}

/// The way the load a digger was on at a clock hour of the last run went, leg by leg (0139, DH4).
#[tauri::command]
pub async fn schedule_haul_route(schedule: ObjectId, unit: String, hour: f64, state: State<'_, AppState>) -> Result<zd_commands::builtin::HaulRouteView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_haul_route(setups, project, schedule, &unit, hour)).await
}

/// A scenario's schedule with no truck limit by month, to hold its run against; nothing is written (0136, TH2).
#[tauri::command]
pub async fn schedule_no_limit(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::NoLimitView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_no_limit(setups, project, schedule)).await
}

/// The fewest trucks a fleet can hold and end within so many days of no limit, the numbers in `also` tried too; nothing is
/// written (0136).
#[tauri::command]
pub async fn schedule_steady_trucks(schedule: ObjectId, fleet: String, share: String, days: Vec<f64>, also: Vec<usize>, state: State<'_, AppState>) -> Result<zd_commands::builtin::SteadyTrucks, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_steady_trucks(setups, project, schedule, &fleet, &share, &days, &also)).await
}

/// A scenario run with a fleet at each of a few numbers, and one more than each; nothing is written (0136, TH3).
#[tauri::command]
pub async fn schedule_try_fleet(schedule: ObjectId, fleet: String, share: String, sizes: Vec<usize>, state: State<'_, AppState>) -> Result<zd_commands::builtin::FleetTriesView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_try_fleet(setups, project, schedule, &fleet, &share, &sizes)).await
}

/// A scenario's levers and cases, each with its last run's figures and whether they're of what's set now (0137, CL2).
/// The measures of the table a scenario schedules on what its last run dug, or one of its cases' own run, by the periods of
/// one of its lists ("by month"): asked for after the results, so the pages don't wait on them (decision 0156).
#[tauri::command]
pub async fn schedule_measures(schedule: ObjectId, what: String, case: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::table_measures::MeasuresDug, String> {
    let app = state.app.clone();
    blocking(move || {
        let project = match played_case(&app, schedule, case.as_deref())? {
            Some(k) => k.project.clone(),
            None => {
                let app = app.lock();
                live(&app.session, schedule)?;
                app.session.shared_project()
            }
        };
        zd_commands::builtin::schedule_measures(&project, schedule, &what)
    })
    .await?
}

#[tauri::command]
pub async fn schedule_cases(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::ScheduleCasesView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_cases(setups, project, schedule)).await
}

/// Whether a scenario has been run, and what its run hangs on that has changed since (0138).
#[tauri::command]
pub async fn schedule_run_state(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::RunState, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_run_state(setups, project, schedule)).await
}

/// A scenario's reports, and the sections, periods and years one may have (0138, RP4).
#[tauri::command]
pub async fn schedule_report_list(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::schedule_report_sheet::ReportsListed, String> {
    aside(state.app.clone(), schedule, move |_, project| zd_commands::schedule_report_sheet::schedule_reports_listed(project, schedule)).await
}

/// The pit as the view drew it at the days a report asks for (0138, RP5), each a JPEG in base64, and what its colours are; or
/// why it couldn't.
#[derive(serde::Deserialize)]
pub struct PicturesSent {
    each: Vec<PictureSent>,
    key: Vec<PictureKey>,
    none: Option<String>,
}

#[derive(serde::Deserialize)]
struct PictureSent {
    hour: f64,
    file: String,
}

#[derive(serde::Deserialize)]
struct PictureKey {
    words: String,
    colour: String,
    #[serde(default)]
    of: String,
}

impl PicturesSent {
    fn read(self) -> Result<zd_commands::builtin::PicturesTaken, String> {
        use base64::Engine;
        let one = |p: PictureSent| Ok(zd_commands::builtin::PictureTaken { hour: p.hour, file: base64::engine::general_purpose::STANDARD.decode(p.file).map_err(|e| format!("a picture didn't come across whole: {e}"))? });
        Ok(zd_commands::builtin::PicturesTaken {
            each: self.each.into_iter().map(one).collect::<Result<_, String>>()?,
            key: self.key.into_iter().map(|k| zd_commands::builtin::PictureLook { words: k.words, colour: k.colour, of: k.of }).collect(),
            none: self.none,
        })
    }
}

/// The days a report wants pictures of the pit at (0138, RP5).
#[tauri::command]
pub async fn schedule_report_days(schedule: ObjectId, report: String, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::PictureAt>, String> {
    of_report(state.app.clone(), schedule, report, None, |from, ask| from.days(ask)).await
}

/// Work on a scenario's report, by its name, with the app let go while it's done.
async fn of_report<T: Send + 'static>(app: Arc<Locked>, schedule: ObjectId, report: String, pictures: Option<PicturesSent>, work: impl FnOnce(&zd_commands::schedule_report_sheet::ReportFrom, &zd_commands::builtin::ReportAsk) -> Result<T, zd_commands::CommandError> + Send + 'static) -> Result<T, String> {
    blocking(move || {
        let from = app.lock().session.schedule_report_from(schedule);
        let ask = zd_commands::builtin::ReportAsk { name: report, pictures: pictures.map(PicturesSent::read).transpose()?.unwrap_or_default(), ..Default::default() };
        work(&from, &ask).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e.to_string()))
    })
    .await?
}

/// Keeps the colours a report gave names met first in it, so the solids have the same (0140).
fn keep_settled(state: &State<'_, AppState>, settled: &zd_commands::builtin::Settled) {
    let mut app = state.app.lock();
    if !settled.is_empty() && app.idle().is_ok() {
        app.session.settle_words(settled);
    }
}

/// A report's page as it would be made now, what's left off it and what has changed since the run; nothing is written (0138, RP4).
#[tauri::command]
pub async fn schedule_report_page(schedule: ObjectId, report: String, pictures: Option<PicturesSent>, utc_offset_minutes: i32, state: State<'_, AppState>) -> Result<zd_commands::schedule_report_sheet::ReportPreview<String>, String> {
    let made = of_report(state.app.clone(), schedule, report, pictures, move |from, ask| from.page(ask, utc_offset_minutes)).await?;
    keep_settled(&state, &made.settled);
    Ok(made)
}

/// A report's workbook as it would be made now, the first `rows` of each sheet; nothing is written (0138, RP4).
#[tauri::command]
pub async fn schedule_report_sheets(schedule: ObjectId, report: String, pictures: Option<PicturesSent>, rows: u32, utc_offset_minutes: i32, state: State<'_, AppState>) -> Result<zd_commands::schedule_report_sheet::ReportPreview<Vec<zd_commands::schedule_report_xlsx::BookSheet>>, String> {
    let made = of_report(state.app.clone(), schedule, report, pictures, move |from, ask| from.workbook_sheets(ask, utc_offset_minutes, rows)).await?;
    keep_settled(&state, &made.settled);
    Ok(made)
}

/// Writes a report as a page, a workbook or both in the project's reports folder, and opens each in what the machine opens it
/// with (0138, RP4).
#[tauri::command]
pub async fn make_schedule_report(schedule: ObjectId, report: String, pictures: Option<PicturesSent>, page: bool, workbook: bool, utc_offset_minutes: i32, state: State<'_, AppState>) -> Result<Vec<ReportFile>, String> {
    let paths = of_report(state.app.clone(), schedule, report, pictures, move |from, ask| {
        let page = page.then(|| from.write_page(ask, utc_offset_minutes, None)).transpose()?;
        let book = workbook.then(|| from.write_workbook(ask, utc_offset_minutes, None)).transpose()?;
        Ok(page.into_iter().chain(book).collect::<Vec<_>>())
    })
    .await?;
    for path in &paths {
        open_file(path)?;
    }
    paths.iter().map(|p| report_file(p).ok_or_else(|| format!("the report was written but can't be read back: {}", p.display()))).collect()
}

/// The pages and workbooks made of a report beside the project, newest first (0138, RP4).
#[tauri::command]
pub fn schedule_report_files(schedule: ObjectId, report: String, state: State<'_, AppState>) -> Result<Vec<ReportFile>, String> {
    let app = state.app.lock();
    let Some(file) = app.session.file() else { return Ok(Vec::new()) };
    let name = app.session.project().object(schedule).map(|o| o.name.clone()).unwrap_or_default();
    Ok(zd_commands::schedule_report_sheet::schedule_report_files(&file, &name, &report).iter().filter_map(|p| report_file(p)).collect())
}

/// The numbers of a scenario's setup a lever or a case may be picked on (0137, CL2).
#[tauri::command]
pub async fn schedule_case_numbers(schedule: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::CaseNumbers>, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_case_numbers(setups, project, schedule)).await
}

/// What a case could use in place of its scenario's own: another table for an input, or another scenario's path (0137, CL5).
#[tauri::command]
pub async fn schedule_case_swaps(schedule: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::CaseSwap>, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_case_swaps(setups, project, schedule)).await
}

/// The rows a change picked on a row (from 0) of a part may be made to (0137, CL2).
#[tauri::command]
pub async fn schedule_case_places(schedule: ObjectId, part: String, row: usize, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::CasePlace>, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_case_places(setups, project, schedule, &part, row)).await
}

/// A scenario's rolling ramps and every first block one of them could have, by its row (from 0) of the dependencies (0142).
#[tauri::command]
pub async fn schedule_ramp_options(schedule: ObjectId, row: Option<usize>, state: State<'_, AppState>) -> Result<zd_commands::builtin::RampOptionsView, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_ramp_options(setups, project, schedule, row)).await
}

/// Two of a scenario's cases side by side, the bridge between them and when each block is dug in either; an empty name is
/// the scenario as it is, and nothing is written (0137, CL3).
#[tauri::command]
pub async fn schedule_compare_cases(schedule: ObjectId, from: String, to: String, product: bool, state: State<'_, AppState>) -> Result<zd_commands::builtin::CasesCompared, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_compare_cases(setups, project, schedule, &from, &to, product)).await
}

/// What changes would do to a scenario's setup, in words; nothing is run or written (0137, CL2).
#[tauri::command]
pub async fn schedule_changes_said(schedule: ObjectId, changes: Vec<zd_commands::builtin::CaseChange>, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::ChangeSaid>, String> {
    aside(state.app.clone(), schedule, move |setups, project| zd_commands::builtin::schedule_changes_said(setups, project, schedule, &changes)).await
}

/// What a scenario's last run came to with its trucks, for Compare; none until it's run (0136, TH3).
#[tauri::command]
pub async fn schedule_trucks_total(schedule: ObjectId, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::TrucksRunTotal>, String> {
    aside(state.app.clone(), schedule, move |_, project| zd_commands::builtin::schedule_trucks_total(project, schedule)).await
}

/// Work on a schedule that only reads, with the app let go while it's done.
async fn aside<T: Send + 'static>(app: Arc<Locked>, schedule: ObjectId, work: impl FnOnce(&zd_commands::builtin::SetupCache, &zd_core::Project) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    blocking(move || {
        let (setups, project) = {
            let app = app.lock();
            (app.session.shared_setups(), app.session.shared())
        };
        work(&setups, &project).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// Rows a page shows written as a CSV, to a path the save dialog gave (CB2), which has asked before replacing a file.
#[tauri::command]
pub async fn write_csv(path: String, text: String) -> Result<(), String> {
    let csv = Path::new(&path).extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    if !csv {
        return Err(format!("{path} isn't a .csv file"));
    }
    blocking(move || std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))).await?
}

/// A period's figure for a process traced to the tasks in it, their leaves, the table's rows and the solids, each step
/// checked (decision 0123, SS4).
#[tauri::command]
pub async fn schedule_period_trace(schedule: ObjectId, case: Option<String>, what: String, period: usize, process: String, state: State<'_, AppState>) -> Result<zd_commands::builtin::PeriodTraceView, String> {
    let app = state.app.clone();
    blocking(move || {
        if let Some(k) = played_case(&app, schedule, case.as_deref())? {
            return k.traces().period_trace(&k.setups, &k.project, schedule, &what, period, &process);
        }
        let mut app = app.lock();
        let AppInner { session, traces, .. } = &mut *app;
        traces.period_trace(session.setups(), session.project(), schedule, &what, period, &process).map_err(|e| session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A picked block's leaf in a schedule: its rows, its solids, what the run dug of it and when, and who may dig it
/// (decision 0123, SS4). None for a solid not in the schedule's table.
#[tauri::command]
pub async fn schedule_pick(schedule: ObjectId, case: Option<String>, solid: ObjectId, state: State<'_, AppState>) -> Result<Option<PickView>, String> {
    let app = state.app.clone();
    blocking(move || {
        if let Some(k) = played_case(&app, schedule, case.as_deref())? {
            let mut traces = k.traces();
            let Some(leaf) = traces.leaf_trace(&k.project, schedule, solid)? else { return Ok(None) };
            let diggers = traces.diggers(&k.setups, &k.project, schedule, solid)?.unwrap_or_default();
            return Ok(Some(PickView { leaf, diggers, diggers_note: None }));
        }
        let mut app = app.lock();
        let AppInner { session, traces, .. } = &mut *app;
        let Some(leaf) = traces.leaf_trace(session.project(), schedule, solid).map_err(|e| session.why_no_schedule_view(schedule, e))? else { return Ok(None) };
        // Who may dig it reads the setup as it stands, which may not pass its check now: said, not refused.
        let (diggers, diggers_note) = match traces.diggers(session.setups(), session.project(), schedule, solid) {
            Ok(d) => (d.unwrap_or_default(), None),
            Err(e) => (Vec::new(), Some(session.why_no_schedule_view(schedule, e))),
        };
        Ok(Some(PickView { leaf, diggers, diggers_note }))
    })
    .await?
}

/// A picked block in a schedule: its leaf traced, and who may dig it.
#[derive(serde::Serialize)]
pub struct PickView {
    pub leaf: zd_commands::builtin::LeafTraceView,
    pub diggers: Vec<zd_commands::builtin::DiggerView>,
    /// Why who may dig it can't be said, when the setup's check doesn't pass.
    pub diggers_note: Option<String>,
}

/// The scheduled table's solids each leaf of a schedule's last run is, and their layers, for the Schedule side to play it
/// in the view (decision 0123, SS1).
#[tauri::command]
pub async fn schedule_solid_leaves(schedule: ObjectId, case: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::SolidLeavesView, String> {
    let app = state.app.clone();
    blocking(move || {
        // Read off the session: on a large mine it takes seconds, and an edit made meanwhile would wait for it.
        let (project, results) = run_off_the_lock(&app, schedule, case.as_deref())?;
        let Some(results) = results else { return Ok(Default::default()) };
        zd_commands::builtin::solid_leaves_of(&project, schedule, &results).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))
    })
    .await?
}

type Run = (Arc<zd_core::Project>, Option<Arc<zd_commands::builtin::ScheduleResultsView>>);

/// The run and the project as they stand, taken under the lock, to be read off it; no run for a schedule not run. With one
/// of its cases, that case's run, and the project as it would be with it.
fn run_off_the_lock(app: &Locked, schedule: ObjectId, case: Option<&str>) -> Result<Run, String> {
    if let Some(k) = played_case(app, schedule, case)? {
        let results = k.traces().results(&k.project, schedule)?;
        return Ok((k.project.clone(), results));
    }
    let mut app = app.lock();
    let AppInner { session, traces, .. } = &mut *app;
    live(session, schedule)?;
    Ok((session.shared_project(), traces.results(session.project(), schedule)?))
}

/// A case run to be played, with the app let go while it runs, and kept until the project changes or another is played;
/// none asked for is none. Two asks at once run it once: the second waits for the first.
fn played_case(app: &Locked, schedule: ObjectId, case: Option<&str>) -> Result<Option<Arc<KeptPlay>>, String> {
    let Some(case) = case.map(str::trim).filter(|c| !c.is_empty()) else { return Ok(None) };
    let one = app.lock().playing_case.clone();
    let mut kept = one.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (setups, project) = {
        let app = app.lock();
        live(&app.session, schedule)?;
        (app.session.shared_setups(), app.session.shared())
    };
    if let Some(k) = kept.as_ref().filter(|k| k.schedule == schedule && k.case.eq_ignore_ascii_case(case) && k.of == project.generation()) {
        return Ok(Some(k.clone()));
    }
    *kept = None;
    let with_it = zd_commands::builtin::schedule_case_played(&setups, &project, schedule, case).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))?;
    let k = Arc::new(KeptPlay::new(schedule, case, project.generation(), with_it));
    *kept = Some(k.clone());
    Ok(Some(k))
}

/// The most nodes the mined-out topography is drawn on: a finer or a wider one is thinned to no more.
const MOST_GROUND_NODES: usize = 8_000_000;

/// A schedule's starting surface, by id; none with none picked. What its mined-out topography is dug out of.
#[tauri::command]
pub async fn schedule_starting_surface(schedule: ObjectId, state: State<'_, AppState>) -> Result<Option<ObjectId>, String> {
    let app = state.app.lock();
    live(&app.session, schedule)?;
    let project = app.session.project();
    Ok(match project.object(schedule).map(|o| &o.body) {
        Some(Body::Schedule(s)) => s.surface.filter(|id| project.object(*id).is_some()),
        _ => None,
    })
}

/// A run's mined-out topography for the view (decision 0123, SS6), dropping to a block's floor as its digging starts:
/// each node's starting height from the view's origin (`f32`), where its drops start (`u32`, one more than the nodes),
/// each drop's hour then each drop's height (`f32`), then a JSON header and its length. Empty with no starting surface.
#[tauri::command]
pub async fn schedule_ground(schedule: ObjectId, case: Option<String>, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let (project, results) = run_off_the_lock(&app, schedule, case.as_deref())?;
        let origin = app.lock().origin().unwrap_or([0.0; 3]);
        let Some(results) = results else { return Ok(Response::new(Vec::new())) };
        let ground = zd_commands::builtin::schedule_ground_view(&project, schedule, results, MOST_GROUND_NODES).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))?;
        Ok(Response::new(ground.map(|g| encode_ground(&g, origin)).unwrap_or_default()))
    })
    .await?
}

fn encode_ground(g: &zd_commands::builtin::GroundView, origin: [f64; 3]) -> Vec<u8> {
    let (start, first, when, z) = (&g.ground.start, &g.ground.first, &g.ground.when, &g.ground.z);
    let mut out: Vec<u8> = Vec::with_capacity((start.z.len() + first.len() + 2 * when.len()) * 4 + 1024);
    let from_origin = |v: &f64| ((v - origin[2]) as f32).to_le_bytes();
    out.extend(start.z.iter().flat_map(from_origin));
    out.extend(first.iter().flat_map(|v| v.to_le_bytes()));
    out.extend(when.iter().flat_map(|v| (*v as f32).to_le_bytes()));
    out.extend(z.iter().flat_map(from_origin));
    let header = serde_json::json!({
        "surface": g.surface,
        "name": g.name,
        "origin": [start.origin[0] - origin[0], start.origin[1] - origin[1]],
        "cell": start.cell_size,
        "cols": start.cols,
        "rows": start.rows,
        "drops": when.len(),
        "solids": g.solids,
        "said": g.said,
        "ms": g.ms,
    });
    end_with_header(out, &header)
}

/// A binary reply's JSON header, last, and its length after it.
fn end_with_header(mut out: Vec<u8>, header: &Value) -> Vec<u8> {
    let json = header.to_string().into_bytes();
    out.extend_from_slice(&json);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out
}

/// What a run dug in each period, outlined (decision 0123, SS6): a segment's two ends in turn, `x, y, z` from the view's
/// origin (`f32`), the periods in order, then a JSON header and its length. Asking again, or with no period, stops one
/// still being worked out, whose own ask then gets nothing.
#[tauri::command]
pub async fn schedule_outlines(schedule: ObjectId, case: Option<String>, every: Option<zd_commands::builtin::EveryPeriod>, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let control = Arc::new(zd_commands::RunControl::new());
        let was = app.lock().outlining.replace(control.clone());
        if let Some(was) = was {
            was.cancel();
        }
        let Some(every) = every else { return Ok(Response::new(Vec::new())) };
        let (project, results) = run_off_the_lock(&app, schedule, case.as_deref())?;
        let origin = app.lock().origin().unwrap_or([0.0; 3]);
        let Some(results) = results else { return Ok(Response::new(Vec::new())) };
        match zd_commands::builtin::schedule_outlines_view(&project, schedule, results, every, control) {
            Ok(view) => Ok(Response::new(encode_outlines(&view, origin))),
            Err(zd_commands::CommandError::Cancelled) => Ok(Response::new(Vec::new())),
            Err(e) => Err(app.lock().session.why_no_schedule_view(schedule, e.to_string())),
        }
    })
    .await?
}

fn encode_outlines(view: &zd_commands::builtin::OutlinesView, origin: [f64; 3]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut periods = Vec::with_capacity(view.periods.len());
    for p in &view.periods {
        let first = out.len() / 12;
        for ring in &p.rings {
            let v = &ring.vertices;
            for (a, b) in v.iter().zip(v.iter().cycle().skip(1)) {
                out.extend([a, b].iter().flat_map(|p| (0..3).map(|k| (p[k] - origin[k]) as f32)).flat_map(f32::to_le_bytes));
            }
        }
        let middle: [f64; 3] = std::array::from_fn(|k| p.middle[k] - origin[k]);
        periods.push(serde_json::json!({ "label": p.label, "end": p.end, "first": first, "count": out.len() / 12 - first, "middle": middle, "area": p.area, "blocks": p.blocks }));
    }
    end_with_header(out, &serde_json::json!({ "periods": periods, "said": view.said, "ms": view.ms }))
}

/// The schedule the view plays, or none: when each of its solids' digging is done, so a snap, a click or a box passes
/// over a block dug by the play's hour as the view does. Gives how many solids.
#[tauri::command]
pub async fn play_dug(schedule: Option<ObjectId>, case: Option<String>, turn: u64, state: State<'_, AppState>) -> Result<usize, String> {
    let app = state.app.clone();
    blocking(move || {
        {
            let mut app = app.lock();
            if turn <= app.play.dug_turn {
                return Ok(0);
            }
            app.play.dug_turn = turn;
            app.play.dug = Default::default();
            app.play.filled = Default::default();
        }
        let Some(schedule) = schedule else { return Ok(0) };
        let (project, Some(results)) = run_off_the_lock(&app, schedule, case.as_deref())? else { return Ok(0) };
        let dug: HashMap<ObjectId, f64> = zd_commands::builtin::schedule_dug_hours(&project, schedule, &results).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))?.into_iter().collect();
        let filled = first_loads(&zd_commands::builtin::schedule_dump_rise(&project, schedule).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))?);
        let count = dug.len();
        let mut app = app.lock();
        // Another schedule played since, or none: this one's hours aren't the view's.
        if app.play.dug_turn == turn {
            app.play.dug = Arc::new(dug);
            app.play.filled = Arc::new(filled);
        }
        Ok(count)
    })
    .await?
}

/// The hour each dump solid takes its first load; infinite for one nothing went into.
fn first_loads(rise: &zd_commands::builtin::DumpRiseView) -> HashMap<ObjectId, f64> {
    let mut first: HashMap<u32, f64> = HashMap::new();
    for (block, start) in rise.to.iter().zip(&rise.start) {
        let at = first.entry(*block).or_insert(f64::INFINITY);
        *at = at.min(*start);
    }
    rise.ids.iter().zip(&rise.block).map(|(id, block)| (*id, first.get(block).copied().unwrap_or(f64::INFINITY))).collect()
}

/// A run's dumps rising, for the Schedule side to play them in the view (0139, DH2): each dump solid's block, and a row a
/// load with the part of its block's room it filled; with a case, that case's.
#[tauri::command]
pub async fn schedule_dump_rise(schedule: ObjectId, case: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::DumpRiseView, String> {
    let app = state.app.clone();
    blocking(move || {
        let (project, _) = run_off_the_lock(&app, schedule, case.as_deref())?;
        zd_commands::builtin::schedule_dump_rise(&project, schedule).map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// The starting surface the mined-out topography stands in for on show, passed over by a snap or a click; or none.
#[tauri::command]
pub async fn play_over(surface: Option<ObjectId>, turn: u64, state: State<'_, AppState>) -> Result<(), String> {
    let play = &mut state.app.lock().play;
    if turn > play.over_turn {
        (play.over, play.over_turn) = (surface, turn);
    }
    Ok(())
}

/// Where a rates row reaches, a paths row puts its unit, a unit may dig or a dependencies row holds, on the scheduled
/// table's solids (decision 0123, SS3; 0130 S5; 0132 P2).
#[tauri::command]
pub async fn schedule_reach(schedule: ObjectId, rates_row: Option<usize>, path_row: Option<usize>, unit: Option<String>, rule_row: Option<usize>, state: State<'_, AppState>) -> Result<zd_commands::builtin::ReachView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let (setups, project) = (app.session.setups(), app.session.project());
        match rule_row {
            Some(row) => zd_commands::builtin::schedule_rule_reach(setups, project, schedule, row),
            None => zd_commands::builtin::schedule_reach(setups, project, schedule, rates_row, path_row, unit.as_deref()),
        }
        .map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// What a cell of a schedule's setup would give, before or after it's written (0155). Nothing is changed.
#[tauri::command]
pub async fn schedule_number(schedule: ObjectId, part: String, row: usize, column: String, place: String, cell: String, state: State<'_, AppState>) -> Result<zd_commands::NumberView, String> {
    let app = state.app.clone();
    blocking(move || zd_commands::builtin::schedule_number(app.lock().session.project(), schedule, &part, row, &column, &place, &cell)).await?
}

/// What a schedule's paths cover: each line, each unit, each process (0130 S5).
#[tauri::command]
pub async fn schedule_paths(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::PathsView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_paths(app.session.setups(), app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// The pit by who takes what for a process (0131, S6c): each solid's leaf, its task, and the units whose paths take it.
#[tauri::command]
pub async fn schedule_path_map(schedule: ObjectId, process: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::PathMapView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_path_map(app.session.setups(), app.session.project(), schedule, process.as_deref()).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A schedule's release logic (0134), the dependencies at `off` left out to try, as `ReleaseView::packed` writes it: the
/// solids only where the page hasn't them of this generation (`have`).
#[tauri::command]
pub async fn schedule_release(schedule: ObjectId, off: Vec<usize>, have: Option<u64>, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let view = zd_commands::builtin::schedule_release(app.session.setups(), app.session.project(), schedule, &off, have).map_err(|e| app.session.why_no_schedule_view(schedule, e))?;
        Ok(Response::new(view.packed()?))
    })
    .await?
}

/// What a picked solid's tasks wait for in the release logic (0134).
#[tauri::command]
pub async fn schedule_release_why(schedule: ObjectId, solid: ObjectId, off: Vec<usize>, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::ReleaseWhyView>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_release_why(app.session.setups(), app.session.project(), schedule, solid, &off).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// Runs a view of a schedule's rolling ramps by the release logic with the rules at `off` left out, or by its run (or a
/// case's) with none given, off the lock: asked for again and again while it plays (0142). Empty before a run.
async fn by_dug<T: Send + 'static>(state: State<'_, AppState>, schedule: ObjectId, off: Option<Vec<usize>>, case: Option<String>, view: impl FnOnce(&zd_commands::builtin::SetupCache, &zd_core::Project, zd_commands::builtin::DugIn<'_>) -> Result<Option<T>, String> + Send + 'static) -> Result<Option<T>, String> {
    use zd_commands::builtin::DugIn;
    let app = state.app.clone();
    blocking(move || {
        let made = match (off, played_case(&app, schedule, case.as_deref())?) {
            (Some(off), _) => {
                let (setups, project) = {
                    let app = app.lock();
                    live(&app.session, schedule)?;
                    (app.session.shared_setups(), app.session.shared_project())
                };
                view(&setups, &project, DugIn::Steps(&off))
            }
            (None, Some(k)) => {
                let Some(run) = k.traces().results(&k.project, schedule)? else { return Ok(None) };
                view(&k.setups, &k.project, DugIn::Run(&run))
            }
            (None, None) => {
                let setups = app.lock().session.shared_setups();
                let (project, Some(run)) = run_off_the_lock(&app, schedule, None)? else { return Ok(None) };
                view(&setups, &project, DugIn::Run(&run))
            }
        };
        made.map_err(|e| app.lock().session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// What a schedule's rolling ramps leave standing, on its solids (0142).
#[tauri::command]
pub async fn schedule_ramp_ground(schedule: ObjectId, off: Option<Vec<usize>>, case: Option<String>, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::RampGroundView>, String> {
    by_dug(state, schedule, off, case, move |setups, project, by| zd_commands::builtin::schedule_ramp_ground(setups, project, schedule, by)).await
}

/// The way out trucks have at a step of the release logic or an hour of the run (0142).
#[tauri::command]
pub async fn schedule_way_out(schedule: ObjectId, off: Option<Vec<usize>>, case: Option<String>, at: f64, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::WayOutView>, String> {
    by_dug(state, schedule, off, case, move |setups, project, by| zd_commands::builtin::schedule_way_out(setups, project, schedule, by, at)).await
}

/// A unit's path in its order on the scheduled table's solids, for the pit coloured by order and the route (0131).
#[tauri::command]
pub async fn schedule_path_order(schedule: ObjectId, unit: String, state: State<'_, AppState>) -> Result<zd_commands::builtin::PathOrderView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_path_order(app.session.setups(), app.session.project(), schedule, &unit).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// The loop a schedule's dependencies make and its blocks, if they make one (0134, DP3).
#[tauri::command]
pub async fn schedule_loop(schedule: ObjectId, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::LoopView>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_loop(app.session.setups(), app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// Picked solids as places in the scheduled table, whether or not the check passes (0134, DP3).
#[tauri::command]
pub async fn schedule_places(schedule: ObjectId, solids: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<Vec<String>>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_places(app.session.project(), schedule, &solids).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// What a schedule's pits stack and what it's called, with names suggested for what has none (0134, DP4).
#[tauri::command]
pub async fn schedule_name_stacks(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::NameStacksView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_name_stacks(app.session.setups(), app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A level's shared names on the pit, and the places that want one (0134, DP4).
#[tauri::command]
pub async fn schedule_names_on_pit(schedule: ObjectId, level: String, state: State<'_, AppState>) -> Result<zd_commands::builtin::NamesOnPitView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_names_on_pit(app.session.setups(), app.session.project(), schedule, &level).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// The scheduled table's words as a path line names them (0133), whether or not the check passes.
#[tauri::command]
pub async fn schedule_path_words(schedule: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::PathWordsView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_path_words(app.session.project(), schedule).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// What a path line can be filtered by, and one field's values on its tasks (0133).
#[tauri::command]
pub async fn schedule_line_fields(schedule: ObjectId, process: String, place: String, field: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::LineFieldsView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_line_fields(app.session.setups(), app.session.project(), schedule, &process, &place, field.as_deref()).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// A unit's line, or its whole path, written out task by task, or with an order not saved yet (0133).
#[tauri::command]
pub async fn schedule_path_tasks(schedule: ObjectId, unit: String, row: Option<usize>, tried: Option<zd_commands::builtin::TriedOrder>, most: usize, state: State<'_, AppState>) -> Result<zd_commands::builtin::PathTasksView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_path_tasks(app.session.setups(), app.session.project(), schedule, &unit, row, tried.as_ref(), most).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// How many tasks each of these places takes, read top down, and how many none does (0133).
#[tauri::command]
pub async fn schedule_split(schedule: ObjectId, process: String, places: Vec<String>, state: State<'_, AppState>) -> Result<(Vec<usize>, usize), String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::schedule_split(app.session.setups(), app.session.project(), schedule, &process, &places).map_err(|e| app.session.why_no_schedule_view(schedule, e))
    })
    .await?
}

/// Every sort and grouping of a schedule and where it's used (0133).
#[tauri::command]
pub async fn schedule_name_uses(schedule: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::NameUsesView>, String> {
    let app = state.app.clone();
    blocking(move || zd_commands::builtin::schedule_name_uses(app.lock().session.project(), schedule)).await?
}

/// One task of a schedule's event log in words, as the Gantt says it on hover.
#[tauri::command]
pub async fn schedule_task(schedule: ObjectId, index: usize, state: State<'_, AppState>) -> Result<zd_commands::builtin::TaskWordsView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, schedule)?;
        zd_commands::builtin::schedule_task(app.session.project(), schedule, index)
    })
    .await?
}

/// Every reserves table's headline figures, Base marked (Reserves case plan, decision 13): what the cases along Open
/// another dataflow's foot show against Base.
#[tauri::command]
pub async fn case_headlines(state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::CaseHeadline>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        Ok(zd_commands::builtin::case_headlines(app.session.project()))
    })
    .await?
}

/// The starter dataflow and its settings table from a seam model (decision 0073), for New case in a project with no
/// reserves dataflow (Reserves case plan, decision 13): two runs, each its own undo. The dataflow's id, and what changed.
#[derive(Serialize)]
pub struct StarterReply {
    dataflow: ObjectId,
    parameters: ObjectId,
    changes: ProjectChanges,
}

#[tauri::command]
pub async fn dataflow_starter(model: ObjectId, name: String, state: State<'_, AppState>) -> Result<StarterReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        let (parameters, dataflow) = app.session.dataflow_starter(model, &name).map_err(|e| e.to_string())?;
        Ok(StarterReply { dataflow, parameters, changes: changes(&mut app, false) })
    })
    .await?
}

/// Adds waste allocation to a dataflow (the Waste allocation plan, decision 7): its parameter tables where the project
/// hasn't one of that name, then the dataflow saved with the schedule fields, allocation steps and checks added. Runs
/// each undone on its own; what changed.
#[tauri::command]
pub async fn add_waste_allocation(dataflow: ObjectId, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        app.session.add_waste_allocation(dataflow).map_err(|e| e.to_string())?;
        Ok(changes(&mut app, false))
    })
    .await?
}

/// Fills a table's washability from its seam model's yield and ash grids (0135): its reserves dataflow carries them, a
/// row dataflow makes the fractions, and its Interrogate step weighs them right. One undo; Run fills them in.
#[tauri::command]
pub async fn add_washability(table: ObjectId, grids: zd_commands::builtin::WashGrids, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        app.session.add_washability(table, &grids).map_err(|e| e.to_string())?;
        Ok(changes(&mut app, false))
    })
    .await?
}

/// Puts a plant on a table that has washability (Plant step plan, 0135): Plant numbers and its formula, after the table's
/// steps. One undo; Run works its yields out.
#[tauri::command]
pub async fn add_plant(table: ObjectId, step: zd_commands::builtin::PlantStep, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        app.session.add_plant(table, &step).map_err(|e| e.to_string())?;
        Ok(changes(&mut app, false))
    })
    .await?
}

/// The plants on a table, in its steps' order.
#[tauri::command]
pub async fn table_plants(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::PlantOn>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        match &live(&app.session, table)?.body {
            zd_core::Body::Table(t) => Ok(zd_commands::builtin::plants_on(app.session.project(), t)),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// What a table's plant makes of the coal under a node that fits a filter, a density at a time, beside a perfect cut.
#[tauri::command]
pub async fn plant_made(table: ObjectId, dataflow: ObjectId, node: Vec<String>, when: std::collections::BTreeMap<String, String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::PlantMade, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::builtin::plant_made(app.session.project(), table, dataflow, &node, &when)
    })
    .await?
}

/// A workflow run's record and what it changed.
#[derive(Serialize)]
pub struct WorkflowReply {
    record: zd_commands::WorkflowRecord,
    changes: ProjectChanges,
}

/// Runs a workflow, or one of its cases (decision 0066), from the step at `from` (from 1) to its end, a pause or the first
/// refusal (decision 0065). Each step's command runs off the lock as any run does (0060), the run going named for it so
/// the status line says what it's doing and Cancel stops it; nothing else changes the project until it's done. One undo.
#[tauri::command]
pub async fn run_workflow(workflow: ObjectId, from: usize, case: Option<String>, state: State<'_, AppState>) -> Result<WorkflowReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let record = run_one_case(&app, workflow, from, case.as_deref().unwrap_or(zd_core::BASE_CASE))?;
        let mut app = app.lock();
        Ok(WorkflowReply { record, changes: changes(&mut app, false) })
    })
    .await?
}

/// Every case's run, Base first.
#[derive(Serialize)]
pub struct CasesReply {
    records: Vec<zd_commands::WorkflowRecord>,
    changes: ProjectChanges,
}

/// Runs every case of a workflow from its first step, Base first, as one undo (decision 0066); a pause or a refusal
/// stops it at that case.
#[tauri::command]
pub async fn run_all_cases(workflow: ObjectId, from: Option<CasesFrom>, state: State<'_, AppState>) -> Result<CasesReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let (names, since) = {
            let app = app.lock();
            app.idle()?;
            (app.session.case_names(workflow).map_err(|e| e.to_string())?, app.session.undo_steps())
        };
        let names = cases_from(names, from.as_ref())?;
        let mut records = Vec::new();
        for (name, step) in names {
            let record = run_one_case(&app, workflow, step, &name)?;
            let stop = record.status != zd_commands::WorkflowStatus::Finished;
            records.push(record);
            if stop {
                break;
            }
        }
        let mut app = app.lock();
        if let Some(first) = records.first() {
            app.session.join_undo(since, first.run);
        }
        Ok(CasesReply { records, changes: changes(&mut app, false) })
    })
    .await?
}

/// Where Continue picks Run all cases up after a pause (app review brief, 17 Nov, item 3): the case that paused, and
/// the step after the pause.
#[derive(serde::Deserialize)]
pub struct CasesFrom {
    case: String,
    step: usize,
}

/// The cases a Run all cases runs, each with the step it starts from: every case from step 1, or, carrying on after a
/// pause, the case that paused from the step after it and the cases after it from step 1.
fn cases_from(names: Vec<String>, from: Option<&CasesFrom>) -> Result<Vec<(String, usize)>, String> {
    let Some(from) = from else { return Ok(names.into_iter().map(|n| (n, 1)).collect()) };
    let at = names.iter().position(|n| *n == from.case).ok_or_else(|| format!("the workflow has no case {}", from.case))?;
    Ok(names.into_iter().skip(at).enumerate().map(|(k, n)| (n, if k == 0 { from.step } else { 1 })).collect())
}

/// One case of a workflow run step by step, each step's command off the lock.
fn run_one_case(app: &Locked, workflow: ObjectId, from: usize, case: &str) -> Result<zd_commands::WorkflowRecord, String> {
    let mut run = {
        let app = app.lock();
        app.idle()?;
        app.session.begin_case(workflow, from, case).map_err(|e| e.to_string())?
    };
    let _going = RunGoing(app);
    loop {
        let job = {
            let mut app = app.lock();
            let Some(job) = app.session.next_step(&mut run) else { break };
            app.running = Some(Running { command: job.command().to_string(), started: Instant::now(), control: job.control() });
            job
        };
        let done = job.run();
        let mut app = app.lock();
        app.session.end_step(&mut run, done);
    }
    let mut app = app.lock();
    app.running = None;
    Ok(app.session.end_workflow(run))
}

/// Captures runs from the run log as a new workflow (decision 0065), saved by a `workflow.save` run.
#[tauri::command]
pub async fn capture_workflow(name: String, runs: Vec<RunId>, state: State<'_, AppState>) -> Result<RunReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        let record = app.session.capture_workflow(&name, &runs).map_err(|e| e.to_string())?;
        Ok(RunReply { record, changes: changes(&mut app, false) })
    })
    .await?
}

/// Adds a tool panel's command and settings to a workflow as a step, at `at` (from 0) or at the end, its objects turned
/// into rules (decision 0065, Add to workflow).
#[tauri::command]
pub async fn add_workflow_step(workflow: ObjectId, at: Option<usize>, command: String, params: Value, note: Option<String>, state: State<'_, AppState>) -> Result<RunReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        app.idle()?;
        let record = app.session.add_workflow_step(workflow, at, &command, &params, note.as_deref().unwrap_or("")).map_err(|e| e.to_string())?;
        Ok(RunReply { record, changes: changes(&mut app, false) })
    })
    .await?
}

/// A report written beside the project (decision 0068): a page, or a scenario's workbook (0138).
#[derive(Serialize)]
pub struct ReportFile {
    path: String,
    name: String,
    modified_unix_ms: u64,
}

fn report_file(path: &std::path::Path) -> Option<ReportFile> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(ReportFile {
        path: path.display().to_string(),
        name: path.file_stem()?.to_string_lossy().into_owned(),
        modified_unix_ms: modified.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
    })
}

/// Writes a workflow's report, every case from its latest run, as one HTML page in the reports folder beside the project,
/// and opens it in the default browser (decision 0068). `utc_offset_minutes` dates it in the machine's local time.
#[tauri::command]
pub async fn write_workflow_report(workflow: ObjectId, utc_offset_minutes: i32, state: State<'_, AppState>) -> Result<ReportFile, String> {
    let app = state.app.clone();
    let path = blocking(move || {
        let app = app.lock();
        app.session.write_workflow_report(workflow, utc_offset_minutes, None).map_err(|e| e.to_string())
    })
    .await??;
    open_file(&path)?;
    report_file(&path).ok_or_else(|| format!("the report was written but can't be read back: {}", path.display()))
}

/// The reports beside the project for a workflow, newest first.
#[tauri::command]
pub fn workflow_reports(workflow: ObjectId, state: State<'_, AppState>) -> Result<Vec<ReportFile>, String> {
    let app = state.app.lock();
    let Some(file) = app.session.file() else { return Ok(Vec::new()) };
    let name = app.session.project().object(workflow).map(|o| o.name.clone()).unwrap_or_default();
    Ok(zd_commands::report::workflow_reports(&file, &name).iter().filter_map(|p| report_file(p)).collect())
}

/// Writes a table's own report (decision 0117, workstream 3c) in the reports folder beside the project and opens it in
/// the default browser. `utc_offset_minutes` dates it in the machine's local time.
#[tauri::command]
pub async fn write_table_report(table: ObjectId, utc_offset_minutes: i32, state: State<'_, AppState>) -> Result<ReportFile, String> {
    let app = state.app.clone();
    let path = blocking(move || {
        let app = app.lock();
        app.session.write_table_report(table, utc_offset_minutes, None).map_err(|e| e.to_string())
    })
    .await??;
    open_file(&path)?;
    report_file(&path).ok_or_else(|| format!("the report was written but can't be read back: {}", path.display()))
}

/// A table's reports beside the project, newest first.
#[tauri::command]
pub fn table_reports(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<ReportFile>, String> {
    let app = state.app.lock();
    let Some(file) = app.session.file() else { return Ok(Vec::new()) };
    let name = app.session.project().object(table).map(|o| o.name.clone()).unwrap_or_default();
    Ok(zd_commands::table_report::table_reports(&file, &name).iter().filter_map(|p| report_file(p)).collect())
}

/// Opens a report in the default browser, or a workbook in Excel: only a file of the project's reports folder.
#[tauri::command]
pub fn open_report(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let app = state.app.lock();
    let file = app.session.file().ok_or("the project isn't saved, so it has no reports")?;
    let path = std::path::PathBuf::from(path);
    let folder = std::fs::canonicalize(zd_commands::report::reports_folder(&file)).ok();
    let inside = folder.is_some() && path.parent().and_then(|p| std::fs::canonicalize(p).ok()) == folder;
    if !inside || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("xlsx")) {
        return Err("only a report in the project's reports folder opens from here".into());
    }
    open_file(&path)
}

/// A page in the machine's default browser, or a workbook in Excel. A check drives the app unattended, so it opens nothing.
fn open_file(path: &std::path::Path) -> Result<(), String> {
    if bench_config().is_some() {
        return Ok(());
    }
    #[cfg(windows)]
    let opened = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let opened = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let opened = std::process::Command::new("xdg-open").arg(path).spawn();
    opened.map(|_| ()).map_err(|e| format!("the report is at {}, but it couldn't be opened: {e}", path.display()))
}

/// The run going, if one is: what it is, how long it's been going and how far it has got.
#[derive(Serialize)]
pub struct RunProgress {
    command: String,
    seconds: f64,
    done: u64,
    /// 0 until the run says what it's counting.
    total: u64,
    of: &'static str,
    cancelled: bool,
}

#[tauri::command]
pub async fn run_progress(state: State<'_, AppState>) -> Result<Option<RunProgress>, String> {
    let app = state.app.lock();
    Ok(app.running.as_ref().map(|r| {
        let p = r.control.progress();
        RunProgress { command: r.command.clone(), seconds: r.started.elapsed().as_secs_f64(), done: p.done, total: p.total, of: p.of, cancelled: r.control.is_cancelled() }
    }))
}

/// Asks the run going to stop: it does at the next solid, strip or file, and applies nothing. False if none is going.
#[tauri::command]
pub async fn cancel_run(state: State<'_, AppState>) -> Result<bool, String> {
    let app = state.app.lock();
    Ok(app.running.as_ref().map(|r| r.control.cancel()).is_some())
}

#[tauri::command]
pub async fn undo(state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.undo();
    Ok(changes(&mut app, false))
}

#[tauri::command]
pub async fn redo(state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.redo();
    Ok(changes(&mut app, false))
}

/// How many runs undo can take off now: where a run of several commands the app makes as one starts (decision 0116).
#[tauri::command]
pub fn undo_mark(state: State<'_, AppState>) -> usize {
    state.app.lock().session.undo_steps()
}

/// The runs applied since `since` made one undo step under `run` (decision 0116): Make a table's take in, interrogate,
/// setup, run and own recipe undone together. Returns how many were joined.
#[tauri::command]
pub fn join_runs(since: usize, run: RunId, state: State<'_, AppState>) -> usize {
    state.app.lock().session.join_undo(since, run)
}

#[tauri::command]
pub async fn new_project(state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    *app = AppInner::new(Session::with_builtins(), None);
    Ok(changes(&mut app, true))
}

#[tauri::command]
pub async fn open_project(path: String, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        app.lock().idle()?;
        let session = Session::open(&path).map_err(|e| e.to_string())?;
        let mut app = app.lock();
        app.idle()?;
        *app = AppInner::new(session, Some(PathBuf::from(path)));
        Ok(changes(&mut app, true))
    })
    .await?
}

/// A project on the start page's list (decision 0147): its file's size, or an older project folder with none.
#[derive(Serialize)]
pub struct ProjectThere {
    bytes: Option<u64>,
}

/// Whether a project is still where it was last opened. Asked one at a time, off the app's lock, as a network share
/// that's gone can be slow to say so.
#[tauri::command]
pub async fn project_there(path: String) -> Result<Option<ProjectThere>, String> {
    blocking(move || std::fs::metadata(&path).ok().map(|m| ProjectThere { bytes: m.is_file().then_some(m.len()) })).await
}

/// Where every seam model's grids are now, and what opening did about any that had moved (decision 0058, stage 4).
#[derive(Serialize)]
pub struct LinksReply {
    /// Seam models relinked to grid folders found beside the project when it opened, and folders found neither way.
    notes: Vec<String>,
    /// What opening converted, a line a table saved before (Fields and levels in the app plan, decision 6).
    converted: Vec<String>,
    models: Vec<ModelLinks>,
}

/// Checks each seam model's grid files where they are now: missing, or changed since the model was built. The files
/// are looked at off the app's lock, as a network share can be slow to answer.
#[tauri::command]
pub async fn check_links(state: State<'_, AppState>) -> Result<LinksReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let (notes, converted, models) = {
            let app = app.lock();
            let models: Vec<(ObjectId, String, Arc<SeamModel>)> = app
                .session
                .project()
                .objects()
                .filter_map(|o| match &o.body {
                    Body::SeamModel(m) => Some((o.id, o.name.clone(), m.clone())),
                    _ => None,
                })
                .collect();
            (app.session.open_notes().to_vec(), app.session.converted().to_vec(), models)
        };
        let models = models.into_iter().map(|(object, name, model)| ModelLinks { object, name, check: check_grid_links(&model) }).collect();
        Ok(LinksReply { notes, converted, models })
    })
    .await?
}

#[derive(Serialize)]
pub struct SaveReply {
    /// The `.zdp` file written: a project opened from an older `.zdproj` folder saves beside it.
    path: String,
    /// Nothing had changed since the last save, so nothing was written.
    unchanged: bool,
    entries: usize,
    /// Entries encoded this time; the rest were kept from the last save.
    encoded: usize,
    /// The file's size.
    bytes: u64,
    ms: f64,
}

/// Saves to `path`, or to the file last opened or saved when `path` is not given. The project is taken under the
/// lock in an instant and written off it, so the viewport and commands carry on while a large project saves
/// (decision 0058).
#[tauri::command]
pub async fn save_project(path: Option<String>, state: State<'_, AppState>) -> Result<SaveReply, String> {
    let app = state.app.clone();
    blocking(move || {
        let job = {
            let mut app = app.lock();
            let path = match path.map(PathBuf::from).or_else(|| app.path.clone()) {
                Some(p) => p,
                None => return Err("this project has not been saved yet; choose a file".to_string()),
            };
            app.session.begin_save(&path).map_err(|e| e.to_string())?
        };
        let result = job.run();
        let mut app = app.lock();
        // A project opened while this one saved keeps its own log and path.
        let same = match &result {
            Ok(saved) => app.session.file().as_deref() == Some(saved.path.as_path()),
            Err(_) => true,
        };
        let saved = if same { app.session.end_save(job, result) } else { result }.map_err(|e| e.to_string())?;
        if same {
            app.path = Some(saved.path.clone());
            app.locked_by = None;
        }
        Ok(SaveReply {
            path: saved.path.display().to_string(),
            unchanged: saved.unchanged,
            entries: saved.entries,
            encoded: saved.encoded,
            bytes: saved.bytes,
            ms: saved.ms,
        })
    })
    .await?
}

/// Display state only: not a command, not undone.
/// Shows or hides objects one by one, under their layer's tick. Display state: not a run, not undone.
#[tauri::command]
pub async fn set_objects_visible(objects: Vec<ObjectId>, visible: bool, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_objects_visible(&objects, visible);
    Ok(changes_after_hiding(&mut app))
}

/// A layer's filter by attributes and measures (decision 0088, workstream 3): what doesn't fit, on it and the layers
/// under it, is drawn, snapped to and cut as hidden. Display state, as hiding is: not a run, not undone. Only the rows
/// whose flags changed come back.
#[tauri::command]
pub async fn set_layer_filter(layer: LayerId, when: std::collections::BTreeMap<String, String>, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_layer_filter(layer, when);
    Ok(changes_after_hiding(&mut app))
}

/// A reserves table's leaves filter carried to the view (decision 0090), or taken away (None): the solids on the leaves
/// it leaves out, and with `coal_only` the waste on those it keeps, drawn, snapped to and cut as hidden. Display state.
#[tauri::command]
pub async fn set_reserves_filter(filter: Option<zd_core::ReservesFilter>, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_reserves_filter(filter);
    Ok(changes_after_hiding(&mut app))
}

/// The units table's field sets a planner named (Reserves case plan, decision 12), in the order made.
#[tauri::command]
pub async fn field_sets(state: State<'_, AppState>) -> Result<Vec<zd_core::FieldSet>, String> {
    Ok(state.app.lock().session.project().display().field_sets.clone())
}

/// The units table's field sets as a planner named them, in place of those there: display state, saved with the
/// project, not undone. Each named once and none a built-in set's; what's kept is given back.
#[tauri::command]
pub async fn set_field_sets(sets: Vec<zd_core::FieldSet>, state: State<'_, AppState>) -> Result<Vec<zd_core::FieldSet>, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_field_sets(sets)?;
    Ok(app.session.project().display().field_sets.clone())
}

/// The Tables side's tabs and their layout as last kept with the project (decision 0117, decision 4); none at first.
#[tauri::command]
pub async fn table_tabs(state: State<'_, AppState>) -> Result<Option<serde_json::Value>, String> {
    Ok(state.app.lock().session.project().display().table_tabs.clone())
}

/// The Tables side's tabs and their layout, as the dock writes them: display state, saved with the project, not undone.
#[tauri::command]
pub async fn set_table_tabs(layout: Option<serde_json::Value>, state: State<'_, AppState>) -> Result<(), String> {
    let mut app = state.app.lock();
    app.session.set_table_tabs(layout);
    Ok(())
}

/// Every attribute of what's on a layer and the layers under it, an object a row: what the filter box lists and counts
/// to tick (decision 0088). Only what the layer tree speaks for: no face designs, workflows, tables or dataflows.
#[tauri::command]
pub async fn layer_attributes(layer: LayerId, state: State<'_, AppState>) -> Result<Vec<zd_core::Attributes>, String> {
    let app = state.app.lock();
    let project = app.session.project();
    let Some(name) = project.layer(layer).map(|l| l.name.clone()) else { return Err("no such layer".into()) };
    let under: std::collections::HashSet<LayerId> = project.layers().iter().filter(|l| l.name == name || l.name.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with('\\'))).map(|l| l.id).collect();
    Ok(project
        .objects()
        .filter(|o| under.contains(&o.layer) && !matches!(o.kind(), zd_core::ObjectKind::FaceDesign | zd_core::ObjectKind::Workflow | zd_core::ObjectKind::ParameterTable | zd_core::ObjectKind::Dataflow | zd_core::ObjectKind::Table | zd_core::ObjectKind::Script))
        .map(|o| o.attributes.clone())
        .collect())
}

/// What one input of a workflow step finds before its filter, an object a row: its attributes and the measures it has
/// that no attribute names (`volume`, `length`, `area`, `rl_min`, `rl_max`), for the Workflow panel's filter box to list
/// and count (decision 0088, workstream 5). Seen as the case picked sees the project.
#[tauri::command]
pub async fn workflow_input_rows(workflow: ObjectId, step: u32, input: String, case: Option<String>, state: State<'_, AppState>) -> Result<Vec<zd_core::Attributes>, String> {
    let app = state.app.lock();
    let pool = app.session.input_pool(workflow, step, &input, case.as_deref().unwrap_or(zd_core::BASE_CASE)).map_err(|e| e.to_string())?;
    let project = app.session.project();
    Ok(pool
        .iter()
        .filter_map(|&id| project.object(id))
        .map(|o| {
            let mut row = o.attributes.clone();
            for name in zd_core::MEASURES {
                if zd_core::attribute_ci(&o.attributes, name).is_none()
                    && let Some(value) = zd_core::measure(o, name)
                {
                    row.insert(name.to_string(), zd_core::AttrValue::Number(value));
                }
            }
            row
        })
        .collect())
}

#[tauri::command]
pub async fn set_layer_visible(layer: LayerId, visible: bool, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_layer_visible(layer, visible);
    Ok(changes_after_hiding(&mut app))
}

/// Puts a side's own list of what's on show in front (decision 0123, SS5): Design's or the Schedule side's layer ticks
/// and hidden objects, each kept while the other side is in front. Display state: not a run, not undone.
#[tauri::command]
pub async fn show_side(side: String, state: State<'_, AppState>) -> Result<ProjectChanges, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.show_side(&side);
    Ok(changes_after_hiding(&mut app))
}

/// Colours objects by RL or by their layer, sets how see-through they are, or both. Display state: not a
/// run, not undone. Only the looks come back, not the whole summary: nothing else changes, and a slider
/// shouldn't wait on a pit's worth of summary.
#[tauri::command]
pub async fn set_looks(objects: Vec<ObjectId>, colouring: Option<Colouring>, opacity: Option<f64>, state: State<'_, AppState>) -> Result<Display, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_looks(&objects, colouring, opacity);
    Ok(app.session.project().display().clone())
}

/// How see-through a layer is. Display state, as above.
#[tauri::command]
pub async fn set_layer_opacity(layer: LayerId, opacity: f64, state: State<'_, AppState>) -> Result<Display, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_layer_opacity(layer, opacity);
    Ok(app.session.project().display().clone())
}

/// The bands of colour by RL. Display state, as above.
#[tauri::command]
pub async fn set_contours(contours: Contours, state: State<'_, AppState>) -> Result<Display, String> {
    let mut app = state.app.lock();
    app.idle()?;
    app.session.set_contours(contours);
    Ok(app.session.project().display().clone())
}

/// The run log from entry `from` on, when the app holds the first `from` entries of `session`'s log; the whole log when
/// it holds another session's (a project opened since), as `from` says.
#[derive(Serialize)]
pub struct LogPart {
    session: u64,
    from: usize,
    entries: Vec<LogEntry>,
}

#[tauri::command]
pub async fn run_log(session: Option<u64>, from: Option<usize>, state: State<'_, AppState>) -> Result<LogPart, String> {
    let app = state.app.lock();
    let log = app.session.log();
    let from = if session == Some(app.log_session) { from.unwrap_or(0).min(log.len()) } else { 0 };
    Ok(LogPart { session: app.log_session, from, entries: log[from..].to_vec() })
}

/// Every attribute of each object, in the order asked, for what needs more than a row carries (naming solids' files
/// by attributes); an object gone has none.
#[tauri::command]
pub async fn objects_attributes(objects: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<Attributes>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        Ok(objects.iter().map(|&id| project.object(id).map(|o| o.attributes.clone()).unwrap_or_default()).collect())
    })
    .await?
}

/// A solid as the block table shows it: its own volume, the volume of record, and every attribute.
#[derive(Serialize)]
pub struct SolidRow {
    volume: Option<f64>,
    attributes: Attributes,
}

/// Each solid's volume and attributes, in the order asked, for the block table (Workflow plan, stage 4); anything gone
/// or not a solid has neither.
#[tauri::command]
pub async fn solids_table(objects: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<SolidRow>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        Ok(objects
            .iter()
            .map(|&id| match project.object(id) {
                Some(o) => match &o.body {
                    zd_core::Body::Solid(s) => SolidRow { volume: Some(s.volume()), attributes: o.attributes.clone() },
                    _ => SolidRow { volume: None, attributes: Attributes::default() },
                },
                None => SolidRow { volume: None, attributes: Attributes::default() },
            })
            .collect())
    })
    .await?
}

/// A library file's items, the latest revision of each (Recipe and library plan, decision 4).
#[tauri::command]
pub async fn library_items(library: String) -> Result<Vec<zd_core::recipe::LibraryItem>, String> {
    blocking(move || {
        let lib = zd_commands::builtin::read_library(&library).map_err(|e| e.to_string())?;
        Ok(lib.latest().into_iter().cloned().collect())
    })
    .await?
}

/// Add from library previewed: each key's place and the rows that would come in and be left out (decision 5).
#[tauri::command]
pub async fn library_add_preview(table: ObjectId, library: String, item: String, map: std::collections::BTreeMap<String, Option<String>>, parts: Vec<zd_commands::builtin::TemplatePart>, state: State<'_, AppState>) -> Result<zd_commands::builtin::AddPreview, String> {
    let app = state.app.clone();
    blocking(move || {
        let lib = zd_commands::builtin::read_library(&library).map_err(|e| e.to_string())?;
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::builtin::library_add_preview(app.session.project(), table, &lib, &item, None, &map, &parts)
    })
    .await?
}

/// What a library template reads off a pit's blocks, matched to these solids and this seam model (0160).
#[tauri::command]
pub async fn template_reads(library: String, item: String, solids: Vec<ObjectId>, model: Option<ObjectId>, asked: std::collections::BTreeMap<String, String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::BlockReads, String> {
    let app = state.app.clone();
    blocking(move || {
        let lib = zd_commands::builtin::read_library(&library).map_err(|e| e.to_string())?;
        let app = app.lock();
        zd_commands::builtin::template_reads(app.session.project(), &lib, &item, &solids, model, &asked)
    })
    .await?
}

/// What saving a table as a template would keep, and what it wouldn't (0158).
#[tauri::command]
pub async fn template_holds(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::TemplateHolds, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::builtin::template_holds(app.session.project(), table)
    })
    .await?
}

/// Save to library (decision 7): one of a table's objects, or its whole recipe; the revision written.
#[tauri::command]
pub async fn library_save(library: String, table: ObjectId, object: Option<ObjectId>, name: String, note: String, state: State<'_, AppState>) -> Result<u32, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::builtin::library_save(app.session.project(), &library, table, object, &name, &note)
    })
    .await?
}

/// What Update from library would do to one of a table's parameter tables (decision 6).
#[tauri::command]
pub async fn library_changes(object: ObjectId, item: Option<String>, library: String, state: State<'_, AppState>) -> Result<zd_commands::builtin::LibraryChanges, String> {
    let app = state.app.clone();
    blocking(move || {
        let lib = zd_commands::builtin::read_library(&library).map_err(|e| e.to_string())?;
        let app = app.lock();
        live(&app.session, object)?;
        zd_commands::builtin::library_changes(app.session.project(), object, item.as_deref(), &lib).map(|(c, _)| c)
    })
    .await?
}

/// Two tables compared (decision 8).
#[tauri::command]
pub async fn table_compare(a: ObjectId, b: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::TableComparison, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, a)?;
        live(&app.session, b)?;
        zd_commands::builtin::table_compare(app.session.project(), a, b)
    })
    .await?
}

/// A table's ranges (decision 0113): each with its words (ranges by name) or the nodes it picked, what it holds now, the
/// picked keys gone, and where it's used.
#[tauri::command]
pub async fn table_ranges(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::RangeView>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::table_ranges(app.session.project(), table).map_err(named(&app.session))
    })
    .await?
}

/// Where Take in again sets a table's solids beside, asked in the app's words (decision 0114, point 1): the design layers
/// and the words, ranges by name.
#[derive(Debug, serde::Deserialize)]
pub struct TakeFromAsked {
    layers: Vec<LayerId>,
    #[serde(default)]
    filter: std::collections::BTreeMap<String, String>,
}

/// The five groups (decision 0114), and where they were read from when other layers or words were asked, its ranges by
/// id, for `table.take_in_again` to keep.
#[derive(Debug, Serialize)]
pub struct TakeInLook {
    changes: zd_commands::builtin::TakeInChanges,
    from: Option<zd_core::TakenFrom>,
}

/// A table's own solids set beside the design (decision 0114): what's added, gone, changed in the design, in the table
/// or in both, nothing changed.
#[tauri::command]
pub async fn take_in_changes(table: ObjectId, from: Option<TakeFromAsked>, state: State<'_, AppState>) -> Result<TakeInLook, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let (project, log) = (app.session.project(), app.session.log());
        let asked = match from {
            None => None,
            Some(f) => {
                let ranges = match &live(&app.session, table)?.body {
                    Body::Table(t) => t.ranges.clone(),
                    _ => return Err(format!("{table} isn't a table")),
                };
                let filter = zd_core::ranges::to_ids(&ranges, &f.filter)?;
                let moved = zd_commands::builtin::taken_from(project, log, table).is_some_and(|x| x.moved);
                Some(zd_core::TakenFrom { layers: f.layers, filter, moved })
            }
        };
        let changes = zd_commands::builtin::take_in_changes(project, log, table, asked.clone()).map_err(named(&app.session))?;
        Ok(TakeInLook { changes, from: asked })
    })
    .await?
}

/// The table and node one of a table's own solids belongs to (decision 0114, point 8), for Properties; none for any other.
#[tauri::command]
pub async fn solid_table(solid: ObjectId, state: State<'_, AppState>) -> Result<Option<zd_commands::builtin::SolidTable>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        Ok(zd_commands::builtin::solid_table(app.session.project(), solid))
    })
    .await?
}

/// A table's recipe objects, each with its library note (decision 1).
#[tauri::command]
pub async fn table_recipe(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::OwnObject>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::builtin::table_recipe(app.session.project(), table)
    })
    .await?
}

/// The Edit schema sheet's check before Apply (decision 0118, workstream 3): `table.schema`'s change worked out on a copy
/// of the table and nothing written, what it would do said, or the first refusal naming its row.
#[tauri::command]
pub async fn table_schema_check(table: ObjectId, mut schema: serde_json::Value, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let zd_core::Body::Table(t) = &live(&app.session, table)?.body else {
            return Err("not a table".to_string());
        };
        schema["table"] = serde_json::to_value(table).map_err(|e| e.to_string())?;
        let params: zd_commands::builtin::SchemaParams = serde_json::from_value(schema).map_err(|e| e.to_string())?;
        zd_commands::builtin::apply_schema(t, &params).map(|(_, said)| said)
    })
    .await?
}

/// The Edit schema sheet's Text view (decision 0118, workstream 4): the table's schema as text and the brief Copy for AI
/// gives.
#[tauri::command]
pub async fn table_schema_text(table: ObjectId, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let object = live(&app.session, table)?;
        let zd_core::Body::Table(t) = &object.body else {
            return Err("not a table".to_string());
        };
        Ok(serde_json::json!({ "text": zd_commands::builtin::schema_text(t), "brief": zd_commands::builtin::schema_brief(&object.name, t) }))
    })
    .await?
}

/// The Text view's text read as one `table.schema` change and checked on a copy, nothing written: the change Apply sends
/// and what it would do, or the first line or row refused.
#[tauri::command]
pub async fn table_schema_from_text(table: ObjectId, text: String, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let zd_core::Body::Table(t) = &live(&app.session, table)?.body else {
            return Err("not a table".to_string());
        };
        let schema = zd_commands::builtin::schema_from_text(t, table, &text)?;
        let (_, said) = zd_commands::builtin::apply_schema(t, &schema)?;
        Ok(serde_json::json!({ "schema": schema, "said": said }))
    })
    .await?
}

/// A level's positions as typed (decision 0119): a list, a range (`1-20`, `B01-B12`) or a column pasted from Excel,
/// in order; a word twice or a range past 10,000 refused, named. Nothing is read or written.
#[tauri::command]
pub fn level_positions(text: String) -> Result<Vec<String>, String> {
    zd_core::positions_from_text(&text)
}

/// A table's levels and fields for the Levels and Fields dialogs (Fields and levels in the app plan).
#[tauri::command]
pub async fn table_model(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::reserves_view::TableModelView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let object = live(&app.session, table)?;
        match &object.body {
            zd_core::Body::Table(t) => Ok(zd_commands::reserves_view::table_model_of(project, object, t)),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// What a grid is of (Tables and scripts plan, decision 1): a table object, or objects as a table, a row an object.
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "of")]
pub enum GridSource {
    Table { table: ObjectId },
    Objects { objects: Vec<ObjectId>, density: Option<String> },
}

/// Any table as a grid: grouped by its word columns, each group added up by every column's own rule, the leaves of the
/// groups opened.
#[tauri::command]
pub async fn table_grid(source: GridSource, ask: zd_commands::table_grid::GridAsk, state: State<'_, AppState>) -> Result<zd_commands::table_grid::Grid, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        match source {
            GridSource::Table { table } => match &live(&app.session, table)?.body {
                zd_core::Body::Table(t) => zd_commands::table_grid::grid_with(t, &ask, project),
                _ => Err("not a table".to_string()),
            },
            // With the Objects table's own calculated columns (Table setup plan, decision 9), worked out as shown.
            GridSource::Objects { objects, density } => zd_commands::table_grid::grid_with(&zd_commands::objects_own::objects_table_with(project, &objects, density.as_deref()), &ask, project),
        }
    })
    .await?
}

/// A table's measures, each with what the whole table comes to (decision 0156).
#[tauri::command]
pub async fn table_measures(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::table_measures::TableMeasure>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        match &live(&app.session, table)?.body {
            zd_core::Body::Table(t) => Ok(zd_commands::table_measures::table_measures(app.session.project(), t)),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// A chart on a table worked out (decision 0117, workstream 3): a saved one or one being set, every mark added up by its
/// field's own rule in the engine.
#[tauri::command]
pub async fn table_chart(table: ObjectId, chart: zd_core::TableChart, state: State<'_, AppState>) -> Result<zd_commands::table_chart::ChartView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        match &live(&app.session, table)?.body {
            zd_core::Body::Table(t) => zd_commands::table_chart::table_chart(t, &chart, project),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// A table's pivot (decision 0121, workstream 1): one field, a level down and a level across, over the leaves under a
/// node, every cell and total added up by the field's own rule.
#[tauri::command]
pub async fn table_pivot(table: ObjectId, ask: zd_commands::table_pivot::PivotAsk, state: State<'_, AppState>) -> Result<zd_commands::table_pivot::Pivot, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        match &live(&app.session, table)?.body {
            zd_core::Body::Table(t) => zd_commands::table_pivot::pivot_with(t, &ask, project),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// The rows under one of a chart's marks, as the chart counted them (a scatter's point by its row): the first `limit`
/// with their words and the chart's fields, and the solids on their leaves, for the grid under the chart and Select its
/// solids (decision 0117, workstream 3b).
#[tauri::command]
pub async fn table_chart_rows(table: ObjectId, chart: zd_core::TableChart, series: usize, mark: usize, limit: usize, state: State<'_, AppState>) -> Result<zd_commands::table_chart::MarkRows, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::table_chart::mark_rows(app.session.project(), table, &chart, series, mark, limit)
    })
    .await?
}

/// A table's checks worked out (decision 0117, workstream 4): each passes, fails or can't tell, with what it found in
/// words. Worked out whenever asked, never stored, so always current.
#[tauri::command]
pub async fn table_checks(table: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::table_checks::CheckResult>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::table_checks::table_checks(app.session.project(), table)
    })
    .await?
}

/// Whether a schedule can map a table (decision 0117, workstream 5): four lines, each passing or saying what's missing,
/// its schedule quantities and how many of its checks fail. Worked out whenever asked, never stored.
#[tauri::command]
pub async fn table_schedule_ready(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::table_ready::ScheduleReady, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::table_ready::schedule_ready(app.session.project(), table)
    })
    .await?
}

/// The rows behind one of a table's checks, by its name or id: the first `limit` with the field it reads, and their
/// solids.
#[tauri::command]
pub async fn table_check_rows(table: ObjectId, check: String, limit: usize, state: State<'_, AppState>) -> Result<zd_commands::table_chart::MarkRows, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        live(&app.session, table)?;
        zd_commands::table_checks::check_rows(app.session.project(), table, &check, limit)
    })
    .await?
}

/// What the Analyse tab lists of a table: its views and charts, the columns a chart goes along, the fields it charts.
#[tauri::command]
pub async fn table_analyse(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::table_chart::AnalyseLists, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        match &live(&app.session, table)?.body {
            zd_core::Body::Table(t) => Ok(zd_commands::table_chart::analyse_lists(t)),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// A CSV matched to objects or a table (Tables and scripts plan, decision 5): what matches and what would change, before
/// anything is written. The run (`table.update_records`) matches the same way.
#[tauri::command]
pub async fn records_preview(params: zd_commands::builtin::UpdateRecordsParams, state: State<'_, AppState>) -> Result<zd_commands::builtin::RecordsReport, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::match_records(app.session.project(), &params).map(|(report, _)| report).map_err(named(&app.session))
    })
    .await?
}

/// What reading a CSV into a table through a mapping would do (decision 0124, decision 7): a file about to be added at
/// `path` (no table: into a new one, Import a table), or the table's CSV input `at` read again, through `mapping` (else
/// the kept one, else the guess). Nothing is written; `table.add_input` and `table.csv_mapping` read the same way.
#[tauri::command]
pub async fn table_csv_preview(table: Option<ObjectId>, path: Option<String>, at: Option<usize>, mapping: Option<zd_core::CsvMapping>, state: State<'_, AppState>) -> Result<zd_commands::builtin::CsvPreview, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        table.map(|id| live(&app.session, id)).transpose()?;
        zd_commands::builtin::csv_preview_for(app.session.project(), table, path.as_deref(), at, mapping.as_ref())
    })
    .await?
}

/// A dataflow as edited, its formulas' loads bound to the project's scripts by name (decision 0099), so an edit can
/// load a script before it's saved; and those scripts, for the loader.
fn bound(project: &zd_core::Project, mut d: zd_core::Dataflow) -> Result<(zd_core::Dataflow, zd_commands::builtin::ScriptLibraries), String> {
    let sources: Vec<String> = d.steps.iter().filter_map(|s| s.script().map(String::from)).collect();
    let refs: Vec<&str> = sources.iter().map(String::as_str).collect();
    let (ids, libraries) = zd_commands::builtin::bind_loads(project.objects(), &refs)?;
    d.scripts = ids;
    let (lookups, named) = zd_commands::builtin::bind_lookups(project.objects(), &refs)?;
    d.lookups = lookups;
    d.lookup_names = named.into_iter().map(|(n, _)| n).collect();
    Ok((d, libraries))
}

/// A script as edited, checked as a library against the project's other scripts (decision 0099): its problems, each on
/// its line. Nothing is kept.
#[tauri::command]
pub async fn script_check(name: String, source: String, script: Option<ObjectId>, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::FormulaProblem>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let others: Vec<(String, String)> = app
            .session
            .project()
            .objects()
            .filter(|o| Some(o.id) != script)
            .filter_map(|o| match &o.body {
                zd_core::Body::Script(s) => Some((o.name.clone(), s.source.clone())),
                _ => None,
            })
            .collect();
        let others = Arc::new(others);
        Ok(match zd_commands::builtin::check_library(name.trim(), &source, &others) {
            // A table script (decision 0099, workstream 7) is checked as one too: `def run(t, p):` and what it calls.
            Ok(()) => zd_commands::builtin::check_table_script(&source, others),
            Err(problems) => problems.into_iter().map(|p| zd_commands::builtin::FormulaProblem { message: p.message, line: p.line }).collect(),
        })
    })
    .await?
}

/// An object a view is asked for. One that's gone is refused by its name and what took it away (decision 0059).
fn live(session: &Session, id: ObjectId) -> Result<&Arc<zd_core::Object>, String> {
    session.live(id).map_err(|e| e.to_string())
}

/// A view's refusal in words, an object that's gone named (decision 0059).
fn named(session: &Session) -> impl Fn(zd_commands::CommandError) -> String + '_ {
    |e| session.name_the_gone(e).to_string()
}

fn results_table(session: &Session, id: ObjectId) -> Result<Arc<zd_core::Table>, String> {
    match &live(session, id)?.body {
        zd_core::Body::Table(t) => Ok(t.clone()),
        _ => Err("not a table".to_string()),
    }
}

/// The Objects table's calculated columns (Table setup plan, decision 9) and their values on these objects, worked out
/// now and never kept: a value an object, none where the formula stopped on it, and what each said.
#[derive(serde::Serialize)]
pub struct ObjectsCalculated {
    columns: Vec<zd_core::CalculatedColumn>,
    values: Vec<Vec<Option<zd_commands::table_grid::Cell>>>,
    said: Vec<zd_commands::table_calc::CalcSaid>,
    /// The scenarios they read that haven't run, or ran before something changed (decision 0152).
    runs: Vec<String>,
}

#[tauri::command]
pub async fn objects_calculated(objects: Vec<ObjectId>, state: State<'_, AppState>) -> Result<ObjectsCalculated, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let columns = match zd_commands::objects_own::objects_own(project).map(|o| &o.body) {
            Some(zd_core::Body::Table(own)) => own.calculated.clone(),
            _ => Vec::new(),
        };
        if columns.is_empty() {
            return Ok(ObjectsCalculated { columns, values: Vec::new(), said: Vec::new(), runs: Vec::new() });
        }
        let (mut by_name, said, runs) = zd_commands::objects_own::calculated_values(project, &objects);
        let values = columns.iter().map(|c| by_name.remove(&c.name).map_or_else(|| vec![None; objects.len()], |v| zd_commands::table_grid::cells_of(&v.values))).collect();
        Ok(ObjectsCalculated { columns, values, said, runs })
    })
    .await?
}

/// The brief an AI is handed to write a script right (decision 0104): one shape for every kind, built from the project.
#[tauri::command]
pub async fn script_brief(brief: zd_commands::builtin::BriefFor, state: State<'_, AppState>) -> Result<String, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::brief(app.session.project(), &brief).map_err(|e| e.to_string())
    })
    .await?
}

/// A script checked against the project as its kind's editor checks it (decision 0104), nothing kept.
#[tauri::command]
pub async fn brief_check(brief: zd_commands::builtin::BriefFor, state: State<'_, AppState>) -> Result<Vec<zd_commands::builtin::FormulaProblem>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::check_script(app.session.project(), &brief).map_err(|e| e.to_string())
    })
    .await?
}

/// The table a calculated column is checked and traced against: a reserves table, or with none the Objects table (Table
/// setup plan, decision 9), every solid's row, or the one solid traced on.
fn calc_table(session: &Session, object: Option<ObjectId>, solid: Option<ObjectId>) -> Result<Arc<zd_core::Table>, String> {
    let project = session.project();
    match object {
        Some(id) => results_table(session, id),
        None => {
            let ids = match solid {
                Some(id) => vec![id],
                None => zd_commands::objects_own::solids(project),
            };
            Ok(Arc::new(zd_commands::objects_own::objects_table_with(project, &ids, Some(zd_commands::objects_own::OBJECTS_DENSITY))))
        }
    }
}

/// The table without the column an edit replaces under its old name, so the one being edited is the only one of it.
fn without(table: Arc<zd_core::Table>, replaces: Option<&str>) -> Arc<zd_core::Table> {
    match replaces {
        Some(old) if table.calculated.iter().any(|c| c.name == old) => {
            let mut t = (*table).clone();
            t.calculated.retain(|c| c.name != old);
            Arc::new(t)
        }
        _ => table,
    }
}

/// A calculated column as edited, checked against its table (Tables and scripts plan, decision 6; 0150): each problem on
/// its line of what was typed, the names it may use, and whether it gives words. `replaces` is the name it had before
/// this edit. Nothing is kept.
#[tauri::command]
pub async fn calc_check(object: Option<ObjectId>, column: zd_core::CalculatedColumn, replaces: Option<String>, state: State<'_, AppState>) -> Result<zd_commands::table_calc::CalcCheck, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let table = without(calc_table(&app.session, object, None)?, replaces.as_deref());
        Ok(zd_commands::table_calc::check_typed(&table, &column, project))
    })
    .await?
}

/// The rows a trace is asked on: one row of the table, or a group of the grid as it's shown, by the filter, what it's
/// grouped by and the words down to it; and, where the grid is split by when its rows were dug (decision 0153), the
/// period it's in, as the grid names it.
#[derive(serde::Deserialize)]
pub struct TraceOn {
    #[serde(flatten)]
    rows: TraceRows,
    #[serde(default)]
    dug: Option<DugIn>,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum TraceRows {
    Row { row: usize },
    Group { when: std::collections::BTreeMap<String, String>, group: Vec<String>, path: Vec<String> },
}

#[derive(serde::Deserialize)]
struct DugIn {
    by: zd_core::ByPeriod,
    period: String,
}

/// A calculated column as edited, traced on one row of its table or on a group of them, line by line. Nothing is kept.
#[tauri::command]
pub async fn calc_trace(object: Option<ObjectId>, column: zd_core::CalculatedColumn, replaces: Option<String>, on: TraceOn, label: String, solid: Option<ObjectId>, state: State<'_, AppState>) -> Result<zd_commands::builtin::FormulaTraceView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let table = without(calc_table(&app.session, object, solid)?, replaces.as_deref());
        let rows = match on.rows {
            TraceRows::Row { .. } if object.is_none() => vec![0],
            TraceRows::Row { row } => vec![row],
            TraceRows::Group { when, group, path } => zd_commands::table_grid::rows_under(&table, &when, &group, &path),
        };
        if rows.iter().any(|&r| r >= table.rows()) {
            return Err(format!("the table has {} rows", table.rows()));
        }
        let column = zd_commands::table_calc::bound(project, &column)?;
        match on.dug {
            Some(d) => zd_commands::table_calc::trace_in(&table, &column, &rows, &label, project, d.by, &d.period),
            None => zd_commands::table_calc::trace(&table, &column, &rows, &label, project),
        }
    })
    .await?
}

/// Every scenario a formula may read the last run of, with its processes (decision 0152).
#[tauri::command]
pub async fn scenarios_to_read(state: State<'_, AppState>) -> Result<Vec<zd_commands::table_calc::ScenarioToRead>, String> {
    let app = state.app.clone();
    blocking(move || zd_commands::table_calc::scenarios_to_read(app.lock().session.project())).await
}

/// The parameter tables a reserves table's dataflow reads, by id and name: what a new calculated column's `p` reads.
#[tauri::command]
pub async fn calc_parameters(object: Option<ObjectId>, state: State<'_, AppState>) -> Result<Vec<(ObjectId, String)>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        // The Objects table reads no dataflow's: a column's `p` is what it's given.
        let Some(object) = object else { return Ok(Vec::new()) };
        let Ok(p) = zd_commands::builtin::rerun_params(project, app.session.log(), object, &[]) else { return Ok(Vec::new()) };
        let Some(zd_core::Body::Dataflow(flow)) = project.object(p.dataflow).map(|o| &o.body) else { return Ok(Vec::new()) };
        Ok(flow.parameters.iter().filter_map(|&id| project.object(id).map(|o| (id, o.name.clone()))).collect())
    })
    .await?
}

/// What a reserves table was made from that has changed since its run (Tables and scripts plan, decision 4): blocks
/// revised (an attribute typed in a table), and anything else it read, by name. Nothing runs again by itself.
#[tauri::command]
pub async fn reserves_changed(object: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::ChangedSince, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::changed_since(app.session.project(), app.session.log(), object).map_err(named(&app.session))
    })
    .await?
}

/// A reserves table's tree of levels (decision 0075): every node with how many leaves are under it.
#[tauri::command]
pub async fn reserves_tree(object: ObjectId, when: Option<std::collections::BTreeMap<String, String>>, state: State<'_, AppState>) -> Result<zd_commands::reserves_view::TreeNode, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        match &live(&app.session, object)?.body {
            zd_core::Body::Table(t) => Ok(zd_commands::reserves_view::tree_where(t, &when.unwrap_or_default())),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// A reserves table's node broken down (decision 0075): its fields down the side, its total and children across, each
/// child in `open` followed by its own. With `revision`, the table as it was at that revision while undo keeps it: the
/// numbers before a Run, to show what it changed (decision 0121, ws5).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn reserves_breakdown(object: ObjectId, node: Vec<String>, open: Vec<Vec<String>>, leaves: Option<bool>, when: Option<std::collections::BTreeMap<String, String>>, revision: Option<u32>, state: State<'_, AppState>) -> Result<zd_commands::reserves_view::Breakdown, String> {
    let app = state.app.clone();
    let when = when.unwrap_or_default();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let table = match revision {
            Some(r) => project.revision(object, r).ok_or_else(|| format!("revision {r} of the table isn't kept any more"))?,
            None => live(&app.session, object)?,
        };
        match &table.body {
            zd_core::Body::Table(t) if leaves == Some(true) => zd_commands::reserves_view::breakdown_leaves_where(t, &node, &when),
            zd_core::Body::Table(t) => zd_commands::reserves_view::breakdown_where(t, &node, &open, &when),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// A reserves table's leaves as attributes, a leaf a row: their levels' words, what the filter box counts to tick
/// (decision 0088, workstream 4).
#[tauri::command]
pub async fn reserves_filter_rows(object: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_core::Attributes>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        match &live(&app.session, object)?.body {
            zd_core::Body::Table(t) => Ok(zd_commands::reserves_view::filter_rows(t)),
            _ => Err("not a table".to_string()),
        }
    })
    .await?
}

/// Open its column (decision 0075, 5b): the block column a reserves table's node sits in, run again through its dataflow
/// with the settings of the run that made the table, every unit after each step. Nothing is kept.
///
/// The notebook (decision 0081): each step with what it is, the units it took and the parameters it read; with
/// `dataflow`, run on that dataflow as edited, not the one saved; with `tables`, on those parameter tables as edited, each
/// in place of the saved one with its id (decision 0082, the Dataflow tab live).
#[tauri::command]
pub async fn reserves_column(
    object: ObjectId,
    node: Vec<String>,
    dataflow: Option<zd_core::Dataflow>,
    tables: Option<Vec<(ObjectId, zd_core::ParameterTable)>>,
    state: State<'_, AppState>,
) -> Result<zd_commands::builtin::ColumnSteps, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let dataflow = dataflow.map(|d| bound(app.session.project(), d).map(|(d, _)| d)).transpose()?;
        let unsaved = unsaved(dataflow, tables);
        zd_commands::builtin::table_column(app.session.project(), app.session.log(), object, &node, &unsaved).map_err(named(&app.session))
    })
    .await?
}

/// Every block of a reserves table's case at one step, as a grid (Tables and scripts plan, decision 10): what the
/// Dataflow tab shows for one block, for all of them, grouped and added up by each field's own rule.
#[derive(Serialize)]
pub struct StepGrid {
    #[serde(flatten)]
    units: zd_commands::builtin::StepUnits,
    grid: zd_commands::table_grid::Grid,
}

/// The step's units for every block, run on what's saved (`step` steps, 0 for the columns as input), then grouped. The
/// units are kept between asks while the project and the step stay the same, so opening or sorting a group doesn't run
/// every block again; nothing goes in the project.
#[tauri::command]
pub async fn reserves_step_grid(object: ObjectId, step: usize, ask: zd_commands::table_grid::GridAsk, state: State<'_, AppState>) -> Result<StepGrid, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        let project = app.session.project();
        // The project as it stands: every object at its revision, and the log, which an edit to anything a run reads adds to.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for o in project.objects() {
            std::hash::Hash::hash(&(o.id, o.revision), &mut hasher);
        }
        let key = format!("{object}|{step}|{}|{}", std::hash::Hasher::finish(&hasher), app.session.log().len());
        let units = match &app.step_units {
            Some((k, units)) if *k == key => units.clone(),
            _ => {
                let units = Arc::new(zd_commands::builtin::units_at_step(project, app.session.log(), object, step, &zd_commands::builtin::Unsaved::default()).map_err(named(&app.session))?);
                app.step_units = Some((key, units.clone()));
                units
            }
        };
        let grid = zd_commands::table_grid::grid(&units.table, &ask)?;
        Ok(StepGrid { units: (*units).clone(), grid })
    })
    .await?
}

/// The Reserves case tab at a step (Reserves case plan, decisions 8 and 9): the whole case's totals there as saved, and
/// as edited where there are unsaved edits; what the step did to each block column; the step's name.
#[derive(Serialize)]
pub struct CaseStepView {
    saved: zd_commands::builtin::StepTotals,
    now: Option<zd_commands::builtin::StepTotals>,
    blocks: Vec<zd_commands::builtin::ColumnDid>,
    /// The case through every step as saved, and as edited where there are edits (decision 10, the flow).
    saved_flow: Vec<zd_commands::builtin::FlowStep>,
    now_flow: Option<Vec<zd_commands::builtin::FlowStep>>,
}

/// A reserves table's case at step `step` (0 for its blocks as read): kept between asks, as saved and as edited
/// (`dataflow`, `tables`, as the Dataflow tab passes them), each run again from the first step a change reaches, so a
/// keystroke reruns only what it reaches. Nothing goes in the project.
#[tauri::command]
pub async fn reserves_case_step(
    table: ObjectId,
    step: usize,
    dataflow: Option<zd_core::Dataflow>,
    tables: Option<Vec<(ObjectId, zd_core::ParameterTable)>>,
    state: State<'_, AppState>,
) -> Result<CaseStepView, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        let inner = &mut *app;
        let project = inner.session.project();
        let log = inner.session.log();
        let dataflow = dataflow.map(|d| bound(project, d).map(|(d, _)| d)).transpose()?;
        let edited = dataflow.is_some() || tables.as_ref().is_some_and(|t| !t.is_empty());
        let unsaved = unsaved(dataflow, tables);
        let none = zd_commands::builtin::Unsaved::default();
        // The case as saved, kept for this table: run again on what's saved now (nothing runs where nothing changed).
        let mut kept = match inner.case_kept.take() {
            Some(mut k) if k.table == table => {
                k.saved.rerun(project, log, &none).map_err(named(&inner.session))?;
                k
            }
            _ => crate::state::KeptCase { table, saved: zd_commands::builtin::CaseAtStep::open(project, log, table, 0, &none).map_err(named(&inner.session))?, live: None },
        };
        let result = (|| -> Result<CaseStepView, String> {
            kept.saved.go_to(step).map_err(named(&inner.session))?;
            if edited {
                let mut live = match kept.live.take() {
                    Some(mut live) => {
                        live.rerun(project, log, &unsaved).map_err(named(&inner.session))?;
                        live
                    }
                    // The first edit: from a copy of the case as saved, so it too runs only what it reaches.
                    None => kept.saved.edited(project, log, &unsaved).map_err(named(&inner.session))?,
                };
                live.go_to(step).map_err(named(&inner.session))?;
                kept.live = Some(live);
            } else {
                kept.live = None;
            }
            let saved_flow = kept.saved.flow();
            let now_flow = kept.live.as_mut().map(|l| l.flow());
            let shown = kept.live.as_ref().unwrap_or(&kept.saved);
            Ok(CaseStepView { saved: kept.saved.totals(), now: kept.live.as_ref().map(|l| l.totals()), blocks: shown.columns(), saved_flow, now_flow })
        })();
        inner.case_kept = Some(kept);
        result
    })
    .await?
}

/// A case's dataflows in run order, each up to date or why not (Reserves case plan, decision 6): what Open another
/// dataflow lists. Read from the run log each time.
#[tauri::command]
pub async fn case_state(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::CaseState, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::case_state(app.session.project(), app.session.log(), table).map_err(named(&app.session))
    })
    .await?
}

/// One of a case's row dataflows at step `step` (0 before its first), its rows in range before and after the step, on
/// what's saved or as edited (`dataflow`, the row dataflow itself; `tables`, its settings tables). Nothing is kept.
#[tauri::command]
pub async fn row_dataflow_step(
    table: ObjectId,
    dataflow: ObjectId,
    step: usize,
    edited: Option<zd_core::Dataflow>,
    tables: Option<Vec<(ObjectId, zd_core::ParameterTable)>>,
    state: State<'_, AppState>,
) -> Result<zd_commands::builtin::RowDataflowAtStep, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let edited = edited.map(|d| bound(project, d).map(|(d, _)| d)).transpose()?;
        zd_commands::builtin::row_dataflow_at_step(project, table, dataflow, step, &unsaved(edited, tables)).map_err(named(&app.session))
    })
    .await?
}

/// A notebook cell's formula traced on one unit (decision 0081): the column run up to the step (1, the first after the
/// column as input), the formula traced on the unit with that id as it stands there. Nothing is kept.
#[tauri::command]
pub async fn reserves_column_trace(
    object: ObjectId,
    node: Vec<String>,
    step: usize,
    unit: u32,
    dataflow: Option<zd_core::Dataflow>,
    tables: Option<Vec<(ObjectId, zd_core::ParameterTable)>>,
    state: State<'_, AppState>,
) -> Result<zd_commands::builtin::FormulaTraceView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let dataflow = dataflow.map(|d| bound(app.session.project(), d).map(|(d, _)| d)).transpose()?;
        let unsaved = unsaved(dataflow, tables);
        zd_commands::builtin::column_trace(app.session.project(), app.session.log(), object, &node, step, unit, &unsaved).map_err(named(&app.session))
    })
    .await?
}

/// The settings to run a reserves table's blocks under `only` again into it (decision 0085): its own run's, the table and
/// the run that last wrote it named. Run with `reserves.run`, as any command, one undo.
#[tauri::command]
pub async fn reserves_rerun_params(object: ObjectId, only: Vec<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::RunReservesParams, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::rerun_params(app.session.project(), app.session.log(), object, &only).map_err(named(&app.session))
    })
    .await?
}

/// A reserves table's setup as the Setup tab shows it (Table setup plan, decision 5): what it's run on, its dataflows and
/// steps, each field's source, its parameter tables in order with what it reads from each. Edits go by `table.setup`.
#[tauri::command]
pub async fn table_setup_view(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::SetupView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::setup_view(app.session.project(), app.session.log(), table).map_err(named(&app.session))
    })
    .await?
}

/// A dataflow and parameter tables as edited, for a column run on them.
fn unsaved(dataflow: Option<zd_core::Dataflow>, tables: Option<Vec<(ObjectId, zd_core::ParameterTable)>>) -> zd_commands::builtin::Unsaved {
    zd_commands::builtin::Unsaved {
        dataflow: dataflow.map(std::sync::Arc::new),
        tables: tables.unwrap_or_default().into_iter().map(|(id, t)| (id, std::sync::Arc::new(t))).collect(),
    }
}

/// The parameter tables read with one, in order, and where a picked solid takes its values from (decision 0075, 5d).
#[derive(Serialize)]
pub struct ParametersPicked {
    /// The tables read: a dataflow's that reads this one, in its order, or this one alone.
    tables: Vec<(ObjectId, String)>,
    /// The dataflow they're read by, if any.
    dataflow: Option<String>,
    picked: Option<zd_core::Picked>,
    /// The picked solid's place in words: `Strip 5, block B2, seam L`.
    place: Option<String>,
}

/// What reads a parameter table (Table setup plan, decision 4): every dataflow, add-on, reserves table and calculated
/// column, through `p` or by name, and who reads each column, and which are shadowed by a table read before it.
#[tauri::command]
pub async fn parameters_read_by(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::ReadBy, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::read_by(app.session.project(), table).map_err(named(&app.session))
    })
    .await?
}

/// The tables read with a parameter table (those of the first dataflow that reads it, in its order, or it alone) and, for
/// a picked solid, the rows it fits and the row each value comes from, this table as edited where `content` is given.
#[tauri::command]
pub async fn parameters_picked(table: ObjectId, solid: Option<ObjectId>, content: Option<zd_core::ParameterTable>, state: State<'_, AppState>) -> Result<ParametersPicked, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let reader = project.objects().find_map(|o| match &o.body {
            zd_core::Body::Dataflow(d) if d.parameters.contains(&table) => Some((o.name.clone(), d.parameters.clone())),
            _ => None,
        });
        let (dataflow, ids) = match reader {
            Some((name, ids)) => (Some(name), ids),
            None => (None, vec![table]),
        };
        let tables: Vec<(ObjectId, String)> = ids.iter().filter_map(|&id| project.object(id)).filter(|o| matches!(o.body, Body::ParameterTable(_))).map(|o| (o.id, o.name.clone())).collect();
        let ids: Vec<ObjectId> = tables.iter().map(|(id, _)| *id).collect();
        let picked = solid.and_then(|s| zd_commands::builtin::parameters_for_solid(project, &ids, content.as_ref().map(|t| (table, t)), s));
        let place = solid.filter(|_| picked.is_some()).and_then(|s| zd_commands::builtin::solid_in_words(project, &ids, s));
        Ok(ParametersPicked { tables, dataflow, picked, place })
    })
    .await?
}

/// Each row of a parameter as edited with the blocks it's for, and whether it touches the range typed above it
/// (decision 0157).
#[tauri::command]
pub async fn parameters_rows(table: ObjectId, content: zd_core::ParameterTable, looked: std::collections::BTreeMap<String, String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::ParameterRows, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::parameter_rows(app.session.project(), table, &content, &looked).map_err(named(&app.session))
    })
    .await?
}

/// Picked solids as the ranges a new row of a parameter is for, in words (decision 0157).
#[tauri::command]
pub async fn parameters_range_of(table: ObjectId, solids: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::range_of_solids(app.session.project(), table, &solids).map_err(named(&app.session))
    })
    .await?
}

/// How a parameter table could be split into parameters of their own columns (decision 0157).
#[tauri::command]
pub async fn parameters_split_suggestion(table: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::SplitSuggestion, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::split_suggestion(app.session.project(), table).map_err(named(&app.session))
    })
    .await?
}

/// Whether a parameter table as edited holds together, before it's saved: the engine's own check.
#[tauri::command]
pub fn parameters_check(content: zd_core::ParameterTable) -> Result<(), String> {
    content.check()
}

/// Whether a dataflow as edited holds together, before it's saved: the engine's own check, its formula steps compiled
/// against its fields and parameter tables and their worked examples run (decision 0077), as `dataflow.save` will.
#[tauri::command]
pub async fn dataflow_check(content: zd_core::Dataflow, state: State<'_, AppState>) -> Result<(), String> {
    content.check()?;
    // An add-on (Table setup plan, decision 2) is checked with a main dataflow's names when one that lists it is saved; a
    // row dataflow (Reserves case plan, decision 2) a step at a time against a case's table, in the formula panel.
    if content.add_on || content.rows {
        return Ok(());
    }
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let tables: Vec<std::sync::Arc<zd_core::ParameterTable>> = content
            .parameters
            .iter()
            .filter_map(|id| match project.object(*id).map(|o| &o.body) {
                Some(zd_core::Body::ParameterTable(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        let refs: Vec<&zd_core::ParameterTable> = tables.iter().map(|t| &**t).collect();
        let fields = content.engine_fields()?;
        let built_in: Vec<&str> = zd_commands::builtin::STEPS.iter().map(|(n, _)| *n).collect();
        let (content, libraries) = bound(project, content)?;
        let mut declared = zd_commands::builtin::formula_declared(&fields, &refs);
        zd_commands::builtin::declare_words(&mut declared, &content.words);
        declared.libraries = libraries;
        zd_commands::builtin::check_formula_steps(&content, &built_in, &declared).map(|_| ())
    })
    .await?
}

/// The columns a row dataflow's formula may read (Reserves case plan, workstream 7): every number column, with its unit,
/// and every word column of the project's reserves tables, each once.
fn case_columns(project: &zd_core::Project) -> (Vec<(String, String)>, Vec<String>) {
    let (mut numbers, mut words): (Vec<(String, String)>, Vec<String>) = (Vec::new(), Vec::new());
    for o in project.objects() {
        let zd_core::Body::Table(t) = &o.body else { continue };
        if !t.has_setup() {
            continue;
        }
        for c in &t.columns {
            match &c.values {
                zd_core::ColumnValues::Number(_) if !numbers.iter().any(|(n, _)| *n == c.name) => numbers.push((c.name.clone(), c.unit.clone())),
                zd_core::ColumnValues::Text(_) if !words.contains(&c.name) => words.push(c.name.clone()),
                _ => {}
            }
        }
    }
    (numbers, words)
}

/// A formula step of a dataflow as edited, checked (decision 0077, 7d): where it sits, every problem with its line, its
/// known answers, and the names it may use.
#[tauri::command]
pub async fn formula_check(content: zd_core::Dataflow, index: usize, state: State<'_, AppState>) -> Result<zd_commands::builtin::FormulaReport, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let tables: Vec<std::sync::Arc<zd_core::ParameterTable>> = content
            .parameters
            .iter()
            .filter_map(|id| match project.object(*id).map(|o| &o.body) {
                Some(zd_core::Body::ParameterTable(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        let refs: Vec<&zd_core::ParameterTable> = tables.iter().map(|t| &**t).collect();
        let built_in: Vec<&str> = zd_commands::builtin::STEPS.iter().map(|(n, _)| *n).collect();
        // A load of a name the project hasn't is said on the formula, as any problem is.
        let libraries = match bound(project, content.clone()) {
            Ok((_, libraries)) => libraries,
            Err(_) => Default::default(),
        };
        // The tables it looks up by name, so its worked examples can look them up as a run does.
        let named = zd_commands::builtin::bind_lookups(project.objects(), &content.steps.iter().filter_map(|s| s.script()).collect::<Vec<_>>()).map(|(_, named)| named).unwrap_or_default();
        if content.rows {
            // A row dataflow's formula reads a case's table: the columns of the project's reserves tables.
            let (numbers, words) = case_columns(project);
            return zd_commands::builtin::check_row_formula(&content, &refs, index, &numbers, &words, libraries, named);
        }
        zd_commands::builtin::check_formula_with(&content, &refs, index, &built_in, libraries, named)
    })
    .await?
}

/// A formula step of a dataflow as edited, traced on a picked solid (decision 0077, 7d): the solid's block column run
/// up to the step, with the blocks on the solid's layer and the project's seam model, then the formula traced on its
/// unit. Nothing is kept.
#[tauri::command]
pub async fn formula_trace(content: zd_core::Dataflow, step: String, solid: ObjectId, state: State<'_, AppState>) -> Result<zd_commands::builtin::FormulaTraceView, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let picked = project.object(solid).ok_or("the picked solid isn't in the project")?;
        let blocks: Vec<ObjectId> = project.objects().filter(|o| o.layer == picked.layer && matches!(o.body, zd_core::Body::Solid(_))).map(|o| o.id).collect();
        let model = project.objects().find(|o| matches!(o.body, zd_core::Body::SeamModel(_))).map(|o| o.id).ok_or("the project has no seam model to put the column in order")?;
        let p = zd_commands::builtin::RunReservesParams { dataflow: ObjectId::new(), blocks, model: Some(model), stack: Vec::new(), layer: "trace".into(), parameters: None, name: String::new(), table: None, only: Vec::new(), previous: None, add_ons: None, sources: Default::default(), tables: None, input: None, row_dataflows: Vec::new() };
        let get = |id: ObjectId| project.object(id).cloned().ok_or(zd_commands::CommandError::MissingObject(id));
        let (content, _) = bound(project, content)?;
        zd_commands::builtin::formula_trace(&get, &std::sync::Arc::new(content), &p, &step, solid).map_err(|e| e.to_string())
    })
    .await?
}

/// How to write a formula: the formula panel's help and what Copy for AI hands over (decision 0077, 7d).
#[tauri::command]
pub fn formula_reference() -> &'static str {
    zd_commands::builtin::FORMULA_REFERENCE
}

/// What a script can call, for the script editors' completions and hover help: each list of calls with how each is
/// called and what it gives (zd-script's `help`, tested against what runs them).
#[tauri::command]
pub fn script_help() -> serde_json::Value {
    use zd_commands::builtin::script_help as h;
    let list = |calls: &[h::Call]| calls.iter().map(|c| serde_json::json!({ "name": c.name, "signature": c.signature, "what": c.what })).collect::<Vec<_>>();
    serde_json::json!({
        "table": list(h::TABLE_CALLS),
        "tableGlobals": list(h::TABLE_GLOBALS),
        "library": list(h::LIBRARY_CALLS),
        "unitParts": list(h::UNIT_PARTS),
        "rowGlobals": list(h::ROW_GLOBALS),
        "rows": list(h::ROWS_CALLS),
        "scheduleGlobals": list(h::SCHEDULE_GLOBALS),
        "schedule": list(h::SCHEDULE_CALLS),
        "column": list(h::COLUMN_CALLS),
        "allocationUnit": list(h::ALLOCATION_UNIT),
        "starlark": list(h::STARLARK),
    })
}

/// The solids a reserves table's node was made from (decision 0075): every solid of the table's case on a leaf the table
/// holds, under the node, and with `when` on a leaf the table's filter keeps (decision 0090). To select or isolate them.
#[tauri::command]
pub async fn reserves_solids(object: ObjectId, node: Vec<String>, when: Option<std::collections::BTreeMap<String, String>>, state: State<'_, AppState>) -> Result<Vec<ObjectId>, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let table = live(&app.session, object)?;
        let zd_core::Body::Table(t) = &table.body else { return Err("not a table".to_string()) };
        let leaves = zd_core::leaves::TableLeaves::new(t, &table.attributes, &when.unwrap_or_default());
        Ok(leaves.solids(&node, project.objects().filter(|o| matches!(o.body, zd_core::Body::Solid(_))).map(|o| (o.id, &o.attributes))))
    })
    .await?
}

/// The moves a table's last run made under a node of its tree (decision 0115, 5d): how many, the first `limit`, and all
/// of them added up by step and destination. Sent apart from the table's other details: the large mine makes half a
/// million.
#[tauri::command]
pub async fn table_moves(object: ObjectId, node: Vec<String>, limit: usize, state: State<'_, AppState>) -> Result<zd_commands::builtin::MovesUnder, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::table_moves_under(app.session.project(), object, &node, limit).map_err(named(&app.session))
    })
    .await?
}

/// Where a table's material ended under a node of its tree (decision 0115, 5d): BCM by destination, their total, and
/// the underburden apart.
#[tauri::command]
pub async fn table_balance(object: ObjectId, node: Vec<String>, state: State<'_, AppState>) -> Result<zd_commands::builtin::TableBalance, String> {
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        zd_commands::builtin::table_balance_under(app.session.project(), object, &node).map_err(named(&app.session))
    })
    .await?
}

/// Where a solid sits in a reserves table (decision 0075): its levels' words as the run placed it, if it's of the table's
/// case and the table holds that leaf.
#[tauri::command]
pub async fn reserves_node_of(object: ObjectId, solid: ObjectId, state: State<'_, AppState>) -> Result<Option<Vec<String>>, String> {
    use zd_commands::reserves_view::{case_of, leaf_of, level_defaults, levels};
    let app = state.app.clone();
    blocking(move || {
        let app = app.lock();
        let project = app.session.project();
        let table = live(&app.session, object)?;
        let zd_core::Body::Table(t) = &table.body else { return Err("not a table".to_string()) };
        let Some(s) = project.object(solid) else { return Ok(None) };
        if !matches!(s.body, zd_core::Body::Solid(_)) || case_of(&s.attributes) != case_of(&table.attributes) {
            return Ok(None);
        }
        let levels = levels(t);
        let leaf = leaf_of(&levels, &level_defaults(t), &s.attributes);
        let held = (0..t.rows()).any(|i| {
            levels.iter().zip(&leaf).all(|(l, w)| match t.column(l).map(|c| &c.values) {
                Some(zd_core::ColumnValues::Text(v)) => v[i].as_deref().unwrap_or("") == w,
                _ => w.is_empty(),
            })
        });
        Ok(held.then_some(leaf))
    })
    .await?
}

/// A layer of a Deswik drawing, to pick from before `deswik.import`.
#[derive(Serialize)]
pub struct DeswikLayerRow {
    name: String,
    bytes: u64,
}

/// The layers of a Deswik `.dcf`, from its zip's directory alone (decision 0036).
#[tauri::command]
pub async fn deswik_layers(path: String) -> Result<Vec<DeswikLayerRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let layers = list_deswik_layers(Path::new(&path)).map_err(|e| format!("{path}: {e}"))?;
        Ok(layers.into_iter().map(|l| DeswikLayerRow { name: l.name, bytes: l.bytes }).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A Solid field of a Spry project, to pick from before `spry.import`.
#[derive(Serialize)]
pub struct SprySolidFieldRow {
    name: String,
    solids: usize,
    bytes: u64,
}

/// What a Spry project holds to import.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpryContentsRow {
    database_version: i64,
    solid_fields: Vec<SprySolidFieldRow>,
    layers: Vec<DeswikLayerRow>,
}

/// The Solid fields and design layers of a Spry `.spry`, from its tables alone (decision 0039).
#[tauri::command]
pub async fn spry_contents(path: String) -> Result<SpryContentsRow, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let contents = list_spry(Path::new(&path)).map_err(|e| format!("{path}: {e}"))?;
        Ok(SpryContentsRow {
            database_version: contents.database_version,
            solid_fields: contents.solid_fields.into_iter().map(|f| SprySolidFieldRow { name: f.name, solids: f.solids, bytes: f.bytes }).collect(),
            layers: contents.layers.into_iter().map(|l| DeswikLayerRow { name: l.name, bytes: l.bytes }).collect(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct StagedMesh {
    /// Pass to `fetch_mesh_shared` or `fetch_mesh_ipc`.
    handle: u32,
    name: String,
    /// `grid` or `triangulation`: which compact layout the buffer uses.
    kind: &'static str,
    triangles: usize,
    bytes: usize,
    log: String,
    timings: Value,
}

/// Encodes a drawn object's geometry for the viewport and holds it to be fetched.
#[tauri::command]
pub async fn stage_object(id: ObjectId, state: State<'_, AppState>) -> Result<StagedMesh, String> {
    let app = state.app.clone();
    let (geometry, name, origin) = {
        let mut app = app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let object = app.session.project().object(id).ok_or("no such object")?.clone();
        if !is_drawn_surface(&object) {
            return Err(format!("'{}' is not drawn as a surface", object.name));
        }
        (object.body.clone(), object.name.clone(), origin)
    };
    let header = serde_json::json!({ "id": 0, "name": name, "timings": {} });
    let (buffer, kind, triangles, encode_ms) = blocking(move || {
        let t = Instant::now();
        let (buffer, kind, triangles) = match &geometry {
            Body::Surface(s) => (encode_triangulation(s.mesh(), origin, header), "triangulation", s.mesh().triangle_count()),
            Body::Solid(s) => (encode_triangulation(s.mesh(), origin, header), "triangulation", s.mesh().triangle_count()),
            Body::Grid(g) => {
                let buffer = encode_grid(g, origin, header);
                (buffer, "grid", 2 * (g.cols - 1) * (g.rows - 1))
            }
            Body::String(_) | Body::SeamModel(_) | Body::FaceDesign(_) | Body::Workflow(_) | Body::ParameterTable(_) | Body::Dataflow(_) | Body::Table(_) | Body::Script(_) | Body::Schedule(_) => unreachable!("only drawn surfaces are staged"),
        };
        (buffer, kind, triangles, ms(t))
    })
    .await?;
    Ok(stage(&state, buffer, name, kind, triangles, String::new(), serde_json::json!({ "encode": encode_ms })))
}

/// Makes the coarser versions of a drawn surface's chunks (decision 0097, workstream 2) and holds them to be fetched,
/// after the surface is drawn at full detail, so the view never waits on them. Chunk k is chunk k of what
/// `stage_object` sent. A grid's versions aren't made yet: it's refused, and drawn at full detail as before.
#[tauri::command]
pub async fn stage_levels(id: ObjectId, state: State<'_, AppState>) -> Result<StagedMesh, String> {
    let app = state.app.clone();
    let (geometry, name, origin) = {
        let mut app = app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let object = app.session.project().object(id).ok_or("no such object")?.clone();
        if !is_drawn_surface(&object) {
            return Err(format!("'{}' is not drawn as a surface", object.name));
        }
        (object.body.clone(), object.name.clone(), origin)
    };
    let header = serde_json::json!({ "id": 0, "name": name, "timings": {} });
    let (buffer, triangles, encode_ms) = blocking(move || {
        let t = Instant::now();
        let mesh = match &geometry {
            Body::Surface(s) => s.mesh(),
            Body::Solid(s) => s.mesh(),
            _ => return Err("only a triangulated surface or solid has coarser versions yet".to_string()),
        };
        Ok((encode_levels(mesh, origin, header), mesh.triangle_count(), ms(t)))
    })
    .await??;
    Ok(stage(&state, buffer, name, "levels", triangles, String::new(), serde_json::json!({ "encode": encode_ms })))
}

/// Encodes a tile of a layer's solids as one mesh for the viewport and holds it to be fetched: a pit's tens of
/// thousands of solids are then a few chunks a tile to draw, not one mesh each, and a change to one sends its tile again
/// (decision 0060, workstream 4). Hidden solids are in it too, each vertex saying which solid it's of, so hiding or
/// picking one changes a table beside the mesh and not the mesh (workstream 3).
#[tauri::command]
pub async fn stage_layer_solids(layer: LayerId, tile: [i64; 2], state: State<'_, AppState>) -> Result<StagedMesh, String> {
    let app = state.app.clone();
    let (solids, name, origin) = {
        let mut app = app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let AppInner { session, tiles, .. } = &mut *app;
        let project = session.project();
        let name = project.layer(layer).ok_or("no such layer")?.name.clone();
        (tile_solids(project, tiles, TileId { layer, col: tile[0], row: tile[1] }), name, origin)
    };
    let header = serde_json::json!({ "id": 0, "name": name, "timings": {} });
    let (buffer, triangles, encode_ms) = blocking(move || {
        let t = Instant::now();
        let (ids, meshes): (Vec<ObjectId>, Vec<Arc<TriMesh>>) = solids.into_iter().unzip();
        let triangles = meshes.iter().map(|m| m.triangle_count()).sum();
        (encode_solids(&ids, &meshes, origin, header), triangles, ms(t))
    })
    .await?;
    Ok(stage(&state, buffer, name, "triangulation", triangles, String::new(), serde_json::json!({ "encode": encode_ms })))
}

/// Makes the coarser versions of a tile of a layer's solids (decision 0097, workstream 4) and holds them to be fetched,
/// after the tile is drawn at full detail. Chunk k is chunk k of what `stage_layer_solids` sent for the tile; block
/// walls stay as they are, and the shared walls' chunks have no versions.
#[tauri::command]
pub async fn stage_layer_levels(layer: LayerId, tile: [i64; 2], state: State<'_, AppState>) -> Result<StagedMesh, String> {
    let app = state.app.clone();
    let (solids, name, origin) = {
        let mut app = app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let AppInner { session, tiles, .. } = &mut *app;
        let project = session.project();
        let name = project.layer(layer).ok_or("no such layer")?.name.clone();
        (tile_solids(project, tiles, TileId { layer, col: tile[0], row: tile[1] }), name, origin)
    };
    let header = serde_json::json!({ "id": 0, "name": name, "timings": {} });
    let (buffer, triangles, encode_ms) = blocking(move || {
        let t = Instant::now();
        let meshes: Vec<Arc<TriMesh>> = solids.into_iter().map(|(_, m)| m).collect();
        let triangles = meshes.iter().map(|m| m.triangle_count()).sum();
        (encode_solid_levels(&meshes, origin, header), triangles, ms(t))
    })
    .await?;
    Ok(stage(&state, buffer, name, "levels", triangles, String::new(), serde_json::json!({ "encode": encode_ms })))
}

/// The box round these objects together, world coordinates, for zoom to selection. `None` if none has a place.
#[tauri::command]
pub async fn objects_bounds(objects: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Option<[[f64; 3]; 2]>, String> {
    let app = state.app.lock();
    Ok(selection::bounds_of(app.session.project(), &objects).map(|b| [b.min, b.max]))
}

/// What the solids among some objects hold (m³): how many they are, their total, and the first `most` one by one in the
/// order given, null for anything that's no solid (decision 0148).
#[derive(Serialize)]
pub struct SolidVolumes {
    solids: usize,
    total: f64,
    each: Vec<Option<f64>>,
}

/// The volumes of what's picked, for Properties' several. Worked out off the project as it stands while the app carries on:
/// a whole mine picked is tens of millions of triangles.
#[tauri::command]
pub async fn solid_volumes(objects: Vec<ObjectId>, most: usize, state: State<'_, AppState>) -> Result<SolidVolumes, String> {
    let project = state.app.lock().session.shared_project();
    blocking(move || {
        let volumes: Vec<Option<f64>> = objects
            .iter()
            .map(|id| match project.object(*id).map(|o| &o.body) {
                Some(zd_core::Body::Solid(solid)) => Some(solid.volume()),
                _ => None,
            })
            .collect();
        SolidVolumes { solids: volumes.iter().flatten().count(), total: volumes.iter().flatten().sum(), each: volumes.into_iter().take(most).collect() }
    })
    .await
}

/// The solids among these objects holding less than `volume` (m³), in the order given: the filter that picks out small
/// pieces to look at and delete by hand (decision 0062, its seventh: no automatic limit, as decided in Phase 1).
#[tauri::command]
pub async fn solids_under(objects: Vec<ObjectId>, volume: f64, state: State<'_, AppState>) -> Result<Vec<ObjectId>, String> {
    let app = state.app.lock();
    let project = app.session.project();
    Ok(objects
        .into_iter()
        .filter(|id| matches!(project.object(*id).map(|o| &o.body), Some(zd_core::Body::Solid(solid)) if solid.volume() < volume))
        .collect())
}

/// What slicing these solids into strips by these faces would refuse, found before the cut and nothing cut (decision
/// 0049): each face, joined by strip as the slice joins it, against each solid, past its ends, above its top and below
/// its floor. Read off the project as it stands while the app carries on.
#[tauri::command]
pub async fn check_slice(solids: Vec<ObjectId>, faces: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<zd_commands::Note>, String> {
    let project = state.app.lock().session.shared_project();
    blocking(move || {
        let params = serde_json::from_value(serde_json::json!({ "solids": solids, "faces": faces, "layer": "strips" })).map_err(|e| e.to_string())?;
        zd_commands::builtin::check_slice(&project, &params).map_err(|e| e.to_string())
    })
    .await?
}

/// Where block polygons leave the solids uncovered in plan, found before a cut by polygons: a warning for each part of a
/// solid outside them all. Read off the project as it stands while the app carries on.
#[tauri::command]
pub async fn check_cut_by_polygons(solids: Vec<ObjectId>, polygons: Vec<ObjectId>, state: State<'_, AppState>) -> Result<Vec<zd_commands::Note>, String> {
    let project = state.app.lock().session.shared_project();
    blocking(move || {
        let params = serde_json::from_value(serde_json::json!({ "solids": solids, "polygons": polygons, "layer": "blocks" })).map_err(|e| e.to_string())?;
        zd_commands::builtin::check_cut_by_polygons(&project, &params).map_err(|e| e.to_string())
    })
    .await?
}

/// Where a seam model's grids don't reach over the solids, found before a cut by seams: a warning for each part of a
/// solid past their edge or over a hole in them. Reads the model's grids in place, while the app carries on.
#[tauri::command]
pub async fn check_cut_by_seams(solids: Vec<ObjectId>, model: ObjectId, state: State<'_, AppState>) -> Result<Vec<zd_commands::Note>, String> {
    let project = state.app.lock().session.shared_project();
    blocking(move || {
        let params = serde_json::from_value(serde_json::json!({ "solids": solids, "model": model, "layer": "layers" })).map_err(|e| e.to_string())?;
        zd_commands::builtin::check_cut_by_seams(&project, &params).map_err(|e| e.to_string())
    })
    .await?
}

/// Everything on show lying wholly inside a box drawn on the viewport: the camera's view-projection matrix in the
/// scene's local frame (column-major, as three.js keeps it) and the box's corners in normalised device coordinates. `now`
/// as [`snap_ray`] has it.
#[tauri::command]
pub async fn objects_in_box(matrix: [f64; 16], min: [f64; 2], max: [f64; 2], now: Option<f64>, tipped: Option<f64>, state: State<'_, AppState>) -> Result<Vec<ObjectId>, String> {
    let app = state.app.clone();
    blocking(move || {
        let mut app = app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let gone = app.play.at(now, tipped);
        let mut inside = selection::objects_in_box(app.session.project(), &selection::ScreenBox { matrix, origin, min, max });
        inside.retain(|id| !gone.has(id));
        inside
    })
    .await
}

/// The section through two plan points (mine grid) as binary: where the plane cuts every visible
/// layer, with strings within `width` drawn flat on it and the `selected` object's lines over the rest. `coloured`, the solids
/// are in the colours the view was last given.
/// View state, not a command.
#[tauri::command]
pub async fn section_lines(a: [f64; 2], b: [f64; 2], width: f64, fill: bool, coloured: bool, selected: Option<ObjectId>, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.app.clone();
    blocking(move || {
        let start = Instant::now();
        let plane = SectionPlane::through(a, b).map_err(|e| e.to_string())?;
        let mut app = app.lock();
        let mut groups = section_groups(&mut app, &plane, width, fill, coloured)?;
        if let Some(id) = selected {
            add_selected(&app, &plane, width, &mut groups, id);
        }
        let origin = app.origin().unwrap_or([0.0; 3]);
        let encoded = encode_section(&groups, origin, &plane, ms(start));
        app.section_cut = Some(SectionCut { plane, groups });
        Ok(Response::new(encoded))
    })
    .await?
}

/// One horizon of a seam model, staged for the viewport: its roof coloured by thickness.
#[derive(Serialize)]
pub struct StagedHorizon {
    staged: StagedMesh,
    horizon: String,
    /// The thickest coal on the horizon (m): the top of the colour ramp.
    thickness_max: f64,
    coal_nodes: usize,
    nodes: usize,
    /// Nodes marked for an issue beyond the model's tolerance.
    flagged_nodes: usize,
    /// The worst node of each blocking issue on this horizon, in scene-local coordinates.
    markers: Vec<IssueMarker>,
    /// Grid files that have changed since the model was built.
    changed: Vec<String>,
    /// Every horizon, top first, to choose from.
    horizons: Vec<HorizonChoice>,
    /// The grid the horizon is coloured by, by its code; none for its thickness.
    variable: Option<String>,
    /// The values the colours span: the thickness from 0, or the grid's lowest to highest where there's coal.
    value_range: [f64; 2],
}

#[derive(Serialize)]
pub struct HorizonChoice {
    code: String,
    material: String,
    working: bool,
    /// Its grids besides roof and floor, by code: what it can be coloured by.
    variables: Vec<String>,
}

#[derive(Serialize)]
pub struct IssueMarker {
    /// Index into the model's issues.
    issue: usize,
    position: [f64; 3],
}

/// Reads a seam model's roofs and floors in place and stages one horizon's roof (the first working
/// horizon if none is named) with its thickness per node, marking the nodes of blocking issues; or, with `variable`, one of
/// its grids per node where it holds coal, to check its blocks by eye against (decision 0061, workstream 6).
#[tauri::command]
pub async fn stage_seam_horizon(id: ObjectId, horizon: Option<String>, variable: Option<String>, state: State<'_, AppState>) -> Result<StagedHorizon, String> {
    let (model, name, origin, key) = {
        let mut app = state.app.lock();
        let origin = app.origin().unwrap_or([0.0; 3]);
        let object = app.session.project().object(id).ok_or("no such object")?.clone();
        let Body::SeamModel(model) = &object.body else { return Err(format!("'{}' is not a seam model", object.name)) };
        (model.clone(), object.name.clone(), origin, geometry_key(&object.body))
    };
    let code = match horizon {
        Some(code) => code,
        None => model.working_section().next().or(model.horizons.first()).ok_or("the model has no horizons")?.code.clone(),
    };
    let title = name.clone();
    let coloured_by = variable.clone();
    let horizons = model.horizons.iter().map(|h| HorizonChoice { code: h.code.clone(), material: h.material.clone(), working: h.working, variables: h.grids.keys().cloned().collect() }).collect();
    let (buffer, triangles, staged_horizon, encode_ms, caster) = blocking(move || -> Result<_, String> {
        let t = Instant::now();
        let index = model.horizons.iter().position(|h| h.code == code).ok_or_else(|| format!("no horizon '{code}' in the model"))?;
        let grids = read_stack_grids(&model).map_err(|e| e.to_string())?;
        let parent = |p: &str| model.horizons.iter().position(|h| h.code.eq_ignore_ascii_case(p));
        let stack: Vec<StackHorizon<'_>> = model
            .horizons
            .iter()
            .enumerate()
            .map(|(i, h)| StackHorizon {
                code: &h.code,
                parent: h.parent.as_deref().and_then(parent),
                working: h.working,
                roof: &grids.roofs[i],
                floor: &grids.floors[i],
            })
            .collect();
        let flags = stack_issue_nodes(&stack, model.tolerance).map_err(|e| e.to_string())?.swap_remove(index);
        let (roof, floor) = (&grids.roofs[index], &grids.floors[index]);
        let thickness: Vec<f64> = roof.z.iter().zip(&floor.z).map(|(r, f)| if r - f > model.tolerance { r - f } else { f64::NAN }).collect();
        let thickness_max = thickness.iter().copied().filter(|t| !t.is_nan()).fold(0.0, f64::max);
        let markers = model
            .issues
            .iter()
            .enumerate()
            .filter(|(_, i)| i.blocking && i.horizon == code)
            .filter_map(|(issue, i)| {
                let [x, y] = i.at?;
                let col = ((x - roof.origin[0]) / roof.cell_size[0]).round() as usize;
                let row = ((y - roof.origin[1]) / roof.cell_size[1]).round() as usize;
                let z = roof.z.get(roof.index(col.min(roof.cols - 1), row.min(roof.rows - 1))).copied().filter(|z| !z.is_nan())?;
                Some(IssueMarker { issue, position: [x - origin[0], y - origin[1], z - origin[2]] })
            })
            .collect();
        // A grid of the horizon, where it holds coal, in place of its thickness.
        let chosen: Option<(String, Vec<f64>)> = match &variable {
            None => None,
            Some(v) => {
                let link = model.horizons[index].grids.get(v).ok_or_else(|| format!("horizon '{code}' has no grid '{v}'"))?;
                let grid = zd_io::read_linked_grid(&model.path(link)).map_err(|e| e.to_string())?.grid;
                if !grid.same_lattice(roof) {
                    return Err(format!("{v} of '{code}' isn't on the model's lattice"));
                }
                Some((v.clone(), grid.z.iter().zip(&thickness).map(|(z, t)| if t.is_nan() { f64::NAN } else { *z }).collect()))
            }
        };
        let (shown, range): (&[f64], [f64; 2]) = match &chosen {
            None => (&thickness, [0.0, thickness_max]),
            Some((_, values)) => {
                let live = values.iter().copied().filter(|z| z.is_finite());
                let range = live.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], z| [lo.min(z), hi.max(z)]);
                (values, if range[0] <= range[1] { range } else { [0.0, 0.0] })
            }
        };
        // A grid's own values carry no issues to mark: the stack's are on the thickness.
        let no_flags = vec![false; shown.len()];
        let values = NodeValues { name: if chosen.is_some() { "variable" } else { "thickness" }, values: shown, flagged: if chosen.is_some() { &no_flags } else { &flags }, range };
        let header = serde_json::json!({ "id": 0, "name": format!("{title} {code}"), "timings": {} });
        let buffer = encode_grid_with(roof, Some(&values), origin, header);
        let triangles = 2 * (roof.cols - 1) * (roof.rows - 1);
        let horizon = (code, thickness_max, thickness.iter().filter(|t| !t.is_nan()).count(), roof.z.len(), flags.iter().filter(|&&f| f).count(), markers, grids.changed, range);
        // The roof drawn is what a press on the model snaps and turns about (decision 0044): its index, as for a grid.
        let caster = SurfaceRayCaster::new(&triangulate_grid(roof)).ok();
        Ok((buffer, triangles, horizon, ms(t), caster))
    })
    .await??;
    // Kept with the model's own key, so it goes when the model changes or is deleted, and is passed over while hidden.
    {
        let mut app = state.app.lock();
        match caster {
            Some(caster) => app.casters.insert(id, (key, Arc::new(caster))),
            None => app.casters.remove(&id),
        };
    }
    let (code, thickness_max, coal_nodes, nodes, flagged_nodes, markers, changed, value_range) = staged_horizon;
    let log = if changed.is_empty() { String::new() } else { format!("{} grid file(s) changed since the model was built", changed.len()) };
    let staged = stage(&state, buffer, format!("{name} {code}"), "grid", triangles, log, serde_json::json!({ "read_and_encode": encode_ms }));
    Ok(StagedHorizon { staged, horizon: code, thickness_max, coal_nodes, nodes, flagged_nodes, markers, changed, horizons, variable: coloured_by, value_range })
}

/// Generates a synthetic topography of `cells` x `cells` and stages it in the `grid` or
/// `triangulation` layout, so the transfer check can time the hand-over alone.
#[tauri::command]
pub async fn prepare_synthetic(cells: usize, kind: String, state: State<'_, AppState>) -> Result<StagedMesh, String> {
    let origin = state.app.lock().origin().unwrap_or([650_000.0, 7_450_000.0, 200.0]);
    let as_grid = match kind.as_str() {
        "grid" => true,
        "triangulation" => false,
        other => return Err(format!("unknown layout '{other}'")),
    };
    let name = format!("synthetic {cells}x{cells}");
    let header = serde_json::json!({ "id": 0, "name": name, "timings": {} });
    let (buffer, triangles, encode_ms) = blocking(move || {
        let grid = synthetic_topography(cells);
        let t = Instant::now();
        let buffer = if as_grid {
            encode_grid(&grid, origin, header)
        } else {
            encode_triangulation(&triangulate_grid(&grid), origin, header)
        };
        (buffer, 2 * cells * cells, ms(t))
    })
    .await?;
    let kind = if as_grid { "grid" } else { "triangulation" };
    Ok(stage(&state, buffer, name, kind, triangles, String::new(), serde_json::json!({ "encode": encode_ms })))
}

/// Hands a staged buffer to the page through a WebView2 shared buffer. The page receives it as a
/// `sharedbufferreceived` event whose additional data is `{"handle": <handle>}`.
#[tauri::command]
pub async fn fetch_mesh_shared(handle: u32, webview: Webview, state: State<'_, AppState>) -> Result<(), String> {
    let buffer = take_staged(&state, handle)?;
    let data = serde_json::json!({ "handle": handle }).to_string();
    blocking(move || post_shared_buffer(&webview, buffer, data)).await?
}

/// Hands a staged buffer to the page as raw bytes over the IPC bridge (the fallback path).
#[tauri::command]
pub fn fetch_mesh_ipc(handle: u32, state: State<'_, AppState>) -> Result<Response, String> {
    Ok(Response::new(take_staged(&state, handle)?))
}

#[derive(Serialize)]
pub struct SnapIndex {
    ms: f64,
    surfaces: usize,
    triangles: usize,
}

/// Builds the snap index for every drawn surface and layer of solids whose geometry has none yet, and drops indexes of
/// objects and layers that are gone. With `shown` (as the app asks after every change), only what's on show: a layer
/// shown later is indexed then. Else that first, then the rest. Surfaces go before solids, so the ground snaps first, a
/// few at a time on the cores (a big surface splits across them itself, `zd_geom::PIECE_TRIANGLES`); each goes in as
/// soon as it's built.
#[tauri::command]
pub async fn build_snap_index(shown: Option<bool>, state: State<'_, AppState>) -> Result<SnapIndex, String> {
    enum Source {
        Mesh(ObjectId, usize, Arc<TriMesh>),
        Grid(ObjectId, usize, Arc<zd_core::Grid>),
        Solids(TileId, String, Vec<(ObjectId, Arc<TriMesh>)>),
    }
    enum Built {
        Object(ObjectId, usize, SurfaceRayCaster),
        Layer(TileId, String, SolidCaster),
    }
    let pending: Vec<(bool, Source)> = {
        let mut app = state.app.lock();
        let live: std::collections::HashSet<ObjectId> = app.session.project().objects().map(|o| o.id).collect();
        app.casters.retain(|id, _| live.contains(id));
        let keys = app.solid_keys.clone();
        app.solid_casters.retain(|tile, _| keys.contains_key(tile));
        // Each tile whose index is missing or stale, with its solids: only the tiles that changed are built again.
        let stale: Vec<(TileId, String)> = keys.iter().filter(|(tile, key)| app.solid_casters.get(tile).is_none_or(|(built, _)| built != *key)).map(|(t, k)| (*t, k.clone())).collect();
        let tiles: Vec<(bool, Source)> = {
            let AppInner { session, tiles, .. } = &mut *app;
            let project = session.project();
            stale.into_iter().map(|(tile, key)| (project.layer(tile.layer).is_some_and(|l| l.visible), Source::Solids(tile, key, tile_solids(project, tiles, tile)))).collect()
        };
        let project = app.session.project();
        let on_show = |o: &zd_core::Object| !project.is_concealed(o.id) && project.layer(o.layer).is_some_and(|l| l.visible);
        let objects = project
            .objects()
            .filter(|o| is_drawn_surface(o) && !matches!(o.body, Body::Solid(_)))
            .filter(|o| app.casters.get(&o.id).is_none_or(|(key, _)| *key != geometry_key(&o.body)))
            .map(|o| {
                let source = match &o.body {
                    Body::Surface(s) => Source::Mesh(o.id, geometry_key(&o.body), s.mesh_arc().clone()),
                    Body::Grid(g) => Source::Grid(o.id, geometry_key(&o.body), g.clone()),
                    Body::Solid(_) | Body::String(_) | Body::SeamModel(_) | Body::FaceDesign(_) | Body::Workflow(_) | Body::ParameterTable(_) | Body::Dataflow(_) | Body::Table(_) | Body::Script(_) | Body::Schedule(_) => unreachable!("only drawn surfaces are snapped to one by one"),
                };
                (on_show(o), source)
            });
        // On show first, then surfaces before solids; a stable sort, so the order is otherwise kept.
        let mut pending: Vec<(bool, Source)> = objects.chain(tiles).filter(|(on, _)| *on || shown != Some(true)).collect();
        pending.sort_by_key(|(on, source)| (!*on, matches!(source, Source::Solids(..))));
        pending
    };
    let surfaces = pending.len();
    let t = Instant::now();
    let shared = state.app.clone();
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let triangles = blocking(move || {
        zd_geom::at_most(pending.len(), cores, |i| {
            let (_, source) = &pending[i];
            let triangles = c_triangles(source);
            let built = match source {
                Source::Mesh(id, key, mesh) => SurfaceRayCaster::new(mesh).map(|c| Built::Object(*id, *key, c)),
                Source::Grid(id, key, grid) => SurfaceRayCaster::new(&triangulate_grid(grid)).map(|c| Built::Object(*id, *key, c)),
                Source::Solids(layer, key, solids) => SolidCaster::new(solids).map(|c| Built::Layer(*layer, key.clone(), c)),
            }
            .map_err(|e| e.to_string())?;
            // In at once, so a press over it turns about it while the rest are still being indexed.
            let mut app = shared.lock();
            match built {
                Built::Object(id, key, caster) => {
                    app.casters.insert(id, (key, Arc::new(caster)));
                }
                Built::Layer(tile, key, caster) => {
                    app.solid_casters.insert(tile, (key, Arc::new(caster)));
                }
            }
            Ok::<_, String>(triangles)
        })
        .into_iter()
        .sum::<Result<usize, _>>()
    })
    .await??;
    return Ok(SnapIndex { ms: ms(t), surfaces, triangles });

    fn c_triangles(source: &Source) -> usize {
        match source {
            Source::Mesh(_, _, m) => m.triangle_count(),
            Source::Grid(_, _, g) => 2 * (g.cols - 1) * (g.rows - 1),
            Source::Solids(_, _, solids) => solids.iter().map(|(_, m)| m.triangle_count()).sum(),
        }
    }
}

#[derive(Serialize)]
pub struct SnapHit {
    /// Offset from the scene origin, for the viewport.
    local: [f64; 3],
    /// Mine grid coordinates: what commands take.
    world: [f64; 3],
    /// The surface or grid hit; none for a solid, which is searched with the rest of its layer.
    object: Option<ObjectId>,
    /// What a section's cut lines gave: a vertex, segment or intersection, and what to call it.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

/// Nearest hit on a drawn surface of a visible layer, along a ray in scene-local coordinates. Hidden
/// objects are passed over, and, while a schedule plays with its dug blocks gone from the view, what's gone by its
/// clock hour `now`.
#[tauri::command]
pub async fn snap_ray(origin: [f64; 3], direction: [f64; 3], now: Option<f64>, tipped: Option<f64>, state: State<'_, AppState>) -> Result<Option<SnapHit>, String> {
    Ok(snap_along(origin, direction, now, tipped, &state))
}

fn snap_along(origin: [f64; 3], direction: [f64; 3], now: Option<f64>, tipped: Option<f64>, state: &AppState) -> Option<SnapHit> {
    Snappable::of(state, now, tipped)?.cast(origin, direction)
}

/// What a ray snaps to: the drawn surfaces and layers of solids with an index that matches what they are now, taken
/// under the lock once, so a fan of rays casts without it.
struct Snappable {
    scene_origin: [f64; 3],
    objects: Vec<(ObjectId, Arc<SurfaceRayCaster>)>,
    layers: Vec<Arc<SolidCaster>>,
    hidden: Arc<std::collections::HashSet<ObjectId>>,
    gone: GoneAt,
}

impl Snappable {
    fn of(state: &AppState, now: Option<f64>, tipped: Option<f64>) -> Option<Snappable> {
        let mut app = state.app.lock();
        let scene_origin = app.origin()?;
        let project = app.session.project();
        let gone = app.play.at(now, tipped);
        let visible = |o: &zd_core::Object| !project.is_concealed(o.id) && !gone.has(&o.id) && project.layer(o.layer).is_some_and(|l| l.visible);
        let objects: Vec<(ObjectId, Arc<SurfaceRayCaster>)> = app
            .casters
            .iter()
            .filter_map(|(id, (key, caster))| {
                let object = project.object(*id)?;
                (visible(object) && *key == geometry_key(&object.body)).then(|| (*id, caster.clone()))
            })
            .collect();
        let layers: Vec<Arc<SolidCaster>> = app.solid_casters.iter().filter(|(tile, (key, _))| app.solid_keys.get(tile) == Some(key) && project.layer(tile.layer).is_some_and(|l| l.visible)).map(|(_, (_, caster))| caster.clone()).collect();
        Some(Snappable { scene_origin, objects, layers, hidden: project.concealed().clone(), gone })
    }

    /// Nearest hit along a ray from `origin` (scene-local).
    fn cast(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<SnapHit> {
        let o = self.scene_origin;
        let from = [origin[0] + o[0], origin[1] + o[1], origin[2] + o[2]];
        let on_objects = self.objects.iter().filter_map(|(id, c)| c.cast(from, direction).map(|hit| (Some(*id), hit)));
        let on_solids = self.layers.iter().filter_map(|c| c.cast_past(from, direction, |id| self.hidden.contains(id) || self.gone.has(id)).map(|(id, hit)| (Some(id), hit)));
        on_objects.chain(on_solids).min_by(|a, b| distance_sq(from, a.1).total_cmp(&distance_sq(from, b.1))).map(|(object, world)| SnapHit {
            local: [world[0] - o[0], world[1] - o[1], world[2] - o[2]],
            world,
            object,
            kind: None,
            label: None,
        })
    }
}

/// Over empty space, the nearest thing to the cursor (decision 0044): `rings` of rays from `origin` (scene-local), in
/// order out from the cursor. The first ring with a hit gives its hit nearest the camera, with the ring's number; rings
/// further out aren't cast. None in any ring gives none.
#[tauri::command]
pub async fn snap_rays(origin: [f64; 3], rings: Vec<Vec<[f64; 3]>>, now: Option<f64>, tipped: Option<f64>, state: State<'_, AppState>) -> Result<Option<(usize, SnapHit)>, String> {
    let Some(snappable) = Snappable::of(&state, now, tipped) else { return Ok(None) };
    Ok(nearest_in_rings(&rings, |direction| snappable.cast(origin, direction).map(|hit| (distance_sq(origin, hit.local), hit))))
}

/// The first ring in which `cast` hits anything, and its hit with the least distance.
fn nearest_in_rings<H>(rings: &[Vec<[f64; 3]>], cast: impl Fn([f64; 3]) -> Option<(f64, H)>) -> Option<(usize, H)> {
    rings.iter().enumerate().find_map(|(ring, directions)| directions.iter().filter_map(|d| cast(*d)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, hit)| (ring, hit)))
}

/// Where a cursor at distance `along` and `rl` on the section snaps to the last cut, if anywhere near.
#[tauri::command]
pub async fn section_snap(along: f64, rl: f64, vertex_reach: f64, segment_reach: f64, ignoring: Option<[f64; 2]>, state: State<'_, AppState>) -> Result<Option<SnapHit>, String> {
    let mut app = state.app.lock();
    let Some(origin) = app.origin() else { return Ok(None) };
    let Some(hit) = snap_on_section(&app, [along, rl], vertex_reach, segment_reach, ignoring) else { return Ok(None) };
    let world = hit.point;
    Ok(Some(SnapHit { local: [world[0] - origin[0], world[1] - origin[1], world[2] - origin[2]], world, object: None, kind: Some(hit.kind), label: Some(hit.label) }))
}

/// What a click at distance `along` and `rl` on the last section cut picks, within `reach` metres.
#[tauri::command]
pub async fn section_pick(along: f64, rl: f64, reach: f64, state: State<'_, AppState>) -> Result<Option<ObjectId>, String> {
    Ok(pick_on_section(&state.app.lock(), [along, rl], reach))
}

#[derive(Serialize)]
pub struct BenchConfig {
    surfaces: Vec<String>,
    /// With `--solids <zip or folder>`: time this import and nothing else.
    solids: Option<String>,
    /// With `--solids`, `--strings a.dxf,b.dxf` loads these into the same scene first.
    strings: Vec<String>,
    /// With `--solids`, `--seam stack.csv` builds this seam model into the same scene first.
    seam: Option<String>,
    /// With `--solids`, `--walls a.sfg,b.srg` steps a wall up these grids, bottom first, on the section.
    walls: Vec<String>,
    results_path: String,
    scale_targets: Vec<u64>,
    transfer_cells: Vec<usize>,
    orbit_seconds: f64,
    drag_updates: usize,
    /// With `--opacity 0.5`, every surface is drawn that see-through: stacked see-through surfaces timed.
    opacity: Option<f64>,
    /// With `--pictures <folder>`, the `--surfaces` are drawn in their looks and saved there as pictures, and
    /// nothing is timed.
    pictures: Option<String>,
    /// With `--webgl`, the viewport runs on three's WebGL2 backend, as it does where there's no WebGPU.
    webgl: bool,
    /// With `--pictures` and `--palettes`, a few views are drawn on every RL ramp, and put on one sheet.
    palettes: bool,
    /// With `--design-lines`, a step design's own line and a copy of it on top: what a click picks, and Delete on each.
    design_lines: bool,
    /// With `--builder`, the Builder panel driven as Tim would: steps built from a toe, a step picked from the list, a berm's
    /// line edited and the wall above built on it (decision 0048).
    builder: bool,
    /// With `--project`, Project on the Strings tab driven as Tim would: the side set by a click in the view, three toes
    /// picked by a box and projected in one run, on to a surface with walls kept, a refusal, and one undo (decision 0079).
    project: bool,
    /// With `--measure`, the distance measure on the view bar driven as Tim would: M, two clicks on a string's ends for a
    /// known leg, a click on for a total, Backspace, Esc, and nothing made (decision 0079).
    measure: bool,
    /// With `--clicks`, how the view takes clicks and Esc driven as Tim would: NS starts a string, a right click finishes
    /// it, a right drag pans, Esc takes back one thing a press, from a tool panel's box too (decision 0080).
    clicks: bool,
    /// With `--string-edits`, Trim, Extend, Split at a click and Join driven as Tim would, by picks and clicks in the
    /// view (String tools plan, workstream 1).
    string_edits: bool,
    /// With `--ramp`, a ramp made by hand from the Walls row as Tim would: an edge graded, offset, projected up and down,
    /// and one surface between the four strings, its area known (decision 0079).
    ramp: bool,
    /// With `--ramp-start`, Ramp from a start driven as Tim would: placed along a toe by two clicks, moved, undone, and
    /// one straight from a start to a surface (decision 0079).
    ramp_start: bool,
    /// With `--cut`, the Cut solids panel driven as Tim would: a pit made between two surfaces inside its limit, sliced
    /// into strips by fifteen numbered faces, the faces joined a face a strip, and the pit cut at an RL (decision 0049).
    cut: bool,
    /// With `--select`, several objects selected by a box, Ctrl-click and Esc in 3D and plan, and zoomed to with F and
    /// Shift+F (decision 0050).
    select: bool,
    /// With `--shell`, panels minimised to strips and brought back, every panel hidden with the ` key, and the toolbar's
    /// groups. The layout saved on the machine is put back after.
    shell: bool,
    /// With `--section-guide`, the dashed line a two-point section draws from its first point to the cursor, on a
    /// made-up topography: shown after the first click, following the cursor, cleared by Esc and by the second click.
    section_guide: bool,
    /// With `--workflow`, the Run log's Capture and the Workflow panel driven as Tim would: two runs captured, run again,
    /// a step's Add to workflow, a pause, one undo (decision 0065).
    workflow: bool,
    /// With `--dataflow <project.zdp>`, a project holding a parameter table, a dataflow and a results table opened, each
    /// clicked in the Layers panel and what Properties shows read back (decision 0072).
    dataflow: Option<String>,
    /// With `--case <project.zdp>`, the Reserves case tab opened on the project's first reserves table, a setting typed
    /// and the whole case read back as it runs again (Reserves case plan, workstream 4).
    case: Option<String>,
    /// With `--fields <project.zdp>`, a table's Fields and Levels dialogs driven (Fields and levels in the app plan).
    fields: Option<String>,
    /// With `--library <project.zdp>`, the Tables side's tables and library driven (Recipe and library plan, 2b).
    library: Option<String>,
    /// With `--formulas <project.zdp>`, a table's formulas typed, read and worked through (Table calculations plan, TC1).
    formulas: Option<String>,
    /// With `--ranges <project.zdp>`, a table's ranges driven (Ranges plan, 3b).
    ranges: Option<String>,
    /// With `--analyse <project.zdp>`, a table's Analyse tab driven (Build a table plan, 3b).
    analyse: Option<String>,
    /// With `--checks <project.zdp>`, a table's checks driven on Build, Analyse and the Tables list (Build a table plan, 4b).
    checks: Option<String>,
    /// With `--washability <project.zdp>`, a table's washability filled from its seam model's grids (0135).
    washability: Option<String>,
    /// With `--plant <project.zdp>`, a plant put on a table that has washability, run and looked at (0135).
    plant: Option<String>,
    /// With `--take-in-again <project.zdp>`, Take its blocks in and Take in again driven (Take in plan, 4b).
    take_in_again: Option<String>,
    /// With `--csv-mapping <file.csv>`, a new table's mapping step driven on the file (CSV mapping plan ws2, 0124).
    csv_mapping: Option<String>,
    /// With `--path-pad <project.zdp>`, a unit's path written on the path pad; `time:<project.zdp>`, timed (0133, PP3).
    path_pad: Option<String>,
    /// With `--release-logic <project.zdp>`, the Dependencies page's release logic driven on it (0134).
    release_logic: Option<String>,
    /// With `--blend`, the Blend page driven on a made-up pit it makes itself (0135, CB2).
    blend: bool,
    /// With `--dumps`, the Dumps page driven and its dumps played on a made-up strip mine (0139, DH2).
    dumps: bool,
    /// With `--colours`, colouring solids driven on a made-up pit; `--colours-on <project.zdp>` times it on a big one (0140).
    colours: bool,
    colours_on: Option<String>,
    /// With `--costs`, the Costs page driven on a made-up pit with dumps (0139, DH5).
    costs: bool,
    /// With `--hauls`, the Hauls page driven on a made-up strip mine with a haul road (0139, DH4).
    hauls: bool,
    /// With `--trucks`, the Trucks page driven on a made-up pit (0136, TH2).
    trucks: bool,
    /// With `--rolling-ramps`, a rolling ramp written and looked at on a made-up pit; `time:<project.zdp>`, timed (0142).
    rolling_ramps: Option<String>,
    /// With `--deadheads`, a deadhead put on a digger's path on a made-up pit (0141).
    deadheads: bool,
    /// With `--compare <project.zdp>`, Compare, Play it and Make a scenario driven on it (0137, CL3). Counts and timings only.
    compare: Option<String>,
    /// With `--cases`, the Cases page driven on a made-up pit (0137, CL2).
    cases: bool,
    /// With `--report-pictures <project.zdp>`, a report's pit pictures taken on a project with a run (0138, RP5). Counts and timings only.
    report_pictures: Option<String>,
    /// With `--reports`, the Report sheet driven on a made-up pit saved in this folder (0138, RP4).
    reports: Option<String>,
    /// With `--dependency-pad <project.zdp>`, the Dependencies page's lines driven on it; `time:<project.zdp>`, timed (0134, DP3).
    dependency_pad: Option<String>,
    /// With `--ready <project.zdp>`, Ready for a schedule driven on Build and the Tables list (Build a table plan, 5b).
    ready: Option<String>,
    /// With `--schedule <project.zdp>`, a schedule made and set up on its page, checked, run and its results opened, the
    /// project saved there and opened again (0120, workstream 2b).
    schedule: Option<String>,
    /// With `--play <project.zdp>`, its schedule played on the Schedule side: ready, frames playing, a year scrubbed
    /// (decision 0123, SS2). Counts and timings only.
    play: Option<String>,
    /// The start page with projects to open again, then a calendars and a downtime table as plain grids (decision 0147).
    first_minute: Option<String>,
    /// Properties over the view: a card, its tag, and docked at the side (decision 0148).
    properties: Option<String>,
    /// A big project to open and orbit at Full and at 1 px (decision 0097, workstream 5).
    lod: Option<String>,
}

/// Present when the app was started with `--bench`: the viewport then runs Checks 1, 3 and 4
/// unattended and writes JSON results. `--surfaces a.xyz,b.dxf` overrides the default synthetic
/// surfaces in `bench/out/synthetic`.
#[tauri::command]
pub fn bench_config() -> Option<BenchConfig> {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == "--bench") {
        return None;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let bench_out = repo.join("bench").join("out");
    let solids = args.iter().position(|a| a == "--solids").and_then(|i| args.get(i + 1)).cloned();
    let list = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|s| s.split(',').map(str::to_string).collect::<Vec<_>>());
    let surfaces = match args.iter().position(|a| a == "--surfaces") {
        Some(i) => args.get(i + 1).map(|s| s.split(',').map(str::to_string).collect()).unwrap_or_default(),
        None if solids.is_some() => Vec::new(),
        None => ["topo.xyz", "roof.xyz", "floor.xyz", "design.dxf"]
            .iter()
            .map(|f| bench_out.join("synthetic").join(f))
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    };
    let results = if solids.is_some() { "app-solids-results.json" } else { "app-results.json" };
    Some(BenchConfig {
        surfaces,
        solids,
        strings: list("--strings").unwrap_or_default(),
        seam: args.iter().position(|a| a == "--seam").and_then(|i| args.get(i + 1)).cloned(),
        walls: list("--walls").unwrap_or_default(),
        results_path: bench_out.join(results).to_string_lossy().into_owned(),
        scale_targets: vec![10_000_000, 25_000_000, 50_000_000, 100_000_000],
        transfer_cells: vec![1000, 2000, 3000],
        orbit_seconds: 8.0,
        drag_updates: 300,
        opacity: args.iter().position(|a| a == "--opacity").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()),
        pictures: args.iter().position(|a| a == "--pictures").and_then(|i| args.get(i + 1)).cloned(),
        webgl: args.iter().any(|a| a == "--webgl"),
        palettes: args.iter().any(|a| a == "--palettes"),
        design_lines: args.iter().any(|a| a == "--design-lines"),
        builder: args.iter().any(|a| a == "--builder"),
        project: args.iter().any(|a| a == "--project"),
        measure: args.iter().any(|a| a == "--measure"),
        clicks: args.iter().any(|a| a == "--clicks"),
        string_edits: args.iter().any(|a| a == "--string-edits"),
        ramp: args.iter().any(|a| a == "--ramp"),
        ramp_start: args.iter().any(|a| a == "--ramp-start"),
        cut: args.iter().any(|a| a == "--cut"),
        select: args.iter().any(|a| a == "--select"),
        shell: args.iter().any(|a| a == "--shell"),
        section_guide: args.iter().any(|a| a == "--section-guide"),
        workflow: args.iter().any(|a| a == "--workflow"),
        dataflow: args.iter().position(|a| a == "--dataflow").and_then(|i| args.get(i + 1)).cloned(),
        case: args.iter().position(|a| a == "--case").and_then(|i| args.get(i + 1)).cloned(),
        fields: args.iter().position(|a| a == "--fields").and_then(|i| args.get(i + 1)).cloned(),
        library: args.iter().position(|a| a == "--library").and_then(|i| args.get(i + 1)).cloned(),
        formulas: args.iter().position(|a| a == "--formulas").and_then(|i| args.get(i + 1)).cloned(),
        ranges: args.iter().position(|a| a == "--ranges").and_then(|i| args.get(i + 1)).cloned(),
        analyse: args.iter().position(|a| a == "--analyse").and_then(|i| args.get(i + 1)).cloned(),
        checks: args.iter().position(|a| a == "--checks").and_then(|i| args.get(i + 1)).cloned(),
        washability: args.iter().position(|a| a == "--washability").and_then(|i| args.get(i + 1)).cloned(),
        plant: args.iter().position(|a| a == "--plant").and_then(|i| args.get(i + 1)).cloned(),
        take_in_again: args.iter().position(|a| a == "--take-in-again").and_then(|i| args.get(i + 1)).cloned(),
        csv_mapping: args.iter().position(|a| a == "--csv-mapping").and_then(|i| args.get(i + 1)).cloned(),
        path_pad: args.iter().position(|a| a == "--path-pad").and_then(|i| args.get(i + 1)).cloned(),
        blend: args.iter().any(|a| a == "--blend"),
        dumps: args.iter().any(|a| a == "--dumps"),
        colours: args.iter().any(|a| a == "--colours"),
        colours_on: args.iter().position(|a| a == "--colours-on").and_then(|i| args.get(i + 1)).cloned(),
        costs: args.iter().any(|a| a == "--costs"),
        hauls: args.iter().any(|a| a == "--hauls"),
        trucks: args.iter().any(|a| a == "--trucks"),
        rolling_ramps: args.iter().position(|a| a == "--rolling-ramps").map(|i| args.get(i + 1).filter(|a| a.starts_with("time:")).cloned().unwrap_or_default()),
        deadheads: args.iter().any(|a| a == "--deadheads"),
        compare: args.iter().position(|a| a == "--compare").and_then(|i| args.get(i + 1)).cloned(),
        cases: args.iter().any(|a| a == "--cases"),
        report_pictures: args.iter().position(|a| a == "--report-pictures").and_then(|i| args.get(i + 1)).cloned(),
        reports: args.iter().position(|a| a == "--reports").and_then(|i| args.get(i + 1)).cloned(),
        release_logic: args.iter().position(|a| a == "--release-logic").and_then(|i| args.get(i + 1)).cloned(),
        dependency_pad: args.iter().position(|a| a == "--dependency-pad").and_then(|i| args.get(i + 1)).cloned(),
        ready: args.iter().position(|a| a == "--ready").and_then(|i| args.get(i + 1)).cloned(),
        schedule: args.iter().position(|a| a == "--schedule").and_then(|i| args.get(i + 1)).cloned(),
        play: args.iter().position(|a| a == "--play").and_then(|i| args.get(i + 1)).cloned(),
        first_minute: args.iter().position(|a| a == "--first-minute").and_then(|i| args.get(i + 1)).cloned(),
        properties: args.iter().position(|a| a == "--properties").and_then(|i| args.get(i + 1)).cloned(),
        lod: args.iter().position(|a| a == "--lod").and_then(|i| args.get(i + 1)).cloned(),
    })
}

/// Saves one picture of the viewport, a PNG data URL, as `<name>.png` in the `--pictures` folder. Bench only,
/// and only there.
#[tauri::command]
pub fn write_picture(name: String, data_url: String) -> Result<String, String> {
    use base64::Engine;
    let folder = bench_config().and_then(|c| c.pictures).ok_or("not taking pictures")?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("'{name}' isn't a plain file name"));
    }
    let png = data_url.strip_prefix("data:image/png;base64,").ok_or("not a PNG data URL")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(png).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = Path::new(&folder).join(format!("{name}.png"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn write_results(text: String) -> Result<String, String> {
    let path = bench_config().ok_or("not in bench mode")?.results_path;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Whether closing, or starting or opening another project, would lose work: anything run, undone or redone since the
/// last save or open, or a run still going (app review brief, 17 Nov, item 1).
#[tauri::command]
pub async fn project_unsaved(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.app.lock().would_lose_work())
}

#[tauri::command]
pub fn exit_app(app: AppHandle) {
    app.exit(0);
}

fn stage(
    state: &State<'_, AppState>,
    buffer: Vec<u8>,
    name: String,
    kind: &'static str,
    triangles: usize,
    log: String,
    timings: Value,
) -> StagedMesh {
    let mut app = state.app.lock();
    let handle = app.handle();
    let bytes = buffer.len();
    app.staged.insert(handle, buffer);
    StagedMesh { handle, name, kind, triangles, bytes, log, timings }
}

fn take_staged(state: &State<'_, AppState>, handle: u32) -> Result<Vec<u8>, String> {
    state.app.lock().staged.remove(&handle).ok_or_else(|| "no staged mesh with that handle".into())
}

/// Runs CPU-heavy or blocking work off the async runtime threads.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::changes::changes;

    /// A fan of rays over a square hole in a flat surface (decision 0044): a press over the hole turns about the hole's
    /// nearest edge. The surface is RL 0 with a hole x, y in (-10, 10), the eye 100 m above (4, 0), so the east edge is
    /// nearest, and rays in rings of 8 landing 2, 7, 12 and 20 m out on the ground. Every ray of the 2 m ring falls in
    /// the hole; of the 7 m ring only the east one lands on the ground, at (11, 0): within 1e-9 m.
    #[test]
    fn a_fan_over_a_hole_turns_about_its_nearest_edge() {
        // Four rectangles round the hole, from -50 to 50.
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for [x0, y0, x1, y1] in [[-50.0, -50.0, 50.0, -10.0], [-50.0, 10.0, 50.0, 50.0], [-50.0, -10.0, -10.0, 10.0], [10.0, -10.0, 50.0, 10.0]] {
            let n = vertices.len() as u32;
            vertices.extend([[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]);
            triangles.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
        }
        let caster = SurfaceRayCaster::new(&TriMesh::new(vertices, triangles)).unwrap();
        let eye = [4.0, 0.0, 100.0];
        let ring = |r: f64| (0..8).map(|i| (i as f64) * std::f64::consts::TAU / 8.0).map(|a| [r * a.cos(), r * a.sin(), -eye[2]]).collect::<Vec<_>>();
        let rings = [ring(2.0), ring(7.0), ring(12.0), ring(20.0)];
        let (n, hit) = nearest_in_rings(&rings, |d| caster.cast(eye, d).map(|h| (distance_sq(eye, h), h))).expect("a hit in some ring");
        assert_eq!(n, 1, "the ring at 7 m reaches past the east edge; the ring at 2 m is all over the hole");
        assert!((hit[0] - 11.0).abs() < 1e-9 && hit[1].abs() < 1e-9 && hit[2].abs() < 1e-9, "{hit:?}");
        // All over the hole, nothing: the caller falls back to the last pivot.
        assert!(nearest_in_rings(&[ring(1.0), ring(3.0)], |d| caster.cast(eye, d).map(|h| (distance_sq(eye, h), h))).is_none());
    }

    /// Run all cases carried on after a pause (app review brief, 17 Nov, item 3): the case that paused from the step
    /// after the pause, then every case after it from step 1; with nothing to carry on from, every case from step 1.
    #[test]
    fn continue_after_a_pause_runs_the_cases_after_it() {
        let names = || vec!["Base".to_string(), "50m".to_string(), "60m".to_string()];
        let from = |case: &str, step| CasesFrom { case: case.into(), step };
        let run = |list: Vec<(String, usize)>| list.into_iter().map(|(n, s)| format!("{n}@{s}")).collect::<Vec<_>>();
        assert_eq!(run(cases_from(names(), None).unwrap()), ["Base@1", "50m@1", "60m@1"]);
        assert_eq!(run(cases_from(names(), Some(&from("Base", 15))).unwrap()), ["Base@15", "50m@1", "60m@1"]);
        assert_eq!(run(cases_from(names(), Some(&from("50m", 3))).unwrap()), ["50m@3", "60m@1"]);
        assert!(cases_from(names(), Some(&from("70m", 1))).is_err(), "a case the workflow hasn't");
    }

    /// A long run on a made-up project named by `ZD_SCALE_PROJECT` (the store bench's `store-scale.zdp`, made with
    /// `store_scale -- 43000 250`), as `run_command` does it: what a snap waits for while the run goes, and how soon a
    /// cancelled run stops (decision 0060). Counts and timings only.
    #[test]
    #[ignore]
    fn a_run_does_not_hold_the_view() {
        let Ok(path) = std::env::var("ZD_SCALE_PROJECT") else { return };
        let state = AppState::holding(AppInner::new(Session::open(&path).unwrap(), None));
        // The snap index over the layer of blocks, as build_snap_index leaves it.
        let (ids, rl, down_at) = {
            let mut app = state.app.lock();
            changes(&mut app, true);
            let t = Instant::now();
            for (tile, key) in app.solid_keys.clone() {
                let AppInner { session, tiles, .. } = &mut *app;
                let caster = SolidCaster::new(&tile_solids(session.project(), tiles, tile)).unwrap();
                app.solid_casters.insert(tile, (key, Arc::new(caster)));
            }
            println!("snap index: {} tiles in {:.0} ms", app.solid_casters.len(), t.elapsed().as_secs_f64() * 1e3);
            let first = bounds(app.session.project().objects().next().unwrap()).unwrap();
            let ids: Vec<ObjectId> = app.session.project().objects().map(|o| o.id).collect();
            let origin = app.origin().unwrap();
            let c = first.centre();
            (ids, (first.min[2] + first.max[2]) / 2.0, [c[0] - origin[0], c[1] - origin[1], first.max[2] + 100.0 - origin[2]])
        };
        let snap = |state: &AppState| {
            let t = Instant::now();
            let hit = snap_along(down_at, [0.0, 0.0, -1.0], None, None, state);
            (t.elapsed().as_secs_f64() * 1e3, hit.is_some())
        };
        let (idle_ms, hit) = snap(&state);
        println!("snap with no run going: {idle_ms:.2} ms, hit {hit}");

        let start = |state: &AppState| {
            let mut app = state.app.lock();
            app.idle().unwrap();
            let job = app.session.begin_run("solid.cut_by_surface", serde_json::json!({ "solids": ids, "rl": rl, "keep": "below", "layer": "cut" }));
            app.running = Some(Running { command: "solid.cut_by_surface".into(), started: Instant::now(), control: job.control() });
            job
        };
        let job = start(&state);
        let control = job.control();
        let t = Instant::now();
        let worker = std::thread::spawn(move || job.run());
        let mut waits = Vec::new();
        while !worker.is_finished() {
            let (ms, _) = snap(&state);
            waits.push(ms);
            assert!(state.app.lock().idle().is_err(), "a change waits while it runs");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let done = worker.join().unwrap();
        let run_ms = t.elapsed().as_secs_f64() * 1e3;
        let progress = control.progress();
        let t = Instant::now();
        let record = {
            let mut app = state.app.lock();
            app.running = None;
            let record = app.session.end_run(done).unwrap();
            changes(&mut app, false);
            record
        };
        let apply_ms = t.elapsed().as_secs_f64() * 1e3;
        waits.sort_by(f64::total_cmp);
        println!(
            "cut {} solids: {run_ms:.0} ms, {} made; applied and sent in {apply_ms:.0} ms; progress {} of {} {}",
            ids.len(),
            record.outputs.len(),
            progress.done,
            progress.total,
            progress.of
        );
        println!("snaps during it: {}, p50 {:.2} ms, max {:.2} ms", waits.len(), waits[waits.len() / 2], waits[waits.len() - 1]);

        // Again, cancelled a second in.
        state.app.lock().session.undo();
        let job = start(&state);
        let control = job.control();
        let worker = std::thread::spawn(move || job.run());
        std::thread::sleep(std::time::Duration::from_secs(1));
        let at = control.progress();
        let t = Instant::now();
        control.cancel();
        let done = worker.join().unwrap();
        let stop_ms = t.elapsed().as_secs_f64() * 1e3;
        let mut app = state.app.lock();
        app.running = None;
        let before = app.session.project().objects().count();
        let refused = app.session.end_run(done).unwrap_err();
        println!("cancelled at {} of {} {}: stopped in {stop_ms:.0} ms, {refused}", at.done, at.total, at.of);
        assert_eq!(app.session.project().objects().count(), before, "nothing applied");
    }
}
