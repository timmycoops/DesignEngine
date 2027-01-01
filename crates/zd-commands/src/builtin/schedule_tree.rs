//! What the Schedule side's tree shows (decision 0130, S2): every scenario with its parts, and every input with the
//! scenarios that read it. Worked out whenever shown from the schedules' own ids, with no check run, so a tree of many
//! scenarios on the large mine costs nothing; the check marks come from the setup page of the scenario open.

use serde::Serialize;
use zd_core::recipe::owner_of;
use zd_core::{Body, ColumnValues, ObjectId, Project, is_owned_part};

use super::schedule_held::SetupCache;
use super::schedule_results::result_tables;
use super::schedule_setup::part_of;

/// A part under a scenario: its own table, or an input it reads, by id and name; none where it has none.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TreePart {
    pub part: String,
    pub id: Option<ObjectId>,
    pub name: Option<String>,
    /// Whether the scenario owns it (0130, decision 1), else it's an input any scenario may share.
    pub owned: bool,
}

/// A scenario as the tree shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TreeScenario {
    pub id: ObjectId,
    pub name: String,
    pub parts: Vec<TreePart>,
    /// The tables its last run wrote.
    pub results: usize,
}

/// An input under Inputs: the reserves table a scenario digs from (`deposit`), the dumps it tips to (0139), a calendars or downtime table, a
/// parameter table, a starting surface or a washability table (0135); with the scenarios that read it, in the project's order.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TreeInput {
    pub role: String,
    pub id: ObjectId,
    pub name: String,
    pub readers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ScheduleTreeView {
    pub scenarios: Vec<TreeScenario>,
    pub inputs: Vec<TreeInput>,
}

/// The parts the tree lists, in the setup's order, and the input role each shared one is listed under.
const TREE_PARTS: [(&str, Option<&str>); 32] = [
    ("table", Some("deposit")),
    ("dumps", Some("dumps")),
    ("surface", Some("surface")),
    ("calendars", Some("calendars")),
    ("downtime", Some("downtime")),
    ("processes", None),
    ("equipment", None),
    ("rates", None),
    ("paths", None),
    ("dependencies", None),
    ("sets", None),
    ("names", None),
    ("groups", None),
    ("sorts", None),
    ("periods", None),
    ("fields", None),
    ("products", None),
    ("prices", None),
    ("feed", None),
    ("plant", None),
    ("stockpiles", None),
    ("trucks", None),
    ("cycles", None),
    ("tips", None),
    ("releases", None),
    ("roads", None),
    ("speeds", None),
    ("costs", None),
    ("levers", None),
    ("cases", None),
    ("reports", None),
    ("washability", Some("washability")),
];

/// The roles in the order the tree lists them.
const ROLES: [&str; 7] = ["deposit", "dumps", "calendars", "downtime", "parameters", "surface", "washability"];

/// The Schedule side's tree (0130, S2).
pub fn schedule_tree(held: &SetupCache, project: &Project) -> ScheduleTreeView {
    // Schedules, tables and parameter tables: none of them a solid.
    let rest = held.rest(project);
    let mut scenarios = Vec::new();
    let mut inputs: Vec<TreeInput> = Vec::new();
    for o in rest.iter() {
        let Body::Schedule(s) = &o.body else { continue };
        let mut parts = Vec::new();
        for (part, role) in TREE_PARTS {
            let id = part_of(s, part);
            let found = id.and_then(|id| project.object(id));
            parts.push(TreePart { part: part.into(), id: found.map(|f| f.id), name: found.map(|f| f.name.clone()), owned: is_owned_part(part) });
            let (Some(role), Some(found)) = (role, found) else { continue };
            match inputs.iter_mut().find(|i| i.role == role && i.id == found.id) {
                Some(i) => i.readers.push(o.name.clone()),
                None => inputs.push(TreeInput { role: role.into(), id: found.id, name: found.name.clone(), readers: vec![o.name.clone()] }),
            }
        }
        scenarios.push(TreeScenario { id: o.id, name: o.name.clone(), parts, results: result_tables(rest.iter(), &o.name).len() });
    }
    // The parameter tables no reserves table owns: any scenario's setup cell may name one (`Area settings › lag_days`),
    // or a calculated column look one up; read by those whose own tables do.
    for o in rest.iter() {
        if !matches!(o.body, Body::ParameterTable(_)) || owner_of(&o.attributes).is_some() {
            continue;
        }
        let readers = rest
            .iter()
            .filter(|s| matches!(s.body, Body::Schedule(_)))
            .filter(|s| rest.iter().any(|t| owner_of(&t.attributes) == Some(s.id) && names_parameter_table(&t.body, o.id, &o.name)))
            .map(|s| s.name.clone())
            .collect();
        inputs.push(TreeInput { role: "parameters".into(), id: o.id, name: o.name.clone(), readers });
    }
    inputs.sort_by_key(|i| ROLES.iter().position(|r| *r == i.role).unwrap_or(ROLES.len()));
    ScheduleTreeView { scenarios, inputs }
}

/// Whether a table names a parameter table: a cell `Area settings › lag_days`, or a calculated column that reads it.
pub(crate) fn names_parameter_table(body: &Body, id: ObjectId, name: &str) -> bool {
    let Body::Table(t) = body else { return false };
    // `Area settings › n` or `Area settings > n`, as a whole cell or after a field (`Length: Area settings › length`), or in quotes
    // in a cell's formula.
    let names = |w: &String| [Some(w.as_str()), w.split_once(':').map(|(_, w)| w)].into_iter().flatten().any(|w| zd_sched::ParamRef::read(w).is_some_and(|p| p.table.eq_ignore_ascii_case(name))) || w.trim_start().starts_with('=') && w.contains(&format!("\"{name}\""));
    let in_cells = t.columns.iter().any(|c| matches!(&c.values, ColumnValues::Text(w) if w.iter().flatten().any(names)));
    in_cells || t.calculated.iter().any(|c| c.reads_parameters(id) || c.script.contains(&format!("\"{name}\"")))
}
