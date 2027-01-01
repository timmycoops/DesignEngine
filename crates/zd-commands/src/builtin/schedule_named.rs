//! A scenario and its parts by name (decision 0130, S7): what Python, table scripts and the AI script brief address a
//! scenario's tables by. A scenario is found by its id or its name, any case; a part by its key (`rates`, `periods`) or
//! the app's words for it (`Rates`, `Reporting periods`, `Output schedule`), any case; the inputs it reads too (`deposit`
//! or `table`, `calendars`, `downtime`). A scenario's own tables and its output are also named `Base › Rates`, `Base ›
//! Output schedule`, the words a table script's `table("…")` takes and the brief lists, so a script never leans on the
//! names the engine gave them.

use serde::Serialize;
use zd_core::{Body, Object, ObjectId, Project, is_owned_part};

use super::schedule_results::output_of;

/// Each part a scenario names, its key, the app's words and whether it's an input, in the tree's order; then its output.
pub const PART_WORDS: [(&str, &str); 33] = [
    ("table", "Deposit"),
    ("dumps", "Dumps"),
    ("surface", "Starting surface"),
    ("calendars", "Calendars"),
    ("downtime", "Downtime"),
    ("processes", "Processes"),
    ("equipment", "Equipment"),
    ("rates", "Rates"),
    ("paths", "Paths"),
    ("dependencies", "Dependencies"),
    ("sets", "Sets"),
    ("names", "Names"),
    ("groups", "Groups"),
    ("sorts", "Sorts"),
    ("periods", "Reporting periods"),
    ("fields", "Reporting fields"),
    ("products", "Products"),
    ("prices", "Prices"),
    ("feed", "Feed"),
    ("plant", "Plant"),
    ("stockpiles", "Stockpiles"),
    ("washability", "Washability"),
    ("trucks", "Trucks"),
    ("cycles", "Cycle times"),
    ("tips", "Where waste goes"),
    ("releases", "Dump releases"),
    ("roads", "Roads"),
    ("speeds", "Truck speeds"),
    ("costs", "Costs"),
    ("levers", "Levers"),
    ("cases", "Cases"),
    ("reports", "Reports"),
    ("output", "Output schedule"),
];

/// What joins a scenario's name and a part's words.
pub const PART_JOIN: &str = " › ";

/// A part's key from its key or the app's words, any case; `deposit` for the table, `output` for the output schedule.
pub fn part_key(words: &str) -> Option<&'static str> {
    let w = words.trim();
    if w.eq_ignore_ascii_case("deposit") || w.eq_ignore_ascii_case("reserves") {
        return Some("table");
    }
    if w.eq_ignore_ascii_case("output") || w.eq_ignore_ascii_case("output schedule") {
        return Some("output");
    }
    PART_WORDS.iter().find(|(k, words)| w.eq_ignore_ascii_case(k) || w.eq_ignore_ascii_case(words)).map(|(k, _)| *k)
}

/// The app's words for a part's key.
pub fn part_words(key: &str) -> &'static str {
    PART_WORDS.iter().find(|(k, _)| *k == key).map(|(_, w)| *w).unwrap_or("")
}

/// A scenario by its id or its name, any case; refused naming the scenarios there are.
pub fn scenario_named<'a>(project: &'a Project, words: &str) -> Result<&'a Object, String> {
    let w = words.trim();
    let scenarios: Vec<&Object> = project.objects().filter(|o| matches!(o.body, Body::Schedule(_))).map(|o| &**o).collect();
    if let Some(o) = ObjectId::parse(w).and_then(|id| scenarios.iter().find(|o| o.id == id)) {
        return Ok(o);
    }
    scenarios.iter().find(|o| o.name == w).or_else(|| scenarios.iter().find(|o| o.name.eq_ignore_ascii_case(w))).copied().ok_or_else(|| {
        let names: Vec<&str> = scenarios.iter().map(|o| o.name.as_str()).collect();
        if names.is_empty() { format!("the project has no scenario named {w}: it has none yet") } else { format!("the project has no scenario named {w}: it has {}", names.join(", ")) }
    })
}

/// A scenario's part as a table, by the part's key or words: its own table, an input it reads, or its output schedule.
/// Refused where the scenario has none of that part yet, or the words name no part.
pub fn part_named<'a>(project: &'a Project, scenario: &str, part: &str) -> Result<(&'a Object, &'a zd_core::Table, &'static str), String> {
    let o = scenario_named(project, scenario)?;
    let Body::Schedule(s) = &o.body else { unreachable!("a scenario") };
    let key = part_key(part).ok_or_else(|| format!("{} has no part {}: its parts are {}", o.name, part.trim(), PART_WORDS.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(", ")))?;
    if key == "output" {
        return output_of(project, &o.name).map(|(t_o, t)| (t_o, t, key)).ok_or_else(|| format!("{} has no output schedule yet: run it", o.name));
    }
    let id = s.parts().into_iter().find(|(k, _)| *k == key).map(|(_, id)| id).ok_or_else(|| format!("{} has no {} yet", o.name, part_words(key).to_lowercase()))?;
    let t_o = project.object(id).ok_or_else(|| format!("{}'s {} is no longer in the project", o.name, part_words(key).to_lowercase()))?;
    match &t_o.body {
        Body::Table(t) => Ok((t_o, t, key)),
        _ => Err(format!("{}'s {} isn't a table", o.name, part_words(key).to_lowercase())),
    }
}

/// Every scenario's own tables and output, each named `<scenario> › <part's words>`, in the project's order.
pub fn scenario_table_names(project: &Project) -> Vec<(String, ObjectId)> {
    let mut out = Vec::new();
    for o in project.objects() {
        let Body::Schedule(s) = &o.body else { continue };
        for (k, id) in s.owned_parts() {
            out.push((format!("{}{PART_JOIN}{}", o.name, part_words(k)), id));
        }
        if let Some((t, _)) = output_of(project, &o.name) {
            out.push((format!("{}{PART_JOIN}{}", o.name, part_words("output")), t.id));
        }
    }
    out
}

/// A part of a scenario as Python and the brief list it: its key and words, the table's id and name, its rows, and
/// whether the scenario owns it or reads it as an input.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NamedPartView {
    pub part: String,
    pub words: String,
    pub id: ObjectId,
    pub name: String,
    pub rows: usize,
    pub owned: bool,
}

/// A scenario by name: its parts and inputs, its output schedule, and, where asked, its check.
#[derive(Debug, Clone, Serialize)]
pub struct NamedScenarioView {
    pub id: ObjectId,
    pub name: String,
    /// Its inputs (the deposit, calendars, downtime, starting surface), then its own parts, in the tree's order.
    pub parts: Vec<NamedPartView>,
    /// Its output schedule, none until it's run.
    pub output: Option<NamedPartView>,
    /// Whether its check passes, and each line of it: asked for one scenario, not for a list of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub check: Vec<super::schedule_setup::CheckLineView>,
}

/// A scenario's parts and output by name; with `check`, its check as the setup page has it.
pub fn named_scenario(project: &Project, words: &str, check: bool) -> Result<NamedScenarioView, String> {
    let o = scenario_named(project, words)?;
    let Body::Schedule(s) = &o.body else { unreachable!("a scenario") };
    let view = |key: &str, id: ObjectId| -> Option<NamedPartView> {
        let t_o = project.object(id)?;
        let rows = match &t_o.body {
            Body::Table(t) => t.rows(),
            _ => 0,
        };
        Some(NamedPartView { part: key.into(), words: part_words(key).into(), id, name: t_o.name.clone(), rows, owned: is_owned_part(key) })
    };
    let mut parts: Vec<NamedPartView> = Vec::new();
    for (key, _) in PART_WORDS.iter().filter(|(k, _)| *k != "output") {
        if let Some((_, id)) = s.parts().into_iter().find(|(k, _)| k == key)
            && let Some(v) = view(key, id)
        {
            parts.push(v);
        }
    }
    // The starting surface is a surface, not a table: listed by name with no rows.
    if let Some(id) = s.surface
        && let Some(sf) = project.object(id)
    {
        parts.insert(parts.iter().position(|p| p.part != "table").unwrap_or(parts.len()), NamedPartView { part: "surface".into(), words: part_words("surface").into(), id, name: sf.name.clone(), rows: 0, owned: false });
    }
    let output = output_of(project, &o.name).and_then(|(t, _)| view("output", t.id));
    let (ready, lines) = if check {
        match super::schedule_setup::schedule_setup(project, o.id) {
            Ok(v) => (Some(v.ready), v.check),
            Err(e) => (Some(false), vec![super::schedule_setup::CheckLineView { part: "settings".into(), title: "Its setup".into(), ok: false, refuses: true, said: e }]),
        }
    } else {
        (None, Vec::new())
    };
    Ok(NamedScenarioView { id: o.id, name: o.name.clone(), parts, output, ready, check: lines })
}

/// Every scenario of the project by name, its parts and output, no check run.
pub fn named_scenarios(project: &Project) -> Vec<NamedScenarioView> {
    project.objects().filter(|o| matches!(o.body, Body::Schedule(_))).filter_map(|o| named_scenario(project, &o.id.to_string(), false).ok()).collect()
}

/// The output schedule cut into a set of periods by name, as the By period view has it: each process's work, each unit's
/// hours and each reporting field, keyed by name for Python.
#[derive(Debug, Clone, Serialize)]
pub struct NamedPeriodsView {
    pub scenario: String,
    /// `by month`, `by quarter`, `by year` or `reporting`.
    pub what: String,
    pub labels: Vec<String>,
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// Each process's work a period, in its own unit: `{process: {unit, done}}`.
    pub processes: std::collections::BTreeMap<String, PeriodSeries>,
    /// Each unit's hours worked and operating hours a period.
    pub worked: std::collections::BTreeMap<String, Vec<f64>>,
    pub operating: std::collections::BTreeMap<String, Vec<f64>>,
    /// Those of them it spent walking deadheads (0141).
    pub deadhead: std::collections::BTreeMap<String, Vec<f64>>,
    /// Each reporting field a period, by its rule; none where a period has none of it.
    pub fields: std::collections::BTreeMap<String, FieldSeries>,
    /// How many leaves were finished a period.
    pub dug: Vec<usize>,
    /// Its trucks a period (0136), none for a run with no Trucks table.
    pub trucks: Option<NamedTrucksView>,
}

/// Each fleet's truck hours there, used and short a period and the trucks wanted, by fleet; the operating hours each unit
/// waited for trucks, by unit.
#[derive(Debug, Clone, Serialize)]
pub struct NamedTrucksView {
    /// Whether the trucks limited the run, or were only counted.
    pub limited: bool,
    pub there: std::collections::BTreeMap<String, Vec<f64>>,
    pub used: std::collections::BTreeMap<String, Vec<f64>>,
    pub short: std::collections::BTreeMap<String, Vec<f64>>,
    pub wanted: std::collections::BTreeMap<String, Vec<Option<f64>>>,
    pub waited: std::collections::BTreeMap<String, Vec<f64>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeriodSeries {
    pub unit: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldSeries {
    pub unit: String,
    pub rule: String,
    pub values: Vec<Option<f64>>,
}

/// The periods words name: `shift` to `year`, with or without `by`, one or many, any case.
fn periods_what(words: &str) -> Option<&'static str> {
    let w = words.trim().to_ascii_lowercase();
    let w = w.strip_prefix("by ").unwrap_or(&w).trim_end_matches('s');
    let grain = match w {
        "daily" => zd_sched::Grain::Day,
        "weekly" => zd_sched::Grain::Week,
        "monthly" => zd_sched::Grain::Month,
        "quarterly" => zd_sched::Grain::Quarter,
        "yearly" | "annual" => zd_sched::Grain::Year,
        w => zd_sched::Grain::read(w)?,
    };
    Some(grain.by())
}

/// A scenario's output cut into periods by name; refused until it's run, or for shifts, days or weeks it isn't reported by.
pub fn named_periods(project: &Project, scenario: &str, by: &str) -> Result<NamedPeriodsView, String> {
    let o = scenario_named(project, scenario)?;
    let what = periods_what(by).ok_or_else(|| format!("no periods called {}: say shift, day, week, month, quarter or year", by.trim()))?;
    let r = super::schedule_results::schedule_results(project, o.id)?.ok_or_else(|| format!("{} has no output schedule yet: run it", o.name))?;
    let p = r.periods.iter().find(|p| p.what == what).ok_or_else(|| format!("{} isn't reported {what}: tick it in its reporting periods", o.name))?;
    let processes = r.processes.iter().zip(&p.done).map(|(pr, done)| (pr.name.clone(), PeriodSeries { unit: pr.unit.clone(), values: done.clone() })).collect();
    let worked = r.units.iter().cloned().zip(p.worked.iter().cloned()).collect();
    let operating = r.units.iter().cloned().zip(p.operating.iter().cloned()).collect();
    let deadhead = r.units.iter().cloned().zip(p.deadhead.iter().cloned()).collect();
    let fields = r.fields.iter().zip(&p.fields).map(|(f, v)| (f.name.clone(), FieldSeries { unit: f.unit.clone(), rule: f.rule.clone(), values: v.clone() })).collect();
    let trucks = r.trucks.as_ref().zip(p.trucks.as_ref()).map(|(ran, t)| {
        let by_fleet = |v: &[Vec<f64>]| ran.fleets.iter().cloned().zip(v.iter().cloned()).collect();
        NamedTrucksView {
            limited: ran.limited,
            there: by_fleet(&t.there),
            used: by_fleet(&t.used),
            short: by_fleet(&t.short),
            wanted: ran.fleets.iter().cloned().zip(t.wanted.iter().cloned()).collect(),
            waited: r.units.iter().cloned().zip(t.waited.iter().cloned()).collect(),
        }
    });
    Ok(NamedPeriodsView { scenario: o.name.clone(), what: what.into(), labels: p.labels.clone(), from: p.from.clone(), to: p.to.clone(), processes, worked, operating, deadhead, fields, dug: p.dug.clone(), trucks })
}
