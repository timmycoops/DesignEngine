//! A template (the Build Plan's "Table calculations plan", TC7, `docs/decisions/0158-templates-hold-everything.md`): all a table
//! is worked out and scheduled by, kept in the library and put on another table, its fields matched to that table's own. What's
//! here makes one from a table and works out the changes that add one; `library.add` and `library_save` are in `recipe.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::recipe::{self, FieldNeeded, Held, HeldAs, HeldBody, LIBRARY_ITEM, LIBRARY_REVISION, LibraryFlow, LibraryItem, LibraryScenario, NamedTable, Template};
use zd_core::{AttrValue, Attributes, Body, CalculatedColumn, Change, ColumnKind, ColumnValues, Object, ObjectId, ObjectKind, ParameterTable, Project, Respell, RunStep, Table, TableColumn, TableIn, loads_in, lookups_in, scenarios_in};
use zd_sched::ParamRef;

use super::recipe::{flow_changes, flow_of, fold_made, map_keys, map_words, owned, owner_ranges, unique_name, unused_name};
use super::schedule::SCHEDULE_TABLE_ATTRIBUTE;
use super::schedule_named::{part_key, part_words};
use super::schedule_setup::{owned_by, part_of, set_part};
use super::template_names::{Names, named_in};
use super::template_structure as structure;
use crate::CommandError;
use crate::setup_numbers::formula_in;

/// The templates put on a table, as JSON: each with the revision it came from, its fields' matches and the parts taken.
pub const TEMPLATES: &str = "templates";

/// The most rows a table that's looked up may have and be kept in a template. Prices, a fleet and the like have tens.
const HELD_ROWS: usize = 5_000;

/// The scenario inputs a template holds. The table it digs, its dumps and its starting surface are a pit's own.
const INPUTS_HELD: [&str; 3] = ["calendars", "downtime", "washability"];

/// A part of a template that can be taken without the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplatePart {
    /// Its levels and fields, laid down on a table with no rows of its own (decision 0160).
    Structure,
    /// Its dataflow and the parameter tables it reads, and the rest of what its run does.
    Dataflow,
    /// Its formulas and measures.
    Formulas,
    /// Its views, charts and checks.
    Analysis,
    Scenarios,
}

/// A template noted on the table it was put on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateAdded {
    pub item: String,
    pub revision: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub map: BTreeMap<String, Option<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<TemplatePart>,
    /// What stands here for each thing the template has an id for, so the library's next revision finds it whatever it's called.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub made: BTreeMap<ObjectId, ObjectId>,
}

/// The templates a table has had put on it, in order.
pub fn templates_on(attributes: &Attributes) -> Vec<TemplateAdded> {
    match attributes.get(TEMPLATES) {
        Some(AttrValue::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// An object's name without the ` (table)` its own copies are given.
pub(super) fn base_name(name: &str) -> &str {
    name.find(" (").map_or(name, |i| &name[..i])
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("{n} {one}") } else { format!("{n} {one}s") }
}

/// The names of tables, scenarios and scripts a scenario's table reads from its cells.
fn names_in_cells(part: &str, t: &Table) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for c in &t.columns {
        let ColumnValues::Text(v) = &c.values else { continue };
        for w in v.iter().flatten() {
            if formula_in(w).is_some() {
                out.extend(lookups_in(w));
                out.extend(scenarios_in(w));
                out.extend(loads_in(w));
            } else if let Some(p) = ParamRef::read(w.rsplit_once(':').map_or(w.as_str(), |(_, v)| v)) {
                out.insert(p.table);
            } else if matches!(part, "levers" | "cases") && c.name.eq_ignore_ascii_case("part") && part_key(w).is_none() && !w.trim().is_empty() {
                out.insert(w.trim().to_string());
            }
        }
    }
    out
}

/// The object a name in a formula or a cell reads: a parameter table, then any other table, a scenario or a script.
fn read_by_name<'a>(project: &'a Project, name: &str) -> Option<&'a Arc<Object>> {
    let rank = |o: &Object| match &o.body {
        Body::ParameterTable(_) => 0,
        Body::Table(t) if !t.objects => 1,
        Body::Schedule(_) => 2,
        Body::Script(_) => 3,
        _ => 9,
    };
    project.objects().filter(|o| o.name.eq_ignore_ascii_case(name) && rank(o) < 9).min_by_key(|o| (rank(o), o.name != name))
}

/// What a table's formulas and scenarios read beside it, gathered as they're gone through.
struct Gather<'a> {
    project: &'a Project,
    table: ObjectId,
    ranges: &'a [zd_core::Range],
    /// What the template has already: the dataflow's tables and scripts, and the scenarios and their own tables.
    has: BTreeSet<ObjectId>,
    held: Vec<Held>,
    called: BTreeMap<ObjectId, String>,
    left: Vec<String>,
}

impl Gather<'_> {
    fn hold(&mut self, o: &Object, held_as: HeldAs, what: HeldBody) {
        self.held.push(Held { id: o.id, name: o.name.clone(), held_as, what });
    }

    /// Something `reader` reads: held, or said where it isn't.
    fn take(&mut self, id: ObjectId, reader: &str) {
        if id == self.table || self.called.contains_key(&id) {
            return;
        }
        let Some(o) = self.project.object(id) else { return self.left.push(format!("{reader} reads something since deleted")) };
        self.called.insert(id, o.name.clone());
        if self.has.contains(&id) {
            return;
        }
        let own = recipe::owner_of(&o.attributes) == Some(self.table);
        let not_kept = |why: &str| format!("{reader} reads {}, {why}: it isn't kept, and a project's own of that name is read where it has one", o.name);
        match &o.body {
            Body::ParameterTable(t) => self.hold(o, if own { HeldAs::Own } else { HeldAs::ByName }, HeldBody::ParameterTable(t.with_range_names(ranges_of(self.project, o, self.ranges)))),
            Body::Script(s) => {
                self.hold(o, HeldAs::ByName, HeldBody::Script((**s).clone()));
                for name in loads_in(&s.source) {
                    self.take_named(&name, &o.name);
                }
            }
            Body::Schedule(_) => self.left.push(not_kept("a scenario that digs another table")),
            Body::Table(_) if o.attributes.contains_key(SCHEDULE_TABLE_ATTRIBUTE) => self.left.push(not_kept("which a run writes")),
            Body::Table(t) if t.reserves_step().is_some() || t.inputs.iter().any(|i| matches!(i, TableIn::Solids(_) | TableIn::Table(_))) => self.left.push(not_kept("a table of its own blocks")),
            Body::Table(t) if t.rows() > HELD_ROWS => self.left.push(not_kept(&format!("a table of {} rows", t.rows()))),
            Body::Table(t) => {
                self.hold(o, HeldAs::ByName, HeldBody::Table(Box::new((**t).clone())));
                for c in &t.calculated {
                    self.formula(c, &o.name);
                }
            }
            _ => {}
        }
    }

    fn take_named(&mut self, name: &str, reader: &str) {
        if let Some(o) = read_by_name(self.project, name) {
            self.take(o.id, reader);
        }
    }

    fn formula(&mut self, c: &CalculatedColumn, reader: &str) {
        for &id in c.parameters.iter().chain(&c.lookups).chain(&c.scripts) {
            self.take(id, reader);
        }
    }
}

/// The ranges a parameter table's rows name: those of the table it belongs to, else of the one that reads it.
fn ranges_of<'a>(project: &'a Project, o: &Object, reader: &'a [zd_core::Range]) -> &'a [zd_core::Range] {
    if recipe::owner_of(&o.attributes).is_some() { owner_ranges(project, o) } else { reader }
}

/// The ids a library flow names, its add-ons' with them.
fn ids_named(flow: &LibraryFlow) -> Vec<ObjectId> {
    flow.names.keys().copied().chain(flow.add_ons.iter().flat_map(ids_named)).collect()
}

/// A table's template, and what of it isn't kept, in words.
pub(super) fn template_of(project: &Project, o: &Object, t: &Table) -> Result<(Template, Vec<String>), String> {
    let to_names = |when: &BTreeMap<String, String>| zd_core::ranges::to_names(&t.ranges, when);
    let mut g = Gather { project, table: o.id, ranges: &t.ranges, has: BTreeSet::new(), held: Vec::new(), called: BTreeMap::new(), left: Vec::new() };
    let mut out = Template { from: Some((o.id, o.name.clone())), ..Template::default() };
    structure::hold(project, t, &mut out, &mut g.left)?;
    for r in &out.rows {
        g.has.extend(ids_named(&r.flow));
        g.has.extend(r.tables.iter().flatten().filter_map(|x| x.id));
    }
    if let Some(setup) = t.setup() {
        let flow = flow_of(project, setup.dataflow)?;
        g.has.extend(ids_named(&flow));
        for &id in setup.tables.iter().flatten() {
            if let Some(x) = project.object(id)
                && let Body::ParameterTable(pt) = &x.body
            {
                out.tables.push(NamedTable { id: Some(id), name: base_name(&x.name).to_string(), table: pt.with_range_names(ranges_of(project, x, &t.ranges)) });
                g.has.insert(id);
            }
        }
        out.flow = Some(flow);
    }
    let scenarios: Vec<(&Arc<Object>, &zd_core::Schedule)> = project
        .objects()
        .filter_map(|x| match &x.body {
            Body::Schedule(s) if s.table == Some(o.id) => Some((x, &**s)),
            _ => None,
        })
        .collect();
    for (x, s) in &scenarios {
        g.has.insert(x.id);
        g.called.insert(x.id, x.name.clone());
        for (_, id) in s.owned_parts() {
            g.has.insert(id);
            g.called.extend(project.object(id).map(|p| (id, p.name.clone())));
        }
    }
    for c in &t.calculated {
        g.formula(c, &c.name);
    }
    for (x, s) in &scenarios {
        let mut schedule = (*s).clone();
        let mut parts = BTreeMap::new();
        for (part, id) in s.owned_parts() {
            let Some(Body::Table(p)) = project.object(id).map(|p| &p.body) else { continue };
            let reader = format!("{} {}", x.name, part_words(part));
            for name in names_in_cells(part, p) {
                g.take_named(&name, &reader);
            }
            for c in &p.calculated {
                g.formula(c, &reader);
            }
            parts.insert(part.to_string(), (**p).clone());
        }
        for part in INPUTS_HELD {
            let Some(i) = part_of(s, part).and_then(|id| project.object(id)) else { continue };
            if let Body::Table(p) = &i.body
                && !g.called.contains_key(&i.id)
            {
                g.called.insert(i.id, i.name.clone());
                g.hold(i, HeldAs::Input, HeldBody::Table(Box::new((**p).clone())));
            }
        }
        for (part, what) in [("dumps", "dumps"), ("surface", "starting surface")] {
            if let Some(i) = part_of(s, part).and_then(|id| project.object(id)) {
                g.left.push(format!("{}'s {what}, {}: a scenario made from it has none until it's picked", x.name, i.name));
                set_part(&mut schedule, part, None)?;
            }
        }
        schedule.table = None;
        out.scenarios.push(LibraryScenario { id: x.id, name: x.name.clone(), schedule, parts });
    }
    for id in g.has.clone() {
        g.called.extend(project.object(id).map(|x| (id, x.name.clone())));
    }
    out.ranges = t.ranges.iter().map(|r| zd_core::Range { words: to_names(&r.words), ..r.clone() }).collect();
    out.views = t.views.iter().map(|v| zd_core::TableView { when: to_names(&v.when), by: None, ..v.clone() }).collect();
    for c in &t.charts {
        if c.period.is_some_and(|p| !out.scenarios.iter().any(|s| s.id == p.scenario)) {
            g.left.push(format!("the chart {}, by when another table's scenario dug its rows", c.name));
            continue;
        }
        out.charts.push(zd_core::TableChart { when: to_names(&c.when), ..c.clone() });
    }
    out.checks = t.checks.iter().map(|c| crate::table_checks::portable(project, t, c)).collect();
    out.formulas = t.calculated.clone();
    out.needs = needs(t, &out);
    (out.held, out.called) = (g.held, g.called);
    if out.levels.is_empty() && out.flow.is_none() && out.formulas.is_empty() && out.scenarios.is_empty() && out.ranges.is_empty() && out.views.is_empty() && out.charts.is_empty() && out.checks.is_empty() {
        return Err(format!("{} has nothing to keep as a template: it has no levels, dataflow, formulas, scenarios, views, charts or checks", o.name));
    }
    Ok((out, g.left))
}

/// The fields and levels of its table a template reads and doesn't make by a formula of its own, in the table's order.
fn needs(t: &Table, template: &Template) -> Vec<FieldNeeded> {
    let levels = t.level_names();
    let mut known = levels.clone();
    for c in &t.columns {
        if !known.contains(&c.name) && !t.calculated.iter().any(|f| f.name == c.name) {
            known.push(c.name.clone());
        }
    }
    let mut read_by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut reads = |by: String, read: &dyn Fn(&Names<'_>)| {
        for n in named_in(&known, read) {
            read_by.entry(n).or_default().push(by.clone());
        }
    };
    for c in &template.formulas {
        reads(c.name.clone(), &|n| n.formula(&mut c.clone()));
    }
    for r in &template.ranges {
        reads(r.name.clone(), &|n| n.keys(&mut r.words.clone()));
    }
    for v in &template.views {
        reads(v.name.clone(), &|n| (n.view(&mut v.clone()), n.keys(&mut v.when.clone())).0);
    }
    for c in &template.charts {
        reads(c.name.clone(), &|n| (n.chart(&mut c.clone()), n.keys(&mut c.when.clone())).0);
    }
    for c in &template.checks {
        reads(c.name.clone(), &|n| (n.check(&mut c.clone()), n.keys(&mut c.when.clone())).0);
    }
    for s in &template.scenarios {
        for (part, p) in &s.parts {
            reads(format!("{} {}", s.name, part_words(part)), &|n| n.part(part, &mut p.clone()));
        }
    }
    let run = t.reserves_step().is_some();
    // A run on block solids writes what it interrogates too; from a CSV, those come with each table's own file.
    let interrogated = |c: &TableColumn| c.kind == ColumnKind::Source && t.solids_in().is_some() && c.name.starts_with(&format!("{}\\", super::table_csv_mapping::IMPORTED));
    known
        .iter()
        .filter_map(|name| {
            let read_by = read_by.remove(name)?;
            let c = t.columns.iter().find(|c| c.name == *name);
            let level = levels.contains(name);
            Some(FieldNeeded {
                name: name.clone(),
                unit: c.map(|c| c.unit.clone()).unwrap_or_default(),
                words: level || c.is_some_and(|c| matches!(c.values, ColumnValues::Text(_))),
                made: run && !level && c.is_some_and(|c| c.kind == ColumnKind::Written || interrogated(c)),
                read_by,
            })
        })
        .collect()
}

/// What saving a table as a template would keep, and what it wouldn't, a line each.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TemplateHolds {
    pub holds: Vec<String>,
    pub left: Vec<String>,
}

pub fn template_holds(project: &Project, table: ObjectId) -> Result<TemplateHolds, String> {
    let o = project.object(table).ok_or("no such table")?;
    let Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let (template, left) = template_of(project, o, t)?;
    Ok(TemplateHolds { holds: holds(&template), left })
}

/// What a template holds, a line each part.
pub(super) fn holds(t: &Template) -> Vec<String> {
    let mut out = Vec::new();
    if !t.levels.is_empty() {
        let levels = t.levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" › ");
        out.push(if t.fields.is_empty() { format!("the levels {levels}") } else { format!("the levels {levels} and {}", plural(t.fields.len(), "field")) });
    }
    if let Some(f) = &t.flow {
        let tables = f.tables.len() + t.tables.iter().filter(|x| !x.id.is_some_and(|id| f.names.contains_key(&id))).count();
        out.push(if tables == 0 { format!("the dataflow {}", f.name) } else { format!("the dataflow {} and {}", f.name, plural(tables, "parameter table")) });
    }
    out.extend((!t.interrogate.is_empty()).then(|| "Interrogate, on the seam model each pit has".to_string()));
    out.extend(t.rows.iter().map(|r| format!("the row dataflow {}", r.flow.name)));
    let measures = t.formulas.iter().filter(|c| c.measure).count();
    let made: Vec<String> = [(t.formulas.len() - measures, "formula"), (measures, "measure"), (t.ranges.len(), "range"), (t.views.len(), "view"), (t.charts.len(), "chart"), (t.checks.len(), "check")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| plural(n, what))
        .collect();
    if !made.is_empty() {
        out.push(made.join(", "));
    }
    out.extend(t.scenarios.iter().map(|s| format!("the scenario {}, {}", s.name, plural(s.parts.len(), "table"))));
    if !t.held.is_empty() {
        out.push(format!("{} they read: {}", plural(t.held.len(), "table or script").replace("table or scripts", "tables and scripts"), t.held.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    out
}

/// What a field of another table a template's own may be matched to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldChoice {
    pub name: String,
    pub unit: String,
    pub words: bool,
}

/// A field a template reads and where it goes on the table it's being put on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldMatch {
    #[serde(flatten)]
    pub field: FieldNeeded,
    /// The table's own it goes to, or none: left as it's written, and what reads it says so.
    pub to: Option<String>,
}

/// A table's levels and columns, its formulas among them, a template's fields may be matched to.
pub(super) fn field_choices(t: &Table) -> Vec<FieldChoice> {
    let mut out: Vec<FieldChoice> = t.level_names().into_iter().map(|name| FieldChoice { name, unit: String::new(), words: true }).collect();
    let columns = t.columns.iter().map(|c| (&c.name, &c.unit, matches!(c.values, ColumnValues::Text(_)))).chain(t.calculated.iter().map(|c| (&c.name, &c.unit, c.words)));
    for (name, unit, words) in columns {
        if !out.iter().any(|c| c.name == *name) {
            out.push(FieldChoice { name: name.clone(), unit: unit.clone(), words });
        }
    }
    out
}

/// Each field a template needs of this table, where `map` puts it, else where the table has it by name. One its dataflow
/// writes isn't asked for where the dataflow comes too.
pub(super) fn field_matches(t: &Template, choices: &[FieldChoice], map: &BTreeMap<String, Option<String>>, with_flow: bool) -> Vec<FieldMatch> {
    t.needs
        .iter()
        .filter(|f| !(f.made && with_flow))
        .map(|f| {
            let to = match map.iter().find(|(k, _)| k.eq_ignore_ascii_case(&f.name)) {
                Some((_, to)) => to.clone(),
                None => choices.iter().find(|c| c.name == f.name).or_else(|| choices.iter().find(|c| c.name.eq_ignore_ascii_case(&f.name))).map(|c| c.name.clone()),
            };
            FieldMatch { field: f.clone(), to }
        })
        .collect()
}

/// The parts a template has to give, of those asked for (all of them where none is).
pub(super) fn parts_of(t: &Template, asked: &[TemplatePart]) -> Vec<TemplatePart> {
    [
        (TemplatePart::Structure, !t.levels.is_empty()),
        (TemplatePart::Dataflow, t.flow.is_some()),
        (TemplatePart::Formulas, !t.formulas.is_empty()),
        (TemplatePart::Analysis, !(t.views.is_empty() && t.charts.is_empty() && t.checks.is_empty() && t.ranges.is_empty())),
        (TemplatePart::Scenarios, !t.scenarios.is_empty()),
    ]
    .into_iter()
    .filter(|(p, has)| *has && (asked.is_empty() || asked.contains(p)))
    .map(|(p, _)| p)
    .collect()
}

/// Names given out as a template is added: one nothing in the project, nor anything made with it, has.
struct Free<'a> {
    project: &'a Project,
    given: BTreeSet<String>,
}

impl Free<'_> {
    fn name(&mut self, wanted: &str) -> String {
        let taken = |n: &str| self.given.contains(&n.to_lowercase()) || self.project.objects().any(|o| o.name.eq_ignore_ascii_case(n));
        let name = std::iter::once(wanted.to_string()).chain((2..).map(|k| format!("{wanted} {k}"))).find(|n| !taken(n)).expect("a free name");
        self.given.insert(name.to_lowercase());
        name
    }
}

/// What a template reads by id or by name of what it holds, for the parts taken: followed through the tables it holds.
fn wanted(t: &Template, parts: &[TemplatePart]) -> BTreeSet<ObjectId> {
    let by_name = |name: &str| t.called.iter().filter(move |(_, n)| n.eq_ignore_ascii_case(name)).map(|(id, _)| *id).collect::<Vec<_>>();
    let of = |c: &CalculatedColumn| c.parameters.iter().chain(&c.lookups).chain(&c.scripts).copied().collect::<Vec<_>>();
    let mut next: Vec<ObjectId> = Vec::new();
    if parts.contains(&TemplatePart::Formulas) {
        next.extend(t.formulas.iter().flat_map(of));
    }
    if parts.contains(&TemplatePart::Scenarios) {
        for s in &t.scenarios {
            next.extend(INPUTS_HELD.iter().filter_map(|p| part_of(&s.schedule, p)));
            for (part, p) in &s.parts {
                next.extend(names_in_cells(part, p).iter().flat_map(|n| by_name(n)));
                next.extend(p.calculated.iter().flat_map(of));
            }
        }
    }
    let mut out = BTreeSet::new();
    while let Some(id) = next.pop() {
        if !out.insert(id) {
            continue;
        }
        match t.held.iter().find(|h| h.id == id).map(|h| &h.what) {
            Some(HeldBody::Table(x)) => next.extend(x.calculated.iter().flat_map(of)),
            Some(HeldBody::Script(s)) => next.extend(loads_in(&s.source).iter().flat_map(|n| by_name(n))),
            _ => {}
        }
    }
    out
}

/// A template put on a table: the table as it becomes, the other objects made, what was added and what to say of it.
pub(super) struct Placed {
    pub table: Table,
    pub changes: Vec<Change>,
    pub added: Vec<String>,
    pub said: Vec<String>,
    /// Every field matched, as asked or as found, and what stands here for what the template has an id for.
    pub map: BTreeMap<String, Option<String>>,
    pub ids: BTreeMap<ObjectId, ObjectId>,
    /// The scenarios it has that were made here before: its own tables as they're spelled here, by the scenario and the part.
    pub scenarios: Vec<(ObjectId, LibraryScenario)>,
}

/// How a template is to be put on: the fields matched, the parts taken (all where it's empty), and what an earlier revision made.
#[derive(Default)]
pub(super) struct Ask<'a> {
    pub map: BTreeMap<String, Option<String>>,
    pub parts: &'a [TemplatePart],
    pub made: BTreeMap<ObjectId, ObjectId>,
    /// The seam model its blocks are interrogated on and stacked by, where the table takes its steps.
    pub model: Option<ObjectId>,
    /// What this pit calls each attribute its dataflow reads, where that's another name.
    pub reads: BTreeMap<String, String>,
}

fn left_out(name: &str, left: &[String]) -> Option<String> {
    (!left.is_empty()).then(|| format!("{name}: {} left out ({})", plural(left.len(), "row"), left.join("; ")))
}

/// A template put on a table, its fields and keys as the table has them.
pub(super) fn place(project: &Project, object: &Object, table: &Table, item: &LibraryItem, t: &Template, ask: &Ask<'_>) -> Result<Placed, CommandError> {
    let map = &ask.map;
    let mut parts = parts_of(t, ask.parts);
    let (mut said, mut changes, mut added) = (Vec::new(), Vec::new(), Vec::new());
    let mut free = Free { project, given: BTreeSet::new() };
    let mut chosen = BTreeSet::new();
    if parts.contains(&TemplatePart::Structure) && !structure::takes_structure(table, t) {
        parts.retain(|p| *p != TemplatePart::Structure);
        if ask.parts.contains(&TemplatePart::Structure) {
            let why = structure::has_its_own(&object.name, table).unwrap_or_else(|| format!("{} has rows of its own", object.name));
            return Err(CommandError::Invalid(format!("the template's levels and fields go on a table with none: {why}")));
        }
    }
    // A table with no reserves step is given one, where its rows are to come from solids.
    let new_step = parts.contains(&TemplatePart::Dataflow) && table.reserves_step().is_none();
    if new_step && let Some(why) = structure::has_its_own(&object.name, table) {
        parts.retain(|p| *p != TemplatePart::Dataflow);
        if parts.is_empty() {
            return Err(CommandError::Invalid(why));
        }
        said.push(format!("its dataflow wasn't added: {why}"));
    }
    if parts.is_empty() {
        return Err(CommandError::Invalid(format!("{} has none of the parts asked for", item.name)));
    }
    let takes = |p: TemplatePart| parts.contains(&p);
    let new_step = new_step && takes(TemplatePart::Dataflow);
    // Its levels and fields first, so all that's read below is matched to the table as it becomes.
    let (row_names, row_fields) = if new_step { structure::row_names(project, t, &mut chosen) } else { Default::default() };
    let laid;
    let table = if takes(TemplatePart::Structure) {
        laid = structure::built(table, t, &row_fields).map_err(CommandError::Invalid)?;
        let fields = laid.columns.len().saturating_sub(laid.levels.len());
        added.push(format!("the levels {} and {}", laid.level_names().join(" › "), plural(fields, "field")));
        &laid
    } else {
        table
    };
    let mut asked = map.clone();
    asked.extend(row_fields.iter().filter(|(was, _)| !map.keys().any(|k| k.eq_ignore_ascii_case(was))).map(|(was, now)| (was.clone(), Some(now.clone()))));
    let map = &asked;
    let matches = field_matches(t, &field_choices(table), map, takes(TemplatePart::Dataflow));
    // One map for what rows are keyed by and what's read: as asked, then each field where it was found.
    let mut map = map.clone();
    map.retain(|k, _| row_fields.contains_key(k) || matches.iter().any(|m| m.field.name.eq_ignore_ascii_case(k)) || !t.needs.iter().any(|f| f.name.eq_ignore_ascii_case(k)));
    for m in &matches {
        if let Some(to) = &m.to
            && !map.keys().any(|k| k.eq_ignore_ascii_case(&m.field.name))
        {
            map.insert(m.field.name.clone(), Some(to.clone()));
        }
    }
    let map = &map;
    let column = |n: &str| map.iter().find(|(k, _)| k.as_str() == n).or_else(|| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(n))).and_then(|(_, to)| to.clone()).filter(|to| to != n);
    let known: Vec<String> = map.keys().cloned().collect();
    let mark = |a: &mut Attributes| {
        a.insert(LIBRARY_ITEM.into(), AttrValue::Text(item.name.clone()));
        a.insert(LIBRARY_REVISION.into(), AttrValue::Number(item.revision as f64));
    };
    let mut next = table.clone();
    // The ids it has for things, each to what stands for it here, and the names that changed.
    let mut ids: BTreeMap<ObjectId, ObjectId> = ask.made.iter().filter(|(_, here)| project.object(**here).is_some()).map(|(a, b)| (*a, *b)).collect();
    ids.extend(t.from.iter().map(|(id, _)| (*id, object.id)));
    let mut renamed: BTreeMap<String, String> = t.from.iter().filter(|(_, n)| *n != object.name).map(|(_, n)| (n.clone(), object.name.clone())).collect();
    let mut scenarios_renamed: BTreeMap<String, String> = BTreeMap::new();
    let mut scenario_names = Vec::new();
    if takes(TemplatePart::Scenarios) {
        for s in &t.scenarios {
            if let Some(o) = ids.get(&s.id).and_then(|id| project.object(*id)) {
                if o.name != s.name {
                    scenarios_renamed.insert(s.name.clone(), o.name.clone());
                }
                scenario_names.push((o.name.clone(), BTreeMap::new()));
                continue;
            }
            let name = free.name(&s.name);
            ids.insert(s.id, ObjectId::new());
            let mut tables = BTreeMap::new();
            for part in s.parts.keys() {
                let part_name = free.name(&format!("{name} {part}"));
                if let Some(old) = part_of(&s.schedule, part) {
                    ids.insert(old, ObjectId::new());
                    renamed.extend(t.called.get(&old).filter(|n| **n != part_name).map(|n| (n.clone(), part_name.clone())));
                }
                tables.insert(part.clone(), part_name);
            }
            if name != s.name {
                said.push(format!("the scenario {} is {name} here: the project has something called {}", s.name, s.name));
                scenarios_renamed.insert(s.name.clone(), name.clone());
            }
            scenario_names.push((name, tables));
        }
    }
    // Its ranges first, so what filters by one finds it (0113): one the table has the same is the table's own. `theirs` is the
    // ranges by the names the template has for them, so its rows and filters read its own where the table has another so named.
    let mut theirs = next.ranges.clone();
    for r in &t.ranges {
        let (words, left) = map_words(&theirs, &r.words, map);
        if next.ranges.iter().any(|have| have.name.eq_ignore_ascii_case(&r.name) && have.words == words && have.nodes == r.nodes) {
            continue;
        }
        let name = unused_name(next.ranges.iter().map(|x| x.name.as_str()), &r.name);
        said.extend(left.into_iter().map(|l| format!("range {name}: {l}")));
        if name != r.name {
            said.push(format!("the table has another range {}: the template's is {name}", r.name));
            if takes(TemplatePart::Scenarios) && !t.scenarios.is_empty() {
                said.push(format!("its scenarios' tables that name range {} read the table's own", r.name));
            }
        }
        let range = zd_core::Range { id: ObjectId::new(), name, words, nodes: r.nodes.clone() };
        theirs.retain(|x| !x.name.eq_ignore_ascii_case(&r.name));
        theirs.push(zd_core::Range { name: r.name.clone(), ..range.clone() });
        next.ranges.push(range);
    }
    if takes(TemplatePart::Dataflow)
        && let Some(flow) = &t.flow
    {
        let (id, add_ons) = flow_changes(project, flow, object.id, item, map, &theirs, &mut chosen, &mut changes, &mut said, &mut ids);
        let add_ons = fold_made(&mut changes, id, &add_ons, &mut said);
        let mut list = Vec::new();
        for x in &t.tables {
            // One its dataflow reads as well is made once.
            if let Some(made) = x.id.and_then(|old| ids.get(&old)) {
                list.push(*made);
                continue;
            }
            let made = own_table(project, object.id, &x.name, &x.table, map, &theirs, &mark, &mut chosen, &mut changes, &mut said);
            ids.extend(x.id.map(|old| (old, made)));
            list.push(made);
        }
        if new_step {
            let (sources, interrogate) = structure::read_by_their_names(t, &ask.reads).map_err(CommandError::Invalid)?;
            let model = ask.model.or_else(|| next.steps.iter().find_map(|s| if let RunStep::Interrogate(i) = s { Some(i.model) } else { None }));
            if !next.steps.iter().any(|s| matches!(s, RunStep::Interrogate(_))) {
                match model {
                    Some(model) => next.steps.extend(interrogate.into_iter().map(|i| RunStep::Interrogate(zd_core::InterrogateStep { model, ..i }))),
                    None if !interrogate.is_empty() => said.push("its Interrogate step wasn't added: no seam model was named".into()),
                    None => {}
                }
            }
            let parameters = t.reserves.parameters.as_ref().map(|x| placed_rows("its own parameter rows", x, map, &theirs, &mut said));
            let stack = if model.is_some() { Vec::new() } else { t.reserves.stack.clone() };
            next.steps.push(RunStep::Reserves(zd_core::ReservesStep { dataflow: id, add_ons: None, tables: None, model, stack, parameters, sources }));
            for (r, name) in t.rows.iter().zip(&row_names) {
                let (flow, _) = flow_changes(project, &r.flow, object.id, item, map, &theirs, &mut chosen, &mut changes, &mut said, &mut ids);
                for c in &mut changes {
                    if let Change::CreateAs { id, name: made, .. } = c
                        && *id == flow
                    {
                        *made = name.clone();
                    }
                }
                let tables = r.tables.as_ref().map(|list| {
                    list.iter()
                        .map(|x| match x.id.and_then(|old| ids.get(&old)) {
                            Some(made) => *made,
                            None => {
                                let made = own_table(project, object.id, &x.name, &x.table, map, &theirs, &mark, &mut chosen, &mut changes, &mut said);
                                ids.extend(x.id.map(|old| (old, made)));
                                made
                            }
                        })
                        .collect()
                });
                let (range, left) = map_words(&theirs, &r.range, map);
                said.extend(left.into_iter().map(|l| format!("{name}: {l}")));
                next.steps.push(RunStep::Rows(zd_core::RowDataflow { dataflow: flow, tables, range }));
                added.push(format!("the row dataflow {name}"));
            }
        } else if !t.rows.is_empty() {
            said.push(format!("its {} {} left out: the table has steps of its own", plural(t.rows.len(), "row dataflow"), if t.rows.len() == 1 { "is" } else { "are" }));
        }
        let s = next.reserves_step_mut().expect("a reserves step");
        s.dataflow = id;
        s.add_ons = add_ons;
        // One with no list of its own runs on its dataflow's tables, as the table it was saved from did.
        s.tables = (!list.is_empty()).then_some(list);
        added.push("its dataflow".to_string());
    }
    // What its formulas and scenarios read beside the table: the project's own where it has one, else made.
    let wanted = wanted(t, &parts);
    let mut keyed_here: BTreeSet<String> = BTreeSet::new();
    let mut made_tables: Vec<(ObjectId, String, Table, Attributes)> = Vec::new();
    for &old in &wanted {
        if ids.contains_key(&old) {
            keyed_here.extend(t.called.get(&old).cloned());
            continue;
        }
        let Some(called) = t.called.get(&old) else { continue };
        let held = t.held.iter().find(|h| h.id == old);
        let here: Vec<&Arc<Object>> = project.objects().filter(|o| o.name.eq_ignore_ascii_case(called)).collect();
        match held.map(|h| (h.held_as, &h.what)) {
            Some((HeldAs::ByName, what)) => {
                let same_kind = |o: &&&Arc<Object>| matches!((&o.body, what), (Body::ParameterTable(_), HeldBody::ParameterTable(_)) | (Body::Table(_), HeldBody::Table(_)) | (Body::Script(_), HeldBody::Script(_)));
                if let Some(o) = here.iter().find(same_kind) {
                    let differs = match (&o.body, what) {
                        (Body::ParameterTable(a), HeldBody::ParameterTable(b)) => a.with_range_names(ranges_of(project, o, &table.ranges)) != *b,
                        (Body::Table(a), HeldBody::Table(b)) => a.columns != b.columns,
                        (Body::Script(a), HeldBody::Script(b)) => a.as_ref() != b,
                        _ => false,
                    };
                    if differs {
                        said.push(format!("{} differs from the template's: the project's is read", o.name));
                    }
                    ids.insert(old, o.id);
                    continue;
                }
                let id = ObjectId::new();
                ids.insert(old, id);
                let mut attributes = Attributes::new();
                mark(&mut attributes);
                match what {
                    HeldBody::ParameterTable(x) => {
                        let mapped = placed_rows(called, x, map, &theirs, &mut said);
                        keyed_here.insert(called.clone());
                        changes.push(Change::CreateAs { id, name: called.clone(), layer: "tables".into(), attributes, body: Body::ParameterTable(Arc::new(mapped)) });
                    }
                    HeldBody::Table(x) => made_tables.push((id, called.clone(), (**x).clone(), attributes)),
                    HeldBody::Script(x) => changes.push(Change::CreateAs { id, name: called.clone(), layer: "scripts".into(), attributes: Attributes::new(), body: Body::Script(Arc::new(x.clone())) }),
                }
                said.push(format!("{called} was made: the project had none"));
            }
            Some((HeldAs::Input, HeldBody::Table(x))) => {
                if let Some(o) = here.iter().find(|o| matches!(&o.body, Body::Table(a) if a.columns == x.columns)) {
                    ids.insert(old, o.id);
                    continue;
                }
                let name = free.name(called);
                said.push(if name == *called { format!("{called} was made for any scenario to share") } else { format!("{name} was made beside the project's {called}, which differs") });
                let id = ObjectId::new();
                ids.insert(old, id);
                let mut attributes = Attributes::new();
                mark(&mut attributes);
                made_tables.push((id, name, (**x).clone(), attributes));
            }
            Some((_, HeldBody::ParameterTable(x))) => {
                let id = own_table(project, object.id, base_name(called), x, map, &theirs, &mark, &mut chosen, &mut changes, &mut said);
                ids.insert(old, id);
                keyed_here.insert(called.clone());
            }
            Some(_) => {}
            None => {
                // One of its dataflow's, where that isn't taken: this table's own of the same name, else made for it.
                let flow_table = t.tables.iter().find(|x| x.id == Some(old)).or_else(|| t.flow.as_ref().and_then(|f| table_in(f, old)));
                if let Some(x) = flow_table {
                    let refs = recipe::recipe_of(project, table);
                    let own = refs.all().filter_map(|id| project.object(id)).find(|o| matches!(o.body, Body::ParameterTable(_)) && base_name(&o.name).eq_ignore_ascii_case(&x.name));
                    let id = match own {
                        Some(o) => o.id,
                        None => {
                            keyed_here.insert(called.clone());
                            own_table(project, object.id, &x.name, &x.table, map, &theirs, &mark, &mut chosen, &mut changes, &mut said)
                        }
                    };
                    ids.insert(old, id);
                } else if let Some(o) = read_by_name(project, called) {
                    ids.insert(old, o.id);
                } else {
                    said.push(format!("it reads {called}, which the template doesn't hold and this project hasn't"));
                }
            }
        }
    }
    // What each thing it names is called here.
    for (old, called) in &t.called {
        let here = ids.get(old).and_then(|id| {
            changes.iter().find_map(|c| match c {
                Change::CreateAs { id: made, name, .. } if made == id => Some(name.clone()),
                _ => None,
            })
            .or_else(|| made_tables.iter().find(|(made, ..)| made == id).map(|(_, name, ..)| name.clone()))
            .or_else(|| project.object(*id).map(|o| o.name.clone()))
        });
        if let Some(name) = here
            && name != *called
        {
            renamed.insert(called.clone(), name);
        }
    }
    let changed = |names: &BTreeMap<String, String>, n: &str| names.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.clone());
    let table_name = |n: &str| changed(&renamed, n);
    let scenario_name = |n: &str| changed(&scenarios_renamed, n);
    let key = |of: &str, k: &str| {
        let to = column(k)?;
        if keyed_here.iter().any(|n| n.eq_ignore_ascii_case(of)) {
            return Some(to);
        }
        // The project's own table is keyed as it is: by what the field is here where it has that.
        let Some(Body::ParameterTable(p)) = read_by_name(project, &table_name(of).unwrap_or_else(|| of.to_string())).map(|o| &o.body) else { return None };
        p.filters.iter().any(|f| f.eq_ignore_ascii_case(&to)).then_some(to)
    };
    // The project's own table, matched to the whole row, goes by what the template calls it: losses by Seam, here Ply.
    let beside = |of: &str| {
        if keyed_here.iter().any(|n| n.eq_ignore_ascii_case(of)) {
            return Vec::new();
        }
        let Some(Body::ParameterTable(p)) = read_by_name(project, &table_name(of).unwrap_or_else(|| of.to_string())).map(|o| &o.body) else { return Vec::new() };
        let has = |n: &str| table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(n)) || table.calculated.iter().any(|c| c.name.eq_ignore_ascii_case(n));
        p.filters.iter().filter(|f| !has(f)).filter_map(|f| Some((f.clone(), column(f).filter(|to| !p.filters.iter().any(|f| f.eq_ignore_ascii_case(to)))?))).collect()
    };
    let names = Names { known: &known, to: Respell { column: &column, table: &table_name, scenario: &scenario_name, key: &key, beside: &beside } };
    // A held table's own formulas read its own columns: only what they look up is spelled as it is here.
    let own_column = |_: &str| None;
    let held_names = Names { known: &[], to: Respell { column: &own_column, beside: &|_| Vec::new(), ..names.to } };
    for (id, name, mut x, attributes) in made_tables {
        for c in &mut x.calculated {
            held_names.formula(c);
            recipe::repoint_formula(c, &ids);
        }
        changes.push(Change::CreateAs { id, name, layer: "tables".into(), attributes, body: Body::Table(Arc::new(x)) });
    }
    // A row dataflow that reads another's fields, where that one goes by another name here.
    if new_step && !row_fields.is_empty() {
        let rows: BTreeSet<ObjectId> = next.steps.iter().filter_map(|s| if let RunStep::Rows(r) = s { Some(r.dataflow) } else { None }).collect();
        for c in &mut changes {
            if let Change::CreateAs { id, body: Body::Dataflow(d), .. } = c
                && rows.contains(id)
            {
                let mut spelled = (**d).clone();
                for f in spelled.steps.iter_mut().filter_map(|s| s.formula.as_mut()) {
                    if let Some(s) = zd_core::respelled(&f.script, &names.to) {
                        f.script = s;
                    }
                }
                *d = Arc::new(spelled);
            }
        }
    }
    if takes(TemplatePart::Formulas) {
        add_formulas(&mut next, t, &names, &ids, &mut added, &mut said);
    }
    if takes(TemplatePart::Analysis) {
        add_analysis(project, &mut next, t, map, &theirs, &names, &ids, &mut added, &mut said);
    }
    let mut here_before = Vec::new();
    for (s, (name, tables)) in t.scenarios.iter().zip(scenario_names) {
        let me = ids[&s.id];
        if project.object(me).is_some() {
            let mut s = s.clone();
            for (part, p) in &mut s.parts {
                names.part(part, p);
                p.calculated.iter_mut().for_each(|c| recipe::repoint_formula(c, &ids));
            }
            here_before.push((me, s));
            continue;
        }
        let mut schedule = s.schedule.clone();
        for (part, _) in s.schedule.parts() {
            set_part(&mut schedule, part, None).map_err(CommandError::Invalid)?;
        }
        for (part, p) in &s.parts {
            let mut p = p.clone();
            names.part(part, &mut p);
            p.calculated.iter_mut().for_each(|c| recipe::repoint_formula(c, &ids));
            let id = part_of(&s.schedule, part).and_then(|old| ids.get(&old).copied()).unwrap_or_default();
            changes.push(Change::CreateAs { id, name: tables[part].clone(), layer: "schedules".into(), attributes: owned_by(me, Attributes::new()), body: Body::Table(Arc::new(p)) });
            set_part(&mut schedule, part, Some(id)).map_err(CommandError::Invalid)?;
        }
        for part in INPUTS_HELD {
            set_part(&mut schedule, part, part_of(&s.schedule, part).and_then(|old| ids.get(&old).copied())).map_err(CommandError::Invalid)?;
        }
        schedule.table = Some(object.id);
        let mut attributes = Attributes::new();
        mark(&mut attributes);
        added.push(format!("the scenario {name}"));
        changes.push(Change::CreateAs { id: me, name, layer: "schedules".into(), attributes, body: Body::Schedule(Arc::new(schedule)) });
    }
    let missing: Vec<String> = matches.iter().filter(|m| m.to.is_none()).map(|m| format!("{} ({})", m.field.name, m.field.read_by.join(", "))).collect();
    if !missing.is_empty() {
        said.push(format!("{} this table hasn't, left as written: {}", plural(missing.len(), "field"), missing.join("; ")));
    }
    let have = table.level_names();
    // Said as it's first put on, not again as its next revision is.
    if ask.made.is_empty() && !t.levels.is_empty() && !t.levels.iter().all(|l| have.iter().any(|h| h.eq_ignore_ascii_case(&column(&l.name).unwrap_or_else(|| l.name.clone())))) {
        said.push(format!("the template expects levels {} and this table has {}", t.levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" › "), have.join(" › ")));
    }
    Ok(Placed { table: next, changes, added, said, map: map.clone(), ids, scenarios: here_before })
}

/// A parameter table's rows put on a table: their keys mapped, and the ranges they name found by name and kept by id (0157).
fn placed_rows(name: &str, x: &ParameterTable, map: &BTreeMap<String, Option<String>>, ranges: &[zd_core::Range], said: &mut Vec<String>) -> ParameterTable {
    let (mapped, left) = map_keys(x, map);
    said.extend(left_out(name, &left));
    let (mapped, unknown) = mapped.with_range_ids(ranges);
    said.extend(unknown.into_iter().map(|u| format!("{name}: {u}")));
    mapped
}

/// A parameter table made for the table, its keys mapped.
#[allow(clippy::too_many_arguments)]
fn own_table(project: &Project, owner: ObjectId, name: &str, x: &ParameterTable, map: &BTreeMap<String, Option<String>>, ranges: &[zd_core::Range], mark: &dyn Fn(&mut Attributes), chosen: &mut BTreeSet<String>, changes: &mut Vec<Change>, said: &mut Vec<String>) -> ObjectId {
    let mapped = placed_rows(name, x, map, ranges, said);
    let id = ObjectId::new();
    let mut attributes = owned(&Attributes::new(), owner);
    mark(&mut attributes);
    changes.push(Change::CreateAs { id, name: unique_name(project, ObjectKind::ParameterTable, name, chosen), layer: "tables".into(), attributes, body: Body::ParameterTable(Arc::new(mapped)) });
    id
}

/// The parameter table a library flow holds by the id it had.
fn table_in(flow: &LibraryFlow, id: ObjectId) -> Option<&NamedTable> {
    flow.names.get(&id).and_then(|n| flow.tables.iter().find(|t| t.name.eq_ignore_ascii_case(n))).or_else(|| flow.add_ons.iter().find_map(|a| table_in(a, id)))
}

/// The template's formulas put on the table, one whose name the table has already left as the table's own.
fn add_formulas(next: &mut Table, t: &Template, names: &Names<'_>, ids: &BTreeMap<ObjectId, ObjectId>, added: &mut Vec<String>, said: &mut Vec<String>) {
    let has = |next: &Table, n: &str| next.columns.iter().any(|c| c.name.eq_ignore_ascii_case(n)) || next.calculated.iter().any(|c| c.name.eq_ignore_ascii_case(n)) || next.is_level(n);
    let (mut taken, mut new) = (Vec::new(), Vec::new());
    for c in &t.formulas {
        if has(next, &c.name) {
            taken.push(c.name.clone());
            continue;
        }
        let mut c = c.clone();
        names.formula(&mut c);
        recipe::repoint_formula(&mut c, ids);
        new.push(c);
    }
    if !taken.is_empty() {
        said.push(format!("the table has {} already, so its own {} kept", taken.join(", "), if taken.len() == 1 { "is" } else { "are" }));
    }
    // One weighted by a field that isn't here, or doesn't add up, can't go on: what's weighted by it can't either.
    let mut all = next.clone();
    all.calculated.extend(new.iter().cloned());
    while let Err(why) = all.check_rules() {
        let Some(at) = new.iter().position(|c| {
            let mut without = all.clone();
            without.calculated.retain(|x| x.name != c.name);
            without.check_rules().as_ref().err() != Some(&why)
        }) else {
            break;
        };
        let gone = new.remove(at);
        said.push(format!("{} wasn't added: {why}", gone.name));
        all.calculated.retain(|c| c.name != gone.name);
    }
    let measures = new.iter().filter(|c| c.measure).count();
    added.extend((new.len() > measures).then(|| plural(new.len() - measures, "formula")));
    added.extend((measures > 0).then(|| plural(measures, "measure")));
    next.calculated.extend(new);
}

/// The template's views, charts and checks put on the table, their words finding its ranges by name (0117).
#[allow(clippy::too_many_arguments)]
fn add_analysis(project: &Project, next: &mut Table, t: &Template, map: &BTreeMap<String, Option<String>>, theirs: &[zd_core::Range], names: &Names<'_>, ids: &BTreeMap<ObjectId, ObjectId>, added: &mut Vec<String>, said: &mut Vec<String>) {
    for v in &t.views {
        let (when, left) = map_words(theirs, &v.when, map);
        let name = unused_name(next.views.iter().map(|x| x.name.as_str()), &v.name);
        said.extend(left.into_iter().map(|l| format!("view {name}: {l}")));
        let mut v = zd_core::TableView { id: ObjectId::new(), name, when, ..v.clone() };
        names.view(&mut v);
        next.views.push(v);
    }
    let mut charts = 0;
    for c in &t.charts {
        let (when, left) = map_words(theirs, &c.when, map);
        let name = unused_name(next.charts.iter().map(|x| x.name.as_str()), &c.name);
        let period = match c.period {
            Some(p) => match ids.get(&p.scenario) {
                Some(&scenario) => Some(zd_core::ByPeriod { scenario, ..p }),
                None => {
                    said.push(format!("the chart {} wasn't added: it goes by when a scenario dug its rows, and no scenario was added", c.name));
                    continue;
                }
            },
            None => None,
        };
        said.extend(left.into_iter().map(|l| format!("chart {name}: {l}")));
        let mut c = zd_core::TableChart { id: ObjectId::new(), name, when, period, ..c.clone() };
        names.chart(&mut c);
        next.charts.push(c);
        charts += 1;
    }
    for c in &t.checks {
        let (when, left) = map_words(theirs, &c.when, map);
        let name = unused_name(next.checks.iter().map(|x| x.name.as_str()), &c.name);
        said.extend(left.into_iter().map(|l| format!("check {name}: {l}")));
        let (against, other) = crate::table_checks::placed_against(project, c.against.as_ref());
        said.extend(other.map(|o| format!("check {name}: {o}")));
        let mut c = zd_core::TableCheck { id: ObjectId::new(), name, when, against, ..c.clone() };
        names.check(&mut c);
        next.checks.push(c);
    }
    added.extend([(t.views.len(), "view"), (charts, "chart"), (t.checks.len(), "check")].into_iter().filter(|(n, _)| *n > 0).map(|(n, what)| plural(n, what)));
}

/// What the library's newer revision of a template would change on a table: what it changed since the one the table has, what was
/// changed here, and both; the changes to make.
pub(super) struct Newer {
    pub library: Vec<String>,
    pub local: Vec<String>,
    pub both: Vec<String>,
    pub said: Vec<String>,
    pub table: Table,
    pub changes: Vec<Change>,
    pub added: TemplateAdded,
}

/// A list of things known by name brought up from one revision to the next: the library's where it changed one and the table
/// hadn't, the table's own where it had.
struct Merge<'a> {
    library: &'a mut Vec<String>,
    local: &'a mut Vec<String>,
    both: &'a mut Vec<String>,
}

impl Merge<'_> {
    /// Whether the library's is to be taken, by whether each side changed it.
    fn takes(&mut self, what: String, was: bool, library_changed: bool, here_changed: bool, same_now: bool, gone: bool) -> bool {
        if library_changed && !here_changed {
            self.library.push(format!("{what} {}", if gone { "taken out" } else if was { "changed" } else { "added" }));
            return true;
        }
        if library_changed && !same_now {
            self.both.push(what);
        } else if here_changed && !library_changed {
            self.local.push(what);
        }
        false
    }

    fn list<T: Clone>(&mut self, kind: &str, base: &[T], latest: &[T], here: &mut Vec<T>, name: &dyn Fn(&T) -> &str, same: &dyn Fn(&T, &T) -> bool) {
        let find = |list: &[T], n: &str| list.iter().find(|x| name(x).eq_ignore_ascii_case(n)).cloned();
        let eq = |a: &Option<T>, b: &Option<T>| match (a, b) {
            (Some(a), Some(b)) => same(a, b),
            (None, None) => true,
            _ => false,
        };
        let mut seen = BTreeSet::new();
        for n in base.iter().chain(latest).map(|x| name(x).to_string()) {
            if !seen.insert(n.to_lowercase()) {
                continue;
            }
            let (b, l, h) = (find(base, &n), find(latest, &n), find(here, &n));
            if !self.takes(format!("{kind} {n}"), b.is_some(), !eq(&b, &l), !eq(&b, &h), eq(&l, &h), l.is_none()) {
                continue;
            }
            let at = here.iter().position(|x| name(x).eq_ignore_ascii_case(&n));
            match (at, l) {
                (Some(at), Some(l)) => here[at] = l,
                (None, Some(l)) => here.push(l),
                (Some(at), None) => _ = here.remove(at),
                (None, None) => {}
            }
        }
    }
}

/// A formula with no ids in it, to hold against another's.
fn as_written(c: &CalculatedColumn) -> CalculatedColumn {
    CalculatedColumn { parameters: Vec::new(), lookups: Vec::new(), lookup_names: Vec::new(), scripts: Vec::new(), script: c.script.trim_end().to_string(), ..c.clone() }
}

/// What the library's latest revision of a template would change here, what's been changed here kept. Its dataflow isn't taken: a
/// table's parameter tables are brought up one by one, as any from the library is.
pub(super) fn newer(project: &Project, object: &Object, table: &Table, on: &TemplateAdded, was: &LibraryItem, item: &LibraryItem) -> Result<Newer, CommandError> {
    use zd_core::recipe::LibraryBody;
    let (LibraryBody::Recipe(base), LibraryBody::Recipe(latest)) = (&was.body, &item.body) else {
        return Err(CommandError::Invalid(format!("{} isn't a template in the library now", item.name)));
    };
    // Saved again from another table, a thing has another id and its name still: it's the one that stands here already.
    let mut made = on.made.clone();
    for (id, name) in latest.called.iter().filter(|(id, _)| !base.called.contains_key(id)) {
        let old = base.called.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).and_then(|(old, _)| on.made.get(old));
        made.extend(old.map(|here| (*id, *here)));
    }
    // A table copied after the template was put on it notes what stands on the first one: its own copies are read in place of
    // the first's, and nothing of the first's is changed.
    let firsts = |id: &ObjectId| {
        let owner = project.object(*id).and_then(|o| recipe::owner_of(&o.attributes)).filter(|t| *t != object.id)?;
        matches!(project.object(owner)?.body, Body::Table(_)).then_some(())
    };
    let copy_of = |id: &ObjectId| {
        let from = AttrValue::Text(id.to_string());
        project.objects().find(|o| recipe::owner_of(&o.attributes) == Some(object.id) && o.attributes.get(recipe::COPIED_FROM) == Some(&from)).map(|o| o.id)
    };
    let made: BTreeMap<ObjectId, ObjectId> = made.into_iter().filter_map(|(a, here)| Some((a, if firsts(&here).is_some() { copy_of(&here)? } else { here }))).collect();
    // A scenario taken out here stays out, as does one that digs another table.
    let gone = |s: &LibraryScenario| {
        made.get(&s.id).is_some_and(|here| match project.object(*here).map(|o| &o.body) {
            Some(Body::Schedule(x)) => x.table != Some(object.id),
            _ => true,
        })
    };
    let taken_out: Vec<String> = base.scenarios.iter().filter(|s| gone(s)).map(|s| format!("the scenario {}, not on this table now", s.name)).collect();
    let (mut base, mut latest) = ((**base).clone(), (**latest).clone());
    base.scenarios.retain(|s| !gone(s));
    latest.scenarios.retain(|s| !gone(s));
    let (base, latest) = (&base, &latest);
    // Each revision as it would be put on this table, were none of it there: in the table's own names.
    let mut bare = table.clone();
    let named = |n: &str| [base, latest].iter().any(|t| t.formulas.iter().any(|c| c.name.eq_ignore_ascii_case(n)));
    bare.calculated.retain(|c| !named(&c.name));
    (bare.views, bare.charts, bare.checks, bare.ranges) = Default::default();
    let asked: Vec<TemplatePart> = if on.parts.is_empty() { vec![TemplatePart::Formulas, TemplatePart::Analysis, TemplatePart::Scenarios] } else { on.parts.clone() };
    let asked: Vec<TemplatePart> = asked.into_iter().filter(|p| !matches!(p, TemplatePart::Dataflow | TemplatePart::Structure)).collect();
    let none = |t: &Template| asked.is_empty() || parts_of(t, &asked).is_empty();
    let blank = || Placed { table: bare.clone(), changes: Vec::new(), added: Vec::new(), said: Vec::new(), map: on.map.clone(), ids: made.clone(), scenarios: Vec::new() };
    let put = |item: &LibraryItem, t: &Template, map: &BTreeMap<String, Option<String>>, made: &BTreeMap<ObjectId, ObjectId>| {
        if none(t) { Ok(blank()) } else { place(project, object, &bare, item, t, &Ask { map: map.clone(), parts: &asked, made: made.clone(), ..Ask::default() }) }
    };
    let b = put(was, base, &on.map, &made)?;
    let l = put(item, latest, &on.map, &made)?;
    let (mut library, mut local, mut both) = (Vec::new(), taken_out, Vec::new());
    let mut said = l.said;
    let mut merge = Merge { library: &mut library, local: &mut local, both: &mut both };
    let mut next = table.clone();
    merge.list("the formula", &b.table.calculated.iter().filter(|c| named(&c.name)).cloned().collect::<Vec<_>>(), &l.table.calculated.iter().filter(|c| named(&c.name)).cloned().collect::<Vec<_>>(), &mut next.calculated, &|c| &c.name, &|a, b| as_written(a) == as_written(b));
    // Their words name ranges by id, each table's its own: they're held against one another with the ranges by name.
    let by_name = |t: &Table| -> Table {
        let words = |when: &BTreeMap<String, String>| zd_core::ranges::to_names(&t.ranges, when);
        Table {
            ranges: t.ranges.iter().map(|r| zd_core::Range { words: words(&r.words), ..r.clone() }).collect(),
            views: t.views.iter().map(|v| zd_core::TableView { when: words(&v.when), ..v.clone() }).collect(),
            charts: t.charts.iter().map(|c| zd_core::TableChart { when: words(&c.when), ..c.clone() }).collect(),
            checks: t.checks.iter().map(|c| zd_core::TableCheck { when: words(&c.when), ..c.clone() }).collect(),
            ..Default::default()
        }
    };
    let (mut here, old, new) = (by_name(table), by_name(&b.table), by_name(&l.table));
    merge.list("the range", &old.ranges, &new.ranges, &mut here.ranges, &|r| &r.name, &|a, b| a.words == b.words && a.nodes == b.nodes);
    merge.list("the view", &old.views, &new.views, &mut here.views, &|v| &v.name, &|a, b| *a == zd_core::TableView { id: a.id, by: a.by, ..b.clone() });
    merge.list("the chart", &old.charts, &new.charts, &mut here.charts, &|c| &c.name, &|a, b| *a == zd_core::TableChart { id: a.id, ..b.clone() });
    merge.list("the check", &old.checks, &new.checks, &mut here.checks, &|c| &c.name, &|a, b| *a == zd_core::TableCheck { id: a.id, ..b.clone() });
    let ranges = here.ranges.clone();
    let to_ids = |when: &BTreeMap<String, String>| zd_core::ranges::to_ids(&ranges, when).map_err(CommandError::Invalid);
    next.ranges = here.ranges;
    for r in &mut next.ranges {
        r.words = to_ids(&r.words)?;
    }
    for v in &mut here.views {
        v.when = to_ids(&v.when)?;
    }
    for c in &mut here.charts {
        c.when = to_ids(&c.when)?;
    }
    for c in &mut here.checks {
        c.when = to_ids(&c.when)?;
    }
    (next.views, next.charts, next.checks) = (here.views, here.charts, here.checks);
    // Its scenarios made here before, a table at a time; one new to the template was made by putting it on.
    let mut changes = l.changes;
    // A parameter table it made names the ranges as they'd be on a bare table: this table's own in their place.
    for c in &mut changes {
        if let Change::CreateAs { name, body: Body::ParameterTable(x), .. } = c
            && x.names_a_range()
        {
            let (rows, unknown) = x.with_range_names(&l.table.ranges).with_range_ids(&ranges);
            said.extend(unknown.into_iter().map(|u| format!("{name}: {u}")));
            *x = Arc::new(rows);
        }
    }
    for (id, s) in &l.scenarios {
        let Some(o) = project.object(*id) else { continue };
        let Body::Schedule(now) = &o.body else { continue };
        let old = b.scenarios.iter().find(|(x, _)| x == id).map(|(_, s)| s);
        let mut schedule = (**now).clone();
        let settings = |s: &zd_core::Schedule| (s.truck_limit, s.truck_share.clone(), s.blend.clone(), s.made_by.clone());
        let (was, new, has) = (old.map(|s| settings(&s.schedule)), settings(&s.schedule), settings(now));
        if merge.takes(format!("{}'s settings", o.name), true, was.as_ref() != Some(&new), was.as_ref() != Some(&has), new == has, false) {
            (schedule.truck_limit, schedule.truck_share, schedule.blend, schedule.made_by) = new;
        }
        let all: BTreeSet<&String> = old.iter().flat_map(|s| s.parts.keys()).chain(s.parts.keys()).collect();
        for part in all {
            let held = part_of(now, part).and_then(|id| project.object(id));
            let table_of = |o: &Arc<Object>| if let Body::Table(t) = &o.body { Some((**t).clone()) } else { None };
            let (b, l, h) = (old.and_then(|s| s.parts.get(part)), s.parts.get(part), held.and_then(table_of));
            let written = |t: Option<&Table>| t.map(|t| (t.columns.clone(), t.calculated.iter().map(as_written).collect::<Vec<_>>()));
            let (wb, wl, wh) = (written(b), written(l), written(h.as_ref()));
            if !merge.takes(format!("{} {}", o.name, part_words(part)), b.is_some(), wb != wl, wb != wh, wl == wh, l.is_none()) {
                continue;
            }
            match (held, l) {
                (Some(held), Some(l)) => {
                    let body = Table { columns: l.columns.clone(), calculated: l.calculated.clone(), ..h.unwrap_or_default() };
                    changes.push(Change::revise_body(held, Body::Table(Arc::new(body))));
                }
                (None, Some(l)) => {
                    let new = ObjectId::new();
                    let name = Free { project, given: BTreeSet::new() }.name(&format!("{} {part}", o.name));
                    changes.push(Change::CreateAs { id: new, name, layer: "schedules".into(), attributes: owned_by(*id, Attributes::new()), body: Body::Table(Arc::new(l.clone())) });
                    set_part(&mut schedule, part, Some(new)).map_err(CommandError::Invalid)?;
                }
                // Its table stays in the project, no longer read.
                (_, None) => set_part(&mut schedule, part, None).map_err(CommandError::Invalid)?,
            }
        }
        if schedule != **now {
            changes.push(Change::revise_body(o, Body::Schedule(Arc::new(schedule))));
        }
    }
    library.extend(latest.scenarios.iter().filter(|s| !made.contains_key(&s.id) && asked.contains(&TemplatePart::Scenarios)).map(|s| format!("the scenario {} added", s.name)));
    for s in base.scenarios.iter().filter(|s| !latest.scenarios.iter().any(|x| x.id == s.id || made.get(&x.id) == made.get(&s.id))) {
        said.push(format!("the scenario {} isn't in the template now: this table's is kept", s.name));
    }
    if on.parts.is_empty() || on.parts.contains(&TemplatePart::Dataflow) {
        let flow = |t: &Template| t.flow.as_ref().map(|f| f.dataflow.clone());
        if flow(base) != flow(latest) {
            said.push("its dataflow changed in the library too: add the template's dataflow on its own to take it, which puts it in place of this table's".into());
        }
    }
    if on.parts.is_empty() || on.parts.contains(&TemplatePart::Structure) {
        let levels = |t: &Template| t.levels.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        if levels(base) != levels(latest) {
            said.push(format!("its levels are {} in the library now: this table's are kept", levels(latest).join(" › ")));
        }
        let new: Vec<&str> = latest.fields.iter().map(|f| f.name.as_str()).filter(|n| !base.fields.iter().any(|f| f.name.eq_ignore_ascii_case(n)) && !table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(n))).collect();
        if !base.fields.is_empty() && !new.is_empty() {
            said.push(format!("it has {} this table hasn't: {}", plural(new.len(), "new field"), new.join(", ")));
        }
    }
    next.check_rules().map_err(CommandError::Invalid)?;
    let mut made = l.ids;
    made.extend(on.made.iter().filter(|(k, _)| !latest.called.contains_key(k)).map(|(a, b)| (*a, *b)));
    let added = TemplateAdded { item: item.name.clone(), revision: item.revision, map: l.map, parts: on.parts.clone(), made };
    Ok(Newer { library, local, both, said, table: next, changes, added })
}
