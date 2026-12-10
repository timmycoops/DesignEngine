//! What a schedule's Results tab shows (decision 0100, S2; 0120): read from the tables its last run wrote, the event log,
//! the period tables and the table by leaf, never worked out again, so the screen and the tables can't differ. The tasks
//! go as columns of numbers (a unit, a process, a leaf, a start and a finish each) for the Gantt; a task's words and why
//! it started then are read one at a time, as the Gantt is hovered.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::Serialize;
use zd_core::{AttrValue, Attributes, Body, ColumnValues, ObjectId, Project, Table};

use super::schedule::{SCHEDULE_ATTRIBUTE, SCHEDULE_TABLE_ATTRIBUTE};
use super::schedule_setup::ResultTableView;

/// The tables a schedule's run wrote, in their order: events, by month, by quarter, by year, by leaf.
pub(crate) fn result_tables(project: &Project, schedule: &str) -> Vec<ResultTableView> {
    let text = |a: &Attributes, key: &str| match a.get(key) {
        Some(AttrValue::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let order = ["events", "by month", "by quarter", "by year", "by leaf"];
    let mut results: Vec<ResultTableView> = project
        .objects()
        .filter(|r| matches!(r.body, Body::Table(_)) && text(&r.attributes, SCHEDULE_ATTRIBUTE).as_deref() == Some(schedule))
        .filter_map(|r| text(&r.attributes, SCHEDULE_TABLE_ATTRIBUTE).map(|what| ResultTableView { what, id: r.id, name: r.name.clone() }))
        .collect();
    results.sort_by_key(|r| order.iter().position(|w| *w == r.what).unwrap_or(order.len()));
    results
}

/// A schedule's results.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduleResultsView {
    pub id: ObjectId,
    pub name: String,
    /// The schedule's first day, `2027-01-30`: clock hour 0 is its midnight.
    pub start: String,
    /// When its last task finished, `2027-02-05 20:34`, and as clock hours from the start.
    pub end: String,
    pub end_hour: f64,
    /// The scheduled table's levels, as each task's words are.
    pub levels: Vec<String>,
    /// The units, in the fleet's order.
    pub units: Vec<String>,
    pub processes: Vec<ProcessDoneView>,
    /// Each unit's hours worked and its operating hours to the end, over the whole schedule.
    pub unit_hours: Vec<UnitDoneView>,
    /// A month, quarter and year at a time.
    pub periods: Vec<PeriodsView>,
    pub tasks: TasksView,
    /// Each leaf's words at each level, a task's `leaf` an index into these.
    pub leaves: Vec<Vec<String>>,
    /// The table by leaf, to colour the blocks by when they were dug.
    pub by_leaf: Option<ObjectId>,
    pub results: Vec<ResultTableView>,
}

/// What a process did, and what the scheduled table holds of it.
#[derive(Debug, Clone, Serialize)]
pub struct ProcessDoneView {
    pub name: String,
    pub unit: String,
    pub done: f64,
    /// The field's total in the scheduled table, as the run read it; none where it can't be read now.
    pub in_table: Option<f64>,
    pub field: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitDoneView {
    pub unit: String,
    pub worked: f64,
    pub operating: f64,
    pub tasks: usize,
}

/// One of the period tables, as columns: a row a period.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodsView {
    /// `by month`, `by quarter` or `by year`.
    pub what: String,
    pub id: ObjectId,
    pub labels: Vec<String>,
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// Each period's first clock hour (the start's for the first).
    pub edges: Vec<f64>,
    /// What each process did in each period: `done[process][period]`.
    pub done: Vec<Vec<f64>>,
    /// Each unit's hours worked and operating hours in each period: `[unit][period]`.
    pub worked: Vec<Vec<f64>>,
    pub operating: Vec<Vec<f64>>,
    /// How many leaves were finished in each period.
    pub dug: Vec<usize>,
}

/// Every task the run placed, a column each, in the event log's order.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TasksView {
    pub unit: Vec<u32>,
    pub process: Vec<u32>,
    pub leaf: Vec<u32>,
    pub start: Vec<f64>,
    pub finish: Vec<f64>,
    /// What each task dug, in its process's unit (SS4: the event log in the dock, what was dug at the date).
    pub done: Vec<f64>,
}

/// One task of the event log in words, as the Gantt says it on hover.
#[derive(Debug, Clone, Serialize)]
pub struct TaskWordsView {
    pub unit: String,
    pub process: String,
    pub words: Vec<String>,
    pub done: Option<f64>,
    pub done_unit: String,
    pub hours: Option<f64>,
    pub rate: Option<f64>,
    pub start: String,
    pub finish: String,
    pub why: String,
}

fn table_of(project: &Project, id: ObjectId) -> Option<&Table> {
    match &project.object(id)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

fn numbers(t: &Table, name: &str) -> Vec<f64> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.unwrap_or(0.0)).collect(),
        _ => vec![0.0; t.rows()],
    }
}

fn words(t: &Table, name: &str) -> Vec<String> {
    match t.column(name).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => v.iter().map(|w| w.clone().unwrap_or_default()).collect(),
        Some(ColumnValues::Number(v)) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
        None => vec![String::new(); t.rows()],
    }
}

/// The names after a prefix of the columns that start with it, in order: `Done\Waste dig` → `Waste dig`.
fn named<'a>(t: &'a Table, prefix: &str) -> Vec<(&'a str, &'a str)> {
    t.columns.iter().filter_map(|c| c.name.strip_prefix(prefix).map(|n| (n, c.name.as_str()))).collect()
}

/// The field each process reads, from the schedule's processes table, and its total in the scheduled table.
fn table_totals(project: &Project, id: ObjectId) -> HashMap<String, (String, Option<f64>)> {
    let mut totals = HashMap::new();
    let Some(Body::Schedule(s)) = project.object(id).map(|o| &o.body) else { return totals };
    let lookup = |id: ObjectId| project.object(id).cloned();
    let worked = |t: &Table| crate::table_calc::with_worked_out(t, &|_| true, &lookup).ok().and_then(|(w, _)| w).unwrap_or_else(|| t.clone());
    let Some(processes) = s.processes.and_then(|p| table_of(project, p)).map(worked) else { return totals };
    let Ok(processes) = zd_sched::inputs::processes_from_table(&processes) else { return totals };
    let scheduled = s.table.and_then(|t| table_of(project, t)).map(worked);
    for p in processes {
        let total = scheduled.as_ref().and_then(|t| {
            let c = t.columns.iter().find(|c| c.name == p.field).or_else(|| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)))?;
            match &c.values {
                ColumnValues::Number(v) => Some(v.iter().flatten().sum()),
                ColumnValues::Text(_) => None,
            }
        });
        totals.insert(p.name.clone(), (p.field.clone(), total));
    }
    totals
}

/// The Results tab's view of a schedule; none until it's run.
pub fn schedule_results(project: &Project, id: ObjectId) -> Result<Option<ScheduleResultsView>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(_) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let results = result_tables(project, &o.name);
    let find = |what: &str| results.iter().find(|r| r.what == what).and_then(|r| table_of(project, r.id).map(|t| (r.id, t)));
    let Some((_, log)) = find("events") else { return Ok(None) };
    let leaf_table = find("by leaf");

    // Units in the fleet's order, as the period tables have them; any only in the log after.
    let mut units: Vec<String> = find("by month").map(|(_, t)| named(t, "Hours\\").into_iter().map(|(n, _)| n.to_string()).collect()).unwrap_or_default();
    let log_units = words(log, "Unit");
    for u in &log_units {
        if !units.contains(u) {
            units.push(u.clone());
        }
    }
    let done_cols = named(log, "Done\\");
    let process_names: Vec<String> = done_cols.iter().map(|(n, _)| n.to_string()).collect();
    let levels: Vec<String> = match leaf_table {
        Some((_, t)) if !t.levels.is_empty() => t.level_names(),
        _ => {
            // The log's word columns between Process and the first Done.
            let at = |name: &str| log.columns.iter().position(|c| c.name == name);
            let from = at("Process").map_or(0, |k| k + 1);
            let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from);
            log.columns[from..to.max(from)].iter().map(|c| c.name.clone()).collect()
        }
    };

    // The tasks: a leaf an index into the leaves met, in the log's order.
    let unit_at: HashMap<&str, u32> = units.iter().enumerate().map(|(k, u)| (u.as_str(), k as u32)).collect();
    let process_at: HashMap<&str, u32> = process_names.iter().enumerate().map(|(k, p)| (p.as_str(), k as u32)).collect();
    let level_words: Vec<Vec<String>> = levels.iter().map(|l| words(log, l)).collect();
    let log_processes = words(log, "Process");
    let mut leaves: Vec<Vec<String>> = Vec::new();
    let mut leaf_at: HashMap<Vec<String>, u32> = HashMap::new();
    let mut tasks = TasksView { start: numbers(log, "Start hour"), finish: numbers(log, "Finish hour"), ..TasksView::default() };
    for r in 0..log.rows() {
        tasks.unit.push(unit_at.get(log_units[r].as_str()).copied().unwrap_or(0));
        tasks.process.push(process_at.get(log_processes[r].as_str()).copied().unwrap_or(0));
        let leaf: Vec<String> = level_words.iter().map(|w| w[r].clone()).collect();
        let k = *leaf_at.entry(leaf.clone()).or_insert_with(|| {
            leaves.push(leaf);
            (leaves.len() - 1) as u32
        });
        tasks.leaf.push(k);
    }
    let done_by: Vec<Vec<f64>> = done_cols.iter().map(|(_, col)| numbers(log, col)).collect();
    tasks.done = (0..log.rows()).map(|r| done_by.get(tasks.process[r] as usize).map_or(0.0, |v| v[r])).collect();
    let end_hour = tasks.finish.iter().copied().fold(0.0, f64::max);
    let end = words(log, "Finish").into_iter().zip(&tasks.finish).filter(|(_, f)| **f >= end_hour).map(|(w, _)| w).next().unwrap_or_default();

    // What each process did, against the table's total.
    let totals = table_totals(project, id);
    let processes = done_cols
        .iter()
        .map(|(name, col)| {
            let c = log.column(col).expect("named from the log");
            let (field, in_table) = totals.get(*name).cloned().unwrap_or_default();
            ProcessDoneView { name: name.to_string(), unit: c.unit.clone(), done: numbers(log, col).iter().sum(), in_table, field }
        })
        .collect();

    // The period tables, and when the schedule starts.
    let mut start = String::new();
    let mut periods = Vec::new();
    for what in ["by month", "by quarter", "by year"] {
        let Some((pid, t)) = find(what) else { continue };
        let from = words(t, "From");
        if start.is_empty() {
            start = from.first().cloned().unwrap_or_default();
        }
        let first = NaiveDate::parse_from_str(&start, "%Y-%m-%d").ok();
        let edges = from
            .iter()
            .map(|f| match (first, NaiveDate::parse_from_str(f, "%Y-%m-%d").ok()) {
                (Some(a), Some(b)) => 24.0 * (b - a).num_days() as f64,
                _ => 0.0,
            })
            .collect();
        let labels = words(t, "Period");
        // Leaves finished in each period, from the table by leaf's `<Month> number` (1 the first period).
        let title = what.trim_start_matches("by ");
        let number = format!("{}{} number", title[..1].to_uppercase(), &title[1..]);
        let mut dug = vec![0; labels.len()];
        if let Some((_, lt)) = leaf_table {
            for n in numbers(lt, &number) {
                if n >= 1.0 && (n as usize) <= dug.len() {
                    dug[n as usize - 1] += 1;
                }
            }
        }
        periods.push(PeriodsView {
            what: what.into(),
            id: pid,
            to: words(t, "To"),
            from,
            edges,
            done: process_names.iter().map(|p| numbers(t, &format!("Done\\{p}"))).collect(),
            worked: units.iter().map(|u| numbers(t, &format!("Hours\\{u}"))).collect(),
            operating: units.iter().map(|u| numbers(t, &format!("Operating\\{u}"))).collect(),
            labels,
            dug,
        });
    }
    let hours = numbers(log, "Hours");
    let unit_hours = units
        .iter()
        .enumerate()
        .map(|(u, name)| {
            let mine = || tasks.unit.iter().enumerate().filter(move |(_, x)| **x as usize == u).map(|(r, _)| r);
            let operating = periods.first().map_or(0.0, |p| p.operating[u].iter().sum());
            UnitDoneView { unit: name.clone(), worked: mine().map(|r| hours[r]).sum(), operating, tasks: mine().count() }
        })
        .collect();

    Ok(Some(ScheduleResultsView {
        id,
        name: o.name.clone(),
        start,
        end,
        end_hour,
        levels,
        units,
        processes,
        unit_hours,
        periods,
        tasks,
        leaves,
        by_leaf: leaf_table.map(|(id, _)| id),
        results,
    }))
}

/// One task of a schedule's event log in words: its row, as the Gantt's `index`.
pub fn schedule_task(project: &Project, id: ObjectId, index: usize) -> Result<TaskWordsView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let results = result_tables(project, &o.name);
    let log = results.iter().find(|r| r.what == "events").and_then(|r| table_of(project, r.id)).ok_or_else(|| format!("{} hasn't been run", o.name))?;
    if index >= log.rows() {
        return Err(format!("the event log has {} rows, not {}", log.rows(), index + 1));
    }
    let at = |name: &str| words(log, name).swap_remove(index);
    let number = |name: &str| match log.column(name).map(|c| &c.values) {
        Some(ColumnValues::Number(v)) => v[index],
        _ => None,
    };
    let process = at("Process");
    let done_col = format!("Done\\{process}");
    let levels: Vec<String> = {
        let from = log.columns.iter().position(|c| c.name == "Process").map_or(0, |k| k + 1);
        let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from);
        log.columns[from..to.max(from)].iter().map(|c| c.name.clone()).collect()
    };
    Ok(TaskWordsView {
        unit: at("Unit"),
        words: levels.iter().map(|l| at(l)).collect(),
        done: number(&done_col),
        done_unit: log.column(&done_col).map(|c| c.unit.clone()).unwrap_or_default(),
        hours: number("Hours"),
        rate: number("Rate"),
        start: at("Start"),
        finish: at("Finish"),
        why: at("Why"),
        process,
    })
}

/// Which of the scheduled table's solids each leaf of a run is, for the Schedule side to play it in the view (0123, SS1):
/// a solid's id, the index of its leaf among the results' `leaves`, and the layers those solids are on. A solid the run
/// never reached isn't listed. Nothing is written on a solid: the view looks the run up by id.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SolidLeavesView {
    pub ids: Vec<String>,
    pub leaf: Vec<u32>,
    /// The layers the matched solids are on, each once, in the order first met.
    pub layers: Vec<String>,
}

/// The run's leaves found on the scheduled table's solids, matched by the words a solid's attributes give the levels, as
/// the view colours any table's solids (case-blind, a level's default for a solid without it). Empty with no run.
pub fn schedule_solid_leaves(project: &Project, id: ObjectId) -> Result<SolidLeavesView, String> {
    let Some(view) = schedule_results(project, id)? else { return Ok(SolidLeavesView::default()) };
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let t = s.table.and_then(|t| project.object(t)).ok_or_else(|| format!("{} has no table picked", o.name))?;
    let Body::Table(table) = &t.body else { return Err(format!("{} isn't a table", t.name)) };
    let levels = zd_core::leaves::levels(table);
    let defaults = zd_core::leaves::level_defaults(&t.attributes);
    let case = zd_core::leaves::case_of(&t.attributes);
    // The results' levels in the table's order: a solid's words put in the order the run wrote them.
    let order: Vec<Option<usize>> = view.levels.iter().map(|l| levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let low = |w: &str| w.trim().to_lowercase();
    let at: HashMap<Vec<String>, u32> = view.leaves.iter().enumerate().map(|(k, words)| (words.iter().map(|w| low(w)).collect(), k as u32)).collect();
    let mut out = SolidLeavesView::default();
    for solid in project.objects().filter(|o| matches!(o.body, Body::Solid(_))) {
        if zd_core::leaves::case_of(&solid.attributes) != case {
            continue;
        }
        let words = zd_core::leaves::leaf_of(&levels, &defaults, &solid.attributes);
        let key: Vec<String> = order.iter().map(|k| k.map(|k| low(&words[k])).unwrap_or_default()).collect();
        if let Some(&k) = at.get(&key) {
            out.ids.push(solid.id.to_string());
            out.leaf.push(k);
            let layer = solid.layer.to_string();
            if !out.layers.contains(&layer) {
                out.layers.push(layer);
            }
        }
    }
    Ok(out)
}
