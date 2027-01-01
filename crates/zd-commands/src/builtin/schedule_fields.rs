//! A scenario's reporting fields worked out for its Output schedule (decision 0130, S4): each field of the scheduled
//! table its Reporting fields part names, carried by each task of the process named in proportion to what the task dug
//! of its leaf, from the table as it is now. Nothing is written: a field added shows at once, and a table changed since
//! the run is said.

use std::collections::HashMap;

use serde::Serialize;
use zd_core::{Body, ColumnValues, Object, ObjectId, Project, Table};
use zd_sched::fields::{Carried, ReportField};

use super::schedule_results::TasksView;

/// A reporting field as the Output schedule shows it.
#[derive(Debug, Clone, Serialize)]
pub struct ReportFieldView {
    /// The name it's shown by.
    pub name: String,
    pub field: String,
    pub process: String,
    pub unit: String,
    /// Its rule in a planner's words: `adds up`, `weighted by coal_t`.
    pub rule: String,
    /// Over the whole schedule.
    pub total: Option<f64>,
    /// Each task's own value, as the lines show it: what it carried of a field that adds up, its leaf's value of a
    /// quality or a ratio; none on a task that doesn't carry it.
    pub each: Vec<Option<f64>>,
}

/// The reporting fields worked out: shown, their parts for the periods to cut, and what couldn't be read.
#[derive(Debug, Default)]
pub(crate) struct Reported {
    pub views: Vec<ReportFieldView>,
    pub carried: Vec<Carried>,
    pub said: Vec<String>,
}

fn table_of(project: &Project, id: ObjectId) -> Option<(&Object, &Table)> {
    let o = project.object(id)?;
    match &o.body {
        Body::Table(t) => Some((&**o, &**t)),
        _ => None,
    }
}

/// The scenario's reporting fields part read: none where it has none (each process's quantity and the strip ratio are
/// reported all the same).
pub(crate) fn report_fields(project: &Project, id: ObjectId) -> Result<Vec<ReportField>, String> {
    let Some(Body::Schedule(s)) = project.object(id).map(|o| &o.body) else { return Ok(Vec::new()) };
    match s.fields.and_then(|f| table_of(project, f)) {
        Some((_, t)) => zd_sched::fields::from_table(t),
        None => Ok(Vec::new()),
    }
}

/// A scenario's processes as its table of them has them now; none where that can't be read.
pub(crate) fn scenario_processes(project: &Project, setup: &zd_core::Schedule) -> Vec<zd_sched::Process> {
    let Some((_, t)) = setup.processes.and_then(|p| table_of(project, p)) else { return Vec::new() };
    let worked = crate::table_calc::with_worked_out(t, &|_| true, project).ok().and_then(|(w, _)| w);
    zd_sched::inputs::processes_from_table(worked.as_ref().unwrap_or(t)).unwrap_or_default()
}

/// Each leaf's row of the table, by its words on the run's levels, case-blind; none where the table hasn't it.
pub(crate) fn leaf_rows(worked: &Table, levels: &[String], leaves: &[Vec<String>]) -> Vec<Option<usize>> {
    // One key a place, its words end to end: a large mine has 140,000 of them, and a string a word took most of the time.
    fn put(key: &mut String, word: &str) {
        let word = word.trim();
        if word.is_ascii() {
            key.extend(word.chars().map(|c| c.to_ascii_lowercase()));
        } else {
            key.push_str(&word.to_lowercase());
        }
        key.push('\u{1f}');
    }
    let columns: Vec<Option<&ColumnValues>> = levels.iter().map(|l| worked.columns.iter().find(|c| c.name.eq_ignore_ascii_case(l)).map(|c| &c.values)).collect();
    let mut row_of: HashMap<String, usize> = HashMap::with_capacity(worked.rows());
    for r in (0..worked.rows()).rev() {
        let mut key = String::new();
        for c in &columns {
            match c {
                Some(ColumnValues::Text(v)) => put(&mut key, v[r].as_deref().unwrap_or("")),
                Some(ColumnValues::Number(v)) => put(&mut key, &v[r].map(|x| x.to_string()).unwrap_or_default()),
                None => put(&mut key, ""),
            }
        }
        row_of.insert(key, r);
    }
    let mut key = String::new();
    leaves
        .iter()
        .map(|words| {
            key.clear();
            words.iter().for_each(|w| put(&mut key, w));
            row_of.get(key.as_str()).copied()
        })
        .collect()
}

/// The reporting fields of a schedule over the tasks of its output: `levels` and `leaves` as the results view has them,
/// `processes` the output's processes, in the tasks' order.
pub(crate) fn reported(project: &Project, id: ObjectId, output: &Object, levels: &[String], leaves: &[Vec<String>], tasks: &TasksView, processes: &[String]) -> Reported {
    let mut out = Reported::default();
    let fields = match report_fields(project, id) {
        Ok(f) => f,
        Err(e) => {
            out.said.push(e);
            return out;
        }
    };
    if fields.is_empty() {
        return out;
    }
    let Some(Body::Schedule(s)) = project.object(id).map(|o| &o.body) else { return out };
    let Some((table_object, table)) = s.table.and_then(|t| table_of(project, t)) else {
        out.said.push("no table is scheduled, so no field can be reported".into());
        return out;
    };
    if let Some((_, revision)) = super::schedule_setup::ran_on(&output.attributes)
        && !table_object.reads_as_at(revision)
    {
        out.said.push(format!("{} has changed since this run: its fields are read as it is now. Run again to match them to what was dug.", table_object.name));
    }
    let worked = crate::table_calc::with_worked_out(table, &|_| true, project).ok().and_then(|(w, _)| w);
    let worked = worked.as_ref().unwrap_or(table);

    let leaf_row = leaf_rows(worked, levels, leaves);
    let task_row: Vec<Option<usize>> = tasks.leaf.iter().map(|l| leaf_row.get(*l as usize).copied().flatten()).collect();

    // The field each process digs, from the scenario's processes.
    let process_field: HashMap<String, String> = scenario_processes(project, s).into_iter().map(|p| (p.name.to_lowercase(), p.field)).collect();
    let of = TasksCarrying { table_name: &table_object.name, table, worked, processes, process_field: &process_field, process: &tasks.process, done: &tasks.done, row: &task_row };
    let read = carried(fields, of);
    out.views = read.views;
    out.carried = read.carried;
    out.said.extend(read.said);
    out
}

/// A run's tasks and the table they carry fields of, as it's scheduled and with its calculated columns worked out.
pub(crate) struct TasksCarrying<'a> {
    pub table_name: &'a str,
    pub table: &'a Table,
    pub worked: &'a Table,
    pub processes: &'a [String],
    /// The field each process digs, by its name in lower case.
    pub process_field: &'a HashMap<String, String>,
    /// Each task's process, what it dug and its row of the table.
    pub process: &'a [u32],
    pub done: &'a [f64],
    pub row: &'a [Option<usize>],
}

/// Reporting fields carried by a run's tasks, each in proportion to what it dug of its leaf.
pub(crate) fn carried(fields: Vec<ReportField>, of: TasksCarrying<'_>) -> Reported {
    let mut out = Reported::default();
    let TasksCarrying { table_name, table, worked, processes, process_field, process, done, row: task_row } = of;
    let numbers = |name: &str| -> Option<&Vec<Option<f64>>> {
        let c = worked.columns.iter().find(|c| c.name == name).or_else(|| worked.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)))?;
        match &c.values {
            ColumnValues::Number(v) => Some(v),
            ColumnValues::Text(_) => None,
        }
    };

    for f in fields {
        let Some(p) = processes.iter().position(|x| x.eq_ignore_ascii_case(&f.process)) else {
            out.said.push(format!("{}: this run has no process {} to carry it ({})", f.shown, f.process, processes.join(", ")));
            continue;
        };
        let Some(quantity) = process_field.get(&processes[p].to_lowercase()).and_then(|q| numbers(q)) else {
            out.said.push(format!("{}: the field {} digs can't be read from {}", f.shown, processes[p], table_name));
            continue;
        };
        let Some(values) = numbers(&f.field) else {
            out.said.push(format!("{}: {} has no field of numbers {}", f.shown, table_name, f.field));
            continue;
        };
        let column = worked.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&f.field)).expect("found by numbers");
        let rule = table.column(&column.name).and_then(|c| c.rule.clone()).or_else(|| table.calculated.iter().find(|c| c.name == column.name).map(|c| c.rule.clone()));
        let Some(rule) = rule else {
            out.said.push(format!("{}: {} has no rule to add it up by: give it one on Build's fields", f.shown, column.name));
            continue;
        };
        // The part of its leaf's quantity each task of the process dug.
        let share: Vec<f64> = (0..process.len())
            .map(|t| match (process[t] as usize == p, task_row[t].and_then(|r| quantity[r])) {
                (true, Some(q)) if q > 0.0 => done[t] / q,
                _ => 0.0,
            })
            .collect();
        let lost = (0..share.len()).filter(|t| process[*t] as usize == p && task_row[*t].is_none()).count();
        if lost > 0 {
            out.said.push(format!("{}: {lost} task{} of {} found no row of {} by its words, and carry none of it", f.shown, if lost == 1 { "" } else { "s" }, processes[p], table_name));
        }
        match zd_sched::fields::carry(worked, &column.name, &rule, values, task_row, &share) {
            Ok(c) => {
                out.views.push(ReportFieldView {
                    name: f.shown.clone(),
                    field: column.name.clone(),
                    process: processes[p].clone(),
                    unit: column.unit.clone(),
                    rule: rule.words(),
                    total: zd_sched::fields::whole_value(&c),
                    each: c.each.clone(),
                });
                out.carried.push(c);
            }
            Err(e) => out.said.push(format!("{}: {e}", f.shown)),
        }
    }
    out
}
