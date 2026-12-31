//! Trucks (decision 0136): the fleets a scenario has, how long a truck's cycle takes, and how a fleet is shared among the
//! units it loads under when there aren't enough.
//!
//! Two tables of the scenario's own, and three columns of tables it has:
//!
//! - **Trucks**: `fleet`, `from` (a date; empty from the start), `trucks` (how many from that date on), `calendar` (the
//!   hours a truck works, its availability and use; the only one when empty) and what one carries, `waste` (BCM) and
//!   `coal` (tonnes). A row a change in how many there are; the rest is a fleet's whole life long, said on any of its rows.
//!   Downtime may name a fleet.
//! - **Cycles**: `unit` (or a class), `process`, `where`, `dump`, `from` and `to` (days, both in) and `minutes`: the whole
//!   cycle, load, haul, dump, return and queue; a number, or a number field of the scheduled table for a time a block. An
//!   empty cell fits anything; `dump` is a place in the dumps table (0139), and a row with one fits only what's tipped there. The first row that fits a unit, a task and the day it's started gives the time, as the first rates row
//!   gives a rate.
//! - `truck load` on **Processes**: `waste`, `coal`, or `no` (as empty): what a process loads into trucks.
//! - `truck fleet` on **Equipment**: the fleet a unit loads (the only one when empty), or `none`; and `truck priority`, its
//!   place when there aren't enough: 1 is coal's and 2 waste's, so 0 goes before coal and 3 after waste.
//!
//! With roads and truck speeds (0139, [`crate::roads`]) the cycle to a dump is worked out wherever no row gives one, and the
//! cycles table isn't needed for what's tipped.
//!
//! A unit digging at its rate keeps `rate ÷ load × minutes ÷ 60` trucks busy. While a fleet has fewer hours than its units
//! want, those first in line are served in full and those at the place it runs out at share what's left evenly, each
//! short by the same proportion; the units after them wait. A unit short of trucks digs at its rate for that share of its
//! hours and waits the rest ([`crate::sequence`]).
//!
//! Who's first is the priority, and within one priority the scenario's own choice ([`TruckShare`]): the block needed
//! soonest ([`Haulage::in_line`]), so one steady fleet goes where it holds nothing up; or everyone alike. Needed soonest, a
//! unit may have a fewest number of trucks under `fewest trucks` on **Equipment**: given fewer it stands, and so do they.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDate};
use zd_core::leaves::rows_fitting;
use zd_core::{ColumnValues, FieldRule, Table, TableColumn};

use crate::calendar::{Downtime, Timeline, UnitClock, when};
use crate::deps::Lag;
use crate::dumps::Dumps;
use crate::inputs::{Calendars, Fleet, Process, RateOf, column, maybe_date, numbers, only_calendar, optional, words, words_or_empty};
use crate::paths::Reach;
use crate::periods::TaskSpans;
use crate::climbs::{PitsNow, Up};
use crate::roads::{FACTOR_COLUMN, FIXED_COLUMN, FleetCycle, Hauls, RoadTables};
use crate::sequence::Event;
use crate::setup::Part;
use crate::tasks::{Plan, Task};

/// The columns of a trucks table and a cycles table, in order.
pub const TRUCK_COLUMNS: [&str; 6] = ["fleet", "from", "trucks#", "calendar", "waste#", "coal#"];
/// `dump` too, put in where a time is for waste to one dump (0139).
pub const CYCLE_COLUMNS: [&str; 6] = ["unit", "process", "where", "from", "to", "minutes"];
/// The columns a processes and an equipment table may have for trucks.
pub const LOAD_COLUMN: &str = "truck load";
pub const FLEET_COLUMN: &str = "truck fleet";
pub const PRIORITY_COLUMN: &str = "truck priority";
pub const FEWEST_COLUMN: &str = "fewest trucks";

/// How a fleet is shared among the units of one priority when there aren't enough.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TruckShare {
    /// The block needed soonest first.
    #[default]
    Soonest,
    /// Each short by the same proportion.
    Evenly,
}

impl TruckShare {
    pub const ALL: [TruckShare; 2] = [TruckShare::Soonest, TruckShare::Evenly];

    pub fn word(self) -> &'static str {
        match self {
            TruckShare::Soonest => "soonest",
            TruckShare::Evenly => "evenly",
        }
    }

    pub fn from_word(word: &str) -> Option<TruckShare> {
        TruckShare::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(word.trim()))
    }
}

/// What a process loads into trucks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Waste,
    Coal,
}

impl Load {
    /// Its place in the order trucks go in, where its unit has none of its own.
    fn priority(self) -> f64 {
        match self {
            Load::Coal => 1.0,
            Load::Waste => 2.0,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Load::Waste => "waste",
            Load::Coal => "coal",
        }
    }

    /// Whether a quantity in `unit` can't be what a load of this is given in, in words.
    fn clash(self, unit: &str) -> Option<&'static str> {
        let u = unit.trim().to_lowercase();
        let tonnes = matches!(u.as_str(), "t" | "tonne" | "tonnes");
        let thousands = matches!(u.as_str(), "kt" | "mt" | "kbcm" | "mbcm" | "mm3" | "mm³" | "ml");
        let volume = matches!(u.as_str(), "m3" | "m³" | "bcm" | "lcm");
        match self {
            Load::Waste if tonnes || thousands => Some("a load of waste is in BCM"),
            Load::Coal if volume || thousands => Some("a load of coal is in tonnes"),
            _ => None,
        }
    }
}

/// A fleet of trucks.
#[derive(Debug, Clone, PartialEq)]
pub struct TruckFleet {
    pub name: String,
    /// What a truck carries: BCM of waste, tonnes of coal.
    pub waste: Option<f64>,
    pub coal: Option<f64>,
    /// The whole fleet's operating hours, as many trucks as there are each day.
    pub clock: UnitClock,
    /// One truck's.
    pub one: UnitClock,
}

impl TruckFleet {
    fn carries(&self, load: Load) -> Option<f64> {
        match load {
            Load::Waste => self.waste,
            Load::Coal => self.coal,
        }
    }
}

/// A row of the cycles table.
#[derive(Debug, Clone, PartialEq)]
struct CycleRow {
    /// Its row in the table, from 1.
    row: usize,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    minutes: RateOf,
    /// The scheduled table's rows its `where` keeps, and its field's minutes on each.
    keeps: Vec<bool>,
    field: Option<Vec<Option<f64>>>,
    /// The dump blocks it's for; none and it's for anywhere.
    dump: Option<Vec<bool>>,
}

impl CycleRow {
    fn on(&self, day: NaiveDate) -> bool {
        self.from.is_none_or(|d| day >= d) && self.to.is_none_or(|d| day <= d)
    }

    /// Whether it fits a task's leaf tipped at a dump block, if it's tipped at one.
    fn fits(&self, leaf: usize, to: Option<usize>) -> bool {
        self.keeps[leaf] && self.dump.as_ref().is_none_or(|d| to.is_some_and(|b| d[b]))
    }

    fn minutes(&self, leaf: usize) -> Option<f64> {
        let m = match &self.minutes {
            RateOf::Hourly(x) => Some(*x),
            RateOf::Field(_) => self.field.as_ref().and_then(|v| v[leaf]),
        };
        m.filter(|x| x.is_finite() && *x > 0.0)
    }
}

/// Which fleet a unit loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Uses {
    Fleet(usize),
    /// None: its loads aren't trucked.
    None,
    /// There are several and it names none.
    Unsaid,
}

/// The trucks a unit wants on a task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Haul {
    pub fleet: usize,
    /// Its unit's priority, and its place in line, first served 0: the priority's among [`Haulage::places`], or in a run
    /// that goes by what's needed soonest its own.
    pub priority: f64,
    pub place: usize,
    /// How long the whole cycle takes and the cycles row that said so, from 1; none where it's worked out from the roads.
    pub minutes: f64,
    pub row: Option<usize>,
    /// The trucks it keeps busy while it digs at its rate.
    pub trucks: f64,
    /// The smallest share of them its unit is worth running with; 0 for any.
    pub least: f64,
}

/// Tasks of a process with no cycle time from a day on, and the units that may dig them.
#[derive(Debug, Clone, PartialEq)]
pub struct NoTime {
    pub process: usize,
    /// The first day a unit would have none.
    pub from: NaiveDate,
    pub tasks: Vec<usize>,
    pub units: Vec<usize>,
}

/// The blocks a cycles row gives a time to on some day of the schedule, and the shortest and longest of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowFits {
    /// Its row in the table, from 1.
    pub row: usize,
    pub blocks: usize,
    pub minutes: Option<(f64, f64)>,
}

/// What a unit loads of a process over every task on its path, at the cycle times of the schedule's first day: its loads an
/// hour × the average cycle ÷ 60 is the trucks that keep it busy.
#[derive(Debug, Clone, PartialEq)]
pub struct Loading {
    pub unit: usize,
    pub process: usize,
    pub load: Load,
    /// None where there are several and it names none.
    pub fleet: Option<usize>,
    pub priority: f64,
    /// What it digs an operating hour, its quantity over its hours.
    pub rate: f64,
    /// Its loads an operating hour; none where its fleet doesn't say what a truck carries.
    pub loads: Option<f64>,
    /// Its average cycle, a load at a time; none where any block has none.
    pub minutes: Option<f64>,
}

impl Loading {
    pub fn trucks(&self) -> Option<f64> {
        Some(self.loads? * self.minutes? / 60.0)
    }
}

/// The tables the trucks are read from.
#[derive(Debug, Clone, Copy)]
pub struct TruckTables<'a> {
    pub trucks: &'a Table,
    /// None only with roads.
    pub cycles: Option<&'a Table>,
    pub processes: &'a Table,
    pub equipment: Option<&'a Table>,
    /// The dumps its loads go to (0139), for the cycles that say which.
    pub dumps: Option<&'a Table>,
    pub share: TruckShare,
    /// What the cycles no row gives are worked out from, and those worked out before, if any.
    pub roads: Option<RoadTables<'a>>,
    pub kept: Option<&'a Hauls>,
}

/// A scenario's trucks worked out against its table, its tasks and its units.
#[derive(Debug, Clone)]
pub struct Haulage {
    pub fleets: Vec<TruckFleet>,
    /// Every place in line there is, first served first.
    pub places: Vec<f64>,
    /// How those of one priority share.
    pub share: TruckShare,
    /// What each process loads.
    loads: Vec<Option<Load>>,
    uses: Vec<Uses>,
    /// Each unit's own place in line, if it has one.
    own: Vec<Option<f64>>,
    /// The fewest trucks each unit is worth running with, if it says.
    fewest: Vec<Option<f64>>,
    rows: Vec<CycleRow>,
    /// For each unit and process, the cycles rows that name them, in the table's order.
    rows_of: Vec<Vec<Vec<usize>>>,
    /// The cycles worked out from the roads.
    pub hauls: Option<Hauls>,
    to: Destinations,
    line: Timeline,
}

/// Where the tasks' loads may go, as far as their cycle times can tell: a dump block for each lot of them the same cycles
/// rows are for.
#[derive(Debug, Clone, Default)]
struct Destinations {
    /// Those of each run of lines of where waste goes, the first line's before the rest, and how many are its.
    sets: Vec<(Vec<Option<usize>>, usize)>,
    /// Each task's; empty where nothing goes to a dump.
    of: Vec<u32>,
    /// With roads, for each set its first line's dump blocks, by the lot each is in: the block that stands for it, and those.
    first: Vec<Vec<(usize, Vec<u32>)>>,
    /// The tasks tipped that have a time to nowhere they may go on any day, and the dump blocks some line may use that no
    /// road comes to and no row gives a time to.
    unreached: (Vec<usize>, Vec<usize>),
}

impl Destinations {
    /// Every one of a task's, and how many are its first line's.
    fn of(&self, task: usize) -> (&[Option<usize>], usize) {
        self.of.get(task).map_or((&[None], 1), |&s| (&self.sets[s as usize].0, self.sets[s as usize].1))
    }
}

/// The fleets' rows before their clocks are made.
struct FleetRows {
    name: String,
    calendar: String,
    waste: Option<f64>,
    coal: Option<f64>,
    cycle: FleetCycle,
    /// How many from a day on, with the row that says so; no day is from the start.
    counts: Vec<(Option<NaiveDate>, f64, usize)>,
}

fn fleet_rows(table: &Table, calendars: &Calendars) -> Result<Vec<FleetRows>, String> {
    let names = words(column(table, "trucks", "fleet")?);
    let trucks_words = words(column(table, "trucks", "trucks")?);
    let trucks = numbers(column(table, "trucks", "trucks")?);
    let from = words_or_empty(table, "from");
    let calendar = words_or_empty(table, "calendar");
    let loads = |name: &str| -> Result<Vec<Option<f64>>, String> {
        let Some(c) = optional(table, name) else { return Ok(vec![None; table.rows()]) };
        numbers(c)
            .into_iter()
            .zip(words(c))
            .enumerate()
            .map(|(r, (x, w))| match x {
                Some(x) if x.is_finite() && x > 0.0 => Ok(Some(x)),
                None if w.is_empty() => Ok(None),
                _ => Err(format!("trucks row {}: {name} is {w:?}, what a truck carries, above zero", r + 1)),
            })
            .collect()
    };
    let (waste, coal) = (loads("waste")?, loads("coal")?);
    let given = |name: &str, says: &str, right: fn(f64) -> bool| -> Result<Vec<Option<f64>>, String> {
        let Some(c) = optional(table, name) else { return Ok(vec![None; table.rows()]) };
        let cell = |(r, (x, w)): (usize, (Option<f64>, String))| match x {
            None if w.is_empty() => Ok(None),
            Some(x) if x.is_finite() && right(x) => Ok(Some(x)),
            _ => Err(format!("trucks row {}: {name} is {w:?}, {says}", r + 1)),
        };
        numbers(c).into_iter().zip(words(c)).enumerate().map(cell).collect()
    };
    let fixed = given(FIXED_COLUMN, "the minutes to load, spot, tip and queue, 0 or more", |x| x >= 0.0)?;
    let factor = given(FACTOR_COLUMN, "what sets a cycle to the site's, such as 0.85: above 0 and up to 2", |x| x > 0.0 && x <= 2.0)?;
    let mut out: Vec<FleetRows> = Vec::new();
    for r in 0..table.rows() {
        let what = format!("trucks row {}", r + 1);
        let name = &names[r];
        if name.is_empty() {
            return Err(format!("{what} has no fleet"));
        }
        if name.eq_ignore_ascii_case("none") {
            return Err(format!("{what}: a fleet can't be called none, which says a unit has no trucks"));
        }
        let count = trucks[r].filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| format!("{what}: trucks is {:?}, how many there are, 0 or more", trucks_words[r]))?;
        let day = maybe_date(&from[r], &what)?;
        let at = out.iter().position(|f| f.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| {
            out.push(FleetRows { name: name.clone(), calendar: String::new(), waste: None, coal: None, cycle: FleetCycle::default(), counts: Vec::new() });
            out.len() - 1
        });
        let f = &mut out[at];
        if let Some((_, _, first)) = f.counts.iter().find(|c| c.0 == day) {
            let when = day.map_or("the start".to_string(), |d| d.to_string());
            return Err(format!("the fleet {} says how many from {when} twice, rows {first} and {}", f.name, r + 1));
        }
        f.counts.push((day, count, r + 1));
        // What a fleet is doesn't change with how many there are.
        if !calendar[r].is_empty() {
            if !f.calendar.is_empty() && !f.calendar.eq_ignore_ascii_case(&calendar[r]) {
                return Err(format!("{what}: the fleet {} is on the calendar {} above. Trucks on another are another fleet", f.name, f.calendar));
            }
            f.calendar = calendar[r].clone();
        }
        for (load, given, held) in [("waste", waste[r], &mut f.waste), ("coal", coal[r], &mut f.coal)] {
            match (*held, given) {
                (Some(a), Some(b)) if a != b => return Err(format!("{what}: a truck of {} carries {a} of {load} above. Trucks that carry {b} are another fleet", f.name)),
                (None, Some(_)) => *held = given,
                _ => {}
            }
        }
        f.cycle.waste = f.waste.is_some();
        for (name, given, held) in [(FIXED_COLUMN, fixed[r], &mut f.cycle.fixed), (FACTOR_COLUMN, factor[r], &mut f.cycle.factor)] {
            match (*held, given) {
                (Some(a), Some(b)) if a != b => return Err(format!("{what}: {name} of {} is {a} above and {b} here, and it's the same whole life long", f.name)),
                (None, Some(_)) => *held = given,
                _ => {}
            }
        }
    }
    if out.is_empty() {
        return Err("the trucks table has no rows".into());
    }
    for f in &mut out {
        f.calendar = only_calendar(&f.calendar, calendars).map_err(|e| format!("the fleet {}: {e}", f.name))?;
        f.counts.sort_by_key(|c| c.0);
    }
    Ok(out)
}

/// The names of the fleets a trucks table gives, for downtime rows that name one.
pub fn fleet_names(table: &Table) -> Vec<String> {
    words_or_empty(table, "fleet").into_iter().filter(|w| !w.is_empty()).collect()
}

/// Which of the processes worked say they load coal.
pub(crate) fn coal_loaders(table: &Table, plan: &Plan) -> Vec<bool> {
    let names = words_or_empty(table, "process");
    let loads = words_or_empty(table, LOAD_COLUMN);
    plan.processes.iter().map(|p| names.iter().position(|n| n.eq_ignore_ascii_case(&p.name)).is_some_and(|r| loads[r].trim().eq_ignore_ascii_case("coal"))).collect()
}

/// What each of the processes worked loads, by the processes table's `truck load`.
fn loads_from_table(table: &Table, plan: &Plan) -> Result<Vec<Option<Load>>, String> {
    let names = words_or_empty(table, "process");
    let loads = words_or_empty(table, LOAD_COLUMN);
    plan.processes
        .iter()
        .enumerate()
        .map(|(p, process)| {
            let word = names.iter().position(|n| n.eq_ignore_ascii_case(&process.name)).map_or("", |r| loads[r].as_str());
            let load = match word.trim().to_ascii_lowercase().as_str() {
                "" | "no" | "none" => return Ok(None),
                "waste" => Load::Waste,
                "coal" => Load::Coal,
                w => return Err(format!("the process {}: {LOAD_COLUMN} is {w:?}, waste, coal or no", process.name)),
            };
            match load.clash(&plan.units[p]) {
                Some(why) => Err(format!("the process {} loads {} into trucks, but its field {} is in {}, and {why}", process.name, load.word(), process.field, plan.units[p])),
                None => Ok(Some(load)),
            }
        })
        .collect()
}

/// The cycles table read against the scheduled table, with who and what each row is for (a unit or class, a process).
type Named = (String, Option<usize>);

fn cycle_rows(table: &Table, scheduled: &Table, dumps: Option<&Table>, processes: &[Process], off: &[String], fleet: &Fleet) -> Result<Vec<(Named, CycleRow)>, String> {
    let minutes = column(table, "cycles", "minutes")?;
    let (minutes_words, minutes) = (words(minutes), numbers(minutes));
    let [who, procs, wheres, to_dump, from, to] = ["unit", "process", "where", "dump", "from", "to"].map(|n| words_or_empty(table, n));
    let find = |name: &str| scheduled.column(name).or_else(|| scheduled.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)));
    let mut out = Vec::new();
    for r in 0..table.rows() {
        let what = format!("cycles row {}", r + 1);
        if !procs[r].is_empty() && off.iter().any(|o| o.eq_ignore_ascii_case(&procs[r])) {
            continue;
        }
        let process = match procs[r].as_str() {
            "" => None,
            w => Some(processes.iter().position(|p| p.name.eq_ignore_ascii_case(w)).ok_or_else(|| format!("{what}: {w:?} isn't a process"))?),
        };
        if !who[r].is_empty() && !fleet.units.iter().any(|u| u.is(&who[r])) {
            return Err(format!("{what}: {} is no unit or class of the equipment", who[r]));
        }
        let when: BTreeMap<String, String> = zd_core::filter_from_words(&wheres[r]).map_err(|e| format!("{what}: where {e}"))?;
        if let Some(key) = when.keys().find(|k| !k.eq_ignore_ascii_case("range") && find(k).is_none()) {
            return Err(format!("{what}: where names {key}, which the table hasn't"));
        }
        let dump = match (to_dump[r].as_str(), dumps) {
            ("", _) => None,
            (w, None) => return Err(format!("{what}: it's for the dump {w}, and the scenario has no dumps")),
            (w, Some(dumps)) => {
                let filter = zd_core::filter_from_words(w).map_err(|e| format!("{what}: dump {e}"))?;
                let mut kept = vec![false; dumps.rows()];
                crate::dumps::fitting(dumps, &filter, &format!("{what}: dump"))?.into_iter().for_each(|b| kept[b] = true);
                Some(kept)
            }
        };
        let (from, to) = (maybe_date(&from[r], &what)?, maybe_date(&to[r], &what)?);
        if let (Some(a), Some(b)) = (from, to)
            && b < a
        {
            return Err(format!("{what}: {b} is before {a}"));
        }
        let (minutes, field) = match minutes[r] {
            Some(x) if x.is_finite() && x > 0.0 => (RateOf::Hourly(x), None),
            Some(x) => return Err(format!("{what}: a cycle of {x} minutes, which must be above zero")),
            None if minutes_words[r].is_empty() => return Err(format!("{what}: no minutes")),
            None => match crate::moved::column_moved(scheduled, &minutes_words[r]).map(|(c, m)| (&c.values, m)) {
                Some((ColumnValues::Number(v), m)) => (RateOf::Field(minutes_words[r].clone()), Some(v.iter().map(|x| x.map(|x| m.of(x))).collect())),
                Some((ColumnValues::Text(_), _)) => return Err(format!("{what}: the field {} holds words, not minutes", minutes_words[r])),
                None => return Err(format!("{what}: minutes is {}, which isn't a number or a field of the table", minutes_words[r])),
            },
        };
        let mut keeps = vec![false; scheduled.rows()];
        for i in rows_fitting(scheduled, &when) {
            keeps[i] = true;
        }
        out.push(((who[r].clone(), process), CycleRow { row: r + 1, from, to, minutes, keeps, field, dump }));
    }
    Ok(out)
}

impl Haulage {
    /// The trucks of a scenario, read against its scheduled table (its groupings on it), its tasks and its units, on
    /// clocks from its first day.
    #[allow(clippy::too_many_arguments)]
    pub fn read(t: TruckTables<'_>, scheduled: &Table, plan: &Plan, off: &[String], fleet: &Fleet, calendars: &Calendars, downtime: &[Downtime], start: NaiveDate) -> Result<Haulage, (Part, String)> {
        let rows = fleet_rows(t.trucks, calendars).map_err(|e| (Part::Trucks, e))?;
        let cycles: Vec<(String, FleetCycle)> = rows.iter().map(|f| (f.name.clone(), f.cycle)).collect();
        let fleets: Vec<TruckFleet> = rows
            .into_iter()
            .map(|f| {
                let calendar = calendars.named(&f.calendar).expect("read with its calendar");
                let own: Vec<&Downtime> = downtime.iter().filter(|d| d.who.eq_ignore_ascii_case(&f.calendar) || d.who.eq_ignore_ascii_case(&f.name)).collect();
                let counts: Vec<(NaiveDate, f64)> = f.counts.iter().map(|c| (c.0.unwrap_or(NaiveDate::MIN), c.1)).collect();
                TruckFleet { name: f.name, waste: f.waste, coal: f.coal, clock: UnitClock::counted(start, calendar, &own, &counts), one: UnitClock::new(start, calendar, &own, None, None, 1.0) }
            })
            .collect();
        let loads = loads_from_table(t.processes, plan).map_err(|e| (Part::Processes, e))?;

        // Which fleet each unit loads, and its own place in line.
        let empty = Table::default();
        let equipment = t.equipment.unwrap_or(&empty);
        let names = words_or_empty(equipment, "unit");
        let named = words_or_empty(equipment, FLEET_COLUMN);
        let priority_words = words_or_empty(equipment, PRIORITY_COLUMN);
        let priority = optional(equipment, PRIORITY_COLUMN).map(numbers).unwrap_or_else(|| vec![None; equipment.rows()]);
        let fewest_words = words_or_empty(equipment, FEWEST_COLUMN);
        let fewest_given = optional(equipment, FEWEST_COLUMN).map(numbers).unwrap_or_else(|| vec![None; equipment.rows()]);
        let (mut uses, mut own, mut fewest) = (Vec::new(), Vec::new(), Vec::new());
        for u in &fleet.units {
            let row = names.iter().position(|n| n.eq_ignore_ascii_case(&u.name));
            let word = row.map_or("", |r| named[r].trim());
            uses.push(match word {
                "" if fleets.len() == 1 => Uses::Fleet(0),
                "" => Uses::Unsaid,
                w if w.eq_ignore_ascii_case("none") || w.eq_ignore_ascii_case("no") => Uses::None,
                w => Uses::Fleet(fleets.iter().position(|f| f.name.eq_ignore_ascii_case(w)).ok_or_else(|| (Part::Equipment, format!("{}: its {FLEET_COLUMN} {w} isn't in the trucks", u.name)))?),
            });
            own.push(match row.map(|r| (priority[r], priority_words[r].as_str())) {
                Some((Some(x), _)) if x.is_finite() => Some(x),
                None | Some((None, "")) => None,
                Some((_, w)) => return Err((Part::Equipment, format!("{}: its {PRIORITY_COLUMN} is {w:?}, a number: 1 is coal's, 2 waste's", u.name))),
            });
            fewest.push(match row.map(|r| (fewest_given[r], fewest_words[r].as_str())) {
                Some((Some(x), _)) if x.is_finite() && x >= 0.0 => Some(x).filter(|x| *x > 0.0),
                None | Some((None, "")) => None,
                Some((_, w)) => return Err((Part::Equipment, format!("{}: its {FEWEST_COLUMN} is {w:?}, the fewest it's worth running with, 0 or more", u.name))),
            });
        }
        let mut places: Vec<f64> = own.iter().flatten().copied().chain([Load::Coal.priority(), Load::Waste.priority()]).collect();
        places.sort_by(f64::total_cmp);
        places.dedup();

        let hauls = t.roads.map(|r| Hauls::read(r, &cycles, start, t.kept).map(|h| h.up_ramps(plan))).transpose()?;
        let read = t.cycles.map_or(Ok(Vec::new()), |c| cycle_rows(c, scheduled, t.dumps, &plan.processes, off, fleet)).map_err(|e| (Part::Cycles, e))?;
        if read.is_empty() && hauls.is_none() {
            return Err((Part::Cycles, "the cycles table has no rows for the processes worked".into()));
        }
        let fits = |u: usize, p: usize, (who, process): &Named| (who.is_empty() || fleet.units[u].is(who)) && process.is_none_or(|x| x == p);
        let rows_of = (0..fleet.units.len()).map(|u| (0..plan.processes.len()).map(|p| (0..read.len()).filter(|&i| fits(u, p, &read[i].0)).collect()).collect()).collect();
        Ok(Haulage { fleets, places, share: t.share, loads, uses, own, fewest, rows: read.into_iter().map(|r| r.1).collect(), rows_of, hauls, to: Destinations::default(), line: Timeline { start } })
    }

    /// The same with where each task's loads may go, so its cycle times are looked for there.
    pub fn tipping(mut self, dumps: &Dumps, plan: &Plan) -> Haulage {
        // The dump blocks the same rows are for are one as far as a cycle time goes: the first of them stands for them.
        let mut first: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        let like: Vec<usize> = (0..dumps.words.len())
            .map(|b| {
                let rows = self.rows.iter().enumerate().filter(|(_, r)| r.dump.as_ref().is_some_and(|d| d[b])).map(|(i, _)| i).collect();
                *first.entry(rows).or_insert(b)
            })
            .collect();
        let of_line: Vec<BTreeSet<usize>> = dumps.line_blocks().iter().map(|blocks| blocks.iter().map(|&b| like[b as usize]).collect()).collect();
        let mut sets: BTreeMap<&[u32], u32> = BTreeMap::new();
        let mut to = Destinations::default();
        for t in 0..plan.tasks.len() {
            let lines = dumps.lines(t);
            let set = *sets.entry(lines).or_insert_with(|| {
                let mut all: Vec<Option<usize>> = Vec::new();
                let mut near = 0;
                for (n, l) in lines.iter().enumerate() {
                    all.extend(of_line[*l as usize].iter().map(|b| Some(*b)).filter(|b| !all.contains(b)).collect::<Vec<_>>());
                    if n == 0 {
                        near = all.len();
                    }
                }
                if self.hauls.is_some() {
                    let mut lots: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
                    for &b in lines.first().map_or(&[][..], |l| &dumps.line_blocks()[*l as usize]) {
                        lots.entry(like[b as usize]).or_default().push(b);
                    }
                    to.first.push(lots.into_iter().collect());
                }
                to.sets.push(if all.is_empty() { (vec![None], 1) } else { (all, near) });
                to.sets.len() as u32 - 1
            });
            to.of.push(set);
        }
        self.to = to;
        self.to.unreached = self.unreached(dumps, plan);
        self
    }

    /// What no road and no cycles row takes a load to or from ([`Destinations::unreached`]).
    fn unreached(&self, dumps: &Dumps, plan: &Plan) -> (Vec<usize>, Vec<usize>) {
        let Some(hauls) = &self.hauls else { return Default::default() };
        let typed = |t: usize| self.rows_of.iter().any(|of| of[plan.tasks[t].process].iter().any(|&i| self.to.of(t).0.iter().any(|b| self.rows[i].fits(plan.tasks[t].row, *b))));
        let mut by: BTreeMap<&[u32], Vec<usize>> = BTreeMap::new();
        for t in (0..plan.tasks.len()).filter(|&t| dumps.tipped(t) && self.loads[plan.tasks[t].process].is_some() && !typed(t)) {
            by.entry(dumps.lines(t)).or_default().push(t);
        }
        let mut tasks = Vec::new();
        for (lines, of) in by {
            let to: BTreeSet<u32> = lines.iter().flat_map(|&l| dumps.line_blocks()[l as usize].iter().copied()).collect();
            let rows: Vec<usize> = of.iter().map(|&t| plan.tasks[t].row).collect();
            let reached = hauls.reached(&rows, &to.into_iter().collect::<Vec<_>>());
            tasks.extend(of.into_iter().zip(reached).filter(|x| !x.1).map(|x| x.0));
        }
        tasks.sort_unstable();
        let used: BTreeSet<u32> = dumps.line_blocks().iter().flatten().copied().collect();
        (tasks, used.into_iter().map(|b| b as usize).filter(|&b| !self.has_way(b)).collect())
    }

    /// Whether some road comes to a dump block, or some cycles row gives a time to it, on some day; so with no roads, always.
    pub(crate) fn has_way(&self, dump: usize) -> bool {
        self.hauls.as_ref().is_none_or(|h| h.meets_dump(dump)) || self.rows.iter().any(|r| r.dump.as_ref().is_none_or(|d| d[dump]))
    }

    /// Whether a unit's cycles to a dump are worked out from the roads where no row gives one.
    fn works(&self, unit: usize) -> bool {
        matches!(self.uses[unit], Uses::Fleet(f) if self.hauls.as_ref().is_some_and(|h| h.works(f)))
    }

    /// The clock hours what a load may use changes with the roads or the cycles table; none with no roads, where a dump
    /// needs no time to be used.
    pub(crate) fn changes(&self) -> Vec<f64> {
        let Some(h) = &self.hauls else { return Vec::new() };
        h.changes().chain(self.rows.iter().flat_map(|r| [r.from, r.to.map(|d| d + Duration::days(1))]).flatten()).map(|d| self.line.hours_at(d)).filter(|h| *h > 0.0).collect()
    }

    /// Whether a unit can't take a task to a dump block now for want of a road: only where its cycles are worked out.
    pub(crate) fn no_road(&self, unit: usize, task: &Task, at: f64, to: usize, up: Option<&Up>) -> bool {
        self.needs_road(unit, task) && self.minutes_to(unit, task, at, to, up).is_none()
    }

    /// The pits with a rolling ramp before anything is dug, for the ways up out of them; none with no ramp or no roads.
    pub(crate) fn pits<'a>(&'a self, plan: &'a Plan) -> Option<PitsNow<'a>> {
        self.hauls.as_ref()?.pits(plan)
    }

    /// The same for a run already made, from when it finished each task, to be taken on to a moment of it.
    pub fn pits_of_run<'a>(&'a self, plan: &'a Plan, finished: &[Option<f64>]) -> Option<PitsNow<'a>> {
        self.hauls.as_ref()?.pits_of_run(plan, finished)
    }

    /// The ways up out of the pit for a unit's loads of a task, as the pit stands; none out of one with no ramp.
    pub fn up(&self, unit: usize, task: &Task, pits: Option<&PitsNow<'_>>) -> Option<Up> {
        let Uses::Fleet(fleet) = self.uses[unit] else { return None };
        self.loads[task.process]?;
        self.hauls.as_ref()?.up(fleet, task.row, pits?)
    }

    /// Whether a unit on a task can only use dumps there's a time to.
    pub(crate) fn needs_road(&self, unit: usize, task: &Task) -> bool {
        self.loads[task.process].is_some() && self.works(unit)
    }

    /// Whether a cycle time may depend on the dump.
    pub(crate) fn by_dump(&self) -> bool {
        self.hauls.is_some() || self.rows.iter().any(|r| r.dump.is_some())
    }

    /// How long a cycle takes for a unit on a task started at clock hour `at`, tipping at a dump block, with the ways `up`
    /// out of its pit then ([`Haulage::up`]).
    pub fn minutes_to(&self, unit: usize, task: &Task, at: f64, to: usize, up: Option<&Up>) -> Option<f64> {
        self.minutes_from(unit, task, at, up)(to)
    }

    /// As [`Haulage::minutes_to`], to be asked of many dump blocks: what doesn't hang on the dump is found once.
    pub(crate) fn minutes_from<'a>(&'a self, unit: usize, task: &'a Task, at: f64, up: Option<&'a Up>) -> impl Fn(usize) -> Option<f64> + 'a {
        let day = self.line.at(at).date();
        let fleet = if let (Uses::Fleet(f), Some(_)) = (self.uses[unit], self.loads[task.process]) { Some(f) } else { None };
        let roads = fleet.and_then(|f| self.hauls.as_ref()?.from(f, day, task.row, up));
        move |to| {
            fleet?;
            let typed = self.row_for(unit, task, day, Some(to)).and_then(|r| r.minutes(task.row));
            typed.or_else(|| roads.as_ref()?(to))
        }
    }

    /// How long a cycle takes for a unit on a task started on a day, tipped at a dump block if it's tipped at one, and the
    /// cycles row that says so; none for one worked out from the roads.
    fn time(&self, unit: usize, task: &Task, day: NaiveDate, to: Option<usize>, up: Option<&Up>) -> Option<(f64, Option<usize>)> {
        let typed = self.row_for(unit, task, day, to).and_then(|r| Some((r.minutes(task.row)?, Some(r.row))));
        typed.or_else(|| {
            let Uses::Fleet(fleet) = self.uses[unit] else { return None };
            Some((self.hauls.as_ref()?.minutes(fleet, day, task.row, to?, up)?, None))
        })
    }

    /// These trucks with one fleet a steady number from start to finish, whatever its rows say.
    pub(crate) fn steady(&self, fleet: usize, trucks: usize) -> Haulage {
        let mut h = self.clone();
        h.fleets[fleet].clock = h.fleets[fleet].one.times(trucks as f64);
        h
    }

    /// Whether any process loads trucks.
    pub fn any(&self) -> bool {
        self.loads.iter().any(Option::is_some)
    }

    /// Whether a process loads coal into trucks.
    pub fn loads_coal(&self, process: usize) -> bool {
        self.loads[process] == Some(Load::Coal)
    }

    /// Whether a unit on a process loads trucks.
    pub fn loads(&self, unit: usize, process: usize) -> bool {
        self.loads[process].is_some() && self.uses[unit] != Uses::None
    }

    /// Where a unit's fleet has no trucks on site at clock hour `at`, when it next has: a unit starts nothing on trucks till
    /// then. On a day they're only rostered off it waits at the face instead.
    pub fn none_till(&self, unit: usize, process: usize, at: f64) -> Option<f64> {
        let Uses::Fleet(f) = self.uses[unit] else { return None };
        self.loads[process]?;
        let f = &self.fleets[f];
        if f.clock.an_hour_at(at) > 0.0 || f.one.an_hour_at(at) == 0.0 { None } else { f.clock.next_working(at) }
    }

    /// The first cycles row that fits a unit on a task started on a day and tipped at a dump block, if it's tipped at one.
    fn row_for(&self, unit: usize, task: &Task, day: NaiveDate, to: Option<usize>) -> Option<&CycleRow> {
        self.rows_of[unit][task.process].iter().map(|&i| &self.rows[i]).find(|r| r.fits(task.row, to) && r.on(day))
    }

    /// The row that fits a unit on a task from the schedule's first day, then from each day that may change it: one a row
    /// that keeps the task starts on, or the day after it ends.
    fn rows_by_day<'a>(&'a self, unit: usize, task: &'a Task, to: Option<usize>) -> impl Iterator<Item = (NaiveDate, Option<&'a CycleRow>)> {
        let mine = move || self.rows_of[unit][task.process].iter().map(|&i| &self.rows[i]).filter(move |r| r.fits(task.row, to));
        let next = move |day: &NaiveDate| mine().flat_map(|r| [r.from, r.to.map(|d| d + Duration::days(1))]).flatten().filter(|d| d > day).min();
        std::iter::successors(Some(self.line.start), next).map(move |day| (day, self.row_for(unit, task, day, to)))
    }

    /// The trucks a unit wants on a task it starts at clock hour `at`, digging at `rate` an operating hour, tipped at a dump
    /// block if it's tipped at one. None where it
    /// loads none, or nothing says how long the cycle takes ([`Haulage::missing`] refuses a limited run for that).
    pub fn haul(&self, unit: usize, task: &Task, at: f64, rate: f64, to: Option<usize>, up: Option<&Up>) -> Option<Haul> {
        let load = self.loads[task.process]?;
        let Uses::Fleet(fleet) = self.uses[unit] else { return None };
        let carries = self.fleets[fleet].carries(load)?;
        let (minutes, row) = self.time(unit, task, self.line.at(at).date(), to, up)?;
        let rank = self.own[unit].unwrap_or(load.priority());
        let place = self.places.iter().position(|p| *p == rank).expect("every place is listed");
        let trucks = rate / carries * minutes / 60.0;
        // A block that wants fewer than its unit's fewest is worth digging with all it wants.
        let least = self.fewest[unit].filter(|_| self.share == TruckShare::Soonest).map_or(0.0, |f| (f / trucks).min(1.0));
        Some(Haul { fleet, priority: rank, place, minutes, row, trucks, least })
    }

    /// When each task is needed by, and the line that puts them in, from a run with no limit (`free`, in the order it
    /// placed them).
    ///
    /// Waste loaded into trucks is needed by the time what waits for it starts in that run: the dragline or the coal behind
    /// it when they started, more trucked waste as late as it could start and still be done when it's needed itself; what
    /// nothing waits for, by the end of the run. Everything else is needed when that run did it. So nothing is needed before
    /// that run had it done.
    pub fn in_line(&self, plan: &Plan, free: &[Event], clocks: &[UnitClock]) -> InLine {
        struct Dug {
            task: usize,
            unit: usize,
            start: f64,
            finish: f64,
            worked: f64,
        }
        // A task dug in pieces, one a dump block, is one here: from its first piece to its last.
        let mut event = vec![usize::MAX; plan.tasks.len()];
        let mut whole: Vec<Dug> = Vec::with_capacity(free.len());
        for e in free {
            match whole.get_mut(event[e.task]) {
                Some(d) => (d.finish, d.worked) = (e.finish, d.worked + e.worked),
                None => {
                    event[e.task] = whole.len();
                    whole.push(Dug { task: e.task, unit: e.unit, start: e.start, finish: e.finish, worked: e.worked });
                }
            }
        }
        let free = whole;
        let waste = |e: &Dug| self.loads(e.unit, plan.tasks[e.task].process) && self.loads[plan.tasks[e.task].process] == Some(Load::Waste);
        let end = free.iter().map(|e| e.finish).fold(0.0, f64::max);
        let mut needed = vec![f64::INFINITY; plan.tasks.len()];
        // By when the waste each event's task is waited for by must be done, taken from what waits as it's passed: what
        // waits is always placed after what it waits for.
        let mut by = vec![end; free.len()];
        for i in (0..free.len()).rev() {
            let e = &free[i];
            let start = if waste(e) {
                needed[e.task] = by[i];
                clocks[e.unit].time_after(0.0, clocks[e.unit].op_at(by[i]) - e.worked).unwrap_or(e.start).max(e.start)
            } else {
                needed[e.task] = e.finish;
                e.start
            };
            for (w, _) in plan.tasks[e.task].waits_on.iter().zip(plan.release.needed.of(e.task)).filter(|(_, need)| **need) {
                let on = event[w.on];
                let done = match w.lag {
                    Lag::None => start,
                    Lag::Hours(h) => start - h,
                    Lag::Share(x) => clocks[free[on].unit].time_after(start, (1.0 - x) * free[on].worked).unwrap_or(start),
                };
                by[on] = by[on].min(done);
            }
        }
        let mut order: Vec<usize> = (0..plan.tasks.len()).collect();
        order.sort_by(|&a, &b| needed[a].total_cmp(&needed[b]).then(a.cmp(&b)));
        let mut rank = vec![0; order.len()];
        for (k, t) in order.into_iter().enumerate() {
            rank[t] = k;
        }
        InLine { needed, rank }
    }

    /// The first day from the schedule's start a unit would have no cycle time on a task, to any dump it may go to.
    fn gap(&self, unit: usize, t: usize, task: &Task) -> Option<NaiveDate> {
        let to = |to: Option<usize>| self.rows_by_day(unit, task, to).find(|(_, r)| r.and_then(|r| r.minutes(task.row)).is_none()).map(|(day, _)| day);
        self.to.of(t).0.iter().filter_map(|b| to(*b)).min()
    }

    /// Each unit that may dig a task, once.
    fn diggers(reach: &Reach, task: usize) -> impl Iterator<Item = usize> {
        let holders = &reach.holders[task];
        holders.iter().enumerate().filter(|(n, h)| holders[..*n].iter().all(|x| x.0 != h.0)).map(|(_, h)| h.0)
    }

    /// The tasks with no cycle time, by process and the first day it's missing from, over the units on a fleet.
    pub fn no_times(&self, plan: &Plan, reach: &Reach) -> Vec<NoTime> {
        let mut none: BTreeMap<(usize, NaiveDate), NoTime> = BTreeMap::new();
        for (t, task) in plan.tasks.iter().enumerate().filter(|(_, task)| self.loads[task.process].is_some()) {
            // What's tipped by roads goes only where they take it: what they take nowhere is said with them.
            let tipped = self.to.of(t).0[0].is_some();
            for u in Self::diggers(reach, t).filter(|&u| matches!(self.uses[u], Uses::Fleet(_)) && !(tipped && self.works(u))) {
                let Some(from) = self.gap(u, t, task) else { continue };
                let at = none.entry((task.process, from)).or_insert_with(|| NoTime { process: task.process, from, tasks: Vec::new(), units: Vec::new() });
                if at.tasks.last() != Some(&t) {
                    at.tasks.push(t);
                }
                if !at.units.contains(&u) {
                    at.units.push(u);
                }
            }
        }
        none.into_values().collect()
    }

    /// What each cycles row gives a time to, in the table's order; none for one of a process switched off.
    pub fn row_fits(&self, plan: &Plan, reach: &Reach) -> Vec<RowFits> {
        let mut out: Vec<RowFits> = self.rows.iter().map(|r| RowFits { row: r.row, blocks: 0, minutes: None }).collect();
        let mut seen: Vec<Vec<bool>> = self.rows.iter().map(|r| vec![false; r.keeps.len()]).collect();
        for (t, task) in plan.tasks.iter().enumerate().filter(|(_, task)| self.loads[task.process].is_some()) {
            for u in Self::diggers(reach, t).filter(|&u| self.uses[u] != Uses::None) {
                for r in self.to.of(t).0.iter().flat_map(|b| self.rows_by_day(u, task, *b)).filter_map(|(_, r)| r) {
                    let i = self.rows.iter().position(|x| x.row == r.row).expect("one of its rows");
                    let Some(m) = r.minutes(task.row).filter(|_| !std::mem::replace(&mut seen[i][task.row], true)) else { continue };
                    out[i].blocks += 1;
                    out[i].minutes = Some(out[i].minutes.map_or((m, m), |(a, b)| (a.min(m), b.max(m))));
                }
            }
        }
        out
    }

    /// What each unit loads, a row a unit and process, in the fleet's order.
    pub fn loading(&self, plan: &Plan, reach: &Reach) -> Vec<Loading> {
        let mut out = Vec::new();
        let pits = self.pits(plan);
        // The quickest worked out to each lot of a first line's dumps, by the fleet and the lot, as they're asked for.
        let mut quickest: BTreeMap<(usize, usize, usize), Vec<Option<f64>>> = BTreeMap::new();
        for (u, steps) in reach.steps.iter().enumerate().filter(|(u, _)| self.uses[*u] != Uses::None) {
            // Of each process: its quantity, its hours, and its quantity × minutes, none once a block has no time.
            let mut of: BTreeMap<usize, (f64, f64, Option<f64>)> = BTreeMap::new();
            for (t, fit) in steps.iter().flat_map(|s| s.tasks.iter().zip(&s.fits)) {
                let task = &plan.tasks[*t];
                if self.loads[task.process].is_none() || fit.rate <= 0.0 || task.quantity <= 0.0 {
                    continue;
                }
                let at = of.entry(task.process).or_insert((0.0, 0.0, Some(0.0)));
                // The nearest of the dumps the first line that fits it sends it to.
                let (to, near) = self.to.of(*t);
                let worked = if let (Uses::Fleet(f), true, Some(&set), Some(hauls)) = (self.uses[u], self.works(u), self.to.of.get(*t), &self.hauls) { to[0].is_some().then_some((f, set as usize, hauls)) } else { None };
                let minutes = if let Some((f, set, hauls)) = worked {
                    let lots = self.to.first[set].iter().enumerate();
                    let least = lots.filter_map(|(k, (rep, dumps))| {
                        self.row_for(u, task, self.line.start, Some(*rep)).and_then(|r| r.minutes(task.row)).or_else(|| {
                            let of = quickest.entry((f, set, k)).or_insert_with(|| {
                                let from = hauls.quickest(f, self.line.start, dumps, pits.as_ref()).expect("its cycles are worked out");
                                (0..plan.words.len()).map(from).collect()
                            });
                            of[task.row]
                        })
                    });
                    least.min_by(f64::total_cmp)
                } else {
                    to[..near].iter().map(|b| self.row_for(u, task, self.line.start, *b).and_then(|r| r.minutes(task.row))).reduce(|a, b| a.zip(b).map(|(a, b)| a.min(b))).flatten()
                };
                *at = (at.0 + task.quantity, at.1 + task.quantity / fit.rate, at.2.zip(minutes).map(|(sum, m)| sum + task.quantity * m));
            }
            let fleet = if let Uses::Fleet(f) = self.uses[u] { Some(f) } else { None };
            out.extend(of.into_iter().map(|(process, (quantity, hours, minutes))| {
                let load = self.loads[process].expect("kept above");
                let (rate, carries) = (quantity / hours, fleet.and_then(|f| self.fleets[f].carries(load)));
                Loading { unit: u, process, load, fleet, priority: self.own[u].unwrap_or(load.priority()), rate, loads: carries.map(|c| rate / c), minutes: minutes.map(|m| m / quantity) }
            }));
        }
        out
    }

    /// A unit's fewest trucks worth running with, if it says.
    pub fn fewest_of(&self, unit: usize) -> Option<f64> {
        self.fewest[unit]
    }

    /// A unit's own place in line, if it has one.
    pub fn own_priority(&self, unit: usize) -> Option<f64> {
        self.own[unit]
    }

    /// What stops a run with the limit on: a unit on trucks with no fleet, a fleet with no load, a task with no cycle
    /// time, said with where they are (`place`, the tasks in filter words).
    pub fn missing(&self, plan: &Plan, fleet: &Fleet, reach: &Reach, place: impl Fn(&[usize]) -> String) -> Result<(), (Part, String)> {
        if !self.any() {
            return Err((Part::Processes, format!("no process loads trucks: say waste or coal under {LOAD_COLUMN} on those that do.")));
        }
        let mut unsaid: Vec<&str> = Vec::new();
        let mut light: Vec<String> = Vec::new();
        for (t, task) in plan.tasks.iter().enumerate() {
            let Some(load) = self.loads[task.process] else { continue };
            for u in Self::diggers(reach, t) {
                let name = fleet.units[u].name.as_str();
                match self.uses[u] {
                    Uses::None => continue,
                    Uses::Unsaid => {
                        if !unsaid.contains(&name) {
                            unsaid.push(name);
                        }
                        continue;
                    }
                    Uses::Fleet(f) if self.fleets[f].carries(load).is_none() => {
                        let said = format!("{} has no {} load, and {} loads it on {}.", self.fleets[f].name, load.word(), name, plan.processes[task.process].name);
                        if !light.contains(&said) {
                            light.push(said);
                        }
                    }
                    Uses::Fleet(_) => {}
                }
            }
        }
        if !unsaid.is_empty() {
            return Err((Part::Equipment, format!("{} name{} no {FLEET_COLUMN}, and there are several.", unsaid.join(", "), if unsaid.len() == 1 { "s" } else { "" })));
        }
        if !light.is_empty() {
            return Err((Part::Trucks, light.join(" ")));
        }
        let none = self.no_times(plan, reach);
        if !none.is_empty() {
            let said = none.iter().map(|NoTime { process, from, tasks, units }| {
                let from = if *from > self.line.start { format!(" from {from}") } else { String::new() };
                let units: Vec<&str> = units.iter().map(|&u| fleet.units[u].name.as_str()).collect();
                format!("{}: {} task{} with no cycle time{from} ({}): {}.", plan.processes[*process].name, crate::setup::amount(tasks.len() as f64), if tasks.len() == 1 { "" } else { "s" }, units.join(", "), place(tasks))
            });
            return Err((Part::Cycles, said.collect::<Vec<_>>().join(" ")));
        }
        Ok(())
    }

    /// The units with a fewest number of trucks, or that it isn't used, in a sentence; none where no unit has one.
    pub fn fewest_said(&self, fleet: &Fleet) -> Option<String> {
        let each: Vec<String> = fleet.units.iter().zip(&self.fewest).filter_map(|(u, f)| f.map(|f| format!("{} {f}", u.name))).collect();
        (!each.is_empty()).then(|| match self.share {
            TruckShare::Soonest => format!("Fewest worth running with: {}.", each.join(", ")),
            TruckShare::Evenly => format!("The fewest trucks given ({}) are only used where trucks go to the waste needed soonest.", each.join(", ")),
        })
    }

    /// The roads and what they don't take a load to or from, `place` the tasks in filter words; whether that's nothing. None
    /// with no roads.
    pub fn roads_said(&self, plan: &Plan, dumps: Option<&Dumps>, place: impl Fn(&[usize]) -> String) -> Option<(bool, String)> {
        use crate::setup::amount;
        let hauls = self.hauls.as_ref()?;
        let mut out = vec![hauls.said()];
        let typed: Vec<&str> = self.fleets.iter().enumerate().filter(|(f, x)| x.waste.is_some() && !hauls.works(*f)).map(|(_, x)| x.name.as_str()).collect();
        if !typed.is_empty() {
            out.push(format!("No truck speeds for {}, so only its typed times count.", typed.join(", ")));
        }
        let Some(dumps) = dumps else {
            out.push("Only what goes to a dump is worked out, and nothing does.".into());
            return Some((true, out.join(" ")));
        };
        let (tasks, blocks) = &self.to.unreached;
        let several = |n: usize, one: &str| format!("{} {one}{}", amount(n as f64), if n == 1 { "" } else { "s" });
        if !tasks.is_empty() {
            let (gone, _) = hauls.unplaced(&tasks.iter().map(|&t| plan.tasks[t].row).collect::<Vec<_>>());
            let why = if gone > 0 { format!(", {} with no solid to say where {}", several(gone, "of them").trim_end_matches('s'), if gone == 1 { "it is" } else { "they are" }) } else { String::new() };
            out.push(format!("No road takes {} to any dump {} may go to{why}: {}.", several(tasks.len(), "waste task"), if tasks.len() == 1 { "it" } else { "they" }, place(tasks)));
        }
        if !blocks.is_empty() {
            let first: Vec<String> = blocks.iter().take(3).map(|&b| dumps.block_words(b)).collect();
            let more = if blocks.len() > 3 { format!(" and {} more", amount((blocks.len() - 3) as f64)) } else { String::new() };
            out.push(format!("No road comes to {}: {}{more}.", several(blocks.len(), "dump block"), first.join(", ")));
        }
        let (far, ramps) = hauls.ramps_met(plan);
        let pit = |&r: &usize| plan.words[r][..plan.strip].join(" › ");
        let named = far.iter().map(pit).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
        match (far.is_empty(), ramps) {
            (true, 0) => {}
            (true, _) => out.push("Loads also go up the rolling ramps, then over the ground to a road at that level.".into()),
            (false, _) => out.push(format!("No road comes to the top of the pit with a rolling ramp{}, so nothing is hauled up it.", if named.is_empty() { String::new() } else { format!(" ({named})") })),
        }
        if tasks.is_empty() && blocks.is_empty() {
            out.push("They take every block of waste to a dump.".into());
        }
        Some((tasks.is_empty() && blocks.is_empty() && far.is_empty(), out.join(" ")))
    }

    /// The fleets and what loads them, in a sentence each.
    pub fn said(&self, plan: &Plan) -> String {
        let mut out: Vec<String> = Vec::new();
        for f in &self.fleets {
            let many = f.one.next_working(0.0).map_or(0.0, |t| (f.clock.an_hour_at(t) / f.one.an_hour_at(t) * 100.0).round() / 100.0);
            let carries: Vec<String> = [f.waste.map(|x| format!("{x} BCM")), f.coal.map(|x| format!("{x} t"))].into_iter().flatten().collect();
            out.push(format!("{}: {} truck{} at the start, a load {}.", f.name, many, if many == 1.0 { "" } else { "s" }, if carries.is_empty() { "not given".into() } else { carries.join(" or ") }));
        }
        let by = |has: bool| plan.processes.iter().zip(&self.loads).filter(|(_, l)| l.is_some() == has).map(|(p, l)| l.map_or(p.name.clone(), |l| format!("{} ({})", p.name, l.word()))).collect::<Vec<_>>();
        let (on, not) = (by(true), by(false));
        out.push(if on.is_empty() { "No process loads trucks.".into() } else { format!("Loads trucks: {}.", on.join(", ")) });
        if !not.is_empty() {
            out.push(format!("Loads none: {}.", not.join(", ")));
        }
        out.join(" ")
    }
}

/// The line a run that goes by what's needed soonest shares its trucks in.
#[derive(Debug, Clone, PartialEq)]
pub struct InLine {
    /// The clock hour each task is needed by; past any for one the run with no limit never did.
    pub needed: Vec<f64>,
    /// Each task's place by that, first needed 0.
    rank: Vec<usize>,
}

impl InLine {
    /// How many places there are for a number of priorities.
    pub(crate) fn places(&self, priorities: usize) -> usize {
        priorities * self.rank.len()
    }

    /// A task's own place in line: its unit's priority, then when it's needed.
    pub(crate) fn place(&self, priority: usize, task: usize) -> usize {
        priority * self.rank.len() + self.rank[task]
    }
}

/// What a unit working wants of its fleet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    /// Its place in line.
    pub place: usize,
    /// Its truck hours a clock hour.
    pub hours: f64,
    /// The smallest share of them it's worth running with; 0 for any.
    pub least: f64,
}

/// How far down the line a fleet's trucks go, from what each unit working wants and the truck hours there are. Every place
/// before the whole part of it is served in full, the one at it by the part left over, and those after not at all; as many
/// as there are places is enough for everyone. Where that part is under what its unit is worth running with, none: unless
/// no one before it has any, so that something is always dug.
pub fn how_far(wants: &[Want], places: usize, there: f64) -> f64 {
    let mut line: Vec<Want> = wants.to_vec();
    line.sort_by_key(|w| w.place);
    let (mut left, mut served) = (there, false);
    for at in line.chunk_by(|a, b| a.place == b.place) {
        let want: f64 = at.iter().map(|w| w.hours).sum();
        // A want met but for the last bits of its sum is met.
        if want > left * (1.0 + 1e-12) {
            let part = (left / want).max(0.0);
            let least = at.iter().map(|w| w.least).fold(0.0, f64::max);
            return at[0].place as f64 + if served && part < least * (1.0 - 1e-9) { 0.0 } else { part };
        }
        served |= want > 0.0;
        left = (left - want).max(0.0);
    }
    places as f64
}

/// The share of its trucks a unit at a place in line has.
pub fn share_at(far: f64, place: usize) -> f64 {
    (far - place as f64).clamp(0.0, 1.0)
}

/// What a run's trucks did, kept with its output so its periods are cut exactly as it dug: whether they limited it, the
/// places in line, and each fleet's clocks and how far down the line it went, from each clock hour that changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TruckRun {
    pub limited: bool,
    /// How they were shared where it was. By what's needed soonest, a task's place in line is its own, kept with it.
    pub share: TruckShare,
    pub places: Vec<f64>,
    pub fleets: Vec<FleetRun>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FleetRun {
    pub name: String,
    pub clock: UnitClock,
    pub one: UnitClock,
    /// How far down the line ([`how_far`]) from a clock hour on; none where the run wasn't limited.
    pub far: Vec<(f64, f64)>,
}

/// How a kept run says it went by what's needed soonest; one from before there was a choice was shared evenly.
const SOONEST: &str = ", soonest";

impl FleetRun {
    /// The fewest and the most trucks it had on any day to clock hour `end`; none where a truck works no hours to then.
    pub fn trucks(&self, end: f64) -> Option<(f64, f64)> {
        let days = (0..).map(|d| 24.0 * f64::from(d)).take_while(|t| *t < end);
        let had = days.filter_map(|t| Some(self.one.an_hour_at(t)).filter(|h| *h > 0.0).map(|h| self.clock.an_hour_at(t) / h));
        had.fold(None, |m: Option<(f64, f64)>, n| Some(m.map_or((n, n), |(a, b)| (a.min(n), b.max(n)))))
    }
}

impl TruckRun {
    pub fn new(haulage: &Haulage, limited: bool, far: Vec<Vec<(f64, f64)>>) -> TruckRun {
        let mut far = far.into_iter();
        let fleets = haulage.fleets.iter().map(|f| FleetRun { name: f.name.clone(), clock: f.clock.clone(), one: f.one.clone(), far: far.next().unwrap_or_default() }).collect();
        TruckRun { limited, share: haulage.share, places: haulage.places.clone(), fleets }
    }

    /// As words: whether it was limited (and by what's needed soonest) and the places, then a line a fleet: its name, its hours and one truck's as
    /// operating runs (`days*hours`), and how far down the line from each hour (`hour:far`), each number written so it
    /// reads back exactly.
    pub fn words(&self) -> String {
        let runs = |c: &UnitClock| c.operating_runs().iter().map(|(_, n, h)| format!("{n}*{h}")).collect::<Vec<_>>().join(" ");
        let places: Vec<String> = self.places.iter().map(f64::to_string).collect();
        let mut out = vec![format!("{}\t{}", if self.limited { "limited" } else { "not limited" }.to_string() + if self.share == TruckShare::Soonest { SOONEST } else { "" }, places.join(" "))];
        out.extend(self.fleets.iter().map(|f| {
            let far: Vec<String> = f.far.iter().map(|(t, x)| format!("{t}:{x}")).collect();
            format!("{}\t{}\t{}\t{}", f.name, runs(&f.clock), runs(&f.one), far.join(" "))
        }));
        out.join("\n")
    }

    /// Back from [`TruckRun::words`]; none where they don't read.
    pub fn from_words(words: &str) -> Option<TruckRun> {
        let mut lines = words.lines();
        let (limited, places) = lines.next()?.split_once('\t')?;
        let (limited, share) = limited.strip_suffix(SOONEST).map_or((limited, TruckShare::Evenly), |w| (w, TruckShare::Soonest));
        let runs = |w: &str| -> Option<UnitClock> {
            let runs: Option<Vec<(usize, usize, f64)>> = w.split_whitespace().map(|r| r.split_once('*').and_then(|(n, h)| Some((0, n.parse().ok()?, h.parse().ok()?)))).collect();
            Some(UnitClock::from_operating_runs(&runs?))
        };
        let fleets: Option<Vec<FleetRun>> = lines
            .map(|l| {
                let mut parts = l.split('\t');
                let (name, clock, one, far) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
                let far: Option<Vec<(f64, f64)>> = far.split_whitespace().map(|w| w.split_once(':').and_then(|(t, x)| Some((t.parse().ok()?, x.parse().ok()?)))).collect();
                Some(FleetRun { name: name.to_string(), clock: runs(clock)?, one: runs(one)?, far: far? })
            })
            .collect();
        Some(TruckRun { limited: limited == "limited", share, places: places.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?, fleets: fleets? })
    }
}

/// The event log's columns for trucks: the fleet a task was loaded into, its place in line, the cycle time and the row
/// that gave it, the trucks it wanted, their hours, and how long its unit waited for them.
pub const FLEET: &str = "Truck fleet";
pub const PLACE: &str = "Truck priority";
pub const WANTED: &str = "Trucks wanted";
pub const HOURS: &str = "Truck hours";
pub const WAITED: &str = "Waiting for trucks";
/// And where the trucks went by what's needed soonest, each task's own place in line (1 first) and when it was needed by.
/// Whether a cycle was typed or worked out from the roads, where there are any.
pub const CYCLE_BY: &str = "Cycle from";
pub const IN_LINE: &str = "Place in line";
pub const NEEDED: &str = "Needed by";
pub const NEEDED_HOUR: &str = "Needed by hour";

pub fn truck_columns(haulage: &Haulage, events: &[Event]) -> Vec<TableColumn> {
    let of = |f: &dyn Fn(&Event, &Haul) -> f64| events.iter().map(|e| e.haul.as_ref().map(|h| f(e, h))).collect::<Vec<_>>();
    let mut columns = vec![
        TableColumn::text(FLEET, events.iter().map(|e| e.haul.as_ref().map(|h| haulage.fleets[h.fleet].name.clone())).collect()),
        TableColumn::number(PLACE, "", of(&|_, h| h.priority)),
        TableColumn::number("Cycle time", "min", of(&|_, h| h.minutes)),
        TableColumn::number("Cycles row", "", events.iter().map(|e| e.haul.and_then(|h| h.row).map(|r| r as f64)).collect()),
        TableColumn::number(WANTED, "", of(&|_, h| h.trucks)),
        TableColumn::adding(HOURS, "h", FieldRule::AddsUp, of(&|e, h| e.worked * h.trucks)),
        TableColumn::adding(WAITED, "h", FieldRule::AddsUp, of(&|e, _| e.waited)),
    ];
    if haulage.hauls.is_some() {
        let by = |h: Haul| if h.row.is_some() { "Typed" } else { "Roads" };
        columns.insert(4, TableColumn::text(CYCLE_BY, events.iter().map(|e| e.haul.map(|h| by(h).into())).collect()));
    }
    if events.iter().any(|e| e.needed.is_some()) {
        columns.push(TableColumn::number(IN_LINE, "", of(&|_, h| h.place as f64 + 1.0)));
        columns.push(TableColumn::text(NEEDED, events.iter().map(|e| e.needed.map(|t| when(haulage.line.at(t)))).collect()));
        columns.push(TableColumn::number(NEEDED_HOUR, "h", events.iter().map(|e| e.needed).collect()));
    }
    columns
}

/// The trucks of a run's tasks, a row a task as [`TaskSpans`]: the fleet it was loaded into (none for one that wasn't), its
/// place in line and the trucks it wanted.
#[derive(Debug, Clone, Copy)]
pub struct TaskTrucks<'a> {
    pub run: &'a TruckRun,
    pub fleet: &'a [Option<usize>],
    pub place: &'a [usize],
    pub wanted: &'a [f64],
}

impl TaskTrucks<'_> {
    /// The hours a task was dug between two clock hours in it, where trucks may have kept its unit waiting: its unit's
    /// operating hours at each share of its trucks. None where they couldn't have.
    pub(crate) fn dug(&self, r: usize, clock: &UnitClock, a: f64, b: f64) -> Option<f64> {
        let f = self.fleet[r].filter(|_| self.run.limited)?;
        let far = &self.run.fleets[f].far;
        let mut sum = 0.0;
        let mut from = a;
        let mut k = far.partition_point(|x| x.0 <= a).saturating_sub(1);
        while from < b && k < far.len() {
            let to = far.get(k + 1).map_or(b, |x| x.0.min(b));
            if to > from {
                sum += share_at(far[k].1, self.place[r]) * (clock.op_at(to) - clock.op_at(from));
                from = to;
            }
            k += 1;
        }
        Some(sum)
    }
}

/// Each fleet's trucks a period: the hours there were, used and short, and the trucks its units wanted; and the hours each
/// unit waited for them. `[fleet][period]` and `[unit][period]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TruckCut {
    /// How many trucks there were, on average over a truck's hours; none in a period it works none.
    pub trucks: Vec<Vec<Option<f64>>>,
    pub there: Vec<Vec<f64>>,
    pub used: Vec<Vec<f64>>,
    /// The hours more its units would have used with enough; with no limit, those used past what there were.
    pub short: Vec<Vec<f64>>,
    /// How many trucks would have kept every unit going; none in a period a truck works no hours.
    pub wanted: Vec<Vec<Option<f64>>>,
    pub waited: Vec<Vec<f64>>,
}

/// A run's trucks cut into periods, each task's by the hours it was dug in each, so they add back to the run's.
pub fn cut_trucks(tasks: TaskSpans<'_>, units: usize, edges: &[f64], end: f64, clocks: &[Option<UnitClock>]) -> Option<TruckCut> {
    let trucks = tasks.trucks?;
    let (fleets, periods) = (trucks.run.fleets.len(), edges.len());
    let mut out = TruckCut { used: vec![vec![0.0; periods]; fleets], short: vec![vec![0.0; periods]; fleets], waited: vec![vec![0.0; periods]; units], ..TruckCut::default() };
    crate::periods::each_share(tasks, edges, clocks, |r| trucks.fleet[r].is_some(), |r, k, share| {
        out.used[trucks.fleet[r].expect("kept")][k] += tasks.hours[r] * share * trucks.wanted[r];
    });
    let to = |k: usize| if k + 1 < periods { edges[k + 1].min(end) } else { end };
    for r in (0..tasks.start.len()).filter(|_| trucks.run.limited) {
        let (Some(f), u) = (trucks.fleet[r], tasks.unit[r] as usize) else { continue };
        let Some(clock) = clocks.get(u).and_then(Option::as_ref) else { continue };
        let (start, finish) = (tasks.start[r], tasks.finish[r]);
        let mut k = edges.partition_point(|x| *x <= start).max(1) - 1;
        while k < periods && edges[k] < finish {
            let (a, b) = (start.max(edges[k]), finish.min(to(k)));
            if b > a {
                let waited = (clock.op_at(b) - clock.op_at(a) - trucks.dug(r, clock, a, b).unwrap_or(0.0)).max(0.0);
                if waited > 1e-9 {
                    out.waited[u][k] += waited;
                    out.short[f][k] += waited * trucks.wanted[r];
                }
            }
            k += 1;
        }
    }
    let hours = |c: &UnitClock, k: usize| (c.op_at(to(k)) - c.op_at(edges[k])).max(0.0);
    out.there = trucks.run.fleets.iter().map(|f| (0..periods).map(|k| hours(&f.clock, k)).collect()).collect();
    if !trucks.run.limited {
        for f in 0..fleets {
            for k in 0..periods {
                out.short[f][k] = (out.used[f][k] - out.there[f][k]).max(0.0);
            }
        }
    }
    let every = |f: usize, k: usize| if trucks.run.limited { out.used[f][k] + out.short[f][k] } else { out.used[f][k] };
    let as_trucks = |of: &dyn Fn(usize, usize) -> f64| -> Vec<Vec<Option<f64>>> { (0..fleets).map(|f| (0..periods).map(|k| Some(hours(&trucks.run.fleets[f].one, k)).filter(|h| *h > 0.0).map(|h| of(f, k) / h)).collect()).collect() };
    out.trucks = as_trucks(&|f, k| out.there[f][k]);
    out.wanted = as_trucks(&every);
    Some(out)
}
