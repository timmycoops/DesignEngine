//! A column run again to be looked at: a step's units, a formula's lines, a table's column as it stands with unsaved edits.

use super::*;

/// Runs a solid's block column through a dataflow (as given, saved or not) up to its formula step `step`, then traces the
/// formula on the unit the solid is part of. Nothing is kept.
pub fn formula_trace(get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, dataflow: &Arc<Dataflow>, p: &RunReservesParams, step: &str, solid: ObjectId) -> Result<FormulaTraceView, CommandError> {
    let prepared = prepare_flow("dataflow", dataflow, get, p, true)?;
    let (key, blocks) = prepared.columns.iter().find(|(_, blocks)| blocks.iter().any(|b| b.id == solid)).ok_or_else(|| CommandError::Invalid("the picked solid isn't one of the blocks run".into()))?;
    let (mut run, input_volume) = begin_column(&prepared, key, blocks).map_err(|s| CommandError::Invalid(s.why))?;
    let mut traced = None;
    for (i, (name, s, settings)) in prepared.steps.iter().enumerate() {
        if name == step {
            match s {
                StepRun::Formula(f) => traced = Some((f.clone(), settings.clone())),
                StepRun::Allocation(a) => return allocation_trace(&mut run, &prepared, a, settings),
                StepRun::BuiltIn(_) => return Err(CommandError::Invalid(format!("{step} isn't a formula step"))),
            }
            break;
        }
        run_checked(&mut run, &prepared, i, input_volume).map_err(CommandError::Invalid)?;
    }
    let (formula, settings) = traced.ok_or_else(|| CommandError::Invalid(format!("{step} isn't a step the dataflow runs (is it off?)")))?;
    let id = solid.to_string();
    let origins = run.column.origins();
    let of_solid = |u: &Unit| {
        origins[u.origin as usize].object == id || u.joined.is_some_and(|j| run.column.joins()[j as usize].benches.iter().any(|b| origins[b.origin as usize].object == id))
    };
    let at = (0..run.column.len()).find(|&i| of_solid(&run.column.units()[i]) && run.column.units()[i].became.is_none()).or_else(|| (0..run.column.len()).find(|&i| of_solid(&run.column.units()[i])));
    let at = at.ok_or_else(|| CommandError::Invalid("the picked solid has no unit at this step".into()))?;
    Ok(trace_at(&run, &prepared, &formula, &settings, at))
}

/// A formula traced on the unit at `at` of a column brought up to its step: the unit as the formula finds it, whether
/// its filter takes it, the lines that ran with their values, what it read and set, what it printed, where it stopped.
pub(super) fn trace_at(run: &ColumnRun<'_>, prepared: &Prepared, formula: &zd_script::Formula, settings: &DataflowStep, at: usize) -> FormulaTraceView {
    let (input, which) = formula_input(run, settings, &prepared.declared);
    let u = &run.column.units()[at];
    let unit = format!("{} {}{}", u.in_situ.seam, u.in_situ.material, u.bench.as_ref().map_or(String::new(), |b| format!(", bench {}", b.label)));
    let before = run.column.fields().list().iter().zip(u.values()).map(|(f, v)| (f.name.clone(), v.is_finite().then_some(*v))).collect();
    let trace = formula.trace(&input, at);
    let show = |v: &zd_script::ScriptValue| v.to_string();
    FormulaTraceView {
        block: run.name_of(at),
        unit,
        fits: which.contains(&at),
        before,
        lines: trace.lines.into_iter().map(|l| TraceLineView { line: l.line, text: l.text, values: l.values }).collect(),
        reads: trace.events.iter().filter_map(|e| match e { zd_script::Event::Read { what, value } => Some((what.clone(), show(value))), _ => None }).collect(),
        sets: trace.sets.iter().map(|(k, v)| (k.clone(), show(v))).collect(),
        said: trace.said,
        stopped: trace.stopped.map(|p| super::super::formulas::FormulaProblem { message: p.message, line: p.line }),
    }
}

/// An allocation step traced on a column brought up to it (Waste allocation plan, decision 4): the whole column's run, line
/// by line, as the notebook shows a formula's on a unit; what it read, set and printed, and where it stopped.
pub(super) fn allocation_trace(run: &mut ColumnRun<'_>, prepared: &Prepared, allocation: &zd_script::Allocation, settings: &DataflowStep) -> Result<FormulaTraceView, CommandError> {
    let block = run.column.key.words();
    let units = run.column.len();
    let trace = run_allocation(run, allocation, settings, &prepared.declared, true).map_err(CommandError::Invalid)?.expect("traced");
    let show = |v: &zd_script::ScriptValue| v.to_string();
    Ok(FormulaTraceView {
        block,
        unit: format!("the column, {units} units"),
        fits: true,
        before: Vec::new(),
        lines: trace.lines.into_iter().map(|l| TraceLineView { line: l.line, text: l.text, values: l.values }).collect(),
        reads: trace.events.iter().filter_map(|e| match e { zd_script::Event::Read { what, value } => Some((what.clone(), show(value))), _ => None }).collect(),
        sets: trace.sets.iter().map(|(k, v)| (k.clone(), show(v))).collect(),
        said: trace.said,
        stopped: trace.stopped.map(|p| super::super::formulas::FormulaProblem { message: p.message, line: p.line }),
    })
}

/// The column after each of the dataflow's steps, for one block: the canvas's before and after (decision 0072, point 7).
pub fn reserves_preview(get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, p: &RunReservesParams, case: &str, path: &[String]) -> Result<Vec<StepView>, CommandError> {
    let prepared = prepare(get, p)?;
    let key = ColumnKey { case: case.to_string(), path: path.to_vec() };
    let blocks = prepared.columns.get(&key).ok_or_else(|| CommandError::Invalid(format!("no blocks of case {case} at {}", key.words())))?;
    let mut views = Vec::new();
    run_column(&prepared, &key, blocks, Some(&mut views)).map_err(|s| CommandError::Invalid(s.why))?;
    Ok(views)
}

/// Runs the column a node of a reserves table sits in (a block, or a seam or bench of it) through the dataflow again,
/// with the table's setup as it is now, as Run again reads it (decision 0129, workstream 4): what a Run would give
/// today; or through `dataflow` as given, one being edited (decision 0081). Nothing is kept. A node above a column (a
/// pit, a strip) is refused, as is a table with no setup.
pub fn table_column(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId, node: &[String], unsaved: &Unsaved) -> Result<ColumnSteps, CommandError> {
    let get = unsaved.reader(project)?;
    let opened = open_column(project, log, &get, table, node, unsaved.dataflow.as_ref())?;
    let blocks = &opened.prepared.columns[&opened.key];
    let mut steps = Vec::new();
    run_column(&opened.prepared, &opened.key, blocks, Some(&mut steps)).map_err(|s| CommandError::Invalid(s.why))?;
    let fields = opened.prepared.fields.list().iter().map(|f| ColumnField { name: f.name.clone(), unit: unit_of_kind(f.kind), kind: f.kind, rule: f.rule.clone() }).collect();
    Ok(ColumnSteps {
        column: opened.key.path.clone(),
        case: opened.key.case.clone(),
        dataflow: opened.prepared.name.clone(),
        dataflow_id: opened.dataflow_id,
        fields,
        tables: opened.tables,
        table_ids: opened.table_ids,
        blocks: blocks.iter().map(|b| b.name.clone()).collect(),
        model: opened.model,
        horizons: opened.prepared.horizons.len(),
        edited: !opened.unsaved.is_empty(),
        unsaved: opened.unsaved,
        failing: opened.prepared.failing.clone(),
        steps,
        changed: opened.changed,
    })
}

/// A formula step of a table's column traced on one unit (decision 0081): the column run up to `step` (its place in
/// the notebook, 1 being the first step after the column as input), then the formula traced on the unit with id `unit`
/// as it stands there. On the saved dataflow, or `dataflow` as edited. Nothing is kept.
pub fn column_trace(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId, node: &[String], step: usize, unit: UnitId, unsaved: &Unsaved) -> Result<FormulaTraceView, CommandError> {
    let get = unsaved.reader(project)?;
    let opened = open_column(project, log, &get, table, node, unsaved.dataflow.as_ref())?;
    let prepared = &opened.prepared;
    let (name, s, settings) = step.checked_sub(1).and_then(|i| prepared.steps.get(i)).ok_or_else(|| CommandError::Invalid(format!("the dataflow runs {} steps, not {step}", prepared.steps.len())))?;
    if matches!(s, StepRun::BuiltIn(_)) {
        return Err(CommandError::Invalid(format!("{name} is built in, not a formula: it has no lines to trace")));
    }
    let (mut run, input_volume) = begin_column(prepared, &opened.key, &prepared.columns[&opened.key]).map_err(|s| CommandError::Invalid(s.why))?;
    for i in 0..step - 1 {
        run_checked(&mut run, prepared, i, input_volume).map_err(CommandError::Invalid)?;
    }
    let formula = match s {
        StepRun::Formula(f) => f,
        StepRun::Allocation(a) => return allocation_trace(&mut run, prepared, a, settings),
        StepRun::BuiltIn(_) => unreachable!("refused above"),
    };
    let at = run.column.position(unit).ok_or_else(|| CommandError::Invalid(format!("the column has no unit {unit} at {name}")))?;
    let mut view = trace_at(&run, prepared, formula, settings, at);
    // A unit the step's filter leaves out isn't run on, so no line ran for it: the cell says so, and shows none.
    if !view.fits {
        view.lines.clear();
        view.reads.clear();
        view.sets.clear();
        view.said.clear();
        view.stopped = None;
    }
    Ok(view)
}

/// Every column of a reserves table's case run through its dataflow to `step` (how many steps, 0 for the columns as
/// input), with the settings of the run that made the table, read from the log as Open its column reads them; the units
/// after it as a table. Run on demand and never kept: on what's saved, or `unsaved` as edited. A column that stops on
/// the way is said, and the rest go on.
pub fn units_at_step(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId, step: usize, unsaved: &Unsaved) -> Result<StepUnits, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    if !matches!(object.body, Body::Table(_)) {
        return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() });
    }
    let mut p = rerun_params(project, log, table, &[])?;
    p.table = None;
    p.previous = None;
    let read = unsaved.reader(project)?;
    let get = crate::objects_own::with_calculated(project, &p.blocks, &read);
    let prepared = match &unsaved.dataflow {
        Some(edited) => prepare_flow(&get(p.dataflow)?.name, edited, &get, &p, true)?,
        None => prepare(&get, &p)?,
    };
    if step > prepared.steps.len() {
        return Err(CommandError::Invalid(format!("the dataflow runs {} steps, not {step}", prepared.steps.len())));
    }
    let case = crate::reserves_view::case_of(&object.attributes);
    let columns: Vec<(&ColumnKey, &Vec<Arc<Object>>)> = prepared.columns.iter().filter(|(k, _)| k.case == case).collect();
    let ran = super::super::in_parallel(&columns, |(key, blocks)| -> Result<Vec<UnitView>, String> {
        let (mut run, input_volume) = begin_column(&prepared, key, blocks).map_err(|s| s.why)?;
        for i in 0..step {
            run_checked(&mut run, &prepared, i, input_volume)?;
        }
        Ok(view(&run, "", Vec::new()).units)
    });
    let keys: Vec<&ColumnKey> = columns.iter().map(|(k, _)| *k).collect();
    Ok(step_units(&prepared, step, &keys, ran))
}

/// The units of each column at a step as a table, a row a unit (Tables and scripts plan, decision 10): each column's
/// units, or why it stopped before the step.
pub(super) fn step_units(prepared: &Prepared, step: usize, keys: &[&ColumnKey], ran: Vec<Result<Vec<UnitView>, String>>) -> StepUnits {
    let columns: Vec<(&ColumnKey, ())> = keys.iter().map(|k| (*k, ())).collect();
    let fields = prepared.fields.list();
    let upper = prepared.upper.clone();
    let words = ["seam", "horizon", "material", "bench", "became", "section", "rom"];
    let mut text: Vec<Vec<Option<String>>> = vec![Vec::new(); upper.len() + 1 + words.len()];
    let mut numbers: Vec<Vec<Option<f64>>> = vec![Vec::new(); fields.len()];
    let word_fields: Vec<String> = prepared.dataflow.words.iter().map(|w| w.name.clone()).collect();
    let mut word_values: Vec<Vec<Option<String>>> = vec![Vec::new(); word_fields.len()];
    let mut stopped = Vec::new();
    for ((key, _), units) in columns.iter().zip(ran) {
        let units = match units {
            Ok(units) => units,
            Err(why) => {
                stopped.push(why);
                continue;
            }
        };
        for u in units {
            let bench = u.bench.clone().unwrap_or_default();
            let name = [key.path.join(" "), u.horizon.clone(), bench.clone(), u.became.clone().unwrap_or_default()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            let labels = [Some(u.seam.clone()), Some(u.horizon.clone()), Some(u.material.clone()), u.bench.clone(), u.became.clone(), u.section.clone(), u.rom.clone()];
            for (i, w) in key.path.iter().enumerate() {
                text[i].push(Some(w.clone()));
            }
            text[upper.len()].push(Some(name));
            for (k, w) in labels.into_iter().enumerate() {
                text[upper.len() + 1 + k].push(w.filter(|w| !w.is_empty()));
            }
            for (f, column) in fields.iter().zip(numbers.iter_mut()) {
                column.push(u.values.get(&f.name).copied().filter(|v| v.is_finite()));
            }
            for (w, column) in word_fields.iter().zip(word_values.iter_mut()) {
                column.push(u.words.get(w).cloned().filter(|w| !w.is_empty()));
            }
        }
    }
    let names: Vec<&str> = upper.iter().map(String::as_str).chain(std::iter::once("name")).chain(words).collect();
    let mut table_columns: Vec<TableColumn> = names.iter().zip(text).map(|(n, v)| TableColumn::text(n, v)).collect();
    // Its word fields after its labels (Waste allocation plan, decision 2).
    table_columns.extend(word_fields.iter().zip(word_values).map(|(n, v)| TableColumn::text(n, v)));
    for (f, v) in fields.iter().zip(numbers) {
        // A field named as a label (a dataflow with a `seam` field) keeps the label's column; its numbers are left out.
        if names.contains(&f.name.as_str()) {
            continue;
        }
        table_columns.push(TableColumn { name: f.name.clone(), unit: unit_of_kind(f.kind).to_string(), rule: Some(f.rule.clone()), basis: None, kind: zd_core::ColumnKind::Written, values: zd_core::ColumnValues::Number(v) });
    }
    let step_name = if step == 0 { "as input".to_string() } else { prepared.steps[step - 1].0.clone() };
    // Shown as a grid and never stored: its levels are named as its words columns (decision 0129, workstream 3).
    let mut table = Table { columns: table_columns, calculated: Vec::new(), objects: false, ..Default::default() };
    table.name_levels_from_words();
    StepUnits { step: step_name, upper, columns: columns.len(), stopped, table }
}

/// A table's column made ready to run: the dataflow prepared with the table's setup as it is now, the column's key,
/// the tables read by name, and what has changed since the column was last run.
pub(super) struct OpenedColumn {
    prepared: Prepared,
    dataflow_id: ObjectId,
    key: ColumnKey,
    tables: Vec<String>,
    table_ids: Vec<Option<ObjectId>>,
    /// The seam model the run named, by name.
    model: Option<String>,
    changed: Vec<String>,
    /// What it's run on as edited, by name: the dataflow, and the edited tables among those it reads.
    unsaved: Vec<String>,
}

/// What of a table's setup, read as a run's settings now, differs from the settings a run was given: each in a
/// planner's words, none where a Run today would be given the same.
pub(super) fn setup_changed(ran: &RunReservesParams, now: &RunReservesParams) -> Vec<&'static str> {
    fn json<T: Serialize>(v: &T) -> serde_json::Value {
        serde_json::to_value(v).unwrap_or_default()
    }
    let same = |a: &dyn Fn(&RunReservesParams) -> serde_json::Value| a(ran) == a(now);
    let blocks = |p: &RunReservesParams| {
        let mut ids: Vec<String> = p.blocks.iter().map(|id| id.to_string()).collect();
        ids.sort_unstable();
        ids.dedup();
        json(&ids)
    };
    let mut out = Vec::new();
    let mut note = |same: bool, what: &'static str| {
        if !same {
            out.push(what);
        }
    };
    note(ran.dataflow == now.dataflow, "its dataflow");
    note(same(&|p| json(&p.add_ons)), "its add-on dataflows");
    note(same(&|p| json(&p.tables)), "its parameter tables");
    note(same(&|p| json(&p.parameters)), "its own parameter rows");
    note(ran.model == now.model && ran.stack == now.stack, "its seam model");
    note(same(&|p| json(&p.sources)), "where its fields come from");
    note(same(&|p| json(&p.input)), "its input table");
    note(same(&blocks), "the blocks it picks");
    out
}

pub(super) fn open_column(project: &zd_core::Project, log: &[crate::LogEntry], get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, table: ObjectId, node: &[String], dataflow: Option<&Arc<Dataflow>>) -> Result<OpenedColumn, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(t) = &object.body else {
        return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() });
    };
    // The table's setup as it is now, as Run again reads it, into no table: the settings a preview runs on.
    let mut p = rerun_params(project, log, table, &[])?;
    p.table = None;
    p.previous = None;
    // The run that last wrote this node's column (decision 0085): what it's read against for what has changed since. A
    // node's words start with its column's, so they're checked against what each run again took. A table whose run
    // isn't in the log has nothing to be read against.
    let wrote = table_run(log, object).map(|record| run_for_column(log, record.run, node).unwrap_or(record));
    let mut changed: Vec<String> = Vec::new();
    if let Some(record) = wrote {
        let mut gone = 0;
        // The table itself, revised by a run again into it, isn't a change to what it was made from.
        for read in read_since(project, log, record, object, true) {
            match read {
                ReadSince::Block(name) | ReadSince::Other(name) => changed.push(name),
                ReadSince::Gone => gone += 1,
            }
        }
        if gone > 0 {
            changed.push(format!("{gone} object{} deleted since", plural(gone)));
        }
        // The setup itself, where it no longer says what that run was given.
        if let Ok(mut ran) = serde_json::from_value::<RunReservesParams>(record.params.clone()) {
            // A run before the table owned its recipe named the originals; its own copies are what it reads now (0112).
            onto_own_copies(project, table, &mut ran);
            ran.blocks.retain(|id| project.object(*id).is_some());
            // A parameter put on since that gives nothing new isn't a change (0157).
            if let (Some(then), Some(now)) = (&ran.tables, &p.tables)
                && super::super::parameters_new::same_list(project, then, now)
            {
                ran.tables = p.tables.clone();
            }
            let differs = setup_changed(&ran, &p);
            if !differs.is_empty() {
                changed.push(format!("{}'s setup ({})", object.name, differs.join(", ")));
            }
        }
    }
    let saved = get(p.dataflow)?;
    let calculated = crate::objects_own::with_calculated(project, &p.blocks, get);
    let get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError> = &calculated;
    let prepared = match dataflow {
        Some(edited) => prepare_flow(&saved.name, edited, get, &p, true)?,
        None => prepare(get, &p)?,
    };
    let mut tables: Vec<String> = Vec::new();
    let mut table_ids: Vec<Option<ObjectId>> = Vec::new();
    if p.parameters.is_some() {
        tables.push("the run's own rows".into());
        table_ids.push(None);
    }
    let mut unsaved: Vec<String> = dataflow.map(|_| saved.name.clone()).into_iter().collect();
    for &id in &prepared.dataflow.parameters {
        let name = crate::gone::name_now_or_last(project, log, id, "a table since deleted");
        // A table read as edited is said by name: the lookup gave it in place of the saved one.
        if get(id).ok().zip(project.object(id)).is_some_and(|(read, stored)| !Arc::ptr_eq(&read, stored)) {
            unsaved.push(name.clone());
        }
        tables.push(name);
        table_ids.push(project.object(id).map(|_| id));
    }
    // The node's words by the table's levels; the column is the words of the dataflow's levels above the seam.
    let levels = crate::reserves_view::levels(t);
    let mut column = Vec::with_capacity(prepared.upper.len());
    for attribute in &prepared.upper {
        let at = levels.iter().position(|l| l.eq_ignore_ascii_case(attribute)).ok_or_else(|| CommandError::Invalid(format!("{} has no {attribute} level", object.name)))?;
        let word = node.get(at).ok_or_else(|| CommandError::Invalid(format!("pick a {} or below it: a column is one {}", prepared.upper.join(", "), prepared.upper.last().map_or("block", String::as_str))))?;
        column.push(word.clone());
    }
    let case = crate::reserves_view::case_of(&object.attributes);
    let key = ColumnKey { case: case.clone(), path: column };
    if !prepared.columns.contains_key(&key) {
        return Err(CommandError::Invalid(format!("no blocks of case {case} at {} now", key.words())));
    }
    let model = p.model.map(|id| crate::gone::name_now_or_last(project, log, id, "a seam model since deleted"));
    Ok(OpenedColumn { prepared, dataflow_id: p.dataflow, key, tables, table_ids, model, changed, unsaved })
}
