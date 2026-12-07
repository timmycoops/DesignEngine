//! `schedule.run` (decision 0100, amended 6 December; its setup, decision 0120): a schedule of a table that is ready for
//! one, from its setup tables (`zd_sched::inputs`): processes, rates, calendars, and optionally equipment and downtime.
//! The check before a run (`zd_sched::check`) must pass first. It writes five new tables on the schedule's layer: the
//! event log (`<name> events`), the periods cut from it (`<name> by month`, `by quarter`, `by year`, each with a bar chart
//! a process saved on it for Analyse), and `<name> by leaf` (when each leaf was dug, on the scheduled table's levels and
//! with its attributes, so the view colours its blocks by period as it colours them by any field). The scheduled table is
//! only read: a schedule follows the chain (objects, the reserves table, its fields, then the schedule by process) and
//! writes back into nothing above it.
//!
//! The orders are still the three of S1 (the process order on a leaf, down the stack, along the strip for digging);
//! each task is worked whole by one unit; no targets and no blend.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, ObjectId, ObjectKind, Table};
use zd_sched::calendar::when;
use zd_sched::periods::{PeriodKind, event_log, leaf_table, period_table};
use zd_sched::{SetupTables, amount};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The layer a schedule's tables go on unless another is named.
pub const SCHEDULES_LAYER: &str = "Schedules";

/// The attribute naming the schedule a table is of, and the one naming which of its tables it is (`events`, `by month`,
/// `by quarter`, `by year`, `by leaf`).
pub const SCHEDULE_ATTRIBUTE: &str = "schedule";
pub const SCHEDULE_TABLE_ATTRIBUTE: &str = "schedule table";

pub struct RunSchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunScheduleParams {
    /// The table scheduled: ready for a schedule as to its levels, names and positions.
    pub table: ObjectId,
    /// The setup tables (0120): processes, rates and calendars; equipment and downtime when there are any.
    pub processes: ObjectId,
    #[serde(alias = "fleet")]
    pub rates: ObjectId,
    #[serde(default)]
    pub equipment: Option<ObjectId>,
    #[serde(alias = "calendar")]
    pub calendars: ObjectId,
    #[serde(default)]
    pub downtime: Option<ObjectId>,
    /// The schedule's name, which its tables' names start with.
    #[serde(default = "schedule_name")]
    pub name: String,
    #[serde(default = "schedules_layer")]
    pub layer: String,
}

fn schedule_name() -> String {
    "Schedule".into()
}

fn schedules_layer() -> String {
    SCHEDULES_LAYER.into()
}

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId, what: &str) -> Result<(&'a zd_core::Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::Invalid(format!("the {what} {} isn't a table", object.name))),
    }
}

/// Every name the setup may give a column of the scheduled table by, lower case: each word of the processes and rates
/// tables (a process's field, a rate that's a field's name), and the names each `where` filters on.
fn names_in_setup(tables: &[&Table]) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    for t in tables {
        for c in &t.columns {
            let zd_core::ColumnValues::Text(cells) = &c.values else { continue };
            for cell in cells.iter().flatten().map(|w| w.trim()).filter(|w| !w.is_empty()) {
                names.insert(cell.to_lowercase());
                if cell.contains(':')
                    && let Ok(filter) = zd_core::filter_from_words(cell)
                {
                    names.extend(filter.keys().map(|k| k.to_lowercase()));
                }
            }
        }
    }
    names
}

/// Whether a table can be scheduled as to its structure: levels, names and positions, the lines of Ready for a
/// schedule a schedule follows. Which fields are worked is the processes table's to say.
pub fn structure_not_ready(table: &Table) -> Vec<String> {
    let ready = crate::table_ready::table_ready(table, 0);
    ready
        .lines
        .iter()
        .filter(|l| !l.ok && matches!(l.line, crate::table_ready::ReadyLine::Levels | crate::table_ready::ReadyLine::Nodes | crate::table_ready::ReadyLine::Positions))
        .map(|l| format!("{}: {}", l.title, l.said))
        .collect()
}

impl Command for RunSchedule {
    type Params = RunScheduleParams;
    const NAME: &'static str = "schedule.run";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Schedule a table from its setup: processes linked to its fields, rates that say which unit may do which task where, calendars and downtime; a task a process on each leaf, linked by the process order, down the stack and along the strip; writes the event log and tables by month, quarter, year and leaf",
            inputs: vec![
                Field::object("table", ObjectKind::Table, "The table scheduled, ready for a schedule"),
                Field::object("processes", ObjectKind::Table, "Processes: process, order, digs, field (any number field), on"),
                Field::object("rates", ObjectKind::Table, "Rates: unit (a unit or class), process, where, rate an operating hour (or a field), priority"),
                Field::object("equipment", ObjectKind::Table, "Equipment, if any: unit, class, calendar, arrives, leaves, count (a factor on its hours)"),
                Field::object("calendars", ObjectKind::Table, "Calendars: calendar, from, hours a day, availability, utilisation, count (a factor on its units' hours)"),
                Field::object("downtime", ObjectKind::Table, "Downtime, if any: who (a calendar, class or unit), from, to, hours, reason"),
            ],
            params: vec![Field::new("name", FieldType::Text, "The schedule's name"), Field::new("layer", FieldType::Text, "The layer its tables go on")],
            outputs: vec![
                Field::object("events", ObjectKind::Table, "The event log"),
                Field::object("by month", ObjectKind::Table, "What was done each month"),
                Field::object("by quarter", ObjectKind::Table, "What was done each quarter"),
                Field::object("by year", ObjectKind::Table, "What was done each year"),
                Field::object("by leaf", ObjectKind::Table, "When each leaf was dug, on the table's levels, for colouring its blocks by period"),
            ],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("the schedule needs a name".into()));
        }
        let (table_object, table) = table_of(inputs, p.table, "table scheduled")?;
        let (_, processes) = table_of(inputs, p.processes, "processes table")?;
        let (_, rates) = table_of(inputs, p.rates, "rates table")?;
        let (_, calendars) = table_of(inputs, p.calendars, "calendars table")?;
        let equipment = p.equipment.map(|id| table_of(inputs, id, "equipment table").map(|(_, t)| t)).transpose()?;
        let downtime = p.downtime.map(|id| table_of(inputs, id, "downtime table").map(|(_, t)| t)).transpose()?;

        let not_ready = structure_not_ready(table);
        if !not_ready.is_empty() {
            return Err(CommandError::Invalid(format!("{} isn't ready for a schedule. {}", table_object.name, not_ready.join(". "))));
        }

        let started = std::time::Instant::now();
        let lookup = |id: ObjectId| inputs.object(id).ok().cloned();
        // The setup tables' own calculated columns worked out on every row first, as their grids show them: a unit's
        // count a formula, a calendar's hours a lookup into a parameter table. A row a formula gives nothing is refused,
        // not read as an empty cell.
        let worked_setup = |t: &Table, what: &str| -> Result<Option<Table>, CommandError> {
            let cant = |e: String| CommandError::Invalid(format!("{name}: a calculated column of the {what} table can't be worked out. {e}"));
            let (worked, said) = crate::table_calc::with_worked_out(t, &|_| true, &lookup).map_err(cant)?;
            if !said.is_empty() {
                return Err(cant(said.join("; ")));
            }
            Ok(worked)
        };
        let mut calc_said = Vec::new();
        let (processes_w, rates_w, calendars_w) = (worked_setup(processes, "processes")?, worked_setup(rates, "rates")?, worked_setup(calendars, "calendars")?);
        let equipment_w = equipment.map(|t| worked_setup(t, "equipment")).transpose()?.flatten();
        let downtime_w = downtime.map(|t| worked_setup(t, "downtime")).transpose()?.flatten();
        let (processes, rates, calendars) = (processes_w.as_ref().unwrap_or(processes), rates_w.as_ref().unwrap_or(rates), calendars_w.as_ref().unwrap_or(calendars));
        let equipment = equipment_w.as_ref().or(equipment);
        let downtime = downtime_w.as_ref().or(downtime);
        // The calculated columns the setup names (a process's field, a rate's field, a `where`) worked out on every leaf
        // first, so the schedule reads the numbers the grid shows: a rate a lookup into a parameter table gives a block.
        let named = names_in_setup(&[processes, rates]);
        let (worked, said) = crate::table_calc::with_worked_out(table, &|n| named.contains(&n.to_lowercase()), &lookup)
            .map_err(|e| CommandError::Invalid(format!("{name}: a calculated column of {} can't be worked out. {e}", table_object.name)))?;
        calc_said.extend(said);
        let table = worked.as_ref().unwrap_or(table);
        let check = zd_sched::check(SetupTables { table, processes, rates, equipment, calendars, downtime });
        if !check.ready() {
            let stops = if calc_said.is_empty() { String::new() } else { format!(" ({})", calc_said.join("; ")) };
            return Err(CommandError::Invalid(format!("{name} can't run until its setup is checked. {}{stops}", check.refusal())));
        }
        let ready = check.prepared.expect("a check that passes prepares the run");
        let (plan, fleet, line, clocks) = (&ready.plan, &ready.fleet, &ready.line, &ready.clocks);
        let done = zd_sched::sequence(plan, fleet, &ready.assign, clocks);
        let events = &done.events;
        if events.is_empty() {
            return Err(CommandError::Invalid(format!("{name}: no unit could do any task in its hours")));
        }
        let end = events.iter().map(|e| e.finish).fold(0.0, f64::max);
        let ms = started.elapsed().as_secs_f64() * 1000.0;

        // The by-leaf table carries the scheduled table's attributes (its case, its levels' defaults), so the view matches
        // its rows to the same block solids as the scheduled table's and colours them by when they were dug.
        let mut tables = vec![("events".to_string(), event_log(plan, fleet, events, line), Default::default())];
        for kind in PeriodKind::ALL {
            tables.push((kind.words().to_string(), period_table(plan, fleet, events, line, clocks, kind), Default::default()));
        }
        tables.push(("by leaf".to_string(), leaf_table(plan, events, line), table_object.attributes.clone()));
        for (_, t, _) in &tables {
            t.check().map_err(|e| CommandError::Invalid(format!("a schedule table is out of shape: {e}")))?;
        }

        // Every process's work adds back to the table's total: taken from it, never worked out again. Each table says the
        // schedule it's of (`schedule`) and which of its tables it is (`schedule table`), so a schedule is found by name.
        let mut outcome = Outcome::new(
            tables
                .into_iter()
                .map(|(what, t, mut attributes): (String, Table, zd_core::Attributes)| {
                    attributes.insert(SCHEDULE_ATTRIBUTE.into(), zd_core::AttrValue::Text(name.to_string()));
                    attributes.insert(SCHEDULE_TABLE_ATTRIBUTE.into(), zd_core::AttrValue::Text(what.clone()));
                    Change::Create { name: format!("{name} {what}"), layer: p.layer.clone(), attributes, body: Body::Table(Arc::new(t)) }
                })
                .collect(),
        );
        let mut lines = vec![format!(
            "{name}: {} tasks on {} units, {} to {} ({} links: {} process order, {} down the stack, {} along the strip; {ms:.0} ms)",
            amount(events.len() as f64),
            fleet.units.len(),
            when(line.at(0.0)),
            when(line.at(end)),
            plan.links.total(),
            plan.links.process_order,
            plan.links.down_the_stack,
            plan.links.along_the_strip,
        )];
        lines.extend(calc_said);
        for (k, process) in plan.processes.iter().enumerate() {
            let did: f64 = events.iter().filter(|e| plan.tasks[e.task].process == k).map(|e| plan.tasks[e.task].quantity).sum();
            let unit = &plan.units[k];
            let agrees = if (did - plan.totals[k]).abs() <= 1e-9 * plan.totals[k].abs().max(1.0) { "equal to the table's total".to_string() } else { format!("the table holds {}", amount(plan.totals[k])) };
            lines.push(format!("{}: {} {unit} from {}, {agrees}", process.name, amount(did), process.field));
        }
        if let Some(&first) = done.undone.first() {
            lines.push(format!("{} tasks not done: no unit could finish them in its hours, first {}", amount(done.undone.len() as f64), plan.task_words(first)));
        }
        // Each unit's hours to the schedule's end, from rostered to worked.
        for (u, unit) in fleet.units.iter().enumerate() {
            let worked: f64 = events.iter().filter(|e| e.unit == u).map(|e| e.worked).sum();
            let h = clocks[u].hours_to(end);
            if worked <= 0.0 {
                lines.push(format!("{}: never used ({} operating hours to the end)", unit.name, amount(h.operating)));
                continue;
            }
            let share = if h.operating > 0.0 { worked / h.operating * 100.0 } else { 0.0 };
            lines.push(format!(
                "{}: {} h rostered, {} lost to downtime, {} available, {} operating, {} worked ({share:.0} % of operating)",
                unit.name,
                amount(h.rostered),
                amount(h.lost),
                amount(h.available),
                amount(h.operating),
                amount(worked)
            ));
        }
        outcome.said(lines);
        Ok(outcome)
    }
}
