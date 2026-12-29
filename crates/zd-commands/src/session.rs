use std::path::{Path, PathBuf};
use crate::result_as::{RESULT, make_anew, take_result};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zd_core::{AppliedChange, Body, Change, Colouring, Contours, Dataflow, LayerId, ObjectId, ObjectRef, Project, RunId, same_path};
use zd_io::{FolderLink, ProjectStore, SavedFile, Snapshot, ZdpStore};

use crate::builtin::{ModelLinks, SetupCache, check_solids_made, seam_links};
use crate::command::Inputs;
use crate::control::RunControl;
use crate::{Code, CommandError, Note, Registry};

/// A run that panicked, refused with what the panic said.
fn stopped_on_a_panic(command: &str, panic: &(dyn std::any::Any + Send)) -> CommandError {
    let said = panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no reason given".into());
    CommandError::Geometry(format!("{command} stopped on an error in the engine and changed nothing ({said}); please send the run log"))
}

/// The serialisable record of one run, successful or not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedRun")]
pub struct RunRecord {
    pub run: RunId,
    pub command: String,
    /// The parameters as the command read them (as given, if they could not be read).
    pub params: Value,
    /// Object revisions the command read.
    pub inputs: Vec<ObjectRef>,
    /// Revisions the run added.
    pub outputs: Vec<AppliedChange>,
    pub layers_created: Vec<String>,
    pub started_unix_ms: u64,
    pub duration_ms: f64,
    /// What the run reported, each line a note (decision 0059).
    pub notes: Vec<Note>,
    /// The notes' sentences, in order, as runs reported them before notes.
    pub messages: Vec<String>,
    pub status: RunStatus,
    /// The kind of refusal, when the run was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Code>,
}

/// A run as saved, by this build or one before notes, whose runs hold only `messages`: those read as info notes.
#[derive(Deserialize)]
struct SavedRun {
    run: RunId,
    command: String,
    params: Value,
    inputs: Vec<ObjectRef>,
    outputs: Vec<AppliedChange>,
    layers_created: Vec<String>,
    started_unix_ms: u64,
    duration_ms: f64,
    #[serde(default)]
    notes: Option<Vec<Note>>,
    #[serde(default)]
    messages: Vec<String>,
    status: RunStatus,
    #[serde(default)]
    refused: Option<Code>,
}

impl From<SavedRun> for RunRecord {
    fn from(r: SavedRun) -> Self {
        let notes = r.notes.unwrap_or_else(|| r.messages.iter().map(Note::info).collect());
        let messages = notes.iter().map(|n| n.text.clone()).collect();
        RunRecord {
            run: r.run,
            command: r.command,
            params: r.params,
            inputs: r.inputs,
            outputs: r.outputs,
            layers_created: r.layers_created,
            started_unix_ms: r.started_unix_ms,
            duration_ms: r.duration_ms,
            notes,
            messages,
            status: r.status,
            refused: r.refused,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Ok,
    Failed(String),
}

/// The run log: every run, undo, redo, save and open, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant, reason = "a log holds runs mostly, and few entries; boxing them buys nothing")]
pub enum LogEntry {
    Run(RunRecord),
    Undo { run: RunId, at_unix_ms: u64 },
    Redo { run: RunId, at_unix_ms: u64 },
    Saved { path: String, at_unix_ms: u64 },
    Opened { path: String, at_unix_ms: u64 },
    /// A workflow run (decision 0065): its steps' own runs are logged before it, each as a run.
    Workflow(crate::WorkflowRecord),
}

/// A project, the commands that can act on it, and the log of what they did.
pub struct Session {
    /// Shared with a run reading it off the session (decision 0060); changed in place once no run holds it.
    project: Arc<Project>,
    registry: Arc<Registry>,
    log: Vec<LogEntry>,
    /// The `.zdp` file this session last saved to or opened, shared with a save running off the session.
    store: Option<Arc<Mutex<ZdpStore>>>,
    /// How long the log was at the last save or open: a save with no new entry and nothing else changed writes nothing.
    saved_log_len: usize,
    /// What opening did beyond reading: grid folders found beside the project and relinked, or not found.
    open_notes: Vec<String>,
    /// What opening converted (Table model, decision 10): a line a table saved before, said on its own (Fields and levels
    /// in the app plan, decision 6).
    converted: Vec<String>,
    /// What checks of its schedules made, for the next to use where nothing they read has changed.
    setups: Arc<SetupCache>,
}

/// A save taken from a session in an instant, to write while the session carries on (decision 0058): the project as
/// it stood, the run log with this save in it, and the file to write.
pub struct SaveJob {
    store: Arc<Mutex<ZdpStore>>,
    snapshot: Snapshot,
    log: String,
    log_changed: bool,
    saved: LogEntry,
}

impl SaveJob {
    /// Encodes and writes the project file. Two saves of one file take turns.
    pub fn run(&self) -> Result<SavedFile, CommandError> {
        let mut store = self.store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        store.save(&self.snapshot, &self.log, self.log_changed).map_err(|e| CommandError::Store(e.to_string()))
    }
}

/// A run taken from a session in an instant (decision 0060): the project as it stood, shared and not copied, and the
/// command to run on it while the session carries on. The session's project stays as it was until [`Session::end_run`].
pub struct RunJob {
    registry: Arc<Registry>,
    project: Arc<Project>,
    generation: u64,
    control: Arc<RunControl>,
    clock: Instant,
    record: RunRecord,
    setups: Arc<SetupCache>,
}

/// What a run did, to hand to [`Session::end_run`]: its record so far and the changes it asks for. It holds nothing
/// of the project, so applying them copies nothing.
pub struct RunDone {
    record: RunRecord,
    made: Result<Vec<Change>, CommandError>,
    generation: u64,
    control: Arc<RunControl>,
    clock: Instant,
}

impl RunJob {
    /// How far the run has got, and how to cancel it, from another thread.
    pub fn control(&self) -> Arc<RunControl> {
        self.control.clone()
    }

    pub fn command(&self) -> &str {
        &self.record.command
    }

    /// The project as the run takes it, to check it before the run.
    pub(crate) fn project(&self) -> &Project {
        &self.project
    }

    pub(crate) fn params(&self) -> &Value {
        &self.record.params
    }

    /// Runs the command on the project as it was taken. A panic anywhere in it, the geometry included, refuses the run:
    /// commands only read the project, and nothing is applied until they're done (the review of 10 November).
    pub fn run(self) -> RunDone {
        let RunJob { registry, project, generation, control, clock, mut record, setups } = self;
        let made = (|| {
            let command = registry.get(&record.command).ok_or_else(|| CommandError::UnknownCommand(record.command.clone()))?;
            // A module the licence doesn't cover refuses the run before it reads anything (decision 0098).
            if let Some(module) = registry.module_of(&record.command).filter(|m| !crate::modules::is_on(*m)) {
                return Err(CommandError::NotLicensed { command: record.command.clone(), module });
            }
            let inputs = Inputs::new(&project, control.clone()).with_setups(setups);
            // In place or as new (decision 0091): the command reads its own parameters; `result` is the session's.
            let (own, result) = take_result(&record.params)?;
            let guarded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let (mut outcome, canonical) = command.run_json(&inputs, &own)?;
                if let Some(result) = result.as_ref().filter(|r| r.as_new) {
                    outcome.changes = make_anew(&project, result, std::mem::take(&mut outcome.changes), &mut outcome.notes)?;
                }
                let checked = check_solids_made(&mut outcome.changes, &mut outcome.notes);
                Ok((outcome, canonical, checked))
            }));
            record.inputs = inputs.into_read();
            let (outcome, mut canonical, checked) = guarded.unwrap_or_else(|panic| Err(stopped_on_a_panic(record.command.as_str(), panic.as_ref())))?;
            if let (Some(result), Some(object)) = (result, canonical.as_object_mut()) {
                object.insert(RESULT.into(), serde_json::to_value(result).map_err(|e| CommandError::BadParams(e.to_string()))?);
            }
            record.params = canonical;
            record.notes = outcome.notes;
            record.messages = record.notes.iter().map(|n| n.text.clone()).collect();
            checked?;
            Ok(outcome.changes)
        })();
        drop(project);
        RunDone { record, made, generation, control, clock }
    }
}

/// The path with `.` and `..` worked out by name, as `D:\pits\b\..\geology` is `D:\pits\geology`.
fn lexically_normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if matches!(out.components().next_back(), Some(std::path::Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Which object each of a run's changes is about, so a note on what the run made can name it once it has an id.
struct ChangedObjects {
    /// For each change: whether it's an object's, and the id it already names (none for one it creates).
    changes: Vec<(bool, Option<ObjectId>)>,
}

fn changed_objects(changes: &[Change]) -> ChangedObjects {
    ChangedObjects {
        changes: changes
            .iter()
            .map(|c| match c {
                Change::Create { .. } | Change::CreateAs { .. } => (true, None),
                Change::Revise { id, .. } | Change::Delete { id, .. } => (true, Some(*id)),
                _ => (false, None),
            })
            .collect(),
    }
}

impl ChangedObjects {
    /// Each change's object, taking the ids the project gave, in order, one an object's change.
    fn resolve(&self, applied: &[AppliedChange]) -> Vec<Option<ObjectId>> {
        let mut given = applied.iter();
        self.changes.iter().map(|&(object, id)| if object { given.next().map(|a| a.id).or(id) } else { None }).collect()
    }
}

/// Where a save goes: a `.zdproj` folder saves as a `.zdp` file beside it, of the same name.
fn zdp_path(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zdproj")) { path.with_extension("zdp") } else { path.to_path_buf() }
}

impl Session {
    pub fn new(registry: Registry) -> Self {
        Session { project: Arc::new(Project::new()), registry: Arc::new(registry), log: Vec::new(), store: None, saved_log_len: 0, open_notes: Vec::new(), converted: Vec::new(), setups: Arc::default() }
    }

    /// A new project with the engine's own commands.
    pub fn with_builtins() -> Self {
        Session::new(Registry::with_builtins())
    }

    /// Opens a `.zdp` project file, or a `<name>.zdproj/` folder saved before it, with the engine's own commands. The
    /// run log carries on from where it was saved; the undo history starts empty.
    pub fn open(path: impl AsRef<Path>) -> Result<Session, CommandError> {
        Session::open_with(Registry::with_builtins(), path)
    }

    pub fn open_with(registry: Registry, path: impl AsRef<Path>) -> Result<Session, CommandError> {
        let path = path.as_ref();
        let store_error = |e: zd_io::StoreError| CommandError::Store(e.to_string());
        let (project, run_log, links, store, converted) = if path.is_dir() {
            let opened = ProjectStore::open(path).map_err(store_error)?;
            (opened.project, opened.run_log, Vec::new(), None, opened.converted)
        } else {
            let (store, read) = ZdpStore::open(path).map_err(store_error)?;
            (read.project, read.run_log, read.links, Some(Arc::new(Mutex::new(store))), read.converted)
        };
        let mut log: Vec<LogEntry> = match run_log.as_deref().filter(|t| !t.is_empty()) {
            Some(text) => serde_json::from_str(text).map_err(|e| CommandError::Store(format!("run log: {e}")))?,
            None => Vec::new(),
        };
        let names = crate::gone::names_of_the_gone(&project, &log);
        let project = project.with_gone_names(names);
        log.push(LogEntry::Opened { path: path.display().to_string(), at_unix_ms: now_ms() });
        // An old folder hasn't been saved as a file yet; a file just read has nothing new to save.
        let saved_log_len = if store.is_some() { log.len() } else { 0 };
        let mut session = Session { project: Arc::new(project), registry: Arc::new(registry), log, store, saved_log_len, open_notes: Vec::new(), converted, setups: Arc::default() };
        session.relink_beside(&links, path);
        session.rename_older_fields();
        session.own_older_recipes();
        session.own_older_schedule_parts();
        session.bring_up_schedule_results();
        session.bring_up_schedule_paths();
        session.make_older_ranges();
        session.hide_off_legend();
        // Tables made before 0110 still follow a design layer (0114, decision 6): said, for Take its blocks in.
        let following = crate::builtin::tables_following_a_layer(&session.project);
        if !following.is_empty() {
            session.open_notes.push(format!(
                "{} table{} still follow{} a design layer, so a redesign changes {}: {}. Take its blocks in, in each one's Setup, puts it onto a layer of its own",
                following.len(),
                if following.len() == 1 { "" } else { "s" },
                if following.len() == 1 { "s" } else { "" },
                if following.len() == 1 { "it" } else { "them" },
                following.join(", ")
            ));
        }
        Ok(session)
    }

    /// A table's filters kept before ranges (decision 0113, point 8) made its ranges as the project opens, by a
    /// `table.make_ranges` run each, logged and undone like any other, and said with what opening converted.
    fn make_older_ranges(&mut self) {
        let tables: Vec<(ObjectId, String)> = self
            .project
            .objects()
            .filter_map(|o| match &o.body {
                Body::Table(t) if crate::builtin::has_old_filters(t) => Some((o.id, o.name.clone())),
                _ => None,
            })
            .collect();
        for (id, name) in tables {
            match self.run("table.make_ranges", serde_json::json!({ "table": id })) {
                Ok(record) => {
                    let said = record.notes.first().map(|n| n.text.clone()).unwrap_or_default();
                    let said = said.strip_prefix(&format!("{name}: ")).unwrap_or(&said).to_string();
                    self.converted.push(format!("{name}: {said}, as the project opened; save to keep it"));
                }
                Err(e) => self.converted.push(format!("{name}: its filters as ranges as the project opened, not done: {e}")),
            }
        }
    }

    /// Dataflows saved with a field's old name (`builtin::RENAMED_FIELDS`) renamed as the project opens, each by a
    /// `dataflow.save` run, logged and undone like any other, and said in the open notes. Reserves tables already
    /// written keep their columns as written: they're results.
    fn rename_older_fields(&mut self) {
        let older: Vec<(ObjectId, String, Dataflow, Vec<String>)> = self
            .project
            .objects()
            .filter_map(|o| match &o.body {
                Body::Dataflow(d) => crate::builtin::renamed_from_older(d).map(|(renamed, said)| (o.id, o.name.clone(), renamed, said)),
                _ => None,
            })
            .collect();
        for (id, name, content, said) in older {
            let params = serde_json::json!({ "dataflow": id, "name": name, "content": content });
            match self.run("dataflow.save", params) {
                Ok(_) => self.open_notes.push(format!("{name}: a field renamed as the project opened ({}); save to keep it", said.join(", "))),
                Err(e) => self.open_notes.push(format!("{name}: a field to rename as the project opened ({}), not done: {e}", said.join(", "))),
            }
        }
    }

    /// A table that runs on a dataflow or parameter table it doesn't own gets its own (the Build Plan's "Recipe and
    /// library plan", decision 2), by a `table.own_recipe` run, logged and undone like any other. A shared object no
    /// table names any more is kept in the project's library (decision 3, b). Each is said with what opening converted.
    fn own_older_recipes(&mut self) {
        use zd_core::recipe::{in_library, owner_of, recipe_of, users};
        let named = users(&self.project);
        let before: std::collections::BTreeSet<ObjectId> = named.keys().copied().collect();
        let shared: Vec<ObjectId> = named.iter().filter(|(_, by)| by.len() > 1).map(|(id, _)| *id).collect();
        let tables: Vec<(ObjectId, String)> = self
            .project
            .objects()
            .filter_map(|o| match &o.body {
                Body::Table(t) if t.has_setup() => {
                    let refs = recipe_of(&self.project, t);
                    let mine = |id: ObjectId| self.project.object(id).is_none_or(|x| owner_of(&x.attributes) == Some(o.id));
                    (!refs.all().all(mine)).then(|| (o.id, o.name.clone()))
                }
                _ => None,
            })
            .collect();
        for (id, name) in tables {
            match self.run("table.own_recipe", serde_json::json!({ "table": id, "shared": shared })) {
                Ok(record) => {
                    let said = record.notes.first().map(|n| n.text.clone()).unwrap_or_default();
                    let said = said.strip_prefix(&format!("{name}: ")).unwrap_or(&said).to_string();
                    self.converted.push(format!("{name}: {said}, as the project opened; save to keep it"));
                }
                Err(e) => self.converted.push(format!("{name}: its own recipe as the project opened, not done: {e}")),
            }
        }
        let now = users(&self.project);
        let left: Vec<(ObjectId, String)> = before
            .into_iter()
            .filter(|id| !now.contains_key(id))
            .filter_map(|id| self.project.object(id).filter(|o| owner_of(&o.attributes).is_none() && !in_library(&o.attributes)).map(|o| (id, o.name.clone())))
            .collect();
        if !left.is_empty() {
            let cells: Vec<serde_json::Value> = left.iter().map(|(id, _)| serde_json::json!({ "object": id, "attribute": zd_core::recipe::IN_LIBRARY, "value": "yes" })).collect();
            let names: Vec<&str> = left.iter().map(|(_, n)| n.as_str()).collect();
            match self.run("object.set_attributes", serde_json::json!({ "cells": cells })) {
                Ok(_) => self.converted.push(format!("{} shared dataflows and parameter tables kept in the project's library: {}", left.len(), names.join(", "))),
                Err(e) => self.converted.push(format!("the shared dataflows and parameter tables ({}) weren't marked as the library's: {e}", names.join(", "))),
            }
        }
    }

    /// A schedule made before scenarios owned their parts (decision 0130, decision 12) is brought to owning them as the
    /// project opens, in the project's order, by a `schedule.own_parts` run each, logged and undone like any other: its
    /// setup tables and results its own, a setup table two schedules shared copied for the later one. Each is said with
    /// what opening converted.
    fn own_older_schedule_parts(&mut self) {
        let schedules: Vec<(ObjectId, String)> = self
            .project
            .objects()
            .filter(|o| matches!(o.body, Body::Schedule(_)))
            .map(|o| (o.id, o.name.clone()))
            .collect();
        for (id, name) in schedules {
            if !crate::builtin::owns_too_little(&self.project, id) {
                continue;
            }
            match self.run("schedule.own_parts", serde_json::json!({ "schedule": id })) {
                Ok(record) => {
                    let said = record.notes.first().map(|n| n.text.clone()).unwrap_or_default();
                    let said = said.strip_prefix(&format!("{name}: ")).unwrap_or(&said).to_string();
                    self.converted.push(format!("{name}: {said}, as the project opened (scenarios own their parts, 0130); save to keep it"));
                }
                Err(e) => self.converted.push(format!("{name}: its parts its own as the project opened, not done: {e}")),
            }
        }
    }

    /// Brings each schedule run before 0130, S3 up to one output (decision 12): its event log its output, the tables
    /// beside it removed, by a `schedule.bring_up_results` run, logged and undone like any other.
    fn bring_up_schedule_results(&mut self) {
        let schedules: Vec<(ObjectId, String)> = self.project.objects().filter(|o| matches!(o.body, Body::Schedule(_))).map(|o| (o.id, o.name.clone())).collect();
        for (id, name) in schedules {
            if !crate::builtin::results_older(&self.project, id) {
                continue;
            }
            match self.run("schedule.bring_up_results", serde_json::json!({ "schedule": id })) {
                Ok(record) => {
                    let said = record.notes.first().map(|n| n.text.clone()).unwrap_or_default();
                    let said = said.strip_prefix(&format!("{name}: ")).unwrap_or(&said).to_string();
                    self.converted.push(format!("{name}: {said}, as the project opened (one output a scenario, 0130); save to keep it"));
                }
                Err(e) => self.converted.push(format!("{name}: its results brought up to one output as the project opened, not done: {e}")),
            }
        }
    }

    /// Gives each schedule made before equipment paths (0130 S5) its Paths part as the project opens: its rates'
    /// priorities made path lines, or an empty Paths table where they were all one, the priority column taken off the
    /// rates, by a `schedule.paths_from_rates` run, logged and undone like any other.
    fn bring_up_schedule_paths(&mut self) {
        let schedules: Vec<(ObjectId, String)> = self.project.objects().filter(|o| matches!(o.body, Body::Schedule(_))).map(|o| (o.id, o.name.clone())).collect();
        for (id, name) in schedules {
            if !crate::builtin::paths_older(&self.project, id) {
                continue;
            }
            match self.run("schedule.paths_from_rates", serde_json::json!({ "schedule": id })) {
                Ok(record) => {
                    let said = record.notes.first().map(|n| n.text.clone()).unwrap_or_default();
                    let said = said.strip_prefix(&format!("{name}: ")).unwrap_or(&said).to_string();
                    self.converted.push(format!("{name}: {said}, as the project opened (equipment paths, 0130); save to keep it"));
                }
                Err(e) => self.converted.push(format!("{name}: its paths made from its rates as the project opened, not done: {e}")),
            }
        }
    }

    /// Tries both of each grid folder's locations (decision 0058, stage 4): where a seam model reads from a folder
    /// that isn't there, but is found where it was relative to the project file, the model is relinked to it by a
    /// `seam.relink` run, logged and undone like any other. A folder found neither way is left for the user to relink.
    fn relink_beside(&mut self, links: &[FolderLink], file: &Path) {
        let Some(base) = std::path::absolute(file).ok().and_then(|f| f.parent().map(Path::to_path_buf)) else { return };
        for link in links {
            let was = Path::new(&link.folder);
            let reads_it = |project: &Project| match project.object(link.object).map(|o| &o.body) {
                Some(Body::SeamModel(model)) => model.folders().iter().any(|f| same_path(Path::new(f), was)),
                _ => false,
            };
            if was.is_dir() || !reads_it(&self.project) {
                continue;
            }
            let name = self.project.object(link.object).map(|o| o.name.clone()).unwrap_or_default();
            let Some(found) = link.from_project.as_ref().map(|rel| lexically_normal(&base.join(rel))).filter(|f| f.is_dir() && !same_path(f, was)) else {
                self.open_notes.push(format!("{name}: its grids aren't in {}, nor where they were beside the project", link.folder));
                continue;
            };
            let params = serde_json::json!({ "from": link.folder, "to": found.to_string_lossy(), "models": [link.object] });
            match self.run("seam.relink", params) {
                Ok(_) => self.open_notes.push(format!("{name}: its grids aren't in {}; found beside the project in {} and relinked", link.folder, found.display())),
                Err(e) => self.open_notes.push(format!("{name}: its grids aren't in {}; {} beside the project was tried: {e}", link.folder, found.display())),
            }
        }
    }

    /// What opening did beyond reading: seam models relinked to grid folders found beside the project, and folders
    /// found neither where they were nor beside it.
    pub fn open_notes(&self) -> &[String] {
        &self.open_notes
    }

    /// What opening converted: a line a table saved before this build (Table model, decision 10), counts and field names.
    pub fn converted(&self) -> &[String] {
        &self.converted
    }

    /// Every seam model's grid files checked where they are now: missing, or changed since the model was built.
    pub fn links(&self) -> Vec<ModelLinks> {
        seam_links(&self.project)
    }

    /// Saves the project and its run log as a `.zdp` file (a `.zdproj` path saves as a `.zdp` beside it). Saving
    /// again re-encodes only what changed, and writes nothing when nothing has.
    pub fn save(&mut self, path: impl AsRef<Path>) -> Result<SavedFile, CommandError> {
        let job = self.begin_save(path)?;
        let result = job.run();
        self.end_save(job, result)
    }

    /// Takes a save in an instant: run it with [`SaveJob::run`] while the session carries on, then hand its result
    /// to [`Session::end_save`].
    pub fn begin_save(&mut self, path: impl AsRef<Path>) -> Result<SaveJob, CommandError> {
        let path = zdp_path(path.as_ref());
        let same = self.store.as_ref().is_some_and(|s| s.lock().unwrap_or_else(|p| p.into_inner()).path() == path);
        if !same {
            self.store = Some(Arc::new(Mutex::new(ZdpStore::create(&path))));
        }
        let saved = LogEntry::Saved { path: path.display().to_string(), at_unix_ms: now_ms() };
        let mut log = self.log.clone();
        log.push(saved.clone());
        Ok(SaveJob {
            store: self.store.clone().expect("store set above"),
            snapshot: Snapshot::of(&self.project),
            log: serde_json::to_string(&log).map_err(|e| CommandError::Store(e.to_string()))?,
            log_changed: self.log.len() != self.saved_log_len,
            saved,
        })
    }

    /// Records a save once it has run: the log notes it, unless nothing was written.
    pub fn end_save(&mut self, job: SaveJob, result: Result<SavedFile, CommandError>) -> Result<SavedFile, CommandError> {
        let saved = result?;
        if !saved.unchanged {
            self.log.push(job.saved);
            self.saved_log_len = self.log.len();
        }
        Ok(saved)
    }

    /// The file this session last saved to or opened, if any.
    pub fn file(&self) -> Option<PathBuf> {
        self.store.as_ref().map(|s| s.lock().unwrap_or_else(|p| p.into_inner()).path().to_path_buf())
    }

    /// Whether anything has been run, undone or redone since the last save or open, so closing would lose it. Display
    /// state alone (shown, hidden, looks) doesn't count: it isn't work.
    pub fn has_unsaved_work(&self) -> bool {
        self.log.len() != self.saved_log_len
    }

    /// Lets go of the project file: its lock note is removed once no save of it is still running. The session keeps
    /// its project but no longer knows its file; for when the app closes or moves to another project.
    pub fn release_file(&mut self) {
        self.store = None;
    }

    /// Who else has this session's file open, when someone does: a save to it is refused.
    pub fn locked_by(&self) -> Option<String> {
        self.store.as_ref()?.lock().unwrap_or_else(|p| p.into_inner()).locked_by().map(|l| l.describe())
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// The project as it is now, for a long read that goes on while the session is used. A change made meanwhile is made to
    /// a copy, so the read still ends on what it started from.
    pub fn shared(&self) -> Arc<Project> {
        self.project.clone()
    }

    /// What's kept of its schedules' checks, for the views of them.
    pub fn setups(&self) -> &SetupCache {
        &self.setups
    }

    /// The same to hold while the session is let go: long work on [`Session::shared`]'s project.
    pub fn shared_setups(&self) -> Arc<SetupCache> {
        self.setups.clone()
    }

    /// The project as it stands, shared and not copied, to read off the session while it carries on (decision 0060).
    pub fn shared_project(&self) -> Arc<Project> {
        self.project.clone()
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn log(&self) -> &[LogEntry] {
        &self.log
    }

    /// Display state only: not a command, not undone.
    pub fn set_layer_visible(&mut self, layer: LayerId, visible: bool) -> bool {
        Arc::make_mut(&mut self.project).set_layer_visible(layer, visible)
    }

    /// See [`Project::show_side`]. Display state only: not a command, not undone.
    pub fn show_side(&mut self, side: &str) -> bool {
        Arc::make_mut(&mut self.project).show_side(side)
    }

    /// See [`Project::set_objects_visible`].
    pub fn set_objects_visible(&mut self, objects: &[ObjectId], visible: bool) -> usize {
        Arc::make_mut(&mut self.project).set_objects_visible(objects, visible)
    }

    /// See [`Project::set_looks`]. Display state only: not a command, not undone.
    pub fn set_looks(&mut self, objects: &[ObjectId], colouring: Option<Colouring>, opacity: Option<f64>) -> usize {
        Arc::make_mut(&mut self.project).set_looks(objects, colouring, opacity)
    }

    /// See [`Project::set_layer_opacity`]. Display state only.
    pub fn set_layer_opacity(&mut self, layer: LayerId, opacity: f64) -> bool {
        Arc::make_mut(&mut self.project).set_layer_opacity(layer, opacity)
    }

    /// See [`Project::set_layer_filter`]. Display state only: not a command, not undone.
    pub fn set_layer_filter(&mut self, layer: LayerId, when: std::collections::BTreeMap<String, String>) -> bool {
        Arc::make_mut(&mut self.project).set_layer_filter(layer, when)
    }

    /// See [`Project::set_reserves_filter`]. Display state only: not a command, not undone.
    pub fn set_reserves_filter(&mut self, filter: Option<zd_core::ReservesFilter>) -> bool {
        Arc::make_mut(&mut self.project).set_reserves_filter(filter)
    }

    /// See [`Project::set_field_sets`]. Display state only: not a command, not undone.
    pub fn set_field_sets(&mut self, sets: Vec<zd_core::FieldSet>) -> Result<bool, String> {
        Arc::make_mut(&mut self.project).set_field_sets(sets)
    }

    /// See [`Project::set_colouring`]. Display state only: not a command, not undone.
    pub fn set_colouring(&mut self, rules: Vec<zd_core::ColourRule>) -> Result<bool, String> {
        let changed = Arc::make_mut(&mut self.project).set_colouring(rules)?;
        self.hide_off_legend();
        Ok(changed)
    }

    /// See [`Project::set_legend`]. Display state only: not a command, not undone.
    pub fn set_legend(&mut self, legend: zd_core::FieldLegend) -> Result<bool, String> {
        let changed = Arc::make_mut(&mut self.project).set_legend(legend)?;
        self.hide_off_legend();
        Ok(changed)
    }

    /// See [`Project::set_hidden_rows`]. Display state only: not a command, not undone.
    pub fn set_hidden_rows(&mut self, rows: Vec<zd_core::HiddenRow>) -> bool {
        let changed = Arc::make_mut(&mut self.project).set_hidden_rows(rows);
        self.hide_off_legend();
        changed
    }

    /// See [`Project::set_colour_looks`]. Display state only: not a command, not undone.
    pub fn set_colour_looks(&mut self, looks: Vec<zd_core::ColourLook>) -> Result<bool, String> {
        Arc::make_mut(&mut self.project).set_colour_looks(looks)
    }

    /// See [`Project::show_colour_look`]. Display state only: not a command, not undone.
    pub fn show_colour_look(&mut self, name: &str) -> Result<bool, String> {
        let changed = Arc::make_mut(&mut self.project).show_colour_look(name)?;
        self.hide_off_legend();
        Ok(changed)
    }

    /// Every solid's colour and the legends, as the project stands (decision 0140). A word met for the first time keeps the
    /// colour it's given here, saved with the project.
    pub fn solid_colours(&mut self) -> crate::builtin::SolidColours {
        let worked = crate::builtin::solid_colours(&self.setups, &self.project);
        self.settle_colours(&worked);
        worked
    }

    /// The colours names have on their fields' legends, a list an ask: a run's diggers, a Gantt's strips. One met for the first
    /// time keeps the colour it's given here, as [`Session::solid_colours`] does.
    pub fn name_colours(&mut self, asked: &[crate::builtin::NamesAsked]) -> Vec<Vec<zd_core::Rgb>> {
        let (each, settled) = crate::builtin::name_colours(&self.project.display().colours, asked);
        self.settle_words(&settled);
        each
    }

    /// What [`Session::solid_colours`] keeps, where they were worked out off the session.
    pub fn settle_colours(&mut self, worked: &crate::builtin::SolidColours) {
        self.settle_words(&worked.settled);
    }

    /// Keeps the colours words were given where they were worked out off the session: a report's, a look's.
    pub fn settle_words(&mut self, settled: &crate::builtin::Settled) {
        for (field, words) in settled {
            let mut legend = self.project.display().colours.legend(field).cloned().unwrap_or_else(|| zd_core::FieldLegend::new(field));
            let new: Vec<_> = words.iter().filter(|(w, _)| legend.word(w).is_none()).cloned().collect();
            legend.words.extend(new);
            // It was a legend already, or only words: nothing to refuse.
            let _ = Arc::make_mut(&mut self.project).set_legend(legend);
        }
    }

    /// Works out again which solids are on the legends' hidden rows: after a change to the colours, or to the project they're
    /// read from. Nothing is read where no row is hidden.
    fn hide_off_legend(&mut self) {
        let off = if self.project.display().colours.hidden.is_empty() {
            Default::default()
        } else {
            crate::builtin::solids_on_hidden_rows(&crate::builtin::solid_colours(&self.setups, &self.project))
        };
        if off != *self.project.off_legend().as_ref() {
            Arc::make_mut(&mut self.project).set_off_legend(off);
        }
    }

    /// See [`Project::set_table_tabs`]. Display state only.
    pub fn set_table_tabs(&mut self, tabs: Option<serde_json::Value>) -> bool {
        Arc::make_mut(&mut self.project).set_table_tabs(tabs)
    }

    /// See [`Project::set_contours`]. Display state only.
    pub fn set_contours(&mut self, contours: Contours) -> bool {
        Arc::make_mut(&mut self.project).set_contours(contours)
    }

    /// Runs a command by name with JSON parameters. Its changes apply together or not at all, and
    /// the run is logged either way; a failure comes back as the error and as a failed record.
    pub fn run(&mut self, command: &str, params: Value) -> Result<RunRecord, CommandError> {
        let done = self.begin_run(command, params).run();
        self.end_run(done)
    }

    /// Takes a run in an instant (decision 0060): run it with [`RunJob::run`] while the session carries on, watching and
    /// cancelling it through [`RunJob::control`], then hand what it did to [`Session::end_run`].
    pub fn begin_run(&self, command: &str, params: Value) -> RunJob {
        RunJob {
            setups: self.setups.clone(),
            registry: self.registry.clone(),
            project: self.project.clone(),
            generation: self.project.generation(),
            control: Arc::new(RunControl::new()),
            clock: Instant::now(),
            record: RunRecord {
                run: RunId::new(),
                command: command.to_string(),
                params,
                inputs: Vec::new(),
                outputs: Vec::new(),
                layers_created: Vec::new(),
                started_unix_ms: now_ms(),
                duration_ms: 0.0,
                notes: Vec::new(),
                messages: Vec::new(),
                status: RunStatus::Ok,
                refused: None,
            },
        }
    }

    /// Applies what a run made, if it wasn't cancelled and the project hasn't changed since it was taken, and logs the
    /// run either way.
    pub fn end_run(&mut self, done: RunDone) -> Result<RunRecord, CommandError> {
        self.end_run_with(done, |_, _, _| {})
    }

    /// [`Session::end_run`], with what the run asks for reworked against the project before it's applied: a workflow
    /// step makes again what it made last time as the next revisions of the same objects (decision 0065).
    pub(crate) fn end_run_with(&mut self, done: RunDone, rework: impl FnOnce(&Project, &mut Vec<Change>, &mut Vec<Note>)) -> Result<RunRecord, CommandError> {
        let RunDone { mut record, made, generation, control, clock } = done;
        let result = made.and_then(|mut made| {
            if control.is_cancelled() {
                return Err(CommandError::Cancelled);
            }
            if self.project.generation() != generation {
                return Err(CommandError::Changed);
            }
            rework(&self.project, &mut made, &mut record.notes);
            record.messages = record.notes.iter().map(|n| n.text.clone()).collect();
            self.apply(record.run, made, &mut record)
        });
        let result = result.map_err(|e| self.name_the_gone(e));
        record.duration_ms = clock.elapsed().as_secs_f64() * 1e3;
        if let Err(e) = &result {
            record.status = RunStatus::Failed(e.to_string());
            record.refused = Some(e.code());
        }
        self.log.push(LogEntry::Run(record.clone()));
        result.map(|()| record)
    }

    fn apply(&mut self, run: RunId, changes: Vec<Change>, record: &mut RunRecord) -> Result<(), CommandError> {
        let ids = changed_objects(&changes);
        let applied = Arc::make_mut(&mut self.project).apply(run, changes)?;
        let made = ids.resolve(&applied.changes);
        for note in &mut record.notes {
            if let Some(index) = note.made.take() {
                note.object = made.get(index).copied().flatten();
            }
        }
        record.outputs = applied.changes;
        record.layers_created = applied.layers_created.into_iter().map(|l| l.name).collect();
        self.hide_off_legend();
        Ok(())
    }

    /// How many runs undo can take off now.
    pub fn undo_steps(&self) -> usize {
        self.project.undo_steps()
    }

    /// Makes the runs applied since undo could take off `since` of them one undo step, under `run`.
    pub fn join_undo(&mut self, since: usize, run: RunId) -> usize {
        Arc::make_mut(&mut self.project).join_since(since, run)
    }

    /// Logs a workflow run once its steps are done.
    pub(crate) fn log_workflow(&mut self, record: crate::WorkflowRecord) {
        self.log.push(LogEntry::Workflow(record));
    }

    /// Takes the last run off the project; returns its id.
    pub fn undo(&mut self) -> Option<RunId> {
        let run = Arc::make_mut(&mut self.project).undo()?;
        self.hide_off_legend();
        self.log.push(LogEntry::Undo { run, at_unix_ms: now_ms() });
        Some(run)
    }

    /// Puts the last undone run back; returns its id.
    pub fn redo(&mut self) -> Option<RunId> {
        let run = Arc::make_mut(&mut self.project).redo()?;
        self.hide_off_legend();
        self.log.push(LogEntry::Redo { run, at_unix_ms: now_ms() });
        Some(run)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
