//! Python bindings for the Zovlyn Pit Design Engine (decision 0012): `import zd`.
//!
//! A thin layer over [`zd_commands::Session`]: open or start a project, list its objects, run any
//! command by name, read the run log, undo, redo and save. Values cross as plain Python dicts and
//! lists, converted through JSON (Python's `json` module on one side, `serde_json` on the other), so
//! coordinates keep every bit: both sides write the shortest text that reads back to the same f64.
//!
//! ```python
//! import zd
//! s = zd.open("pit.zdp")
//! for o in s.objects(kind="solid"):
//!     print(o["name"], s.object(o["id"])["volume"])
//! record = s.run("surface.import", path="topo.00t", layer="topo")
//! print(s.log()[-1]["messages"])
//! ```

use std::path::PathBuf;

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use serde_json::{Value, json};
use zd_commands::Session;
use zd_core::{Body, Object, ObjectId, Project};

create_exception!(zd, Error, PyException, "Something the engine refused or could not do.");
create_exception!(zd, CommandError, Error, "A command was refused or failed. The failed run is in the run log.");
create_exception!(zd, ProjectError, Error, "A project could not be opened or saved.");

/// A project, the engine's commands, and the log of what they did.
#[pyclass(module = "zd", name = "Session")]
struct PySession {
    inner: Session,
    /// Each reserves table's case kept at a step (Reserves case plan, decision 9), by table.
    steps: std::collections::HashMap<ObjectId, zd_commands::builtin::CaseAtStep>,
}

#[pymethods]
impl PySession {
    /// A new, empty project.
    #[new]
    fn new() -> Self {
        PySession { inner: Session::with_builtins(), steps: Default::default() }
    }

    /// Opens a `.zdp` project file, or an older `<name>.zdproj` folder. The run log carries on from where it was saved.
    #[staticmethod]
    fn open(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        let inner = py.detach(|| Session::open(&path)).map_err(|e| ProjectError::new_err(format!("{}: {e}", path.display())))?;
        Ok(PySession { inner, steps: Default::default() })
    }

    /// Saves to a `.zdp` project file (a `.zdproj` path saves as a `.zdp` beside it); saving again re-encodes only what
    /// changed. Returns what the save wrote.
    fn save(&mut self, py: Python<'_>, path: PathBuf) -> PyResult<Py<PyAny>> {
        let report = py.detach(|| self.inner.save(&path)).map_err(|e| ProjectError::new_err(format!("{}: {e}", path.display())))?;
        to_py(
            py,
            &json!({
                "path": report.path.display().to_string(),
                "unchanged": report.unchanged,
                "entries": report.entries,
                "encoded": report.encoded,
                "bytes": report.bytes,
                "ms": report.ms,
            }),
        )
    }

    /// The live objects, optionally of one kind (`string`, `surface`, `solid`, `grid`,
    /// `seam_model`) or on one layer: each a dict of id, name, layer, kind, revision and attributes.
    #[pyo3(signature = (kind=None, layer=None))]
    fn objects(&self, py: Python<'_>, kind: Option<&str>, layer: Option<&str>) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let listed: Vec<Value> = project
            .objects()
            .map(|o| summary(project, o))
            .filter(|v| kind.is_none_or(|k| v["kind"] == k) && layer.is_none_or(|l| v["layer"] == l))
            .collect();
        to_py(py, &Value::Array(listed))
    }

    /// One object with its measurements: a string's points, lengths and area; a surface's counts,
    /// area, validity flags and crossing check; a solid's too, with its volume; a grid's lattice; a
    /// seam model's horizons and issues. `bounds` is the lowest and highest corner of its geometry.
    fn object(&self, py: Python<'_>, id: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let object = project.object(object_id(id)?).ok_or_else(|| PyValueError::new_err(format!("no live object {id}")))?;
        let mut value = summary(project, object);
        if let (Value::Object(fields), Value::Object(measured)) = (&mut value, measures(&object.body)) {
            fields.extend(measured);
            fields.insert("bounds".into(), json!(bounds(&object.body)));
        }
        to_py(py, &value)
    }

    /// A surface's or solid's mesh: `vertices` as `[x, y, z]` and `triangles` as vertex numbers from
    /// 0, counter-clockwise about the outward normal.
    fn mesh(&self, py: Python<'_>, id: &str) -> PyResult<Py<PyAny>> {
        let object = self.inner.project().object(object_id(id)?).ok_or_else(|| PyValueError::new_err(format!("no live object {id}")))?;
        let mesh = match &object.body {
            Body::Surface(s) => s.mesh(),
            Body::Solid(s) => s.mesh(),
            other => return Err(PyValueError::new_err(format!("'{}' is a {:?}, not a surface or solid", object.name, other.kind()))),
        };
        to_py(py, &json!({ "vertices": mesh.vertices, "triangles": mesh.triangles }))
    }

    /// The layers: id, name, colour and whether shown.
    fn layers(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        to_py(py, &json!(self.inner.project().layers()))
    }

    /// Runs a command by name, its parameters given as a dict, as keywords, or both (keywords win;
    /// a dict also takes names Python reserves, such as `from`). Returns the run record. A refused
    /// or failed run raises `zd.CommandError` and is logged all the same. Other Python threads run
    /// while the command does.
    #[pyo3(signature = (command, params=None, **keywords))]
    fn run(&mut self, py: Python<'_>, command: &str, params: Option<&Bound<'_, PyDict>>, keywords: Option<&Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let merged = PyDict::new(py);
        for given in [params, keywords].into_iter().flatten() {
            merged.update(given.as_mapping())?;
        }
        let value = from_py(merged.as_any())?;
        let command = command.to_string();
        let record = py.detach(|| self.inner.run(&command, value)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(record))
    }

    /// Captures runs from the run log as a new workflow (decision 0065), each run a step and each object id it was given
    /// a rule that finds the same objects again. `runs` are run ids from `log()`, still applied (not refused, not
    /// undone). Returns the `workflow.save` run record; the workflow is its output.
    fn capture_workflow(&mut self, py: Python<'_>, name: &str, runs: Vec<String>) -> PyResult<Py<PyAny>> {
        let runs = runs
            .iter()
            .map(|r| serde_json::from_value(Value::String(r.clone())).map_err(|_| PyValueError::new_err(format!("'{r}' is not a run id"))))
            .collect::<PyResult<Vec<zd_core::RunId>>>()?;
        let record = py.detach(|| self.inner.capture_workflow(name, &runs)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(record))
    }

    /// Runs a workflow from step `from_step` (from 1) to its end, a pause or the first refusal, as one undo step. What
    /// each step made last time is made again as the next revisions of the same objects. Returns the workflow run's
    /// record: `status` is `finished`, `paused` or `refused`, with `at` the step it stopped at, and `steps` says what
    /// each step did. A refusal is in the record, not raised.
    /// `case` runs one of the workflow's cases (decision 0066), on its own layers; Base if left out.
    #[pyo3(signature = (workflow, from_step=1, case=None))]
    fn run_workflow(&mut self, py: Python<'_>, workflow: &str, from_step: usize, case: Option<&str>) -> PyResult<Py<PyAny>> {
        let id = object_id(workflow)?;
        let case = case.unwrap_or(zd_core::BASE_CASE).to_string();
        let record = py.detach(|| self.inner.run_case(id, from_step, &case)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(record))
    }

    /// Runs every case of a workflow from its first step, Base first, as one undo step (decision 0066); a pause or a
    /// refusal stops it at that case. Returns each case's run record.
    fn run_all_cases(&mut self, py: Python<'_>, workflow: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(workflow)?;
        let records = py.detach(|| self.inner.run_all_cases(id)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(records))
    }

    /// The workflow report's figures (decision 0068): every case from its latest run, its blocks by seam and material,
    /// what was left out and the reconciliation to the pit, the steps and the inputs. `utc_offset_minutes` dates it in
    /// local time (`time.localtime().tm_gmtoff // 60`); UTC if left out.
    /// Saves a starter parameter table and a dataflow reading it from a seam model (decision 0073): every step, a field
    /// for the density and each quality grid, and a table with every column the steps read. Two runs, each undone on its
    /// own. Gives back `{"parameters": id, "dataflow": id}`.
    #[pyo3(signature = (model, name=None))]
    fn dataflow_starter(&mut self, py: Python<'_>, model: &str, name: Option<&str>) -> PyResult<Py<PyAny>> {
        let id = object_id(model)?;
        let name = name.unwrap_or("Reserves").to_string();
        let (table, flow) = py.detach(|| self.inner.dataflow_starter(id, &name)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!({ "parameters": table, "dataflow": flow }))
    }

    /// A dataflow's content with its built-in `small_volumes`, `rom_loss`, `rom_dilution` and `rom_ash_cutoff` steps replaced
    /// by the starter Move steps (decision 0115), each where it was, its settings its constants; save it with
    /// `run("dataflow.save", ...)`. Nothing in the project changes.
    fn starter_steps(&self, py: Python<'_>, content: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let mut d: zd_core::Dataflow = serde_json::from_value(from_py(content)?).map_err(|e| CommandError::new_err(format!("that isn't a dataflow: {e}")))?;
        zd_commands::builtin::with_starter_steps(&mut d);
        to_py(py, &serde_json::to_value(d).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// What fills a reserves table (Table setup plan, decision 1): the setup it holds; a table with no reserves dataflow
    /// is refused. Save a changed one with `run("table.setup", table=..., setup=...)`.
    fn table_setup(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let setup = zd_commands::builtin::setup_of(self.inner.project(), id).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(setup).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// What reads a parameter table (Table setup plan, decision 4): `{"table", "readers": [{kind, name, id, how}],
    /// "columns": [{column, read_by, shadowed_by}]}`.
    fn read_by(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let read = zd_commands::builtin::read_by(self.inner.project(), id).map_err(|e| CommandError::new_err(self.inner.name_the_gone(e).to_string()))?;
        to_py(py, &serde_json::to_value(read).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A reserves table's setup as the app's Setup tab shows it (Table setup plan, decision 5): its blocks, dataflows and
    /// steps, each field's source (`own` where the table gives its own), its parameter tables in order with the columns
    /// read from each, and any problems.
    fn setup_view(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let view = zd_commands::builtin::setup_view(self.inner.project(), self.inner.log(), id).map_err(|e| CommandError::new_err(self.inner.name_the_gone(e).to_string()))?;
        to_py(py, &serde_json::to_value(view).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Each node of a table with the nodes next to it, by name (Table model, Nodes and fields plan, decision 7): above
    /// and below in its column, in the seam model's or stack's order, and the next and the one before along the strip.
    fn neighbours(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let project = self.inner.project();
        let Some(zd_core::Body::Table(t)) = project.object(id).map(|o| &o.body) else {
            return Err(PyValueError::new_err(format!("{table} is not a table")));
        };
        to_py(py, &serde_json::to_value(zd_commands::reserves_view::neighbours(project, t)).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A library file's items, the latest revision of each (Recipe and library plan, decision 4): name, kind, revision
    /// and what it's for, and whether it comes with the app (0161).
    fn library_items(&self, py: Python<'_>, library: &str) -> PyResult<Py<PyAny>> {
        let lib = zd_commands::builtin::read_library(library).map_err(|e| ProjectError::new_err(e.to_string()))?;
        let items: Vec<serde_json::Value> = lib.latest().iter().map(|i| json!({ "name": i.name, "kind": i.kind(), "revision": i.revision, "note": i.note, "shipped": i.shipped })).collect();
        to_py(py, &json!(items))
    }

    /// Saves one of a table's parameter tables or its dataflow (`object`), or its whole recipe, to a library file as
    /// the next revision of `name` (decision 7). Returns that revision. The project isn't changed.
    #[pyo3(signature = (library, table, name, object=None, note=""))]
    fn library_save(&self, library: &str, table: &str, name: &str, object: Option<&str>, note: &str) -> PyResult<u32> {
        let object = object.map(object_id).transpose()?;
        zd_commands::builtin::library_save(self.inner.project(), library, object_id(table)?, object, name, note).map_err(CommandError::new_err)
    }

    /// What saving a table as a template would keep, and what it wouldn't (0158), each a list of lines.
    fn template_holds(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let holds = zd_commands::builtin::template_holds(self.inner.project(), object_id(table)?).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(holds).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// What Add from library would do (0111, 0158): each key and field the item reads and where it goes on the table, `map` first
    /// and then by name, what it may go to, and the parts a template has.
    #[pyo3(signature = (table, library, item, map=None))]
    fn library_add_preview(&self, py: Python<'_>, table: &str, library: &str, item: &str, map: Option<std::collections::BTreeMap<String, Option<String>>>) -> PyResult<Py<PyAny>> {
        let lib = zd_commands::builtin::read_library(library).map_err(|e| ProjectError::new_err(e.to_string()))?;
        let preview = zd_commands::builtin::library_add_preview(self.inner.project(), object_id(table)?, &lib, item, None, &map.unwrap_or_default(), &[]).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(preview).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// What a library template reads off a pit's blocks (0160): each level and attribute, what of these solids, and of
    /// the seam model that interrogates them, gives it, and how many have it. `asked` is what to read for each in place of its own name.
    #[pyo3(signature = (library, item, solids, model=None, asked=None))]
    fn template_reads(&self, py: Python<'_>, library: &str, item: &str, solids: Vec<String>, model: Option<&str>, asked: Option<std::collections::BTreeMap<String, String>>) -> PyResult<Py<PyAny>> {
        let lib = zd_commands::builtin::read_library(library).map_err(|e| ProjectError::new_err(e.to_string()))?;
        let solids = solids.iter().map(|s| object_id(s)).collect::<PyResult<Vec<_>>>()?;
        let reads = zd_commands::builtin::template_reads(self.inner.project(), &lib, item, &solids, model.map(object_id).transpose()?, &asked.unwrap_or_default()).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(reads).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// What Update from library would do to one of a table's parameter tables (decision 6), or to a template put on a table (0158;
    /// `item` where it has several): the library's changes since the revision it came from, the table's own, and what both changed.
    #[pyo3(signature = (object, library, item=None))]
    fn library_changes(&self, py: Python<'_>, object: &str, library: &str, item: Option<&str>) -> PyResult<Py<PyAny>> {
        let lib = zd_commands::builtin::read_library(library).map_err(|e| ProjectError::new_err(e.to_string()))?;
        let (changes, _) = zd_commands::builtin::library_changes(self.inner.project(), object_id(object)?, item, &lib).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(changes).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Two tables compared (decision 8): what differs in their recipes, then the totals that differ.
    fn table_compare(&self, py: Python<'_>, a: &str, b: &str) -> PyResult<Py<PyAny>> {
        let c = zd_commands::builtin::table_compare(self.inner.project(), object_id(a)?, object_id(b)?).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(c).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's own solids set beside the design as it is now (decision 0114): five groups by block name (added, gone,
    /// changed in the design, changed in the table, changed in both) with volumes, and how many are the same. Nothing
    /// changes.
    fn take_in_changes(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let c = zd_commands::builtin::take_in_changes(self.inner.project(), self.inner.log(), object_id(table)?, None).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(c).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Takes a table's solids in again (decision 0114): what's added taken in, what's gone taken off, what changed in the
    /// design replaced; those changed in the table or in both kept as the table has them unless named in `take`. One
    /// undo. The run's record.
    #[pyo3(signature = (table, take=None, keep_gone=false))]
    fn take_in_again(&mut self, py: Python<'_>, table: &str, take: Option<Vec<String>>, keep_gone: bool) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let c = zd_commands::builtin::take_in_changes(self.inner.project(), self.inner.log(), id, None).map_err(|e| CommandError::new_err(e.to_string()))?;
        let take = take.unwrap_or_default();
        let picked = |i: &&zd_commands::builtin::TakeItem| take.iter().any(|n| n.eq_ignore_ascii_case(&i.name));
        let replace: Vec<[String; 2]> = c
            .design
            .iter()
            .chain(c.table_changed.iter().filter(picked))
            .chain(c.both.iter().filter(picked))
            .filter_map(|i| Some([i.own?.to_string(), i.design?.to_string()]))
            .collect();
        let params = serde_json::json!({
            "table": id,
            "add": c.added.iter().filter_map(|i| i.design).collect::<Vec<_>>(),
            "replace": replace,
            "remove": if keep_gone { Vec::new() } else { c.gone.iter().filter_map(|i| i.own).collect::<Vec<_>>() },
        });
        let record = py.detach(|| self.inner.run("table.take_in_again", params)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(&record).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// The moves a table's last run made (decision 0115), in order: each with its block column, the node it came off,
    /// where it went and the node it went into, its BCM and tonnes, and the step, script line and parameter rows that did
    /// it. With `node`, only those off it or into it.
    #[pyo3(signature = (table, node=None))]
    fn moves(&self, py: Python<'_>, table: &str, node: Option<&str>) -> PyResult<Py<PyAny>> {
        let m = zd_commands::builtin::table_moves(self.inner.project(), object_id(table)?, node).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(m).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Where a table's material ended at its last run (decision 0115): BCM by destination (`ground`, `loss (roof)`,
    /// `dilution (roof)`, ...) over its columns, their total (what came in), and how many columns and moves.
    fn balance(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let b = zd_commands::builtin::table_balance(self.inner.project(), object_id(table)?).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(b).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// The table a solid of a table's own layer belongs to, and its node by that table's levels (decision 0114); None for
    /// a design solid.
    fn solid_table(&self, py: Python<'_>, solid: &str) -> PyResult<Py<PyAny>> {
        let t = zd_commands::builtin::solid_table(self.inner.project(), object_id(solid)?);
        to_py(py, &serde_json::to_value(t).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's ranges (decision 0113): each with its words (other ranges by name) or the nodes it picked, the nodes it
    /// holds now by name, the picked keys gone, and where it's used. Saved, renamed and deleted by `range.save`,
    /// `range.rename` and `range.delete`.
    fn table_ranges(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let r = zd_commands::builtin::table_ranges(self.inner.project(), object_id(table)?).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(r).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's measures (decision 0156), each its formula and what the whole table comes to, worked on the totals. Put on by
    /// `table.calculate` with `measure` true and its rule from its inputs.
    fn table_measures(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let m = zd_commands::table_measures::table_measures(self.inner.project(), &self.table_of(table)?);
        to_py(py, &serde_json::to_value(m).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// The measures of the table a scenario schedules on what its last run dug (decision 0156): a figure a period of `what`
    /// (`by month`, as its results name them) and the whole, each worked on the totals of what was dug in it.
    #[pyo3(signature = (schedule, what="by month"))]
    fn schedule_measures(&self, py: Python<'_>, schedule: &str, what: &str) -> PyResult<Py<PyAny>> {
        let m = zd_commands::builtin::schedule_measures(self.inner.project(), object_id(schedule)?, what).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(m).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// One of a table's saved charts worked out (decision 0117, workstream 3), by its name or id: its categories, each
    /// series' marks (value by the field's own rule, rows under it, the words that pick them), a scatter's points, and
    /// what it says about itself. Saved by `table.save_chart`.
    fn table_chart(&self, py: Python<'_>, table: &str, chart: &str) -> PyResult<Py<PyAny>> {
        let c = zd_commands::table_chart::saved_chart(self.inner.project(), object_id(table)?, chart).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(c).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's checks worked out (decision 0117, workstream 4): each check as kept (its words naming ranges by name),
    /// whether it passes, fails or can't tell, what it found in words, the rows behind it, and a total's two totals.
    /// Saved by `table.save_check`, taken off by `table.remove_check`.
    fn table_checks(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let c = zd_commands::table_checks::table_checks(self.inner.project(), object_id(table)?).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(c).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's schema as text (decision 0118, workstream 4): `levels: Strip › Block › Seam`, then a line a field,
    /// `name: unit, basis, rule, what fills it`. A Fixed level carries its list in brackets, `Block [B01-B12]` (decision
    /// 0119); an Open level is its name alone. Change it and give it back to `set_schema_text`.
    fn schema_text(&self, table: &str) -> PyResult<String> {
        Ok(zd_commands::builtin::schema_text(&self.table_of(table)?))
    }

    /// The text for an AI: how the schema text reads, and the table's schema now (decision 0118, workstream 4).
    fn schema_brief(&self, table: &str) -> PyResult<String> {
        let id = object_id(table)?;
        let name = self.inner.project().object(id).map(|o| o.name.clone()).unwrap_or_default();
        Ok(zd_commands::builtin::schema_brief(&name, &self.table_of(table)?))
    }

    /// A table's schema set from text, the whole of it (decision 0118, workstream 4): read as one `table.schema` change,
    /// checked whole first, one undo; a field the text leaves out is taken out. Returns the run record; a line that can't
    /// be read, or a change refused, raises with its line or row named.
    fn set_schema_text(&mut self, py: Python<'_>, table: &str, text: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let params = zd_commands::builtin::schema_from_text(&self.table_of(table)?, id, text).map_err(CommandError::new_err)?;
        let value = serde_json::to_value(params).map_err(|e| CommandError::new_err(e.to_string()))?;
        let record = py.detach(|| self.inner.run("table.schema", value)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(record))
    }

    /// What reading a CSV through a mapping would do, nothing written (decision 0124): each column's guess and reason
    /// and what the mapping makes it, the levels with their nodes, the leaves, the checks (`stops` where the read would be
    /// refused), the tree and the first rows. The file's text in `csv` or its `path`; into `table` (a new, empty one where
    /// none is given), or that table's CSV input `at` read again; through `mapping`, else the input's kept one, else the
    /// guess. Give the `mapping` it returns, changed, to `run("table.add_input", ...)`, `run("table.import", ...)` or
    /// `run("table.csv_mapping", ...)`.
    #[pyo3(signature = (csv=None, path=None, table=None, at=None, mapping=None))]
    fn csv_preview(&self, py: Python<'_>, csv: Option<&str>, path: Option<&str>, table: Option<&str>, at: Option<usize>, mapping: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        let mapping: Option<zd_core::CsvMapping> = match mapping {
            Some(m) => Some(serde_json::from_value(from_py(m)?).map_err(|e| PyValueError::new_err(format!("mapping: {e}")))?),
            None => None,
        };
        let preview = match csv {
            Some(text) => {
                let t = match table {
                    Some(t) => self.table_of(t)?,
                    None => zd_core::Table::default(),
                };
                zd_commands::builtin::csv_preview(&t, text, mapping.as_ref(), None)
            }
            None => {
                let id = table.map(object_id).transpose()?;
                zd_commands::builtin::csv_preview_for(self.inner.project(), id, path, at, mapping.as_ref())
            }
        }
        .map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(preview).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Whether a schedule can map a table (decision 0117, workstream 5): `ready`, its four `lines` (levels, nodes, coal and
    /// waste, qualities), each `ok` with what it `said`, the fields and rows behind it; what's `missing`; its schedule
    /// fields; how many of its checks fail; and the whole in words.
    fn table_schedule_ready(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let r = zd_commands::table_ready::schedule_ready(self.inner.project(), object_id(table)?).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(r).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Every scenario of the project (decision 0130, S7), each its `id`, `name`, `parts` (its inputs, then its own tables,
    /// each `part`, `words`, `id`, `name`, `rows`, `owned`) and its `output` (none until it's run). No check is run.
    fn scenarios(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        to_py(py, &json!(zd_commands::builtin::named_scenarios(self.inner.project())))
    }

    /// One scenario by its name (any case) or id, as `scenarios` lists it; with `check`, its check as the setup page has
    /// it: `ready` and each `check` line (`part`, `title`, `ok`, `refuses`, `said`).
    #[pyo3(signature = (scenario, check=false))]
    fn scenario(&self, py: Python<'_>, scenario: &str, check: bool) -> PyResult<Py<PyAny>> {
        let v = zd_commands::builtin::named_scenario(self.inner.project(), scenario, check).map_err(CommandError::new_err)?;
        to_py(py, &json!(v))
    }

    /// A scenario's part as a table, by the scenario's name and the part's: `rates`, `Paths`, `Reporting periods`,
    /// `output`, or an input it reads (`deposit`, `calendars`, `downtime`). The table as `object` gives it, with its
    /// `part`, `id` and `name`.
    fn scenario_table(&self, py: Python<'_>, scenario: &str, part: &str) -> PyResult<Py<PyAny>> {
        let (o, t, key) = zd_commands::builtin::part_named(self.inner.project(), scenario, part).map_err(CommandError::new_err)?;
        let mut v = table_json(t);
        if let Value::Object(fields) = &mut v {
            fields.insert("part".into(), json!(key));
            fields.insert("id".into(), json!(o.id));
            fields.insert("name".into(), json!(o.name));
        }
        to_py(py, &v)
    }

    /// A scenario's output schedule as a table (0130, S3): a row a unit on a task, its levels, process, unit, quantity,
    /// hours, rate, start and finish, path line and why. `scenario_table(scenario, "output")`.
    fn output(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        self.scenario_table(py, scenario, "output")
    }

    /// A scenario's output cut into periods, `by` month, quarter or year, or by shift, day or week where it's reported by
    /// them (0154): `labels`, `from`, `to`, each process's work (`processes[name]` with `unit` and `values`), each unit's
    /// hours `worked`, `operating` and walking deadheads (`deadhead`, 0141), each reporting field (`fields[name]` with `unit`, `rule`, `values`), `dug`, and
    /// `trucks` (None with no Trucks table, 0136): `limited`, each fleet's truck hours `there`, `used` and `short` and the
    /// trucks `wanted`, and the operating hours each unit `waited`. `run("schedule.set", schedule=..., truck_limit=True)`
    /// limits the runs from then on by the trucks; without it they're only counted.
    #[pyo3(signature = (scenario, by="month"))]
    fn output_periods(&self, py: Python<'_>, scenario: &str, by: &str) -> PyResult<Py<PyAny>> {
        let v = zd_commands::builtin::named_periods(self.inner.project(), scenario, by).map_err(CommandError::new_err)?;
        to_py(py, &json!(v))
    }

    /// A scenario's blend (decision 0135), as `run("schedule.blend", schedule=...)` last wrote it: `blended` (false, and
    /// nothing else, until it has been), the periods it was `by`, what has `changed` since (None while it's as it was),
    /// how it's blended (`mode`: empty as things change, `by hand` or `off`), and its tables as `object` gives them:
    /// `products`, `specs`, `coal` and `fractions`, `campaigns` where it has a plant, `plant`, `piles` and `balance`
    /// where that has a feed rate, and with it by price `worth`, the plan by price beside the same by rank. Products are made by rank, or by price once `run("schedule.set", schedule=...,
    /// made_by="price")` says so; with prices, `products` has each one's `Price` and `Value` in $ whichever it is.
    fn blend(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let state = zd_commands::builtin::schedule_blend_state(project, id).map_err(CommandError::new_err)?;
        if !state.blended {
            return to_py(py, &json!({ "blended": false }));
        }
        let mut v = json!(state);
        let plan = std::iter::once(zd_commands::builtin::CAMPAIGNS_TABLE).chain(zd_commands::builtin::RUN_TABLES).chain([zd_commands::builtin::WORTH_TABLE]).filter_map(|what| Some((what, zd_commands::builtin::blend_table(project, id, what)?)));
        for (what, t) in zd_commands::builtin::blend_tables(project, id).into_iter().chain(plan) {
            v[what.trim_start_matches("blend ")] = table_json(t);
        }
        to_py(py, &v)
    }

    /// A scenario's coal blended with `product` at each of `prices` ($ a tonne, up to nine), every other product at its own
    /// price: nothing is written. `by` is the periods, as `schedule.blend` has them; none given, as it was last blended. Each
    /// of `tries` has its `price`, then `by_price` and `by_rank`, a product each of `products`: `made`, `value` and `short`
    /// (of its least), with `washing` and `worth` over the run; `rank_kept` where by rank is worth more.
    #[pyo3(signature = (scenario, product, prices, by=""))]
    fn try_prices(&self, py: Python<'_>, scenario: &str, product: &str, prices: Vec<f64>, by: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let tries = zd_commands::builtin::schedule_try_prices(project, id, by, product, &prices).map_err(CommandError::new_err)?;
        to_py(py, &json!(tries))
    }

    /// The fewest of a scenario's trucks that can be held from start to finish and end within each of `days` of when it would
    /// with no limit (decision 0136): nothing is written. `fleet` is one of its fleets, its only one where none is given. The
    /// answer has `no_limit` (when it ends), `busiest` (the most working at once with no limit), `fewest` (for each of
    /// `days`, `trucks`, none where no number does it) and `tried`, each number run: `trucks`, `finish`, `later` (days),
    /// `undone`, `waited` (operating hours) and `used` (the share of the fleet's hours).
    #[pyo3(signature = (scenario, fleet="", days=vec![3.0, 7.0, 14.0, 30.0], share="", also=vec![]))]
    fn steady_trucks(&self, py: Python<'_>, scenario: &str, fleet: &str, days: Vec<f64>, share: &str, also: Vec<usize>) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let steady = py.detach(|| zd_commands::builtin::schedule_steady_trucks(self.inner.setups(), project, id, fleet, share, &days, &also)).map_err(CommandError::new_err)?;
        to_py(py, &json!(steady))
    }

    /// A scenario run with a fleet at each of `sizes` from start to finish, up to nine, beside no limit (decision 0136): nothing
    /// is written. `fleet` and `share` as `steady_trucks` has them. `no_limit` and each of `tries` have `trucks`, `finish`,
    /// `later` (days), `undone`, `waited` (operating hours), `used` (the share of the fleet's hours) and `coal`, the tonnes in
    /// the first `months`; `sooner` and `more_coal` are the days and tonnes one more truck gains.
    #[pyo3(signature = (scenario, sizes, fleet="", share=""))]
    fn try_fleet(&self, py: Python<'_>, scenario: &str, sizes: Vec<usize>, fleet: &str, share: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let tries = py.detach(|| zd_commands::builtin::schedule_try_fleet(self.inner.setups(), project, id, fleet, share, &sizes)).map_err(CommandError::new_err)?;
        to_py(py, &json!(tries))
    }

    /// A scenario's levers and cases with what each came to when `schedule.run_cases` last ran them (decision 0137): `base`,
    /// `cases` (`name`, `changes`, `run`), `levers` (`name`, `low`, `high`), `ranked` (the levers by how much they move each
    /// measure) and `changed`, what's other than it was since. A run has `figures` (`finish`, `done` and `fields` by month) or
    /// why it was `refused`, and its `measures` against the scenario as it is: `later` (days), and over the first twelve
    /// months `coal`, `waste` and `ratio`. Where the scenario is blended its figures have `product` (`made`, each product by
    /// month, and `worth`) or why it's `not_blended`, and its measures `product` (tonnes) and `worth` ($), over those months too.
    /// Where it has costs its figures have `costs`, each by month in $, or why it's `not_costed`, and its measures `cost` ($) and
    /// `a_bcm` ($ a BCM of waste). Where it has a rolling ramp (decision 0142) its figures have `ramps`: `strips` (when each strip's
    /// stands `from` and `until`, in clock hours, and what it `holds` and has `left` for good, by `processes`), `waiting` at each
    /// month's end and `no_way_out`; and its measures `in_ramps`, `left` (coal, the whole run's) and `no_way_out` (blocks).
    fn cases(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        to_py(py, &json!(zd_commands::builtin::schedule_cases(self.inner.setups(), project, id).map_err(CommandError::new_err)?))
    }

    /// A scenario's rolling ramps (decision 0142), and every first block one of them could have, going either way: `ramps`, which was
    /// asked about by its row of the dependencies from 0 (`row`; the first that's on where none is given), and `starts`, each with
    /// its `block`, `other_way`, `down`, how many `pieces` it leaves standing, its steepest `grade` (%) and tallest `step` (m), or why
    /// it's `refused`. A case that starts it there changes `dependencies`, `where` as given here, its `down` to the start's `to`.
    #[pyo3(signature = (scenario, row=None))]
    fn ramp_options(&self, py: Python<'_>, scenario: &str, row: Option<usize>) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        to_py(py, &json!(zd_commands::builtin::schedule_ramp_options(self.inner.setups(), project, id, row).map_err(CommandError::new_err)?))
    }

    /// Every solid's colour and the legends that say why (decision 0140). First, where given, `rules` sets what they're coloured by:
    /// a dict each with `on` (a layer's id) and `material` (`coal` or `waste`), either left out for any, and `by`, such as
    /// `{"from": "solid", "name": "seam"}` or `{"from": "field", "table": id, "column": "ash"}`; and `legend` sets a field's, such as
    /// `{"field": "ash", "cuts": [10]}`. Both are saved with the project and neither is undone. Gives `ids`, each solid's `legend` and
    /// `row` there, `legends` (`rows` with `label`, `colour`, `solids`, `bcm` and `tonnes`) and `said`, what to know of them.
    #[pyo3(signature = (rules=None, legend=None))]
    fn solid_colours(&mut self, py: Python<'_>, rules: Option<&Bound<'_, PyAny>>, legend: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        if let Some(legend) = legend {
            let legend = serde_json::from_value(from_py(legend)?).map_err(|e| PyValueError::new_err(format!("legend: {e}")))?;
            self.inner.set_legend(legend).map_err(CommandError::new_err)?;
        }
        if let Some(rules) = rules {
            let rules = serde_json::from_value(from_py(rules)?).map_err(|e| PyValueError::new_err(format!("rules: {e}")))?;
            self.inner.set_colouring(rules).map_err(CommandError::new_err)?;
        }
        to_py(py, &json!(self.inner.solid_colours()))
    }

    /// The colours names have on a field's legend (decision 0140), `[r, g, b]` each, blank the legend's no value: `field` as the
    /// legend is named, such as `Digger` or `seam`. A name met for the first time keeps the colour it's given, saved with the project.
    fn name_colours(&mut self, py: Python<'_>, field: String, words: Vec<String>) -> PyResult<Py<PyAny>> {
        let each = self.inner.name_colours(&[zd_commands::builtin::NamesAsked { field, words }]);
        to_py(py, &json!(each.into_iter().flatten().collect::<Vec<_>>()))
    }

    /// What a scenario costs by its Costs table (decision 0139), read from its last run; nothing is run or written. `lines`, a
    /// cost each: `name`, `part`, `total` ($) and `rows`, each with its `quantity`, `rate` and `cost`. `run`, none before it's run:
    /// `total`, `waste` (BCM), `coal` (t), `trucked` (BCM), `periods` (by `what`, month, quarter and year: `labels`, and `cost` a line
    /// a period) and `dumps` (`bcm`, `minutes` a cycle, `haul` in $). `refused` says why the table can't be read, `said` what to know.
    fn costs(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        to_py(py, &json!(zd_commands::builtin::schedule_costs_page(self.inner.setups(), project, id).map_err(CommandError::new_err)?))
    }

    /// The last run's hauls against the best its own loads could have done (decision 0139): the least truck time with them shared
    /// another way among the dumps open to each. `labels`, `hours` and `least` are by month; `months` is every month on its own,
    /// together, and `whole` the run shared at once, none over `at_once` loads: each `hours`, `least`, `floor` (what they could be no
    /// less than) and `moves` (`place`, `from`, `to`, `bcm`, `saved` truck hours), with how many `more`. Nothing is written.
    fn hauls_best(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        to_py(py, &json!(zd_commands::builtin::schedule_hauls_best(self.inner.setups(), project, id).map_err(CommandError::new_err)?))
    }

    /// A scenario's report worked out from its last run and its last blend (decision 0138); nothing is written. `name` is which
    /// of its reports, the first where it's empty; `by` (`months`, `quarters`, `years`, `months then quarters`, `days then
    /// months`, and the same by shifts or weeks) and `year` (`January`, `July`) are put in place of what the report says. `physicals`, `by_month`, `by_year`,
    /// `pits`, `equipment`, `trucks` and `costs` are each `labels`, `from`, `to`, `years` and `rows`; a row has its `values`, its
    /// `total` and `how` they're made. `pits` is by the table's level called Pit, else its top one, which `pits_by` names. `headline` names the rows the top of a page says, `left_out` says which sections have nothing behind them, `changed` what is other than it
    /// was when it was run, `checks` the figures that should agree, and `ran_at` when it was run, in ms since 1970.
    #[pyo3(signature = (scenario, name="", by=None, year=None))]
    fn report(&self, py: Python<'_>, scenario: &str, name: &str, by: Option<String>, year: Option<String>) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let ask = zd_commands::builtin::ReportAsk { name: name.into(), by, year_starts: year, ..Default::default() };
        let report = py.detach(|| zd_commands::builtin::schedule_report(self.inner.setups(), project, id, &ask)).map_err(CommandError::new_err)?;
        let mut out = json!(report);
        out["ran_at"] = json!(zd_commands::builtin::schedule_ran_at(project, self.inner.log(), id));
        to_py(py, &out)
    }

    /// Writes a scenario's report as one page that opens offline and prints on A3 or A4 landscape (decision 0138), its figures
    /// `report`'s own, into `folder`, or the project's `<project> reports` folder beside its file, as
    /// `<scenario> <report> <date> <time>.html`, never over another. Returns the page's path.
    #[pyo3(signature = (scenario, name="", by=None, year=None, folder=None, utc_offset_minutes=None))]
    #[allow(clippy::too_many_arguments)]
    fn write_report(&self, py: Python<'_>, scenario: &str, name: &str, by: Option<String>, year: Option<String>, folder: Option<std::path::PathBuf>, utc_offset_minutes: Option<i32>) -> PyResult<String> {
        let id = zd_commands::builtin::scenario_named(self.inner.project(), scenario).map_err(CommandError::new_err)?.id;
        let ask = zd_commands::builtin::ReportAsk { name: name.into(), by, year_starts: year, ..Default::default() };
        let path = py.detach(|| self.inner.write_schedule_report(id, &ask, utc_offset_minutes.unwrap_or(0), folder.as_deref())).map_err(|e| CommandError::new_err(e.to_string()))?;
        Ok(path.display().to_string())
    }

    /// The report as an Excel workbook (decision 0138, RP3), as `write_report` has it: its sums, ratios and totals live formulas,
    /// every task a row. Returns the workbook's path.
    #[pyo3(signature = (scenario, name="", by=None, year=None, folder=None, utc_offset_minutes=None))]
    #[allow(clippy::too_many_arguments)]
    fn write_workbook(&self, py: Python<'_>, scenario: &str, name: &str, by: Option<String>, year: Option<String>, folder: Option<std::path::PathBuf>, utc_offset_minutes: Option<i32>) -> PyResult<String> {
        let id = zd_commands::builtin::scenario_named(self.inner.project(), scenario).map_err(CommandError::new_err)?.id;
        let ask = zd_commands::builtin::ReportAsk { name: name.into(), by, year_starts: year, ..Default::default() };
        let path = py.detach(|| self.inner.write_schedule_workbook(id, &ask, utc_offset_minutes.unwrap_or(0), folder.as_deref())).map_err(|e| CommandError::new_err(e.to_string()))?;
        Ok(path.display().to_string())
    }

    /// Whether a scenario has been run (`ran`), and what its run hangs on that has `changed` since, each `said` (decision 0138).
    fn run_state(&self, py: Python<'_>, scenario: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        to_py(py, &json!(zd_commands::builtin::schedule_run_state(self.inner.setups(), project, id).map_err(CommandError::new_err)?))
    }

    /// A scenario run with each of `sets` of changes, side by side (decision 0137): nothing is written. A change is a dict as a
    /// Cases row has it: `part`, `where`, `column`, `how` (`to`, `by`, `by %` or `add like`) and `to`; an empty set is the
    /// scenario as it is. Each run has `said` (what its changes did), and `figures` or why it was `refused`.
    fn try_changes(&self, py: Python<'_>, scenario: &str, sets: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let sets: Vec<Vec<zd_commands::builtin::CaseChange>> = serde_json::from_value(from_py(sets)?).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let runs = py.detach(|| zd_commands::builtin::schedule_try_changes(self.inner.setups(), project, id, &sets)).map_err(CommandError::new_err)?;
        to_py(py, &json!(runs))
    }

    /// Two of a scenario's cases side by side, by name (decision 0137, CL3); an empty name is the scenario as it is. `runs` has
    /// every run made, the first and the second case first; `differences` each change one has and the other hasn't, with the
    /// runs of it `alone` in the first and taken `out` of the second; `bridge` the steps from one to the other; and `dug` when
    /// each leaf is dug out in each. Nothing is written.
    #[pyo3(signature = (scenario, first="", second=""))]
    fn compare_cases(&self, py: Python<'_>, scenario: &str, first: &str, second: &str) -> PyResult<Py<PyAny>> {
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let compared = py.detach(|| zd_commands::builtin::schedule_compare_cases(self.inner.setups(), project, id, first, second, true)).map_err(CommandError::new_err)?;
        to_py(py, &json!(compared))
    }

    /// The output schedule a scenario would have with these `changes` made, as `output` gives a run's; nothing is written.
    fn case_output(&self, py: Python<'_>, scenario: &str, changes: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let changes: Vec<zd_commands::builtin::CaseChange> = serde_json::from_value(from_py(changes)?).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let project = self.inner.project();
        let id = zd_commands::builtin::scenario_named(project, scenario).map_err(CommandError::new_err)?.id;
        let output = py.detach(|| zd_commands::builtin::schedule_case_output(self.inner.setups(), project, id, &changes)).map_err(CommandError::new_err)?;
        to_py(py, &table_json(&output))
    }

    /// A table's own report's figures (decision 0117, workstream 3c-a), worked out now: its rows, levels, inputs and
    /// steps, when a run last wrote it, whether a schedule can map it, its checks, each saved chart worked out (or why it
    /// can't be), and its views by name.
    #[pyo3(signature = (table, utc_offset_minutes=None))]
    fn table_report(&self, py: Python<'_>, table: &str, utc_offset_minutes: Option<i32>) -> PyResult<Py<PyAny>> {
        let report = self.inner.table_report(object_id(table)?, utc_offset_minutes.unwrap_or(0)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(report))
    }

    /// Writes a table's own report as one HTML page that opens offline, each saved chart drawn with its numbers under it,
    /// into `folder`, or the project's `<project> reports` folder beside its file as `<table> table report <date>
    /// <time>.html`. Returns the page's path.
    #[pyo3(signature = (table, folder=None, utc_offset_minutes=None))]
    fn write_table_report(&self, table: &str, folder: Option<&str>, utc_offset_minutes: Option<i32>) -> PyResult<String> {
        let path = self.inner.write_table_report(object_id(table)?, utc_offset_minutes.unwrap_or(0), folder.map(std::path::Path::new)).map_err(|e| CommandError::new_err(e.to_string()))?;
        Ok(path.display().to_string())
    }

    /// The rows behind one of a table's checks, by its name or id: how many, the first `limit` with the field it reads,
    /// and the solids on them.
    #[pyo3(signature = (table, check, limit=200))]
    fn table_check_rows(&self, py: Python<'_>, table: &str, check: &str, limit: usize) -> PyResult<Py<PyAny>> {
        let r = zd_commands::table_checks::check_rows(self.inner.project(), object_id(table)?, check, limit).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(r).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table as the Grid shows it (Tables and scripts plan, decision 1): `ask` as the app sends it (`when`, `group`,
    /// `open`, `columns`, `sort`, `limit`), each group added up by every field's own rule. `by` (`{"scenario": id, "every":
    /// "month"}`, or quarter or year) splits its rows by when that scenario's last run dug them (decision 0153).
    #[pyo3(signature = (table, ask=None))]
    fn table_grid(&self, py: Python<'_>, table: &str, ask: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        let ask: zd_commands::table_grid::GridAsk = match ask {
            Some(a) => serde_json::from_value(from_py(a)?).map_err(|e| CommandError::new_err(e.to_string()))?,
            None => serde_json::from_value(serde_json::json!({})).map_err(|e| CommandError::new_err(e.to_string()))?,
        };
        let project = self.inner.project();
        let o = project.object(object_id(table)?).ok_or_else(|| CommandError::new_err("no such table"))?;
        let zd_core::Body::Table(t) = &o.body else { return Err(CommandError::new_err(format!("{} isn't a table", o.name))) };
        let g = zd_commands::table_grid::grid_with(t, &ask, project).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(g).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A table's pivot (decision 0121, workstream 1): `ask` gives `down` and `across` (two of its levels), `field`, and
    /// optionally `node` (the level words of the node whose leaves go in) and `when` (a filter). Every cell, each row's
    /// and column's total and the whole are added up by the field's own rule over their own leaves.
    fn table_pivot(&self, py: Python<'_>, table: &str, ask: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let ask: zd_commands::table_pivot::PivotAsk = serde_json::from_value(from_py(ask)?).map_err(|e| CommandError::new_err(e.to_string()))?;
        let project = self.inner.project();
        let o = project.object(object_id(table)?).ok_or_else(|| CommandError::new_err("no such table"))?;
        let zd_core::Body::Table(t) = &o.body else { return Err(CommandError::new_err(format!("{} isn't a table", o.name))) };
        let p = zd_commands::table_pivot::pivot_with(t, &ask, project).map_err(CommandError::new_err)?;
        to_py(py, &serde_json::to_value(p).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// The nodes one of a table's ranges holds now, by name (decision 0113), the range by its name or id.
    fn range_nodes(&self, table: &str, range: &str) -> PyResult<Vec<String>> {
        let all = zd_commands::builtin::table_ranges(self.inner.project(), object_id(table)?).map_err(|e| CommandError::new_err(e.to_string()))?;
        let found = all.into_iter().find(|r| r.name.eq_ignore_ascii_case(range) || r.id.to_string() == range).ok_or_else(|| CommandError::new_err(format!("the table has no range {range}")))?;
        Ok(found.nodes)
    }

    /// Runs a table (decision 0117, decision 8): its steps in order, Interrogate, its reserves dataflow with its row
    /// dataflows, and its scripts, each its own run, joined as one undo. With `only` (`["Pit", "3", "B1"]`), only its
    /// reserves dataflow runs, on those blocks. The last run's record; none for a table with no steps.
    #[pyo3(signature = (table, only=None))]
    fn run_table(&mut self, py: Python<'_>, table: &str, only: Option<Vec<String>>) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let only = only.unwrap_or_default();
        let records = py.detach(|| self.inner.run_table(id, &only)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(records.last()).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Runs a table, as `run_table` does, its steps in order as one undo. `dataflow` is kept for scripts written before:
    /// any of the table's dataflows runs the whole table. With `out_of_date`, only where the table is out of date. A list
    /// of the runs' records: one a step that ran, or none where it was up to date.
    #[pyo3(signature = (table, dataflow=None, only=None, out_of_date=false))]
    fn run_case(&mut self, py: Python<'_>, table: &str, dataflow: Option<&str>, only: Option<Vec<String>>, out_of_date: bool) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let _ = dataflow.map(object_id).transpose()?;
        if out_of_date {
            let state = zd_commands::builtin::case_state(self.inner.project(), self.inner.log(), id).map_err(|e| CommandError::new_err(e.to_string()))?;
            if state.dataflows.first().is_some_and(|d| d.up_to_date) {
                return to_py(py, &serde_json::Value::Array(Vec::new()));
            }
        }
        let only = only.unwrap_or_default();
        let records = py.detach(|| self.inner.run_table(id, &only)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(&records).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Each of a case's dataflows in run order, up to date or why not (Reserves case plan, decision 6): `{"table", "name",
    /// "dataflows": [{dataflow, name, reserves, range, run, ran, up_to_date, why}]}`, read from the run log.
    fn case_state(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let state = zd_commands::builtin::case_state(self.inner.project(), self.inner.log(), id).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(state).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Every reserves table's headline figures (Reserves case plan, decision 13): `[{table, name, base, insitu_coal,
    /// rom_coal, rom_waste, strip_ratio}]`, tonnes, BCM and BCM/t from each table's own summary columns; Base is the first
    /// named ... Base, else the first.
    fn case_headlines(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let heads = zd_commands::builtin::case_headlines(self.inner.project());
        to_py(py, &serde_json::to_value(heads).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// A reserves table's case at a step (Reserves case plan, decisions 8 and 9): every column of its case run to `step`
    /// (a step's name, or its number, 0 for the blocks as read) and kept, on what's saved, with `tables` as edited
    /// (`{parameter table name or id: CSV text}`, read in place of those tables and never saved). Kept from the last call
    /// on the same table: an edit runs again from the first step that reads it, the steps before it reused, and a later
    /// step runs on from where it is. The case's totals at the step: `{step, name, steps, columns, stopped, fields, units,
    /// written, said, balance, ran_from, ran, kept_mb}`; units by material and what became of them, written by folder,
    /// each `{group, count, values}`.
    #[pyo3(signature = (table, step, tables=None))]
    fn step_case(&mut self, py: Python<'_>, table: &str, step: &Bound<'_, PyAny>, tables: Option<std::collections::BTreeMap<String, String>>) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let project = self.inner.project();
        let unsaved = zd_commands::builtin::Unsaved { dataflow: None, tables: self.edited_tables(tables)? };
        let refused = |e: zd_commands::CommandError| CommandError::new_err(e.to_string());
        let mut case = match self.steps.remove(&id) {
            Some(mut case) => {
                case.rerun(project, self.inner.log(), &unsaved).map_err(refused)?;
                case
            }
            None => zd_commands::builtin::CaseAtStep::open(project, self.inner.log(), id, 0, &unsaved).map_err(refused)?,
        };
        let n = match step.extract::<usize>() {
            Ok(n) => n,
            Err(_) => case.step_number(&step.extract::<String>()?).map_err(refused)?,
        };
        case.go_to(n).map_err(refused)?;
        let totals = case.totals();
        self.steps.insert(id, case);
        to_py(py, &serde_json::to_value(totals).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// The units of a table's case at the step `step_case` keeps it at, a row a unit (Tables and scripts plan, decision
    /// 10): `{step, upper, columns, stopped, table: {rows, units, columns}}`.
    fn step_units(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let case = self.kept_case(table)?;
        let units = case.units();
        to_py(py, &json!({ "step": units.step, "upper": units.upper, "columns": units.columns, "stopped": units.stopped, "table": table_json(&units.table) }))
    }

    /// The table a table's case kept by `step_case` would make from its step: run on to the dataflow's last step and
    /// written as a reserves run writes a new table, with the edits it was last given. Nothing is saved.
    fn step_table(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let case = self.kept_case(table)?;
        let made = case.table(self.inner.project()).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &table_json(&made))
    }

    /// The flow of a table's case kept by `step_case` (Reserves case plan, decision 10): the case after every step of its
    /// dataflow, 0 for its blocks as read, its units by material and what became of them, `[{step, name, groups:
    /// [{material, became, detail, units, volume, tonnes}], stopped}]`. The steps after the one kept run on and aren't kept.
    fn step_flow(&mut self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let case = self.steps.get_mut(&id).ok_or_else(|| PyValueError::new_err(format!("no case kept for {table}: open it at a step with step_case first")))?;
        to_py(py, &serde_json::to_value(case.flow()).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// One of a case's row dataflows at step `step` (Reserves case plan, workstream 6; 0 before its first step), on what's
    /// saved or with `tables` as edited (`{parameter table name or id: CSV text}`, never saved): `{name, step, steps, range,
    /// rows_in_range, outside, columns: [{field, column, unit, before, after, last_run}], rows: [{row, label, before,
    /// after}], tables, stopped, said, ms}`. `dataflow` is its id or name. Nothing is kept or saved.
    #[pyo3(signature = (table, dataflow, step, tables=None))]
    fn row_step(&self, py: Python<'_>, table: &str, dataflow: &str, step: usize, tables: Option<std::collections::BTreeMap<String, String>>) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let project = self.inner.project();
        let flow = object_id(dataflow)
            .ok()
            .filter(|i| project.object(*i).is_some())
            .or_else(|| project.objects().find(|o| o.name == dataflow && matches!(o.body, Body::Dataflow(_))).map(|o| o.id))
            .ok_or_else(|| PyValueError::new_err(format!("no dataflow {dataflow}")))?;
        let unsaved = zd_commands::builtin::Unsaved { dataflow: None, tables: self.edited_tables(tables)? };
        let view = zd_commands::builtin::row_dataflow_at_step(project, id, flow, step, &unsaved).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &serde_json::to_value(view).map_err(|e| CommandError::new_err(e.to_string()))?)
    }

    /// Adds waste allocation to a dataflow (the Waste allocation plan, decision 7): its four parameter tables, where the
    /// project hasn't one of that name, then the dataflow saved with the schedule fields, allocation steps and checks as
    /// its own steps (decision 0115, 5c-1). Gives back `{"tables": [ids, settings first], "dataflow": id}`.
    fn add_waste_allocation(&mut self, py: Python<'_>, dataflow: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(dataflow)?;
        let (tables, flow) = py.detach(|| self.inner.add_waste_allocation(id)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!({ "tables": tables.iter().map(|t| t.to_string()).collect::<Vec<_>>(), "dataflow": flow.to_string() }))
    }

    /// Fills a table's washability from its seam model's grids (decision 0135): `cuts` lightest first, each `(density, yield
    /// grid, ash grid)` by code, cumulative floats, and the raw ash's grid, blank where the
    /// heaviest cut floats nearly all the coal. Run the table to fill it in. Gives back the id of
    /// the row dataflow whose formula makes the fractions.
    #[pyo3(signature = (table, cuts, raw_ash, name="Wash"))]
    fn add_washability(&mut self, py: Python<'_>, table: &str, cuts: Vec<(f64, String, String)>, raw_ash: &str, name: &str) -> PyResult<String> {
        let id = object_id(table)?;
        let grids = zd_commands::builtin::WashGrids {
            name: name.to_string(),
            cuts: cuts.into_iter().map(|(density, floats, ash)| zd_commands::builtin::WashCut { density, floats, ash }).collect(),
            raw_ash: raw_ash.to_string(),
        };
        py.detach(|| self.inner.add_washability(id, &grids)).map(|id| id.to_string()).map_err(|e| CommandError::new_err(e.to_string()))
    }

    /// Puts a plant on a table that has washability ("Plant step plan", 0135): the yield and ash it makes of each record at
    /// each of `densities`, from a parameter table of the plant's numbers. `wash` names the fraction set where there are
    /// several; `feed` and `clean` are the columns of the ROM coal fed and of it without its stone, in air-dried tonnes.
    /// Change the numbers, then run the table. Gives back the ids: `dataflow` and `numbers`.
    #[pyo3(signature = (table, densities, name="Plant", wash=None, feed="ROM\\Coal\\tonnes_ad", clean="ROM\\Clean coal\\tonnes_ad"))]
    #[allow(clippy::too_many_arguments)]
    fn add_plant(&mut self, py: Python<'_>, table: &str, densities: Vec<f64>, name: &str, wash: Option<String>, feed: &str, clean: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        let step = zd_commands::builtin::PlantStep { name: name.to_string(), densities, wash, feed: feed.to_string(), clean: clean.to_string() };
        let (flow, numbers) = py.detach(|| self.inner.add_plant(id, &step)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!({ "dataflow": flow.to_string(), "numbers": numbers.to_string() }))
    }

    /// The plants on a table: each one's `name`, `dataflow`, `numbers` and `densities`. Change its densities with the command
    /// `table.plant_densities`.
    fn plants(&self, py: Python<'_>, table: &str) -> PyResult<Py<PyAny>> {
        let id = object_id(table)?;
        match self.inner.project().object(id).map(|o| &o.body) {
            Some(zd_core::Body::Table(t)) => to_py(py, &json!(zd_commands::builtin::plants_on(self.inner.project(), t))),
            _ => Err(CommandError::new_err("not a table")),
        }
    }

    /// What a table's plant (its `dataflow`) makes of the coal under `node`, a value a level from the top, that fits `when`: its
    /// yield, ash and tonnes at each density, a perfect cut of the same coal, and what it keeps of each density fraction.
    #[pyo3(signature = (table, dataflow, node=Vec::new(), when=std::collections::BTreeMap::new()))]
    fn plant_made(&self, py: Python<'_>, table: &str, dataflow: &str, node: Vec<String>, when: std::collections::BTreeMap<String, String>) -> PyResult<Py<PyAny>> {
        let made = zd_commands::builtin::plant_made(self.inner.project(), object_id(table)?, object_id(dataflow)?, &node, &when).map_err(CommandError::new_err)?;
        to_py(py, &json!(made))
    }

    /// One block's column after each of a dataflow's steps (decision 0072): `params` as `reserves.run` takes them, the block
    /// by case and its values of the dataflow's levels above the seam (`["Pit", "3", "B1"]` by default, decision 0074). A
    /// list of steps, each with its units and their values by field.
    #[pyo3(signature = (params, path, case=None))]
    fn reserves_preview(&self, py: Python<'_>, params: &Bound<'_, PyDict>, path: Vec<String>, case: Option<&str>) -> PyResult<Py<PyAny>> {
        let p: zd_commands::builtin::RunReservesParams = serde_json::from_value(from_py(params.as_any())?).map_err(|e| CommandError::new_err(e.to_string()))?;
        let project = self.inner.project();
        let get = |id| project.object(id).cloned().ok_or(zd_commands::CommandError::MissingObject(id));
        let views = zd_commands::builtin::reserves_preview(&get, &p, case.unwrap_or(zd_core::BASE_CASE), &path).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(views))
    }

    /// The brief an AI is handed to write a script right (decision 0104): how scripts are written, what this kind may
    /// set, every name it can read with its meaning, the parameter tables and scripts, the script and the ask, as
    /// Markdown. Keywords as the app's: `kind` (formula, allocation, calculated, object, table, library), `dataflow`,
    /// `table`, `objects`, `source`, `name`, `words` (the words columns hold, off unless asked), `ask`, `problems`.
    #[pyo3(signature = (**brief))]
    fn brief(&self, brief: Option<&Bound<'_, PyDict>>) -> PyResult<String> {
        let b = brief_of(brief)?;
        zd_commands::builtin::brief(self.inner.project(), &b).map_err(|e| CommandError::new_err(e.to_string()))
    }

    /// A script checked against the project as its editor checks it, nothing kept: a list of `{message, line}`, empty
    /// where it holds. Keywords as `brief`.
    #[pyo3(signature = (**brief))]
    fn check_script(&self, py: Python<'_>, brief: Option<&Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let b = brief_of(brief)?;
        let problems = zd_commands::builtin::check_script(self.inner.project(), &b).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(problems))
    }

    /// A script tried on the project as it stands, nothing kept: `{said, problems}`. A calculated column on row `row`
    /// line by line, an object script's sets on the first blocks, a table script's table and first rows.
    #[pyo3(signature = (row=0, **brief))]
    fn try_script(&self, py: Python<'_>, row: usize, brief: Option<&Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let b = brief_of(brief)?;
        let tried = zd_commands::builtin::try_script(self.inner.project(), &b, row).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(tried))
    }

    #[pyo3(signature = (workflow, utc_offset_minutes=None))]
    fn workflow_report(&self, py: Python<'_>, workflow: &str, utc_offset_minutes: Option<i32>) -> PyResult<Py<PyAny>> {
        let id = object_id(workflow)?;
        let report = self.inner.workflow_report(id, utc_offset_minutes.unwrap_or(0)).map_err(|e| CommandError::new_err(e.to_string()))?;
        to_py(py, &json!(report))
    }

    /// Writes the workflow report as one HTML page that opens offline (decision 0068), into `folder`, or the project's
    /// `<project> reports` folder beside its file, dated as `workflow_report` is. Returns the page's path.
    #[pyo3(signature = (workflow, folder=None, utc_offset_minutes=None))]
    fn write_workflow_report(&self, workflow: &str, folder: Option<&str>, utc_offset_minutes: Option<i32>) -> PyResult<String> {
        let id = object_id(workflow)?;
        let path = self.inner.write_workflow_report(id, utc_offset_minutes.unwrap_or(0), folder.map(std::path::Path::new)).map_err(|e| CommandError::new_err(e.to_string()))?;
        Ok(path.display().to_string())
    }

    /// Every run, undo, redo, save and open, oldest first, as saved in the project.
    fn log(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        to_py(py, &json!(self.inner.log()))
    }

    /// Every seam model's grid files checked where they are now (decision 0058, stage 4): for each model its id,
    /// name, the folders it reads from with how many files each holds and how many are missing, and the files whose
    /// content has changed since it was built. `seam.relink` points a folder at where it is now.
    fn links(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let links = py.detach(|| self.inner.links());
        to_py(py, &json!(links))
    }

    /// What opening did beyond reading: seam models relinked to grid folders found beside the project, and folders
    /// found neither where they were nor beside it.
    #[getter]
    fn open_notes(&self) -> Vec<String> {
        self.inner.open_notes().iter().chain(self.inner.converted()).cloned().collect()
    }

    /// Shows or hides a layer by name, as its tick in the app does: display state, saved with the project, not a run
    /// and not undone. False if no layer has that name.
    fn set_layer_visible(&mut self, layer: &str, visible: bool) -> bool {
        match self.inner.project().layer_named(layer).map(|l| l.id) {
            Some(id) => {
                self.inner.set_layer_visible(id, visible);
                true
            }
            None => false,
        }
    }

    /// Every command: its name, summary, inputs, parameters and outputs.
    fn commands(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        to_py(py, &json!(self.inner.registry().specs()))
    }

    /// Takes the last run off the project; returns its id, or None if there is nothing to undo.
    fn undo(&mut self) -> Option<String> {
        self.inner.undo().map(|run| json!(run).as_str().unwrap_or_default().to_string())
    }

    /// Puts the last undone run back; returns its id, or None if there is nothing to redo.
    fn redo(&mut self) -> Option<String> {
        self.inner.redo().map(|run| json!(run).as_str().unwrap_or_default().to_string())
    }

    #[getter]
    fn can_undo(&self) -> bool {
        self.inner.project().can_undo()
    }

    #[getter]
    fn can_redo(&self) -> bool {
        self.inner.project().can_redo()
    }

    fn __repr__(&self) -> String {
        let project = self.inner.project();
        format!("<zd.Session: {} objects on {} layers>", project.objects().count(), project.layers().len())
    }
}

/// Opens a `.zdp` project file, or an older `<name>.zdproj` folder: the same as `zd.Session.open(path)`.
#[pyfunction]
fn open(py: Python<'_>, path: PathBuf) -> PyResult<PySession> {
    PySession::open(py, path)
}

/// Python access to the Zovlyn Pit Design Engine.
#[pymodule]
fn zd(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySession>()?;
    m.add_function(wrap_pyfunction!(open, m)?)?;
    let py = m.py();
    m.add("Error", py.get_type::<Error>())?;
    m.add("CommandError", py.get_type::<CommandError>())?;
    m.add("ProjectError", py.get_type::<ProjectError>())?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(licence, m)?)?;
    #[cfg(not(feature = "every-module"))]
    apply_licence(&zd_licence::check_this_machine());
    Ok(())
}

/// The licence this machine holds (decision 0098): `import zd` runs the modules a licence turns on only if it lists
/// Python; otherwise only the Viewer's commands run.
#[cfg(not(feature = "every-module"))]
fn apply_licence(status: &zd_licence::Status) {
    use zd_commands::modules::{set_licence_stamp, set_modules_on};
    let on: Vec<zd_commands::Module> = if status.has("python") { status.modules.iter().filter_map(|m| zd_commands::Module::from_name(m)).collect() } else { Vec::new() };
    set_modules_on(on);
    set_licence_stamp(status.stamp());
}

impl PySession {
    /// A table by its id, cloned, or why not.
    fn table_of(&self, table: &str) -> PyResult<zd_core::Table> {
        match &self.inner.project().object(object_id(table)?).ok_or_else(|| PyValueError::new_err(format!("no object {table}")))?.body {
            Body::Table(t) => Ok((**t).clone()),
            _ => Err(PyValueError::new_err(format!("{table} isn't a table"))),
        }
    }

    /// Parameter tables as edited, `{name or id: CSV text}`, each read and checked, by id.
    fn edited_tables(&self, tables: Option<std::collections::BTreeMap<String, String>>) -> PyResult<Vec<(zd_core::ObjectId, std::sync::Arc<zd_core::ParameterTable>)>> {
        let project = self.inner.project();
        let mut edited = Vec::new();
        for (key, csv) in tables.unwrap_or_default() {
            let found = object_id(&key).ok().and_then(|i| project.object(i)).or_else(|| project.objects().find(|o| o.name == key && matches!(o.body, Body::ParameterTable(_))));
            let object = found.ok_or_else(|| PyValueError::new_err(format!("no parameter table {key}")))?;
            let parsed = zd_core::ParameterTable::from_csv(&csv).map_err(|e| PyValueError::new_err(format!("{key}: {e}")))?;
            edited.push((object.id, std::sync::Arc::new(parsed)));
        }
        Ok(edited)
    }

    /// The case `step_case` keeps for a table, or why there's none.
    fn kept_case(&self, table: &str) -> PyResult<&zd_commands::builtin::CaseAtStep> {
        let id = object_id(table)?;
        self.steps.get(&id).ok_or_else(|| PyValueError::new_err(format!("no case kept for {table}: open it at a step with step_case first")))
    }
}

/// What this machine's licence says, where it stands, the modules on and this machine's code, as a dict.
#[pyfunction]
fn licence(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let status = serde_json::to_value(zd_licence::check_this_machine()).map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_py(py, &status)
}

fn object_id(id: &str) -> PyResult<ObjectId> {
    serde_json::from_value(Value::String(id.to_string())).map_err(|_| PyValueError::new_err(format!("'{id}' is not an object id")))
}

fn summary(project: &Project, object: &Object) -> Value {
    let layer = project.layer(object.layer).map(|l| l.name.clone()).unwrap_or_default();
    json!({
        "id": object.id,
        "name": object.name,
        "layer": layer,
        "kind": object.kind(),
        "revision": object.revision,
        "attributes": object.attributes,
    })
}

/// The lowest and highest corner of the object's geometry, or None (a seam model, or no geometry).
fn bounds(body: &Body) -> Option<[[f64; 3]; 2]> {
    let corners = |points: &[[f64; 3]]| {
        points.iter().fold(None, |acc: Option<[[f64; 3]; 2]>, p| match acc {
            None => Some([*p, *p]),
            Some([lo, hi]) => Some([[0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))]),
        })
    };
    match body {
        Body::String(line) => corners(&line.vertices),
        Body::Surface(s) => s.mesh().bounds().map(|b| [b.min, b.max]),
        Body::Solid(s) => s.mesh().bounds().map(|b| [b.min, b.max]),
        Body::Grid(g) => {
            let [lo, hi] = g.z_range()?;
            let far = [g.origin[0] + (g.cols - 1) as f64 * g.cell_size[0], g.origin[1] + (g.rows - 1) as f64 * g.cell_size[1]];
            Some([[g.origin[0], g.origin[1], lo], [far[0], far[1], hi]])
        }
        Body::SeamModel(_) | Body::FaceDesign(_) | Body::Workflow(_) | Body::ParameterTable(_) | Body::Dataflow(_) | Body::Table(_) | Body::Script(_) | Body::Schedule(_) => None,
    }
}

/// The measurements Properties shows in the app.
fn measures(body: &Body) -> Value {
    match body {
        Body::String(line) => json!({
            "points": line.vertices,
            "closed": line.closed,
            "length": line.length(),
            "plan_length": line.plan_length(),
            "plan_area": line.plan_area(),
        }),
        Body::Surface(s) => json!({
            "vertices": s.mesh().vertices.len(),
            "triangles": s.mesh().triangle_count(),
            "area": s.mesh().area(),
            "validity": s.validity(),
            "crossings": s.crossings(),
        }),
        Body::Solid(s) => json!({
            "vertices": s.mesh().vertices.len(),
            "triangles": s.mesh().triangle_count(),
            "area": s.mesh().area(),
            "volume": s.volume(),
            "pieces": s.pieces(),
            "validity": s.validity(),
            "crossings": s.crossings(),
        }),
        Body::Grid(g) => json!({
            "origin": g.origin,
            "cell_size": g.cell_size,
            "cols": g.cols,
            "rows": g.rows,
            "nulls": g.null_count(),
            "z_range": g.z_range(),
        }),
        Body::SeamModel(m) => json!({ "model": **m }),
        Body::FaceDesign(d) => json!({ "design": **d }),
        Body::Workflow(w) => json!({ "workflow": **w }),
        Body::ParameterTable(table) => json!({ "parameters": **table, "csv": table.to_csv() }),
        Body::Dataflow(d) => json!({ "dataflow": **d }),
        Body::Script(s) => json!({ "script": **s }),
        Body::Schedule(s) => json!({ "schedule": **s }),
        Body::Table(table) => table_json(table),
    }
}

/// A table's columns by name, each a list of its values (None where there's none), and their units; its inputs and steps
/// (decision 0117) as `table.add_step` takes them.
fn table_json(table: &zd_core::Table) -> Value {
    json!({
        "rows": table.rows(),
        "inputs": table.inputs,
        "steps": table.steps,
        "views": table.views,
        "charts": table.charts,
        "checks": table.checks,
        "units": table.columns.iter().map(|c| (c.name.clone(), json!(c.unit))).collect::<serde_json::Map<String, Value>>(),
        "columns": table.columns.iter().map(|c| (c.name.clone(), match &c.values {
            zd_core::ColumnValues::Number(v) => json!(v),
            zd_core::ColumnValues::Text(v) => json!(v),
        })).collect::<serde_json::Map<String, Value>>(),
    })
}

/// A JSON value as Python objects, through Python's `json` module.
fn to_py(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    let text = serde_json::to_string(value).map_err(|e| Error::new_err(e.to_string()))?;
    Ok(py.import("json")?.call_method1("loads", (text,))?.unbind())
}

/// Python objects as a JSON value. Paths (`pathlib.Path`) become their text; anything else JSON
/// cannot hold is a `TypeError`.
fn from_py(object: &Bound<'_, PyAny>) -> PyResult<Value> {
    let py = object.py();
    let options = PyDict::new(py);
    options.set_item("default", py.import("os")?.getattr("fspath")?)?;
    options.set_item("allow_nan", false)?;
    let text: String = py.import("json")?.call_method("dumps", (object,), Some(&options))?.extract()?;
    serde_json::from_str(&text).map_err(|e| PyValueError::new_err(format!("parameters: {e}")))
}

/// A brief's keywords read as the engine's `BriefFor`.
fn brief_of(brief: Option<&Bound<'_, PyDict>>) -> PyResult<zd_commands::builtin::BriefFor> {
    let value = match brief {
        Some(d) => from_py(d.as_any())?,
        None => json!({}),
    };
    serde_json::from_value(value).map_err(|e| CommandError::new_err(e.to_string()))
}
