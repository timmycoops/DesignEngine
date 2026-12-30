//! Everything the solids can be coloured by, as the Colour by button lists it (decision 0140): what's on the solids, each
//! table's levels and fields, and each scenario's groups and what its last run says. Only what could give some solid a value
//! is listed; the values themselves are read by [`super::solid_values`].

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use zd_core::table_model::natural;
use zd_core::{AttrValue, Body, ColourBy, ColumnValues, Object, ObjectId, Project, RunField, Schedule, Table, attribute_word};
use zd_sched::dumps::{LOOSE, STOOD};
use zd_sched::trucks::{CYCLE_BY, FLEET, WAITED, WANTED};

use super::schedule_cases::coal_and_waste;
use super::schedule_costs::costs_of;
use super::schedule_dumps::filled_of;
use super::schedule_held::SetupCache;
use super::schedule_results::{numbers, output_of, words};
use super::table_build::schedule_owns;

/// Attributes the app keeps on a solid for itself.
const OURS: [&str; 6] = ["build", "build_id", "copied_from", "face_design", "not_a_solid", "owner"];

/// The words a planner looks for first.
const FIRST: [&str; 5] = ["material", "seam", "strip", "block", "bench"];

/// Different words are counted up to this many.
const MOST_COUNTED: usize = 1_000;

/// One thing to colour by.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColourChoice {
    pub by: ColourBy,
    pub label: String,
    /// What it holds: `9 to 13.5 %`, `8 names`.
    pub note: String,
    /// It can be added up over a block.
    pub adds_up: bool,
}

/// The choices read from one place, under its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColourChoiceGroup {
    pub title: String,
    pub choices: Vec<ColourChoice>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ColourChoices {
    pub groups: Vec<ColourChoiceGroup>,
    /// Some solids are coal and some waste, so the two can be told apart.
    pub coal_and_waste: bool,
}

/// What's met of one field.
#[derive(Default)]
struct Met<'a> {
    words: HashSet<&'a str>,
    numbers: Option<(f64, f64)>,
}

impl<'a> Met<'a> {
    fn number(&mut self, x: f64) {
        if x.is_finite() {
            let (low, high) = self.numbers.unwrap_or((x, x));
            self.numbers = Some((low.min(x), high.max(x)));
        }
    }

    fn word(&mut self, w: &'a str) {
        let w = w.trim();
        if !w.is_empty() && self.words.len() < MOST_COUNTED {
            self.words.insert(w);
        }
    }

    /// None where it holds nothing.
    fn note(&self, unit: &str) -> Option<String> {
        let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
        match (self.words.len(), self.numbers) {
            (0, None) => None,
            (0, Some((low, high))) if low == high => Some(format!("{}{unit}", short(low))),
            (0, Some((low, high))) => Some(format!("{} to {}{unit}", short(low), short(high))),
            (1, _) => Some("1 name".into()),
            (n, _) if n >= MOST_COUNTED => Some(format!("{MOST_COUNTED} names or more")),
            (n, _) => Some(format!("{n} names")),
        }
    }
}

/// A number to four figures, a whole one of more in full.
fn short(x: f64) -> String {
    if x == 0.0 || x.abs() >= 1_000.0 {
        return attribute_word(&AttrValue::Number(x.round()));
    }
    let places = (3 - x.abs().log10().floor() as i32).clamp(0, 9) as usize;
    attribute_word(&AttrValue::Number(format!("{x:.places$}").parse().unwrap_or(x)))
}

fn choice(by: ColourBy, label: &str, note: String) -> ColourChoice {
    ColourChoice { by, label: label.to_string(), note, adds_up: false }
}

pub fn colour_choices(held: &SetupCache, project: &Project) -> ColourChoices {
    let solids: Vec<&Object> = project.objects().filter(|o| matches!(o.body, Body::Solid(_))).map(|o| &**o).collect();
    if solids.is_empty() {
        return ColourChoices::default();
    }
    let mut out = ColourChoices::default();
    let (own, on_solids) = on_the_solids(&solids);
    out.coal_and_waste = {
        let waste = |o: &&Object| zd_core::leaves::is_waste(&o.attributes);
        on_solids.contains("material") && solids.iter().any(waste) && !solids.iter().all(waste)
    };
    out.groups.push(ColourChoiceGroup { title: "On the solids".into(), choices: own });
    for o in project.objects() {
        if let Body::Table(t) = &o.body
            && !t.objects
            && !schedule_owns(project, o)
            // One no solid says a level of finds none of them.
            && t.level_names().iter().any(|l| on_solids.contains(&l.to_lowercase()))
        {
            let choices = of_a_table(&held.worked_out(t, project), o.id);
            if !choices.is_empty() {
                out.groups.push(ColourChoiceGroup { title: o.name.clone(), choices });
            }
        }
    }
    for o in project.objects() {
        if let Body::Schedule(s) = &o.body {
            let choices = of_a_scenario(project, o, s);
            if !choices.is_empty() {
                out.groups.push(ColourChoiceGroup { title: format!("{}, scenario", o.name), choices });
            }
        }
    }
    out
}

/// What's on the solids and their measures, with every attribute's name in small letters.
fn on_the_solids(solids: &[&Object]) -> (Vec<ColourChoice>, HashSet<String>) {
    let mut met: BTreeMap<&str, Met<'_>> = BTreeMap::new();
    let mut mixed: BTreeMap<&str, usize> = BTreeMap::new();
    for o in solids {
        for (name, value) in o.attributes.iter() {
            let m = met.entry(name).or_default();
            match value {
                AttrValue::Number(x) => m.number(*x),
                AttrValue::Text(t) => m.word(t),
                AttrValue::Bool(b) => m.word(if *b { "true" } else { "false" }),
            }
            *mixed.entry(name).or_default() += 1;
        }
    }
    let every: HashSet<String> = met.keys().map(|n| n.to_lowercase()).collect();
    // One name in two cases is one field, listed as most solids have it.
    let mut listed: BTreeMap<String, (&str, usize)> = BTreeMap::new();
    for (name, count) in mixed {
        let at = listed.entry(name.to_lowercase()).or_insert((name, 0));
        if count > at.1 {
            *at = (name, count);
        }
    }
    let first = |n: &str| FIRST.iter().position(|f| *f == n).unwrap_or(FIRST.len());
    let mut names: Vec<(String, &str)> = listed.into_iter().filter(|(k, _)| !OURS.contains(&k.as_str())).map(|(k, (n, _))| (k, n)).collect();
    names.sort_by(|a, b| first(&a.0).cmp(&first(&b.0)).then_with(|| natural(&a.0, &b.0)));
    let mut out: Vec<ColourChoice> = names.into_iter().filter_map(|(_, n)| Some(choice(ColourBy::Solid { name: n.into() }, n, met[n].note("")?))).collect();
    for (measure, label, note) in [("volume", "Volume", "BCM"), ("rl_min", "Lowest RL", "m"), ("rl_max", "Highest RL", "m")] {
        if !every.contains(measure) {
            out.push(choice(ColourBy::Solid { name: measure.into() }, label, note.into()));
        }
    }
    (out, every)
}

/// A table's levels and fields that hold something, in its own order.
fn of_a_table(t: &Table, table: ObjectId) -> Vec<ColourChoice> {
    t.columns
        .iter()
        .filter_map(|c| {
            let mut met = Met::default();
            match &c.values {
                ColumnValues::Text(v) => v.iter().flatten().for_each(|w| met.word(w)),
                ColumnValues::Number(v) => v.iter().flatten().for_each(|x| met.number(*x)),
            }
            let by = ColourBy::Field { table, column: c.name.clone(), block: false };
            Some(ColourChoice { by, label: c.name.replace('\\', " › "), note: met.note(&c.unit)?, adds_up: c.rule.is_some() && matches!(c.values, ColumnValues::Number(_)) })
        })
        .collect()
}

/// A scenario's groups, and what its last run says: only what the run kept.
fn of_a_scenario(project: &Project, o: &Object, s: &Schedule) -> Vec<ColourChoice> {
    let schedule = o.id;
    let mut out = Vec::new();
    if let Some(Body::Table(t)) = s.groups.and_then(|id| project.object(id)).map(|o| &o.body) {
        let mut met: Vec<String> = Vec::new();
        for g in words(t, "grouping").into_iter().map(|g| g.trim().to_string()).filter(|g| !g.is_empty()) {
            if !met.iter().any(|m| m.eq_ignore_ascii_case(&g)) {
                met.push(g);
            }
        }
        out.extend(met.into_iter().map(|name| ColourChoice { label: name.clone(), note: "its groups".into(), by: ColourBy::Grouping { schedule, name }, adds_up: false }));
    }
    let Some((_, log)) = output_of(project, &o.name) else { return out };
    let run = |what, level: &str| ColourBy::Run { schedule, what, level: level.to_string(), date: String::new() };
    let mut say = |what, label: &str, note: &str| out.push(choice(run(what, ""), label, note.into()));
    let has_words = |column: &str| words(log, column).iter().any(|w| !w.is_empty());
    let has_numbers = |column: &str| log.column(column).is_some() && numbers(log, column).iter().any(|x| *x > 0.0);
    say(RunField::Digger, "Digger", "the unit that worked it longest");
    say(RunField::Process, "Process", "");
    say(RunField::Period, "Reporting period", "when it was finished");
    say(RunField::DateDug, "Date dug", "the day it was finished");
    say(RunField::DateStarted, "Date started", "");
    say(RunField::State, "State", "dug, part dug or not dug");
    let done = log.columns.iter().filter_map(|c| Some((c.name.strip_prefix("Done\\")?, c.unit.as_str())));
    let (coal, waste) = coal_and_waste(project, s, done);
    if !coal.is_empty() && !waste.is_empty() {
        say(RunField::RatioLeft, "Strip ratio left at a date", "the block's, not dug yet");
    }
    say(RunField::Rate, "Rate", "");
    say(RunField::RateShare, "Rate against the usual", "%");
    if has_words(FLEET) {
        say(RunField::TruckFleet, "Truck fleet", "");
    }
    if has_numbers("Cycle time") {
        say(RunField::CycleTime, "Cycle time", "min");
    }
    if has_words(CYCLE_BY) {
        say(RunField::CycleFrom, "Cycle from", "typed or from the roads");
    }
    if has_numbers(WANTED) {
        say(RunField::TrucksWanted, "Trucks wanted", "");
    }
    if has_numbers(WAITED) {
        say(RunField::TruckWait, "Waiting for trucks", "h");
    }
    if has_numbers(STOOD) {
        say(RunField::TipWait, "Waiting to tip", "h");
    }
    if costs_of(project, s).is_ok_and(|c| !c.is_empty()) {
        say(RunField::CostBcm, "Cost a BCM", "$, waste");
        say(RunField::CostTonne, "Cost a tonne", "$, coal");
    }
    if let Some((_, filled)) = filled_of(project, &o.name).filter(|_| has_numbers(LOOSE)) {
        out.push(choice(run(RunField::WentTo, ""), "Dump it went to", String::new()));
        out.extend(filled.level_names().iter().map(|l| choice(run(RunField::WentTo, l), &format!("Dump {} it went to", l.to_lowercase()), String::new())));
        if let Some((_, Body::Table(t))) = s.table.and_then(|t| project.object(t)).map(|o| (o.id, &o.body)) {
            out.extend(t.level_names().iter().map(|l| choice(run(RunField::CameFrom, l), &format!("{l} the waste came from"), "on the dumps".into())));
        }
    }
    out
}
