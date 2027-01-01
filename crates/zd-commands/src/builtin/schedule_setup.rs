//! A schedule as an object of the project (decision 0120, workstream 2): `schedule.new` makes one with its five setup
//! tables, `schedule.set` changes which tables it reads, `table.set_rows` writes a setup table's rows as the setup page
//! edits them, and [`schedule_setup`] is what the page shows: each table's rows (calculated columns worked out), the
//! scheduled table's fields, and the check before a run, worked out whenever shown. `schedule.run` runs one.
//!
//! A schedule owns its processes, rates, equipment, dependencies and groups (decision 0130, decision 1): each a table
//! marked with the schedule as its `owner`, made, copied and deleted with it, never another schedule's. Its table,
//! calendars, downtime and starting surface are inputs (decision 2), picked by any schedule and never copied.
//! `schedule.own_parts` brings a schedule made before 0130 to this as the project opens.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::recipe::{OWNER, owner_of};
use zd_core::table_model::SeamsWrong;
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, INPUT_COLUMN, Object, ObjectId, ObjectKind, Project, RunStep, Schedule, Table, TableColumn, TableIn, is_owned_part};
use zd_sched::TruckShare;

use super::schedule::{SCHEDULE_ATTRIBUTE, SCHEDULES_LAYER, share_from, share_kept, share_of};
use super::schedule_held::{Checked, ReadySetup, SetupCache, SetupParts};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// The setup tables, in the setup's order, with the columns a new one is made with: words, or numbers (`#`).
pub const SETUP_PARTS: [(&str, &[&str]); 29] = [
    ("processes", &["process", "order#", "digs", "field", "by", "on"]),
    ("equipment", &["unit", "class", "calendar", "arrives", "leaves", "count#"]),
    ("rates", &["unit", "process", "where", "rate"]),
    ("paths", &zd_sched::paths::COLUMNS),
    ("calendars", &["calendar", "from", "hours#", "availability#", "utilisation#", "count#", "note"]),
    ("downtime", &["who", "from", "to", "hours#", "reason"]),
    ("dependencies", &zd_sched::deps::COLUMNS),
    ("sets", &zd_sched::sets::COLUMNS),
    ("names", &zd_sched::names::COLUMNS),
    ("groups", &["grouping", "group", "how", "value", "where", "order"]),
    ("sorts", &zd_sched::sorts::COLUMNS),
    ("periods", &zd_sched::periods::REPORTING_COLUMNS),
    ("fields", &zd_sched::fields::COLUMNS),
    ("products", &zd_sched::blend_inputs::PRODUCT_COLUMNS),
    ("prices", &zd_sched::price_inputs::PRICE_COLUMNS),
    ("feed", &zd_sched::blend_inputs::FEED_COLUMNS),
    ("plant", &zd_sched::blend_inputs::PLANT_COLUMNS),
    ("stockpiles", &zd_sched::blend_inputs::STOCKPILE_COLUMNS),
    ("washability", &zd_sched::blend_inputs::WASHABILITY_COLUMNS),
    ("trucks", &zd_sched::trucks::TRUCK_COLUMNS),
    ("cycles", &zd_sched::trucks::CYCLE_COLUMNS),
    ("tips", &zd_sched::dumps::TIP_COLUMNS),
    ("releases", &zd_sched::dumps::RELEASE_COLUMNS),
    ("roads", &zd_sched::roads::ROAD_COLUMNS),
    ("speeds", &zd_sched::roads::SPEED_COLUMNS),
    ("costs", &zd_sched::costs::COST_COLUMNS),
    ("levers", &super::schedule_case_rows::LEVER_COLUMNS),
    ("cases", &super::schedule_case_rows::CASE_COLUMNS),
    ("reports", &super::schedule_report_rows::REPORT_COLUMNS),
];

/// The rows a new dependencies table is made with: the three rules a schedule has with none.
const DEPENDENCY_ROWS: [&str; 3] = ["process order", "down the stack", "along the strip"];

pub(crate) fn part_of(s: &Schedule, part: &str) -> Option<ObjectId> {
    match part {
        "table" => s.table,
        "processes" => s.processes,
        "rates" => s.rates,
        "paths" => s.paths,
        "equipment" => s.equipment,
        "calendars" => s.calendars,
        "downtime" => s.downtime,
        "dependencies" => s.dependencies,
        "sets" => s.sets,
        "names" => s.names,
        "groups" => s.groups,
        "sorts" => s.sorts,
        "periods" => s.periods,
        "fields" => s.fields,
        "surface" => s.surface,
        "products" => s.products,
        "prices" => s.prices,
        "feed" => s.feed,
        "plant" => s.plant,
        "stockpiles" => s.stockpiles,
        "washability" => s.washability,
        "trucks" => s.trucks,
        "cycles" => s.cycles,
        "dumps" => s.dumps,
        "tips" => s.tips,
        "releases" => s.releases,
        "roads" => s.roads,
        "speeds" => s.speeds,
        "costs" => s.costs,
        "levers" => s.levers,
        "cases" => s.cases,
        "reports" => s.reports,
        _ => None,
    }
}

pub(crate) fn set_part(s: &mut Schedule, part: &str, id: Option<ObjectId>) -> Result<(), String> {
    match part {
        "table" => s.table = id,
        "processes" => s.processes = id,
        "rates" => s.rates = id,
        "paths" => s.paths = id,
        "equipment" => s.equipment = id,
        "calendars" => s.calendars = id,
        "downtime" => s.downtime = id,
        "dependencies" => s.dependencies = id,
        "sets" => s.sets = id,
        "names" => s.names = id,
        "groups" => s.groups = id,
        "sorts" => s.sorts = id,
        "periods" => s.periods = id,
        "fields" => s.fields = id,
        "surface" => s.surface = id,
        "products" => s.products = id,
        "prices" => s.prices = id,
        "feed" => s.feed = id,
        "plant" => s.plant = id,
        "stockpiles" => s.stockpiles = id,
        "washability" => s.washability = id,
        "trucks" => s.trucks = id,
        "cycles" => s.cycles = id,
        "dumps" => s.dumps = id,
        "tips" => s.tips = id,
        "releases" => s.releases = id,
        "roads" => s.roads = id,
        "speeds" => s.speeds = id,
        "costs" => s.costs = id,
        "levers" => s.levers = id,
        "cases" => s.cases = id,
        "reports" => s.reports = id,
        other => return Err(format!("a schedule has no part {other:?}: table, processes, rates, paths, equipment, calendars, downtime, dependencies, sets, names, groups, sorts, periods, fields, surface, products, prices, feed, plant, stockpiles, washability, trucks, cycles, dumps, tips, releases, roads, speeds, costs, levers, cases or reports")),
    }
    Ok(())
}

/// `schedule.bring_up_results`: a schedule run before 0130, S3 brought up to one output: its event log becomes its output
/// (named for it, its units' clocks kept when its setup checks now) and the tables it wrote beside it, by month,
/// quarter, year and leaf, go: their figures are cut from the output when shown. Run by the session on open.
pub struct BringUpResults;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BringUpResultsParams {
    pub schedule: ObjectId,
}

/// Whether a schedule's results are still as a run before S3 wrote them: what `schedule.bring_up_results` changes.
pub fn results_older(project: &Project, id: ObjectId) -> bool {
    let Some(o) = project.object(id) else { return false };
    project.objects().any(|t| matches!(t.body, Body::Table(_)) && result_of(&t.attributes, &o.name) && older_result(&t.attributes).is_some())
}

/// Which of the tables a run before S3 wrote this is, if it's one.
fn older_result(attributes: &Attributes) -> Option<&'static str> {
    match attributes.get(super::schedule::SCHEDULE_TABLE_ATTRIBUTE) {
        Some(AttrValue::Text(t)) => super::schedule::OLDER_RESULT_TABLES.iter().copied().find(|w| w == t),
        _ => None,
    }
}

impl Command for BringUpResults {
    type Params = BringUpResultsParams;
    const NAME: &'static str = "schedule.bring_up_results";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Bring a schedule run before scenarios had one output up to it: its event log its output, its period and by-leaf tables removed",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![],
            outputs: vec![Field::object("output", ObjectKind::Table, "Its output")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        use super::schedule::{OUTPUT_TABLE, SCHEDULE_TABLE_ATTRIBUTE, UNIT_CLOCKS_ATTRIBUTE};
        let o = inputs.object(p.schedule)?;
        if !matches!(o.body, Body::Schedule(_)) {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        }
        let older: Vec<(&Arc<Object>, &str)> =
            inputs.objects().filter(|t| matches!(t.body, Body::Table(_)) && result_of(&t.attributes, &o.name)).filter_map(|t| older_result(&t.attributes).map(|w| (t, w))).collect();
        if older.is_empty() {
            return Err(CommandError::Invalid(format!("{}'s results are its output already", o.name)));
        }
        let has_output = inputs.objects().any(|t| matches!(t.body, Body::Table(_)) && result_of(&t.attributes, &o.name) && matches!(t.attributes.get(SCHEDULE_TABLE_ATTRIBUTE), Some(AttrValue::Text(w)) if w == OUTPUT_TABLE));
        let mut changes = Vec::new();
        let mut said = Vec::new();
        let mut gone = Vec::new();
        for (t, what) in older {
            if what == "events" && !has_output {
                let mut attributes = t.attributes.clone();
                attributes.insert(SCHEDULE_TABLE_ATTRIBUTE.into(), AttrValue::Text(OUTPUT_TABLE.into()));
                // Its units' clocks as the setup gives them now, if it checks: periods split by operating hours.
                match checked_setup(inputs.setups(), inputs.project(), o.id) {
                    Ok((_, _, _, ready)) => {
                        let names: Vec<String> = ready.fleet.units.iter().map(|u| u.name.clone()).collect();
                        attributes.insert(UNIT_CLOCKS_ATTRIBUTE.into(), AttrValue::Text(zd_sched::clocks_words(&names, &ready.clocks)));
                    }
                    Err(_) => said.push("its setup doesn't check now, so its periods split a task by clock hours until it's run again".to_string()),
                }
                let base = format!("{} {OUTPUT_TABLE}", o.name);
                let name = if t.name.eq_ignore_ascii_case(&base) { None } else { Some(free_name(inputs, &base)) };
                said.insert(0, format!("its event log {} is its output{}", t.name, name.as_ref().map(|n| format!(", named {n}")).unwrap_or_default()));
                changes.push(Change::Revise { id: t.id, base: t.revision, name, layer: None, attributes: Some(attributes), body: None });
            } else {
                gone.push(t.name.clone());
                changes.push(Change::Delete { id: t.id, base: t.revision });
            }
        }
        if !gone.is_empty() {
            said.push(format!("{} removed, cut from the output when shown", gone.join(", ")));
        }
        Ok(Outcome::new(changes).message(format!("{}: {}", o.name, said.join("; "))))
    }
}

/// A new setup table: its columns, entered, and its rows, words to be read as each column's kind.
pub(crate) fn setup_table(columns: &[&str], rows: &[Vec<&str>]) -> Table {
    let cols = columns
        .iter()
        .enumerate()
        .map(|(c, name)| match name.strip_suffix('#') {
            Some(n) => TableColumn::number(n, "", rows.iter().map(|r| r[c].parse::<f64>().ok()).collect()).entered(),
            None => TableColumn::text(name, rows.iter().map(|r| Some(r[c].to_string()).filter(|w| !w.is_empty())).collect()).entered(),
        })
        .collect();
    Table { columns: cols, inputs: vec![TableIn::ByHand], ..Table::default() }
}

pub(crate) fn table_object<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<&'a Arc<zd_core::Object>, CommandError> {
    let o = inputs.object(id)?;
    match o.body {
        Body::Table(_) => Ok(o),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: o.kind() }),
    }
}

/// A surface or grid of the project, for a schedule's starting surface: a survey is as often a grid as not.
fn surface_object<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<&'a Arc<zd_core::Object>, CommandError> {
    let o = inputs.object(id)?;
    match o.body {
        Body::Surface(_) | Body::Grid(_) => Ok(o),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Surface, found: o.kind() }),
    }
}

/// The attributes of a table a schedule owns (0130, decision 1): its own, with the schedule as its owner.
pub(crate) fn owned_by(schedule: ObjectId, mut attributes: Attributes) -> Attributes {
    attributes.insert(OWNER.into(), AttrValue::Text(schedule.to_string()));
    attributes
}

/// The schedule an object belongs to, if it's a schedule's own (0130).
pub(crate) fn owning_schedule<'a>(inputs: &'a Inputs<'_>, o: &Object) -> Option<&'a Arc<Object>> {
    owner_of(&o.attributes).and_then(|id| inputs.object(id).ok()).filter(|s| matches!(s.body, Body::Schedule(_)))
}

/// `base`, or `base 2`, `base 3` … : the first name nothing in the project has.
pub(crate) fn free_name(inputs: &Inputs<'_>, base: &str) -> String {
    let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
    std::iter::once(base.to_string()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name")
}

/// A table given for a part a schedule owns: its own already; a table no one owns, taken as its own; or one another
/// schedule or a table owns, copied for it (0130, decisions 1 and 12). Returns the id it reads, the change (none if it's
/// its own already) and what was done in words (none likewise).
pub(crate) fn take_part(inputs: &Inputs<'_>, schedule: ObjectId, schedule_name: &str, part: &str, id: ObjectId) -> Result<(ObjectId, Option<Change>, Option<String>), CommandError> {
    let t = table_object(inputs, id)?;
    match owner_of(&t.attributes) {
        Some(owner) if owner == schedule => Ok((id, None, None)),
        Some(owner) => {
            let whose = inputs.object(owner).map(|o| o.name.clone()).unwrap_or_else(|_| "another".into());
            let new = ObjectId::new();
            let name = free_name(inputs, &format!("{schedule_name} {part}"));
            let said = format!("{part}: a copy of {}, {whose}'s own", t.name);
            Ok((new, Some(Change::CreateAs { id: new, name, layer: inputs.layer_name(t), attributes: owned_by(schedule, t.attributes.clone()), body: t.body.clone() }), Some(said)))
        }
        None => {
            let change = Change::Revise { id, base: t.revision, name: None, layer: None, attributes: Some(owned_by(schedule, t.attributes.clone())), body: None };
            Ok((id, Some(change), Some(format!("{part}: {} now its own", t.name))))
        }
    }
}

/// A table given for an input (the table scheduled, calendars, downtime): refused if it's a schedule's own part.
fn input_table<'a>(inputs: &'a Inputs<'_>, part: &str, id: ObjectId) -> Result<&'a Arc<Object>, CommandError> {
    let t = table_object(inputs, id)?;
    if let Some(s) = owning_schedule(inputs, t) {
        return Err(CommandError::Invalid(format!(
            "{} is {}'s own: the {part} is an input any schedule may share, so pick a table of the project, not another schedule's part",
            t.name, s.name
        )));
    }
    Ok(t)
}

/// The calendars or downtime a new schedule reads when none is given (0130, decision 2): the one the most schedules
/// read, the first in the project's order of those that tie, and how many read it; none if no schedule reads one.
fn shared_input_in_use(inputs: &Inputs<'_>, part: &str) -> Option<(ObjectId, usize)> {
    let mut count: Vec<(ObjectId, usize)> = Vec::new();
    for o in inputs.objects() {
        let Body::Schedule(s) = &o.body else { continue };
        let Some(id) = part_of(s, part) else { continue };
        if inputs.object(id).is_ok_and(|t| matches!(t.body, Body::Table(_)) && owner_of(&t.attributes).is_none()) {
            match count.iter_mut().find(|(c, _)| *c == id) {
                Some((_, n)) => *n += 1,
                None => count.push((id, 1)),
            }
        }
    }
    let most = count.iter().map(|(_, n)| *n).max()?;
    count.into_iter().find(|(_, n)| *n == most)
}

/// `schedule.new`: a schedule of a table, with a setup table of its own for each part it owns and isn't given
/// (processes, equipment, rates, dependencies, groups), each named for it and empty but for the dependencies' three
/// rules (0130, decision 1). A part given is taken as its own, or copied for it if another schedule owns it. Its
/// calendars and downtime are inputs (decision 2): those given, else those the most schedules read, else a site
/// calendar (one row from its start) and a site downtime made for any schedule to share.
pub struct NewSchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewScheduleParams {
    pub name: String,
    /// The table scheduled; picked later if none.
    #[serde(default)]
    pub table: Option<ObjectId>,
    /// Setup tables already in the project, used in place of new ones.
    #[serde(default)]
    pub processes: Option<ObjectId>,
    #[serde(default)]
    pub rates: Option<ObjectId>,
    #[serde(default)]
    pub paths: Option<ObjectId>,
    #[serde(default)]
    pub equipment: Option<ObjectId>,
    #[serde(default)]
    pub calendars: Option<ObjectId>,
    #[serde(default)]
    pub downtime: Option<ObjectId>,
    #[serde(default)]
    pub dependencies: Option<ObjectId>,
    #[serde(default)]
    pub sets: Option<ObjectId>,
    #[serde(default)]
    pub names: Option<ObjectId>,
    #[serde(default)]
    pub groups: Option<ObjectId>,
    #[serde(default)]
    pub sorts: Option<ObjectId>,
    /// The first day of a new calendar, `2027-01-01`; none, a calendar with no rows.
    #[serde(default)]
    pub start: Option<String>,
    /// The layer the schedule and its tables go on.
    #[serde(default = "schedules_layer")]
    pub layer: String,
}

fn schedules_layer() -> String {
    SCHEDULES_LAYER.into()
}

impl Command for NewSchedule {
    type Params = NewScheduleParams;
    const NAME: &'static str = "schedule.new";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a schedule of a table, with its own processes, equipment, rates, paths, calendars, downtime and dependencies tables unless given",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table scheduled; picked later if none")],
            params: vec![
                Field::new("name", FieldType::Text, "The schedule's name"),
                Field::new("start", FieldType::Text, "A new calendar's first day, yyyy-mm-dd"),
                Field::new("layer", FieldType::Text, "The layer it and its tables go on"),
            ],
            outputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("give the schedule a name".into()));
        }
        let taken = |n: &str| inputs.objects().any(|o| o.name.eq_ignore_ascii_case(n));
        if taken(name) {
            return Err(CommandError::Invalid(format!("there's already something called {name}: name the schedule something else")));
        }
        let start = match p.start.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => Some(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| CommandError::Invalid(format!("the start {s:?} isn't a date like 2027-01-01")))?),
            None => None,
        };
        let mut schedule = Schedule { table: p.table, layer: p.layer.clone(), ..Schedule::default() };
        if let Some(id) = p.table {
            input_table(inputs, "table scheduled", id)?;
        }
        let me = ObjectId::new();
        let mut changes = Vec::new();
        let mut made = Vec::new();
        let mut said_parts = Vec::new();
        let mut reads = Vec::new();
        // The blender's tables are made when a scenario is blended (0135), its trucks' when it has some (0136), its costs' when they're typed (0139), its levers and
        // cases when some are tried (0137), its reports when one is asked for (0138), not with every one.
        for (part, columns) in SETUP_PARTS.into_iter().filter(|(part, _)| ![&zd_core::BLEND_PARTS[..], &zd_core::TRUCK_PARTS, &zd_core::DUMP_PARTS, &zd_core::HAUL_PARTS, &zd_core::COST_PARTS, &zd_core::CASE_PARTS, &zd_core::REPORT_PARTS].iter().any(|made| made.contains(part))) {
            let given = match part {
                "processes" => p.processes,
                "rates" => p.rates,
                "paths" => p.paths,
                "equipment" => p.equipment,
                "calendars" => p.calendars,
                "downtime" => p.downtime,
                "dependencies" => p.dependencies,
                "sets" => p.sets,
                "names" => p.names,
                "groups" => p.groups,
                "sorts" => p.sorts,
                _ => None,
            };
            let day = start.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
            if is_owned_part(part) {
                let id = match given {
                    Some(id) => {
                        let (id, change, said) = take_part(inputs, me, name, part, id)?;
                        changes.extend(change);
                        said_parts.extend(said);
                        id
                    }
                    None => {
                        let id = ObjectId::new();
                        let table_name = free_name(inputs, &format!("{name} {part}"));
                        let body = Body::Table(Arc::new(setup_table(columns, &new_rows(part, columns, &day))));
                        changes.push(Change::CreateAs { id, name: table_name, layer: p.layer.clone(), attributes: owned_by(me, Default::default()), body });
                        made.push(part);
                        id
                    }
                };
                set_part(&mut schedule, part, Some(id)).map_err(CommandError::Invalid)?;
                continue;
            }
            // An input: given, else the one the most schedules read, else one made for every schedule to share.
            let id = match given.map(|id| input_table(inputs, part, id).map(|t| (t.id, t.name.clone()))).transpose()? {
                Some((id, _)) => id,
                None => match shared_input_in_use(inputs, part) {
                    Some((id, users)) => {
                        let t = inputs.object(id)?;
                        let start_said = if part == "calendars" && start.is_some() { ", its start the calendar's" } else { "" };
                        reads.push(format!("{part} {} as {users} other schedule{} do{}{start_said}", t.name, if users == 1 { "" } else { "s" }, if users == 1 { "es" } else { "" }));
                        id
                    }
                    None => {
                        let id = ObjectId::new();
                        let table_name = free_name(inputs, if part == "calendars" { "Site calendar" } else { "Site downtime" });
                        let body = Body::Table(Arc::new(setup_table(columns, &new_rows(part, columns, &day))));
                        reads.push(format!("{part} {table_name}, made for any schedule to share"));
                        changes.push(Change::CreateAs { id, name: table_name, layer: p.layer.clone(), attributes: Default::default(), body });
                        id
                    }
                },
            };
            set_part(&mut schedule, part, Some(id)).map_err(CommandError::Invalid)?;
        }
        changes.push(Change::CreateAs { id: me, name: name.to_string(), layer: p.layer.clone(), attributes: Default::default(), body: Body::Schedule(Arc::new(schedule)) });
        let mut said = if made.is_empty() { format!("made the schedule {name}") } else { format!("made the schedule {name} and its own {} tables", made.join(", ")) };
        for s in said_parts.iter().chain(&reads) {
            said.push_str("; ");
            said.push_str(s);
        }
        Ok(Outcome::new(changes).message(said))
    }
}

/// `schedule.copy`: a new schedule with a copy of each part the schedule owns (processes, rates, equipment,
/// dependencies, groups), named for the copy and owned by it, so the copy is set up and run on its own and the original
/// stays as it was (decision 0123, decision 4; 0130, decision 9). One run, one undo. Its inputs (the table it
/// schedules, calendars, downtime, starting surface) are shared, not copied, each kept unless another is given; its
/// results aren't copied: the copy runs to make its own.
pub struct CopySchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyScheduleParams {
    pub schedule: ObjectId,
    /// The copy's name.
    pub name: String,
    /// Inputs the copy reads in place of the schedule's: next year's reserves, another calendar, a new survey.
    #[serde(default)]
    pub table: Option<ObjectId>,
    #[serde(default)]
    pub calendars: Option<ObjectId>,
    #[serde(default)]
    pub downtime: Option<ObjectId>,
    #[serde(default)]
    pub surface: Option<ObjectId>,
    #[serde(default)]
    pub dumps: Option<ObjectId>,
}

impl Command for CopySchedule {
    type Params = CopyScheduleParams;
    const NAME: &'static str = "schedule.copy";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Copy a schedule: a copy of each part it owns, named for the copy; the same inputs unless others are given",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule copied")],
            params: vec![
                Field::new("name", FieldType::Text, "The copy's name"),
                Field::object("table", ObjectKind::Table, "The table the copy schedules, if not the same"),
                Field::object("calendars", ObjectKind::Table, "The calendars the copy reads, if not the same"),
                Field::object("downtime", ObjectKind::Table, "The downtime the copy reads, if not the same"),
                Field::object("surface", ObjectKind::Surface, "The copy's starting surface, if not the same"),
                Field::object("dumps", ObjectKind::Table, "The dumps the copy tips to, if not the same"),
            ],
            outputs: vec![Field::object("schedule", ObjectKind::Schedule, "The copy")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(from) = &o.body else { return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() }) };
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("give the copy a name".into()));
        }
        let taken = |n: &str| inputs.objects().any(|o| o.name.eq_ignore_ascii_case(n));
        if taken(name) {
            return Err(CommandError::Invalid(format!("there's already something called {name}: name the copy something else")));
        }
        let me = ObjectId::new();
        let mut schedule = (**from).clone();
        let mut changes = Vec::new();
        let mut copied = Vec::new();
        let mut reads = Vec::new();
        for (part, _) in SETUP_PARTS {
            let Some(id) = part_of(from, part) else { continue };
            if !is_owned_part(part) {
                continue;
            }
            let t = table_object(inputs, id)?;
            let new = ObjectId::new();
            let table_name = free_name(inputs, &format!("{name} {part}"));
            changes.push(Change::CreateAs { id: new, name: table_name, layer: inputs.layer_name(t), attributes: owned_by(me, t.attributes.clone()), body: t.body.clone() });
            set_part(&mut schedule, part, Some(new)).map_err(CommandError::Invalid)?;
            copied.push(part);
        }
        // Inputs: the same ones, or another given in its place (0130, decision 9).
        for (part, given) in [("table", p.table), ("dumps", p.dumps), ("calendars", p.calendars), ("downtime", p.downtime), ("surface", p.surface)] {
            let Some(id) = given else { continue };
            let t = if part == "surface" { surface_object(inputs, id)? } else { input_table(inputs, part, id)? };
            if part_of(from, part) != Some(id) {
                reads.push(format!("{} {}", if part == "surface" { "starting surface" } else { part }, t.name));
            }
            set_part(&mut schedule, part, Some(id)).map_err(CommandError::Invalid)?;
        }
        changes.push(Change::CreateAs { id: me, name: name.to_string(), layer: inputs.layer_name(o), attributes: o.attributes.clone(), body: Body::Schedule(Arc::new(schedule)) });
        let what = if copied.is_empty() { String::new() } else { format!(" with its own copy of {}'s {} tables", o.name, copied.join(", ")) };
        let inputs_said = if reads.is_empty() { format!("; it reads the same inputs as {}", o.name) } else { format!("; it reads {} in place of {}'s", reads.join(", "), o.name) };
        Ok(Outcome::new(changes).message(format!("copied {} as {name}{what}{inputs_said}", o.name)))
    }
}

/// `schedule.set`: which tables a schedule reads, a part at a time; a part given no table is taken off (equipment,
/// downtime and dependencies may be none; the others are needed to run).
pub struct SetSchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetScheduleParams {
    pub schedule: ObjectId,
    /// Each part named to its table, or to none to take it off: `table`, `processes`, `rates`, `equipment`,
    /// `calendars`, `downtime`, `dependencies`, `groups`; and `surface`, the starting surface, to a surface (0123).
    #[serde(default)]
    pub parts: std::collections::BTreeMap<String, Option<ObjectId>>,
    /// The layer its results go on.
    #[serde(default)]
    pub layer: Option<String>,
    /// How it's blended (0135): `automatic`, `by hand` or `off`.
    #[serde(default)]
    pub blend: Option<String>,
    /// What its products are made by (0135, PC1): `rank` or `price`.
    #[serde(default)]
    pub made_by: Option<String>,
    /// Whether its trucks limit it (0136), or are only counted.
    #[serde(default)]
    pub truck_limit: Option<bool>,
    /// Who has them when there aren't enough, after coal: `soonest` or `evenly`.
    #[serde(default)]
    pub truck_share: Option<String>,
}

/// How a scenario may be blended, as a schedule holds it and in words.
pub(crate) const BLEND_MODES: [(&str, &str); 3] = [("", "automatic"), ("by hand", "by hand"), ("off", "off")];
/// What a scenario's products may be made by, the same way.
pub(crate) const MADE_BY: [(&str, &str); 2] = [("", "rank"), ("price", "price")];

impl Command for SetSchedule {
    type Params = SetScheduleParams;
    const NAME: &'static str = "schedule.set";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Change which tables a schedule reads: the table scheduled, processes, rates, equipment, calendars, downtime, dependencies, groups; its starting surface; and the blender's products, prices, feed, plant, stockpiles and washability; and its trucks and cycle times, and whether they limit it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("parts", FieldType::Text, "Each part to a table's id, or none to take it off"), Field::new("layer", FieldType::Text, "Its results' layer"), Field::new("blend", FieldType::Text, "How it's blended: automatic, by hand or off"), Field::new("made_by", FieldType::Text, "What its products are made by: rank (1 first), or price (the most money, by its prices)"), Field::new("truck_limit", FieldType::Text, "Whether its trucks limit it (true) or are only counted (false)"), Field::new("truck_share", FieldType::Text, "Who has its trucks when there aren't enough, after coal: soonest (the waste needed soonest first) or evenly")],
            outputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule, its tables changed")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let mut next = (**s).clone();
        let mut said = Vec::new();
        let mut changes = Vec::new();
        for (part, id) in &p.parts {
            // A part it owns: the table given is taken as its own, or copied for it (0130, decision 1); the table it
            // owned before goes with the change, in the same undo, since nothing else may read it.
            let mut id = *id;
            if is_owned_part(part) {
                if let Some(given) = id {
                    let (reads, change, how) = take_part(inputs, o.id, &o.name, part, given)?;
                    changes.extend(change);
                    said.push(how.unwrap_or_else(|| format!("{part}: {}", inputs.object(reads).map(|t| t.name.clone()).unwrap_or_default())));
                    id = Some(reads);
                } else {
                    said.push(format!("{part}: none"));
                }
                if let Some(old) = part_of(s, part).filter(|old| Some(*old) != id).and_then(|old| inputs.object(old).ok()).filter(|t| owner_of(&t.attributes) == Some(o.id)) {
                    said.push(format!("{} taken out with it", old.name));
                    changes.push(Change::Delete { id: old.id, base: old.revision });
                }
            } else if let Some(given) = id {
                let named = if part == "surface" { surface_object(inputs, given)? } else { input_table(inputs, part, given)? };
                said.push(format!("{}: {}", if part == "surface" { "starting surface" } else { part }, named.name));
            } else {
                said.push(format!("{part}: none"));
            }
            set_part(&mut next, part, id).map_err(CommandError::Invalid)?;
        }
        if let Some(l) = &p.layer {
            next.layer = l.trim().to_string();
            said.push(format!("results on {}", if next.layer.is_empty() { SCHEDULES_LAYER } else { &next.layer }));
        }
        if let Some(w) = &p.blend {
            let (held, words) = BLEND_MODES.into_iter().find(|(_, words)| w.trim().eq_ignore_ascii_case(words)).ok_or_else(|| CommandError::Invalid(format!("blend is {w:?}: automatic, by hand or off")))?;
            next.blend = held.into();
            said.push(format!("blended {words}").replace("blended off", "not blended"));
        }
        if let Some(w) = &p.made_by {
            let (held, words) = MADE_BY.into_iter().find(|(_, words)| w.trim().eq_ignore_ascii_case(words)).ok_or_else(|| CommandError::Invalid(format!("made by {w:?}: rank or price")))?;
            next.made_by = held.into();
            said.push(format!("products made by {words}"));
        }
        if let Some(on) = p.truck_limit {
            next.truck_limit = on;
            said.push(format!("truck limit {}", if on { "on" } else { "off" }));
        }
        if let Some(w) = &p.truck_share {
            let share = share_from(w)?;
            next.truck_share = share_kept(share).into();
            said.push(match share {
                TruckShare::Soonest => "trucks to coal, then the waste needed soonest".into(),
                TruckShare::Evenly => "trucks to coal, then waste shared evenly".into(),
            });
        }
        if next == **s {
            return Err(CommandError::Invalid(format!("{} reads those tables already", o.name)));
        }
        changes.push(Change::revise_body(o, Body::Schedule(Arc::new(next))));
        Ok(Outcome::new(changes).message(format!("{}: {}", o.name, said.join("; "))))
    }
}

/// The density a new plant is set to, or the nearest its table's own has.
const USUAL_DENSITY: f64 = 1.45;

/// `schedule.make_part`: a setup table made for a part a schedule hasn't (a schedule made before dependencies, or one
/// whose downtime was taken off), as `schedule.new` makes it (the dependencies with their three rules), and picked. One
/// undo takes both back.
pub struct MakePart;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MakePartParams {
    pub schedule: ObjectId,
    /// `processes`, `equipment`, `rates`, `calendars`, `downtime`, `dependencies`, `groups`, `sorts`, `products`, `prices`, `feed`, `plant`, `stockpiles`, `washability`, `trucks`, `cycles`, `tips`, `releases`, `roads`, `speeds`,
    /// `costs` (the lines the setup has, their rates to type), `levers` (filled in from the setup), `cases` or `reports` (one to start with).
    pub part: String,
}

impl Command for MakePart {
    type Params = MakePartParams;
    const NAME: &'static str = "schedule.make_part";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a setup table for a part a schedule hasn't, as a new schedule's is made, and pick it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("part", FieldType::Text, "processes, equipment, rates, calendars, downtime, dependencies, groups, sorts, products, prices, feed, plant, stockpiles, washability, trucks, cycles, tips (where waste goes), releases (what opens a dump), roads (the strings hauled on), speeds (the trucks' by grade), costs (the lines the setup has, their rates to type), levers (filled in from the setup), cases or reports (one to start with)")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The new setup table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let part = p.part.trim().to_lowercase();
        let Some(&(part, columns)) = SETUP_PARTS.iter().find(|(k, _)| *k == part) else {
            return Err(CommandError::Invalid(format!("a schedule has no setup part {:?}: {}", p.part, SETUP_PARTS.map(|(k, _)| k).join(", "))));
        };
        if let Some(id) = part_of(s, part).filter(|id| inputs.object(*id).is_ok()) {
            return Err(CommandError::Invalid(format!("{} reads {} as its {part} already", o.name, inputs.object(id)?.name)));
        }
        // A part it owns is made its own and named for it; calendars or downtime are an input, made for any schedule to
        // share (0130, decisions 1 and 2).
        let owned = is_owned_part(part);
        let name = match (owned, part) {
            (true, "cycles") => free_name(inputs, &format!("{} cycle times", o.name)),
            (true, "tips") => free_name(inputs, &format!("{} where waste goes", o.name)),
            (true, "releases") => free_name(inputs, &format!("{} dump releases", o.name)),
            (true, "speeds") => free_name(inputs, &format!("{} truck speeds", o.name)),
            (true, _) => free_name(inputs, &format!("{} {part}", o.name)),
            (false, "calendars") => free_name(inputs, "Site calendar"),
            (false, "washability") => free_name(inputs, "Site washability"),
            (false, _) => free_name(inputs, "Site downtime"),
        };
        let id = ObjectId::new();
        let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
        let mut next = (**s).clone();
        set_part(&mut next, part, Some(id)).map_err(CommandError::Invalid)?;
        let attributes = if owned { owned_by(o.id, Default::default()) } else { Default::default() };
        // A plant's calendar needs no name where there's one; of several, it starts on the first.
        let calendars = s.calendars.and_then(|id| inputs.object(id).ok()).and_then(|o| if let Body::Table(t) = &o.body { zd_sched::inputs::calendars_from_table(t).ok() } else { None });
        // Its densities are picked from those its table's plant was worked at: the nearest to the usual one to start with.
        let usual = |d: &f64| ((d - USUAL_DENSITY).abs() * 1e6).round() as i64;
        let on = (part == "plant").then(|| s.table.and_then(|t| super::schedule_blend_plant::plant_on(inputs.project(), t))).flatten();
        let density = on.as_ref().and_then(|p| p.densities.iter().min_by_key(|d| usual(d))).map(f64::to_string);
        let mut rows = new_rows(part, columns, "");
        if let (Some(at), Some(d)) = (columns.iter().position(|c| *c == "density#"), &density) {
            rows[0][at] = d;
        }
        if let (Some(at), Some([first, _, ..])) = (columns.iter().position(|c| part == "plant" && *c == "calendar"), calendars.as_ref().map(|c| c.list.as_slice())) {
            rows[0][at] = &first.name;
        }
        let filled: Vec<Vec<String>> = match part {
            "levers" => super::schedule_case_rows::first_levers(inputs.project(), s),
            "costs" => super::schedule_costs::first_costs(inputs.project(), s),
            _ => Vec::new(),
        };
        rows.extend(filled.iter().map(|r| r.iter().map(String::as_str).collect::<Vec<_>>()));
        let changes = vec![
            Change::CreateAs { id, name: name.clone(), layer, attributes, body: Body::Table(Arc::new(setup_table(columns, &rows))) },
            Change::revise_body(o, Body::Schedule(Arc::new(next))),
        ];
        let whose = if owned { "its own" } else { "for any schedule to share" };
        let from = on.zip(density).map(|(p, d)| format!(", at {d}, one of the densities {} was worked at", p.name)).unwrap_or_default();
        Ok(Outcome::new(changes).message(format!("{}: made {name}, {whose}, and picked it as its {part}{from}", o.name)))
    }
}

/// `schedule.own_parts`: a schedule made before 0130 brought to owning its parts, run as the project opens (0130,
/// decision 12): each table it reads as processes, rates, equipment, dependencies or groups becomes its own, or is copied
/// for it where another schedule owns it already (the first schedule in the project's order keeps a shared one), and
/// the tables its runs wrote become its own. Its table, calendars and downtime stay inputs, as they are. One undo.
pub struct OwnParts;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnPartsParams {
    pub schedule: ObjectId,
}

/// Whether a schedule reads a part it doesn't own, or its runs wrote tables it doesn't own: what `schedule.own_parts`
/// would change.
pub fn owns_too_little(project: &Project, id: ObjectId) -> bool {
    let Some(o) = project.object(id) else { return false };
    let Body::Schedule(s) = &o.body else { return false };
    let not_mine = |t: &Object| owner_of(&t.attributes) != Some(id);
    s.owned_parts().iter().any(|(_, t)| project.object(*t).is_some_and(|t| matches!(t.body, Body::Table(_)) && not_mine(t)))
        || project.objects().any(|t| matches!(t.body, Body::Table(_)) && result_of(&t.attributes, &o.name) && owner_of(&t.attributes).is_none())
}

/// Whether a table is one a schedule of this name wrote.
fn result_of(attributes: &Attributes, schedule: &str) -> bool {
    matches!(attributes.get(SCHEDULE_ATTRIBUTE), Some(AttrValue::Text(t)) if t == schedule)
}

impl Command for OwnParts {
    type Params = OwnPartsParams;
    const NAME: &'static str = "schedule.own_parts";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Bring a schedule made before scenarios owned their parts to owning them: its setup tables and results its own, shared ones copied",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![],
            outputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule, its parts its own")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let mut next = (**s).clone();
        let mut changes = Vec::new();
        let mut taken = Vec::new();
        let mut copied = Vec::new();
        for (part, id) in s.owned_parts() {
            let Ok(t) = inputs.object(id) else { continue };
            if !matches!(t.body, Body::Table(_)) || owner_of(&t.attributes) == Some(o.id) {
                continue;
            }
            let (reads, change, _) = take_part(inputs, o.id, &o.name, part, id)?;
            changes.extend(change);
            if reads == id {
                taken.push(part);
            } else {
                copied.push(format!("{part} (a copy of {})", t.name));
                set_part(&mut next, part, Some(reads)).map_err(CommandError::Invalid)?;
            }
        }
        let results: Vec<&Arc<Object>> = inputs.objects().filter(|t| matches!(t.body, Body::Table(_)) && result_of(&t.attributes, &o.name) && owner_of(&t.attributes).is_none()).collect();
        for t in &results {
            changes.push(Change::Revise { id: t.id, base: t.revision, name: None, layer: None, attributes: Some(owned_by(o.id, t.attributes.clone())), body: None });
        }
        if changes.is_empty() {
            return Err(CommandError::Invalid(format!("{} owns its parts already", o.name)));
        }
        if next != **s {
            changes.push(Change::revise_body(o, Body::Schedule(Arc::new(next))));
        }
        let mut said = Vec::new();
        if !taken.is_empty() {
            said.push(format!("its {} tables its own", taken.join(", ")));
        }
        if !copied.is_empty() {
            said.push(format!("its own copy of what another schedule owns: {}", copied.join(", ")));
        }
        if !results.is_empty() {
            said.push(format!("the {} table{} its runs wrote its own", results.len(), if results.len() == 1 { "" } else { "s" }));
        }
        Ok(Outcome::new(changes).message(format!("{}: {}", o.name, said.join("; "))))
    }
}

/// A new setup table's rows: the dependencies' three rules; a calendar's first row from its start, if one is given.
fn new_rows<'a>(part: &str, columns: &[&'a str], day: &'a str) -> Vec<Vec<&'a str>> {
    match part {
        "calendars" if !day.is_empty() => vec![vec!["Site", day, "24", "", "", "", ""]],
        "dependencies" => DEPENDENCY_ROWS.iter().map(|r| std::iter::once(*r).chain(std::iter::repeat_n("", columns.len() - 1)).collect()).collect(),
        // The reporting periods a scenario starts with (0130, S3): shifts to six months, days to two years, months to five,
        // years after.
        "periods" => zd_sched::periods::default_reporting_words().into_iter().map(|r| r.to_vec()).collect(),
        // One density, a day's campaign, four changes a month, 800 t/h and usual moistures (0135, CB3 and CB4).
        "plant" => vec![zd_sched::blend_inputs::PLANT_ROW.to_vec()],
        "reports" => super::schedule_report_rows::first_rows(),
        _ => Vec::new(),
    }
}

/// `table.set_rows`: a table's rows written whole, every column by name, as the schedule's setup page edits a setup
/// table: cells as words, a number column's read as numbers. Only a table whose rows are its own (read from CSV or
/// typed, no steps); a column it hasn't is added, numbers where every cell given is one. Calculated columns are kept
/// as they are and can't be given.
pub struct SetRows;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRowsParams {
    pub table: ObjectId,
    /// Every written column of the table, by name, and any new.
    pub columns: Vec<String>,
    /// A row each, a cell a column, as words; empty is no value.
    pub rows: Vec<Vec<String>>,
}

impl Command for SetRows {
    type Params = SetRowsParams;
    const NAME: &'static str = "table.set_rows";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Write a table's rows whole, every column by name: a setup table edited on the schedule's setup page",
            inputs: vec![Field::object("table", ObjectKind::Table, "A table whose rows are its own")],
            params: vec![Field::new("columns", FieldType::Text, "Every column, by name"), Field::new("rows", FieldType::Text, "A row each, a cell a column, as words")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its rows written")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = table_object(inputs, p.table)?;
        let Body::Table(t) = &o.body else { unreachable!("a table") };
        // A scenario's own table keeps its columns of words as words.
        let part = owning_schedule(inputs, o).and_then(|x| match &x.body {
            Body::Schedule(s) => SETUP_PARTS.iter().map(|(k, _)| *k).find(|k| part_of(s, k) == Some(p.table)),
            _ => None,
        });
        let next = match part {
            Some(part) => part_rows_written(part, t, &p.columns, &p.rows),
            // One every scenario shares takes a formula too (0155).
            None if read_as_setup(inputs.project(), p.table) => rows_written(&taking_formulas(t, &p.columns, &p.rows), &p.columns, &p.rows),
            None => rows_written(t, &p.columns, &p.rows),
        }
        .map_err(|e| CommandError::Invalid(format!("{}: {e}", o.name)))?;
        if next == **t {
            return Err(CommandError::Invalid(format!("{}: nothing changed", o.name)));
        }
        let said = format!("{}: {} row{} written", o.name, p.rows.len(), if p.rows.len() == 1 { "" } else { "s" });
        Ok(Outcome::new(vec![Change::revise_body(o, Body::Table(Arc::new(next)))]).message(said))
    }
}

/// Whether any schedule reads a table as part of its setup, and not as what it schedules or puts its waste in.
fn read_as_setup(project: &Project, table: ObjectId) -> bool {
    project.objects().any(|o| matches!(&o.body, Body::Schedule(s) if SETUP_PARTS.iter().any(|(part, _)| part_of(s, part) == Some(table))))
}

/// The table with its columns of numbers that are given a formula, or a parameter's column, read as words, so they take it.
fn taking_formulas(t: &Table, columns: &[String], rows: &[Vec<String>]) -> Table {
    let mut t = t.clone();
    let given = |name: &str| columns.iter().position(|n| n.eq_ignore_ascii_case(name)).is_some_and(|i| rows.iter().filter_map(|r| r.get(i)).any(|w| crate::setup_numbers::formula_in(w).is_some() || zd_sched::params::ParamRef::read(w).is_some()));
    for c in t.columns.iter_mut().filter(|c| matches!(c.values, ColumnValues::Number(_)) && given(&c.name)) {
        c.values = ColumnValues::Text(vec![None; c.values.len()]);
    }
    t
}

/// A setup part's table with its rows replaced ([`rows_written`]), its columns of words kept words whatever is typed in
/// them first: a label `7`, or a stay left empty, must not make a column that refuses the next line's words.
pub(crate) fn part_rows_written(part: &str, t: &Table, columns: &[String], rows: &[Vec<String>]) -> Result<Table, String> {
    let own = SETUP_PARTS.iter().find(|(k, _)| *k == part).map(|(_, c)| *c).unwrap_or_default();
    let more: &[&str] = match part {
        "paths" => &zd_sched::paths::LINE_COLUMNS,
        "dependencies" => &zd_sched::deps::LINE_COLUMNS,
        // The day a rate is from, on a table that has one that changes (0155).
        "rates" => &["from"],
        _ => &[],
    };
    let holds_words = |name: &str| own.iter().chain(more).any(|c| c.eq_ignore_ascii_case(name));
    let mut t = t.clone();
    let n = t.rows();
    for c in t.columns.iter_mut().filter(|c| holds_words(&c.name) && matches!(c.values, ColumnValues::Number(_))) {
        c.values = ColumnValues::Text(vec![None; n]);
    }
    for name in columns.iter().filter(|c| holds_words(c)) {
        if !t.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            t.columns.push(TableColumn::text(name, vec![None; n]).entered());
        }
    }
    rows_written(&taking_formulas(&t, columns, rows), columns, rows)
}

/// The table with its rows replaced by `rows`, every written column named in `columns`.
pub fn rows_written(t: &Table, columns: &[String], rows: &[Vec<String>]) -> Result<Table, String> {
    if !(t.steps.is_empty() && t.inputs.iter().all(|i| matches!(i, TableIn::Csv(_) | TableIn::ByHand))) || t.steps.iter().any(|s| matches!(s, RunStep::Reserves(_))) {
        return Err("its rows come from its run or its solids, not typed in".into());
    }
    if let Some(r) = rows.iter().position(|r| r.len() != columns.len()) {
        return Err(format!("row {} has {} cells for {} columns", r + 1, rows[r].len(), columns.len()));
    }
    for (i, c) in columns.iter().enumerate() {
        if c.trim().is_empty() || c == INPUT_COLUMN {
            return Err(format!("a column can't be named {c:?}"));
        }
        if columns[..i].iter().any(|d| d.eq_ignore_ascii_case(c)) {
            return Err(format!("{c} is given twice"));
        }
        if t.calculated.iter().any(|k| k.name.eq_ignore_ascii_case(c)) {
            return Err(format!("{c} is a calculated column: change its formula instead"));
        }
    }
    if let Some(missing) = t.columns.iter().find(|c| c.name != INPUT_COLUMN && !columns.iter().any(|n| n.eq_ignore_ascii_case(&c.name))) {
        return Err(format!("give every column: {} is missing", missing.name));
    }
    let cells = |i: usize| rows.iter().map(move |r| r[i].trim());
    let mut out = Vec::new();
    for c in &t.columns {
        if c.name == INPUT_COLUMN {
            out.push(TableColumn { values: ColumnValues::Text(vec![Some("by hand".into()); rows.len()]), ..c.clone() });
        }
        let Some(i) = columns.iter().position(|n| n.eq_ignore_ascii_case(&c.name)) else { continue };
        let values = match &c.values {
            ColumnValues::Number(_) => ColumnValues::Number(
                cells(i)
                    .enumerate()
                    .map(|(r, w)| if w.is_empty() { Ok(None) } else { w.parse::<f64>().ok().filter(|x| x.is_finite()).map(Some).ok_or_else(|| format!("row {}: {} is {w:?}, a number", r + 1, c.name)) })
                    .collect::<Result<_, _>>()?,
            ),
            ColumnValues::Text(_) => ColumnValues::Text(cells(i).map(|w| Some(w.to_string()).filter(|w| !w.is_empty())).collect()),
        };
        out.push(TableColumn { values, ..c.clone() });
    }
    for (i, name) in columns.iter().enumerate() {
        if t.column(name).is_some() || t.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        let numbers: Vec<Option<f64>> = cells(i).map(|w| w.parse::<f64>().ok().filter(|x| x.is_finite())).collect();
        let all = cells(i).zip(&numbers).all(|(w, x)| w.is_empty() || x.is_some());
        out.push(if all { TableColumn::number(name, "", numbers) } else { TableColumn::text(name, cells(i).map(|w| Some(w.to_string()).filter(|w| !w.is_empty())).collect()) }.entered());
    }
    let mut next = t.clone();
    next.columns = out;
    if !next.inputs.iter().any(|i| matches!(i, TableIn::ByHand)) {
        next.inputs.push(TableIn::ByHand);
    }
    next.check()?;
    Ok(next)
}

/// A part of a schedule as the setup page names it: which table, or none, or one since deleted.
#[derive(Debug, Clone, Serialize)]
pub struct SetupPartView {
    pub part: String,
    pub id: Option<ObjectId>,
    pub name: Option<String>,
    /// Picked once, deleted since: `name` is then the one it had last, where the run log knows it.
    pub gone: bool,
}

/// A column of a setup table: its name, numbers or words, and a calculated column's formula.
#[derive(Debug, Clone, Serialize)]
pub struct SetupColumnView {
    pub name: String,
    pub numbers: bool,
    pub unit: String,
    pub calculated: bool,
    pub formula: String,
}

/// A setup table as the page shows it: its columns and its rows as words, calculated columns worked out.
#[derive(Debug, Clone, Serialize)]
pub struct SetupTableView {
    pub part: String,
    pub id: ObjectId,
    pub name: String,
    pub columns: Vec<SetupColumnView>,
    pub rows: Vec<Vec<String>>,
    /// Whether its rows may be written (read from CSV or typed, no steps).
    pub own_rows: bool,
}

/// A field of the scheduled table a process may link to, or a rate read from.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduledField {
    pub name: String,
    pub unit: String,
    pub calculated: bool,
}

/// The table scheduled, as the setup page needs it.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduledView {
    pub id: ObjectId,
    pub name: String,
    pub levels: Vec<String>,
    pub rows: usize,
    pub numbers: Vec<ScheduledField>,
    pub words: Vec<String>,
    /// What keeps it from being scheduled as to its structure.
    pub not_ready: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckLineView {
    pub part: String,
    pub title: String,
    pub ok: bool,
    pub refuses: bool,
    pub said: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapacityView {
    pub process: String,
    pub work: f64,
    pub units: Vec<String>,
    pub hours: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitHoursView {
    pub unit: String,
    pub hours: f64,
}

/// What the schedule's setup page shows (0120, workstream 2), worked out whenever shown.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduleSetupView {
    /// The project's generation as it was read and how long the run log was: two views of a schedule alike in both are
    /// the same view, so what's asked again of an unchanged project needn't be shown again.
    pub generation: u64,
    pub logged: usize,
    pub id: ObjectId,
    pub name: String,
    pub layer: String,
    /// What its products are made by (0135, PC1): `rank` or `price`.
    pub made_by: String,
    /// Whether its trucks limit it (0136).
    pub truck_limit: bool,
    /// Who has them when there aren't enough, after coal: `soonest` or `evenly`.
    pub truck_share: &'static str,
    pub parts: Vec<SetupPartView>,
    pub table: Option<ScheduledView>,
    pub tables: Vec<SetupTableView>,
    pub check: Vec<CheckLineView>,
    /// Whether Run may go ahead.
    pub ready: bool,
    /// How many tasks a run would dig, 0 till the check gets as far as making them.
    pub tasks: usize,
    pub capacity: Vec<CapacityView>,
    /// Each unit's operating hours in the first year.
    pub unit_hours: Vec<UnitHoursView>,
    /// Each dependency rule and the links it makes, by its row (none for the three a schedule has with no table).
    pub rules: Vec<RuleLinksView>,
    /// The tables its last run wrote (events, by month, by quarter, by year, by leaf), found by its name.
    pub results: Vec<ResultTableView>,
    /// The project's parameter tables, each with what it filters on and its value columns: what a setup cell may name
    /// (`Area settings › lag_days`, 0122 D2b), offered in the grids' lists (D2c).
    pub params: Vec<ParamTableView>,
}

/// A parameter table as a setup cell may name it: its filters and its value columns with their units.
#[derive(Debug, Clone, Serialize)]
pub struct ParamTableView {
    pub name: String,
    pub filters: Vec<String>,
    pub columns: Vec<ParamColumnView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParamColumnView {
    pub name: String,
    pub unit: String,
    pub numbers: bool,
}

/// A dependency rule as the check read it: its row, its rule and name, whether it's on, and its links.
#[derive(Debug, Clone, Serialize)]
pub struct RuleLinksView {
    pub row: Option<usize>,
    pub rule: String,
    pub name: String,
    pub on: bool,
    pub links: usize,
    /// How many of them are needed, the rest covered by others read with it (0134).
    pub needed: usize,
    /// The rules that cover them, by name.
    pub by: Vec<String>,
    /// The gaps it filled (0134): blocks without the seam it names, strips without the group.
    pub gaps: GapsView,
    /// What a rolling ramp came to (0142).
    pub ramp: Option<RampLineView>,
}

/// What a rolling ramp leaves standing and how steep it is, from the solids' own floors (0142).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampLineView {
    pub strips: usize,
    pub pieces: usize,
    /// Of the pieces, those with no strip after them to dig past, so they stay.
    pub stays: usize,
    /// The steepest it gets, in per cent, and the strip that's on; the tallest step from one block to the next (m). None
    /// where the solids don't say.
    pub grade: Option<f64>,
    pub on: String,
    pub step: Option<f64>,
    /// Strips without a block it names, the nearest there standing for it.
    pub filled: usize,
    /// The strips no grade is worked out for as their blocks double back, in words.
    pub doubled: Option<String>,
}

impl From<&zd_sched::RampLine> for RampLineView {
    fn from(l: &zd_sched::RampLine) -> RampLineView {
        let (grade, on) = l.grade.clone().map_or((None, String::new()), |(g, on)| (Some(g * 100.0), on));
        RampLineView { strips: l.strips, pieces: l.pieces, stays: l.stays, grade, on, step: l.step, filled: l.filled, doubled: l.doubled.as_ref().map(zd_sched::DoublesBack::said) }
    }
}

/// What a dependency filled in for (0134).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct GapsView {
    /// Blocks without the seam it finishes, the next one up standing for it.
    pub up: usize,
    /// Blocks without the seam that waits, the next one down waiting for it.
    pub down: usize,
    /// Times a strip hadn't the group, the nearest standing for it.
    pub groups: usize,
    /// Blocks passed over: nothing says what's above or below there.
    pub unplaced: usize,
    /// Pieces of ramp ground it leaves out (0142).
    pub ramp: usize,
    /// For blocks level: links left out as they'd make a loop with the other rules, and pieces with no bench, held by none.
    pub loops: usize,
    pub bare: usize,
}

impl From<zd_sched::Gaps> for GapsView {
    fn from(g: zd_sched::Gaps) -> GapsView {
        GapsView { up: g.up, down: g.down, groups: g.groups, unplaced: g.unplaced, ramp: g.ramp, loops: g.loops, bare: g.bare }
    }
}

/// A table a schedule's run wrote: which of its tables, and the table.
#[derive(Debug, Clone, Serialize)]
pub struct ResultTableView {
    pub what: String,
    pub id: ObjectId,
    pub name: String,
}

pub(crate) fn words_of(v: &ColumnValues, r: usize) -> String {
    match v {
        ColumnValues::Number(x) => x[r].map(|x| x.to_string()).unwrap_or_default(),
        ColumnValues::Text(w) => w[r].clone().unwrap_or_default(),
    }
}

fn check_line(part: &str, title: &str, ok: bool, said: String) -> CheckLineView {
    CheckLineView { part: part.into(), title: title.into(), ok, refuses: true, said }
}

/// The setup page's view of a schedule, without its run log.
pub fn schedule_setup(project: &Project, id: ObjectId) -> Result<ScheduleSetupView, String> {
    setup_page(&SetupCache::default(), project, &[], id)
}

/// A setup table's rows as its page shows and writes them: every column but the one naming its input, what it calculates
/// worked out, and whether its rows may be written.
fn rows_as_written(project: &Project, part: &str, id: ObjectId, name: String, t: &Table) -> SetupTableView {
    let (worked, _) = crate::table_calc::with_worked_out(t, &|_| true, project).unwrap_or((None, Vec::new()));
    let shown = worked.as_ref().unwrap_or(t);
    let columns: Vec<SetupColumnView> = shown
        .columns
        .iter()
        .filter(|c| c.name != INPUT_COLUMN)
        .map(|c| {
            let calc = t.calculated.iter().find(|k| k.name == c.name);
            SetupColumnView { name: c.name.clone(), numbers: matches!(c.values, ColumnValues::Number(_)), unit: c.unit.clone(), calculated: calc.is_some(), formula: calc.map(|k| k.script.clone()).unwrap_or_default() }
        })
        .collect();
    let rows = (0..shown.rows()).map(|r| columns.iter().map(|c| shown.column(&c.name).map(|k| words_of(&k.values, r)).unwrap_or_default()).collect()).collect();
    SetupTableView { part: part.into(), id, name, columns, rows, own_rows: own_rows(t) }
}

/// Whether a table's rows may be written: read from a CSV or typed, with no steps to write them again.
fn own_rows(t: &Table) -> bool {
    t.steps.is_empty() && t.inputs.iter().all(|i| matches!(i, TableIn::Csv(_) | TableIn::ByHand))
}

/// What a cell of a schedule's setup would give (0155): `cell` in `column` of `part`'s row `row` (from 0), the row's place as
/// `place` for a rate or a cycle time, which are for a block. Nothing is written.
pub fn schedule_number(project: &Project, id: ObjectId, part: &str, row: usize, column: &str, place: &str, cell: &str) -> Result<crate::setup_numbers::NumberView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let table = |part: &str| part_of(s, part).and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(t) } else { None }).ok_or_else(|| format!("{} has no {part} table", o.name));
    Ok(crate::setup_numbers::tried(project, table("table")?, table(part)?, &crate::setup_numbers::Tried { part, column, row, place, cell }))
}

/// A plain table (decision 0147): `calendars` or `downtime`, when a schedule reads it as one, or when none does and its
/// columns are one's. None for any other, and for one whose rows a run writes: those need a table's whole set of tools.
pub(crate) fn plain_part(project: &Project, id: ObjectId, t: &Table) -> Option<&'static str> {
    if t.objects || !own_rows(t) {
        return None;
    }
    let schedules = || project.objects().filter_map(|o| if let Body::Schedule(s) = &o.body { Some(s) } else { None });
    if schedules().any(|s| s.table == Some(id) || s.dumps == Some(id)) {
        return None;
    }
    let read_as = |part: &str| schedules().any(|s| part_of(s, part) == Some(id));
    let has = |names: &[&str]| names.iter().all(|n| t.columns.iter().any(|c| c.name.trim().eq_ignore_ascii_case(n)));
    if read_as("calendars") || has(&["calendar", "from", "hours"]) {
        Some("calendars")
    } else if read_as("downtime") || has(&["who", "from", "to"]) {
        Some("downtime")
    } else {
        None
    }
}

/// A plain table's page on the Tables side (decision 0147): its rows, the schedules that read it, and the names a
/// downtime row may be for, from those schedules: their calendars, classes and units, and the wash plant.
#[derive(Debug, Clone, Serialize)]
pub struct PlainTableView {
    pub table: SetupTableView,
    pub readers: Vec<PlainReader>,
    pub who: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlainReader {
    pub id: ObjectId,
    pub name: String,
}

/// The table `id` as a plain page, or none when it isn't a calendars or downtime table.
pub fn plain_table(project: &Project, id: ObjectId) -> Option<PlainTableView> {
    let o = project.object(id)?;
    let Body::Table(t) = &o.body else { return None };
    let part = plain_part(project, id, t)?;
    let mut readers = Vec::new();
    let (mut calendars, mut classes, mut units, mut plant) = (Vec::new(), Vec::new(), Vec::new(), false);
    let take = |into: &mut Vec<String>, table: Option<ObjectId>, column: &str| {
        let Some(Body::Table(t)) = table.and_then(|id| project.object(id)).map(|o| &o.body) else { return };
        let Some(c) = t.columns.iter().find(|c| c.name.trim().eq_ignore_ascii_case(column)) else { return };
        for w in (0..t.rows()).map(|r| words_of(&c.values, r)).filter(|w| !w.trim().is_empty()) {
            if !into.contains(&w) {
                into.push(w);
            }
        }
    };
    for o in project.objects() {
        let Body::Schedule(s) = &o.body else { continue };
        if part_of(s, part) != Some(id) {
            continue;
        }
        readers.push(PlainReader { id: o.id, name: o.name.clone() });
        take(&mut calendars, s.calendars, "calendar");
        take(&mut classes, s.equipment, "class");
        take(&mut units, s.equipment, "unit");
        plant |= part_of(s, "plant").is_some_and(|p| project.object(p).is_some());
    }
    let mut who: Vec<String> = Vec::new();
    for w in calendars.into_iter().chain(classes).chain(units).chain(plant.then(|| "Plant".to_string())) {
        if !who.contains(&w) {
            who.push(w);
        }
    }
    Some(PlainTableView { table: rows_as_written(project, part, id, o.name.clone(), t), readers, who })
}

fn setup_page(held: &SetupCache, project: &Project, log: &[crate::LogEntry], id: ObjectId) -> Result<ScheduleSetupView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let rest = held.rest(project);
    let table_named = |id: ObjectId| project.object(id).and_then(|o| if let Body::Table(t) = &o.body { Some((o.name.clone(), t.clone())) } else { None });

    // A part deleted since it was picked, by the name it had last.
    let last_name = |id: Option<ObjectId>| id.and_then(|id| crate::gone::gone(project, log, id)).map(|g| g.name);

    let mut parts = Vec::new();
    let mut tables = Vec::new();
    let mut check = Vec::new();
    for part in ["table", "processes", "equipment", "rates", "paths", "calendars", "downtime", "dependencies", "sets", "names", "groups", "sorts", "periods", "fields", "products", "prices", "feed", "plant", "stockpiles", "washability", "trucks", "cycles", "dumps", "tips", "releases", "roads", "speeds", "costs", "levers", "cases", "reports"] {
        let pid = part_of(s, part);
        let found = pid.and_then(table_named);
        parts.push(SetupPartView { part: part.into(), id: pid, name: found.as_ref().map(|(n, _)| n.clone()).or_else(|| last_name(pid)), gone: pid.is_some() && found.is_none() });
        let Some((name, t)) = found else { continue };
        // The tables of blocks, dug and dumped, are shown as what they are, not a setup table's rows.
        if part == "table" || part == "dumps" {
            continue;
        }
        tables.push(rows_as_written(project, part, pid.expect("found"), name, &t));
    }

    // The starting surface (0123, SS3): a surface or grid, not a table, listed with the parts.
    let surface = s.surface.and_then(|id| project.object(id)).filter(|o| matches!(o.body, Body::Surface(_) | Body::Grid(_)));
    parts.push(SetupPartView { part: "surface".into(), id: s.surface, name: surface.map(|o| o.name.clone()).or_else(|| last_name(s.surface)), gone: s.surface.is_some() && surface.is_none() });

    let scheduled = s.table.and_then(table_named);
    let table = scheduled.as_ref().map(|(name, t)| {
        let levels = zd_core::leaves::levels(t);
        let calculated = t.calculated.iter().filter(|c| !c.words).map(|c| ScheduledField { name: c.name.clone(), unit: c.unit.clone(), calculated: true });
        ScheduledView {
            id: s.table.expect("found"),
            name: name.clone(),
            rows: t.rows(),
            numbers: t.columns.iter().filter(|c| matches!(c.values, ColumnValues::Number(_))).map(|c| ScheduledField { name: c.name.clone(), unit: c.unit.clone(), calculated: false }).chain(calculated).collect(),
            words: t.columns.iter().filter(|c| matches!(c.values, ColumnValues::Text(_)) && !levels.contains(&c.name) && c.name != INPUT_COLUMN).map(|c| c.name.clone()).collect(),
            not_ready: held.not_ready(t),
            levels,
        }
    });

    let mut tasks = 0;
    let mut capacity = Vec::new();
    let mut unit_hours = Vec::new();
    let mut rules = Vec::new();
    let get = |part: &str| tables.iter().find(|t| t.part == part).and_then(|t| table_named(t.id)).map(|(_, t)| t);
    let needed = [("table", "A table to schedule"), ("processes", "A processes table"), ("rates", "A rates table"), ("calendars", "A calendars table")];
    // One picked and deleted since says which it was.
    let was = |p: &str| parts.iter().find(|x| x.part == p && x.gone).and_then(|x| x.name.as_ref());
    let missing: Vec<String> = needed
        .iter()
        .filter(|(p, _)| if *p == "table" { scheduled.is_none() } else { get(p).is_none() })
        .map(|(p, w)| was(p).map_or_else(|| w.to_string(), |n| format!("{w} ({n} deleted since)")))
        .collect();
    if !missing.is_empty() {
        check.push(check_line("schedule", "Every part picked", false, format!("{} still to pick.", missing.join(", "))));
    } else if let Some(table) = table.as_ref().filter(|t| !t.not_ready.is_empty()) {
        check.push(check_line("schedule", "The table is ready for a schedule", false, table.not_ready.join(". ")));
    } else {
        let (t, p, r, c) = (scheduled.as_ref().expect("picked").1.clone(), get("processes").expect("picked"), get("rates").expect("picked"), get("calendars").expect("picked"));
        let (e, d, k, g, pa, so) = (get("equipment"), get("downtime"), get("dependencies"), get("groups"), get("paths"), get("sorts"));
        let table_object = project.object(s.table.expect("picked")).expect("found");
        let picked = SetupParts { table: t, processes: p, rates: r, paths: pa, sorts: so, equipment: e, calendars: c, downtime: d, dependencies: k, sets: get("sets"), names: get("names"), groups: g, trucks: get("trucks"), cycles: get("cycles"), dumps: s.dumps.and_then(table_named).map(|(_, t)| t), tips: get("tips"), releases: get("releases"), roads: get("roads"), speeds: get("speeds"), truck_limit: s.truck_limit, truck_share: share_of(s), blend: Default::default() };
        match held.check(project, table_object, &picked, project) {
            Err(e) => check.push(check_line("schedule", "Every formula gives a value", false, e.replace("{table}", &t_name(&scheduled)))),
            Ok(w) => {
                let c = &w.check;
                for l in &c.lines {
                    let said = if !l.ok && !w.said.is_empty() { format!("{} ({})", l.said, w.said.join("; ")) } else { l.said.clone() };
                    check.push(CheckLineView { part: l.part.word().into(), title: l.title.into(), ok: l.ok, refuses: l.refuses, said });
                }
                tasks = c.plan.as_ref().map_or(0, |p| p.tasks.len());
                capacity = c.capacity.iter().map(|k| CapacityView { process: k.process.clone(), work: k.work, units: k.units.clone(), hours: k.hours }).collect();
                unit_hours = c.unit_hours.iter().map(|(u, h)| UnitHoursView { unit: u.clone(), hours: *h }).collect();
                let ramp = |i: usize| c.plan.as_ref().and_then(|p| p.ramps.lines.iter().find(|l| l.rule == i)).map(RampLineView::from);
                rules = c.rules.iter().enumerate().map(|(i, r)| RuleLinksView { row: r.row, rule: r.rule.into(), name: r.name.clone(), on: r.on, links: r.links, needed: r.needed, by: r.by.clone(), gaps: r.gaps.into(), ramp: ramp(i) }).collect();
            }
        }
    }
    let results = super::schedule_results::result_tables(rest.iter(), &o.name);
    // A run on an older table (0123, SS3): said, never refused, so an edit to the table doesn't stop the next run.
    if let (Some((ran_table, ran)), Some(table_object)) = (results.first().and_then(|r| project.object(r.id)).and_then(|r| ran_on(&r.attributes)), s.table.and_then(|t| project.object(t))) {
        let now = table_object.revision;
        let said = if ran_table != table_object.id.to_string() {
            let other = ObjectId::parse(&ran_table).map_or_else(|| "a table since deleted".to_string(), |id| crate::gone::name_now_or_last(project, log, id, "a table since deleted"));
            Some(format!("{} last ran on {other}, not {}. Run again to schedule {} as it is.", o.name, table_object.name, table_object.name))
        } else if !table_object.reads_as_at(ran) {
            Some(format!("{} ran on {} as it was at revision {ran}; it's at revision {now} now. Run again to schedule it as it is.", o.name, table_object.name))
        } else {
            None
        };
        if let Some(said) = said {
            check.push(CheckLineView { part: "table".into(), title: "Run on the table as it is".into(), ok: false, refuses: false, said });
        }
    }
    // A seam list as the first rows happened to bring it: said, never refused, as the list is the planner's to order.
    if let Some((name, SeamsWrong { level, listed, over, solids })) = s.table.and_then(|t| project.object(t)).and_then(|o| if let Body::Table(t) = &o.body { t.seams_out_of_order(&held.heights(project, o, t)).map(|w| (&o.name, w)) } else { None }) {
        let have = match solids {
            None => format!("its blocks have {over} on top"),
            Some((blocks, more)) => {
                let more = if more == 0 { String::new() } else { format!(" ({more} more pair{} the wrong way round too)", if more == 1 { " is" } else { "s are" }) };
                format!("the solids have {over} on top in {blocks} block{}{more}", if blocks == 1 { "" } else { "s" })
            }
        };
        let said = format!("The {level} list of {name} has {listed} above {over}, and {have}, so what's above what is wrong. In Levels… on {name}, pick {level}, then As the data brings them.");
        check.push(CheckLineView { part: "table".into(), title: "Seams in order down the pit".into(), ok: false, refuses: false, said });
    }
    let ready = check.iter().all(|l| l.ok || !l.refuses);
    let mut params: Vec<ParamTableView> = rest
        .iter()
        .filter_map(|o| match &o.body {
            Body::ParameterTable(t) => Some(ParamTableView {
                name: o.name.clone(),
                filters: t.filters.clone(),
                columns: t.columns.iter().map(|c| ParamColumnView { name: c.name.clone(), unit: c.unit.clone(), numbers: !c.text }).collect(),
            }),
            _ => None,
        })
        .collect();
    params.sort_by_key(|a| a.name.to_lowercase());
    Ok(ScheduleSetupView { generation: project.generation(), logged: log.len(), id, name: o.name.clone(), layer: if s.layer.is_empty() { SCHEDULES_LAYER.into() } else { s.layer.clone() }, made_by: MADE_BY.into_iter().find(|(held, _)| *held == s.made_by).map_or(MADE_BY[0].1, |(_, words)| words).into(), truck_limit: s.truck_limit, truck_share: share_of(s).word(), parts, table, tables, check, ready, tasks, capacity, unit_hours, rules, results, params })
}

/// The schedule's setup page with what the run log knows besides (decision 0123, SS5): the table it schedules out of
/// date, its solids or what else it read changed since the table last ran, said in the check and never refused.
pub fn schedule_setup_logged(held: &SetupCache, project: &Project, log: &[crate::LogEntry], id: ObjectId) -> Result<ScheduleSetupView, String> {
    let mut view = setup_page(held, project, log, id)?;
    if let Some(said) = schedule_table_state(project, log, id) {
        view.check.push(CheckLineView { part: "table".into(), title: "The table is up to date".into(), ok: false, refuses: false, said });
    }
    Ok(view)
}

/// What has changed of the table a schedule schedules since that table last ran, in words; none where nothing has, or
/// the table isn't made by a reserves run this log holds (a table from a CSV, or made before the project's log began).
/// An edit to its solids on Design (0123, decision 10) is said here, as the Tables side says it.
pub fn schedule_table_state(project: &Project, log: &[crate::LogEntry], id: ObjectId) -> Option<String> {
    let o = project.object(id)?;
    let Body::Schedule(s) = &o.body else { return None };
    let table = project.object(s.table?)?;
    let changed = super::changed_since(project, log, table.id).ok()?;
    if changed.is_empty() {
        return None;
    }
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let mut what = Vec::new();
    if changed.blocks > 0 {
        what.push(format!("{} block{} changed", changed.blocks, plural(changed.blocks)));
    }
    what.extend(changed.others.iter().map(|o| format!("{o} changed")));
    if changed.gone > 0 {
        what.push(format!("{} of what it read {} gone", changed.gone, if changed.gone == 1 { "is" } else { "are" }));
    }
    let mut why = Vec::new();
    if !what.is_empty() {
        why.push(format!("{} since it ran", what.join(", ")));
    }
    if !changed.not_run.is_empty() {
        why.push(format!("{} {} run yet", changed.not_run.join(", "), if changed.not_run.len() == 1 { "hasn't" } else { "haven't" }));
    }
    Some(format!("{} is out of date: {}. Run it on the Tables side, then Run again to schedule it as it is.", table.name, why.join("; ")))
}

/// The table a run scheduled (its id) and the revision it read, from one of its tables; none for a run before 0123's SS3.
pub(crate) fn ran_on(attributes: &zd_core::Attributes) -> Option<(String, u32)> {
    let table = match attributes.get(super::schedule::SCHEDULED_TABLE_ATTRIBUTE) {
        Some(zd_core::AttrValue::Text(t)) => t.clone(),
        _ => return None,
    };
    match attributes.get(super::schedule::SCHEDULED_REVISION_ATTRIBUTE) {
        Some(zd_core::AttrValue::Number(x)) if x.is_finite() && *x >= 0.0 => Some((table, *x as u32)),
        _ => None,
    }
}

fn t_name(scheduled: &Option<(String, Arc<Table>)>) -> String {
    scheduled.as_ref().map(|(n, _)| n.clone()).unwrap_or_default()
}

/// What a rates row covers or where a unit may dig, on the scheduled table's solids (decision 0123, SS3): each solid a
/// level, 2 strong (the row keeps it; the unit is a first choice there), 1 pale (the unit may dig it, after another);
/// solids at 0 are left out.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReachView {
    pub ids: Vec<String>,
    pub level: Vec<u8>,
    /// The table's leaves at each level: strong, then pale.
    pub leaves: [usize; 2],
    pub said: String,
}

/// A schedule's setup checked as a run checks it, for what reads the setup without running (the reach, who may dig a
/// block): its table object and table, and what a run would use. Refused while the check doesn't pass, naming why.
pub(crate) fn checked_setup<'a>(held: &SetupCache, project: &'a Project, id: ObjectId) -> Result<CheckedSetup<'a>, String> {
    checked_setup_with(held, project, id, None)
}

/// A schedule, the table it schedules (its object, then the table), and its setup checked.
pub(crate) type CheckedSetup<'a> = (&'a Arc<zd_core::Object>, &'a Arc<zd_core::Object>, Arc<Table>, ReadySetup);

/// A schedule's table (its object, then the table) and its tasks linked by its dependencies.
pub(crate) type CheckedPlan<'a> = (&'a Arc<zd_core::Object>, Arc<Table>, Arc<zd_sched::Plan>);

/// A schedule's tasks linked by its dependencies, with its table: all the release logic reads,
/// so units, rates and paths needn't pass their check yet (0134). Refused where the tasks can't be made or linked, naming
/// why.
pub(crate) fn checked_plan<'a>(held: &SetupCache, project: &'a Project, id: ObjectId) -> Result<CheckedPlan<'a>, String> {
    let (o, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let plan = checked.check.plan.clone().ok_or_else(|| format!("{}'s tasks can't be linked yet: {}", o.name, checked.check.refusal()))?;
    if plan.tasks.is_empty() {
        return Err(format!("{} has no tasks: no leaf of {} holds a quantity above zero in any process's field", o.name, table_object.name));
    }
    Ok((table_object, t, plan))
}

/// A schedule's setup checked with its rates and paths given in place of its own (`(rates, paths)`): what making paths
/// from rates compares the old order with.
pub(crate) fn checked_setup_with<'a>(held: &SetupCache, project: &'a Project, id: ObjectId, instead: Option<(Arc<Table>, Option<Arc<Table>>)>) -> Result<CheckedSetup<'a>, String> {
    let (o, table_object, t, checked) = checked_as_is(held, project, id, instead)?;
    let refusal = checked.check.refusal();
    let ready = ReadySetup::of(checked).ok_or_else(|| format!("{}'s check doesn't pass yet: {refusal}", o.name))?;
    Ok((o, table_object, t, ready))
}

/// The tables a schedule named `name` reads, as they are in the project; refused where one it can't do without isn't there.
pub(super) fn setup_parts(project: &Project, name: &str, s: &Schedule) -> Result<SetupParts, String> {
    let table_named = |pid: Option<ObjectId>| pid.and_then(|id| project.object(id)).and_then(|o| if let Body::Table(t) = &o.body { Some(t.clone()) } else { None });
    let need = |pid: Option<ObjectId>, what: &str| table_named(pid).ok_or_else(|| format!("{name} has no {what} yet"));
    Ok(SetupParts {
        table: need(s.table, "table to schedule")?,
        processes: need(s.processes, "processes table")?,
        rates: need(s.rates, "rates table")?,
        calendars: need(s.calendars, "calendars table")?,
        paths: table_named(s.paths),
        sorts: table_named(s.sorts),
        equipment: table_named(s.equipment),
        downtime: table_named(s.downtime),
        dependencies: table_named(s.dependencies),
        sets: table_named(s.sets),
        names: table_named(s.names),
        groups: table_named(s.groups),
        trucks: table_named(s.trucks),
        cycles: table_named(s.cycles),
        dumps: table_named(s.dumps),
        tips: table_named(s.tips),
        releases: table_named(s.releases),
        roads: table_named(s.roads),
        speeds: table_named(s.speeds),
        truck_limit: s.truck_limit,
        truck_share: share_of(s),
        blend: zd_core::BLEND_PARTS.into_iter().chain(zd_core::COST_PARTS).filter_map(|p| Some((p, table_named(part_of(s, p))?))).collect(),
    })
}

/// A schedule, its table's object, the table, and its setup checked, whether or not it passes.
pub(super) type CheckedAsIs<'a> = (&'a Arc<zd_core::Object>, &'a Arc<zd_core::Object>, Arc<Table>, Arc<Checked>);

pub(super) fn checked_as_is<'a>(held: &SetupCache, project: &'a Project, id: ObjectId, instead: Option<(Arc<Table>, Option<Arc<Table>>)>) -> Result<CheckedAsIs<'a>, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let mut picked = setup_parts(project, &o.name, s)?;
    let t = picked.table.clone();
    let table_object = project.object(s.table.expect("needed")).expect("found");
    if let Some((rates, paths)) = instead {
        (picked.rates, picked.paths) = (rates, paths);
    }
    let checked = held.check(project, table_object, &picked, project).map_err(|e| e.replace("{table}", &table_object.name))?;
    Ok((o, table_object, t, checked))
}

/// Where a rates row reaches (its row number in the rates table, from 1), where a paths row puts its unit (its row in
/// the Paths table, 0130 S5) or where a unit may dig (by name), as the schedule's check reads its setup now. Refused while
/// the check doesn't pass, naming why.
pub fn schedule_reach(held: &SetupCache, project: &Project, id: ObjectId, rates_row: Option<usize>, path_row: Option<usize>, unit: Option<&str>) -> Result<ReachView, String> {
    let (o, table_object, t, ready) = checked_setup(held, project, id)?;
    let (plan, fleet, assign, reach) = (&ready.plan, &ready.fleet, &ready.assign, &ready.reach);

    // Each of the table's leaves (a row a leaf): 0, 1 or 2.
    let mut level = vec![0u8; plan.words.len()];
    let said_of = match (path_row, rates_row, unit) {
        (Some(n), ..) => {
            // 2 where the row's line takes the task for its unit; 1 where its place keeps it but a line above took it.
            let i = reach.rows.iter().position(|x| x.row == n).ok_or_else(|| format!("the paths table has no row {n}"))?;
            let row = &reach.rows[i];
            for (t, task) in plan.tasks.iter().enumerate().filter(|(_, t)| t.process == row.process && reach.keeps(i, t.row)) {
                let here = if reach.holders[t].iter().any(|&(u, s, k)| reach.steps[u][s].from[k] == Some(n)) { 2 } else { 1 };
                for &(leaf, _) in &task.parts {
                    level[leaf] = level[leaf].max(here);
                }
            }
            reach.row_said(n)
        }
        (None, Some(n), _) => {
            let i = fleet.rows.iter().position(|x| x.row == n).ok_or_else(|| format!("the rates table has no row {n}"))?;
            let row = &fleet.rows[i];
            for task in plan.tasks.iter().filter(|t| t.process == row.process && assign.keeps(i, t.row)) {
                for &(leaf, _) in &task.parts {
                    level[leaf] = 2;
                }
            }
            let where_words = if row.where_words.trim().is_empty() { "everywhere".to_string() } else { row.where_words.trim().to_string() };
            format!("rates row {n} ({}, {}, {where_words})", row.who, plan.processes[row.process].name)
        }
        (None, None, Some(name)) => {
            // 2 where no unit has the task on an earlier line than this one; 1 where another has it sooner.
            let u = fleet.units.iter().position(|x| x.name.eq_ignore_ascii_case(name.trim())).ok_or_else(|| format!("{} has no unit {name}", o.name))?;
            for (t, task) in plan.tasks.iter().enumerate() {
                let line_of = |&(v, s, _): &(usize, usize, usize)| (v, reach.steps[v][s].line);
                let lines: Vec<(usize, f64)> = reach.holders[t].iter().map(line_of).collect();
                let Some(&(_, mine)) = lines.iter().find(|(v, _)| *v == u) else { continue };
                let best = lines.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
                let here = if mine <= best { 2 } else { 1 };
                for &(leaf, _) in &task.parts {
                    level[leaf] = level[leaf].max(here);
                }
            }
            fleet.units[u].name.clone()
        }
        (None, None, None) => return Err("name a paths row, a rates row or a unit to show".into()),
    };
    let mut out = reach_on_solids(held, project, table_object, &t, plan, &level);
    let leaves = out.leaves;
    out.said = if unit.is_some() && rates_row.is_none() && path_row.is_none() {
        format!("{said_of}: first choice on {} leaves, after another unit on {}; {} solids shown", leaves[0], leaves[1], out.ids.len())
    } else if path_row.is_some() {
        format!("{said_of}: takes {} leaves, {} more a line above took; {} solids shown", leaves[0], leaves[1], out.ids.len())
    } else {
        format!("{said_of}: {} leaves, {} solids shown", leaves[0], out.ids.len())
    };
    Ok(out)
}

/// The table's solids at each leaf's level (2 strong, 1 pale, 3 ramp ground that stays, 0 not shown), matched to its leaves by their words as the
/// play matches them, and the leaves at each level; the words are the caller's.
pub(super) fn reach_on_solids(held: &SetupCache, project: &Project, table_object: &Arc<Object>, t: &Table, plan: &zd_sched::Plan, level: &[u8]) -> ReachView {
    let leaves = [level.iter().filter(|&&l| l == 2).count(), level.iter().filter(|&&l| l == 1).count()];
    let mut out = ReachView { leaves, ..ReachView::default() };
    for solid in held.solid_leaves(project, table_object, t, plan).iter() {
        if level[solid.leaf] > 0 {
            out.ids.push(solid.id.clone());
            out.level.push(level[solid.leaf]);
        }
    }
    out
}

/// Where a dependencies row holds (decision 0132, P2): its row in the dependencies table, from 1, as the schedule's check
/// reads its setup now. Strong on the leaves whose tasks wait by the rule (held, for a hold; done by blast unit, for the
/// blast unit rule), pale on the leaves they wait for. A rule switched off, or linking nothing, shows nothing and says so.
/// It reads the linked tasks alone, so units, rates and paths needn't pass their check, and a rule in a loop still shows
/// (0134). Refused where the tasks can't be linked, naming why, and for a row the dependencies table hasn't.
pub fn schedule_rule_reach(held: &SetupCache, project: &Project, id: ObjectId, row: usize) -> Result<ReachView, String> {
    use zd_sched::RuleKind;
    let (o, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let looped = checked.check.looped.as_ref().map(|l| &l.plan);
    let plan = checked.check.plan.as_ref().or(looped).ok_or_else(|| format!("{}'s tasks can't be linked yet: {}", o.name, checked.check.refusal()))?;
    let i = plan.rules.iter().position(|r| r.row == Some(row)).ok_or_else(|| format!("{}'s dependencies have no rule on row {row}", o.name))?;
    let rule = &plan.rules[i];
    let named = format!("dependencies row {row} ({})", rule.name);
    let mut level = vec![0u8; plan.words.len()];
    if !rule.on {
        let mut out = reach_on_solids(held, project, table_object, &t, plan, &level);
        out.said = format!("{named} is switched off: it holds nothing back");
        return Ok(out);
    }
    let mut mark = |task: &zd_sched::Task, l: u8| {
        for &(leaf, _) in &task.parts {
            level[leaf] = level[leaf].max(l);
        }
    };
    match rule.kind {
        RuleKind::Hold => {
            for (task, _) in plan.tasks.iter().zip(&plan.held).filter(|(_, h)| h.is_some_and(|(_, r)| r == i)) {
                mark(task, 2);
            }
        }
        RuleKind::BlastUnit => {
            for task in plan.tasks.iter().filter(|x| x.parts.len() > 1 || plan.processes[x.process].by_blast_unit) {
                mark(task, 2);
            }
        }
        // Both places whole: its links are only from the last of one to the first of the other.
        RuleKind::Before | RuleKind::RollingRamp => {
            for tie in plan.ties.iter().filter(|t| t.rule == i) {
                tie.to.iter().for_each(|&t| mark(&plan.tasks[t as usize], 2));
                tie.from.iter().for_each(|&t| mark(&plan.tasks[t as usize], 1));
            }
        }
        _ => {
            for task in &plan.tasks {
                if task.waits_on.iter().any(|w| w.rule == i) {
                    mark(task, 2);
                }
            }
            for task in &plan.tasks {
                for w in task.waits_on.iter().filter(|w| w.rule == i) {
                    mark(&plan.tasks[w.on], 1);
                }
            }
        }
    }
    // Ramp ground with no strip after it to dig past waits for nothing: it stays, and is its own (0142).
    let mut stays = 0;
    if rule.kind == RuleKind::RollingRamp {
        for (r, l) in level.iter_mut().enumerate().filter(|(r, _)| plan.ramps.keeps(*r) && plan.ramps.lines[plan.ramps.line[*r] as usize].rule == i) {
            debug_assert!(plan.ramps.holds(r));
            (*l, stays) = (3, stays + 1);
        }
    }
    let mut out = reach_on_solids(held, project, table_object, &t, plan, &level);
    let [waiting, waited] = out.leaves;
    out.said = match rule.kind {
        _ if waiting == 0 && stays == 0 => format!("{named} links nothing on {}", table_object.name),
        _ if stays > 0 => format!("{named}: {waiting} leaves wait by it, on {waited} more, and {stays} stay with no strip after them; {} solids shown", out.ids.len()),
        RuleKind::Hold => format!("{named}: holds {waiting} leaves back; {} solids shown", out.ids.len()),
        RuleKind::BlastUnit => format!("{named}: {waiting} leaves blasted with others; {} solids shown", out.ids.len()),
        _ => format!("{named}: {waiting} leaves wait by it, on {waited} more; {} solids shown", out.ids.len()),
    };
    Ok(out)
}

/// The scheduled table's solids and the leaf each is, matched by their words as the play matches them; a solid of another
/// case or no leaf of the table left out.
pub(crate) fn table_solids(project: &Project, table_object: &zd_core::Object, t: &Table, of: &[String], words: &[Vec<String>]) -> Vec<(ObjectId, usize)> {
    let levels = zd_core::leaves::levels(t);
    let defaults = zd_core::leaves::level_defaults(t);
    let case = zd_core::leaves::case_of(&table_object.attributes);
    let order: Vec<Option<usize>> = of.iter().map(|l| levels.iter().position(|x| x.eq_ignore_ascii_case(l))).collect();
    let low = |w: &str| w.trim().to_lowercase();
    let at: std::collections::HashMap<Vec<String>, usize> = words.iter().enumerate().map(|(k, words)| (words.iter().map(|w| low(w)).collect(), k)).collect();
    let mut out = Vec::new();
    for solid in project.objects().filter(|o| matches!(o.body, Body::Solid(_))) {
        if zd_core::leaves::case_of(&solid.attributes) != case {
            continue;
        }
        let words = zd_core::leaves::leaf_of(&levels, &defaults, &solid.attributes);
        let key: Vec<String> = order.iter().map(|k| k.map(|k| low(&words[k])).unwrap_or_default()).collect();
        if let Some(&leaf) = at.get(&key) {
            out.push((solid.id, leaf));
        }
    }
    out
}

/// Who may dig a block (decision 0123, SS4; 0130 S5): for each process on the picked solid's leaf, every unit whose path
/// reaches it, by the line it's on, the first choice marked.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DiggerView {
    pub process: String,
    pub unit: String,
    /// The line of its path the task is on.
    pub line: f64,
    /// The paths row that puts it there, from 1; none where the process is open to every unit.
    pub path_row: Option<usize>,
    /// The rates row that gives its rate, from 1.
    pub row: usize,
    pub rate: f64,
    pub first: bool,
    /// Whether the line took it on by hand, or leaves it off by hand, the unit not digging it there (0131).
    pub added: bool,
    pub left_out: bool,
}

/// Who may dig the leaf a solid is, as the schedule's check reads its setup now; none for a solid not in its table.
pub fn schedule_diggers(held: &SetupCache, project: &Project, id: ObjectId, solid: ObjectId) -> Result<Option<Vec<DiggerView>>, String> {
    let (_, _, t, ready) = checked_setup(held, project, id)?;
    let so = project.object(solid).ok_or_else(|| format!("no object {solid}"))?;
    Ok(diggers_of(&ready, &t, so))
}

/// Who may dig a solid's leaf, from a setup checked: for each task on the leaf, every unit whose path reaches it, by the
/// line it's on then the fleet's order, a unit once a process.
pub(crate) fn diggers_of(ready: &zd_sched::Prepared, t: &Table, so: &zd_core::Object) -> Option<Vec<DiggerView>> {
    let (plan, fleet, reach) = (&ready.plan, &ready.fleet, &ready.reach);
    let levels = zd_core::leaves::levels(t);
    let defaults = zd_core::leaves::level_defaults(t);
    let words = zd_core::leaves::leaf_of(&levels, &defaults, &so.attributes);
    let low = |w: &str| w.trim().to_lowercase();
    let key: Vec<String> = plan.levels.iter().map(|l| levels.iter().position(|x| x.eq_ignore_ascii_case(l)).map(|k| low(&words[k])).unwrap_or_default()).collect();
    let leaf = plan.words.iter().position(|w| w.len() == key.len() && w.iter().zip(&key).all(|(x, k)| low(x) == *k))?;
    let mut out: Vec<DiggerView> = Vec::new();
    for (t, task) in plan.tasks.iter().enumerate().filter(|(_, t)| t.row == leaf || t.parts.iter().any(|&(l, _)| l == leaf)) {
        let mut on: Vec<(usize, f64, Option<usize>, zd_sched::Fit)> = reach.holders[t].iter().map(|&(u, s, k)| { let st = &reach.steps[u][s]; (u, st.line, st.from[k], st.fits[k]) }).collect();
        on.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let best = on.first().map(|f| f.1);
        let process = &plan.processes[task.process].name;
        for (u, line, path_row, f) in on {
            if out.iter().any(|d| d.process == *process && d.unit == fleet.units[u].name) {
                continue;
            }
            let added = path_row.and_then(|n| reach.rows.iter().position(|r| r.row == n)).is_some_and(|i| reach.added[i].contains(&task.row));
            out.push(DiggerView { process: process.clone(), unit: fleet.units[u].name.clone(), line, path_row, row: f.row, rate: f.rate, first: Some(line) == best, added, left_out: false });
        }
        // The lines that leave it off by hand, for each unit on them.
        for (_, r) in reach.rows.iter().enumerate().filter(|(i, r)| r.process == task.process && reach.left[*i].contains(&task.row)) {
            for (u, unit) in fleet.units.iter().enumerate().filter(|(_, x)| x.is(&r.who)) {
                let fit = ready.assign.fit(fleet, u, task);
                out.push(DiggerView { process: process.clone(), unit: unit.name.clone(), line: r.line, path_row: Some(r.row), row: fit.map_or(0, |f| f.row), rate: fit.map_or(0.0, |f| f.rate), first: false, added: false, left_out: true });
            }
        }
    }
    Some(out)
}
