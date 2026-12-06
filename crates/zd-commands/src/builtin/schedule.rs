//! `schedule.run` (decision 0100, amended 6 December, S1): a schedule of a table that is ready for one, from a processes
//! table, a fleet table and a calendar table (`zd_sched::inputs`). It writes five new tables on the schedule's layer: the
//! event log (`<name> events`), the periods cut from it (`<name> by month`, `by quarter`, `by year`, each with a bar chart
//! a process saved on it for Analyse), and `<name> by leaf` (S2: when each leaf was dug, on the scheduled table's levels
//! and with its attributes, so the view colours its blocks by period as it colours them by any field). The reserves
//! table is only read: a schedule follows the chain (objects, the reserves table, its `Scheduled` fields, then the
//! schedule by process) and writes back into nothing above it.
//!
//! S1 is the thin slice: the three orders only (the process order on a leaf, down the stack, along the strip for
//! digging), one calendar for every unit, each task worked whole by one unit, no targets and no blend.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, ObjectId, ObjectKind, Table};
use zd_sched::periods::{PeriodKind, event_log, leaf_table, period_table};
use zd_sched::{calendar::when, inputs};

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
    /// The processes, fleet and calendar tables.
    pub processes: ObjectId,
    pub fleet: ObjectId,
    pub calendar: ObjectId,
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

fn invalid(what: &str) -> impl Fn(String) -> CommandError + '_ {
    move |e| CommandError::Invalid(format!("{what}: {e}"))
}

/// A quantity as a planner reads it: whole numbers with thousands marked.
fn amount(x: f64) -> String {
    let whole = x.round() as i64;
    let digits = whole.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if whole < 0 { format!("-{out}") } else { out }
}

impl Command for RunSchedule {
    type Params = RunScheduleParams;
    const NAME: &'static str = "schedule.run";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Schedule a table: a task a process on each leaf with its quantity, linked by the process order, down the stack and along the strip, worked by the fleet on the calendar; writes the event log and tables by month, quarter and year",
            inputs: vec![
                Field::object("table", ObjectKind::Table, "The table scheduled, ready for a schedule"),
                Field::object("processes", ObjectKind::Table, "Processes: process, field, order, digs"),
                Field::object("fleet", ObjectKind::Table, "Fleet: unit, process, rate an hour"),
                Field::object("calendar", ObjectKind::Table, "Calendar: from (a date), hours a day"),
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
        let (_, fleet) = table_of(inputs, p.fleet, "fleet table")?;
        let (_, calendar) = table_of(inputs, p.calendar, "calendar table")?;

        // Ready for a schedule as to its structure: levels, names and positions. Which fields are worked is the processes
        // table's to say, so the coal, waste and qualities lines aren't asked for here.
        let ready = crate::table_ready::table_ready(table, 0);
        let not_ready: Vec<String> = ready
            .lines
            .iter()
            .filter(|l| !l.ok && matches!(l.line, crate::table_ready::ReadyLine::Levels | crate::table_ready::ReadyLine::Nodes | crate::table_ready::ReadyLine::Positions))
            .map(|l| format!("{}: {}", l.title, l.said))
            .collect();
        if !not_ready.is_empty() {
            return Err(CommandError::Invalid(format!("{} isn't ready for a schedule. {}", table_object.name, not_ready.join(". "))));
        }

        let started = std::time::Instant::now();
        let processes = inputs::processes_from_table(processes).map_err(invalid("processes"))?;
        let fleet = inputs::fleet_from_table(fleet, &processes).map_err(invalid("fleet"))?;
        let calendar = inputs::calendar_from_table(calendar).map_err(invalid("calendar"))?;
        let plan = zd_sched::plan_tasks(table, &processes).map_err(CommandError::Invalid)?;
        if plan.tasks.is_empty() {
            return Err(CommandError::Invalid(format!("{} has no quantity above zero in any process's field", table_object.name)));
        }
        let events = zd_sched::sequence(&plan, &fleet).map_err(CommandError::Invalid)?;
        let end = events.iter().map(|e| e.finish).fold(0.0, f64::max);
        let clock = calendar.clock(end).map_err(invalid("calendar"))?;
        let ms = started.elapsed().as_secs_f64() * 1000.0;

        // The by-leaf table carries the scheduled table's attributes (its case, its levels' defaults), so the view matches
        // its rows to the same block solids as the scheduled table's and colours them by when they were dug.
        let mut tables = vec![("events".to_string(), event_log(&plan, &fleet, &events, &clock), Default::default())];
        for kind in PeriodKind::ALL {
            tables.push((kind.words().to_string(), period_table(&plan, &fleet, &events, &clock, kind), Default::default()));
        }
        tables.push(("by leaf".to_string(), leaf_table(&plan, &events, &clock), table_object.attributes.clone()));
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
            "{name}: {} tasks on {} units, {} to {}, {} operating hours ({} links: {} process order, {} down the stack, {} along the strip; {ms:.0} ms)",
            plan.tasks.len(),
            fleet.units.len(),
            when(clock.at(0.0)),
            when(clock.at(end)),
            amount(end),
            plan.links.total(),
            plan.links.process_order,
            plan.links.down_the_stack,
            plan.links.along_the_strip,
        )];
        for (k, process) in plan.processes.iter().enumerate() {
            let done: f64 = events.iter().filter(|e| plan.tasks[e.task].process == k).map(|e| plan.tasks[e.task].quantity).sum();
            let unit = &plan.units[k];
            let agrees = if (done - plan.totals[k]).abs() <= 1e-9 * plan.totals[k].abs().max(1.0) { "equal to the table's total".to_string() } else { format!("the table holds {}", amount(plan.totals[k])) };
            lines.push(format!("{}: {} {unit} from {}, {agrees}", process.name, amount(done), process.field));
        }
        let idle: Vec<String> = (0..fleet.units.len()).filter(|&u| !events.iter().any(|e| e.unit == u)).map(|u| fleet.units[u].clone()).collect();
        if !idle.is_empty() {
            lines.push(format!("Never used: {} (no task it does)", idle.join(", ")));
        }
        outcome.said(lines);
        Ok(outcome)
    }
}
