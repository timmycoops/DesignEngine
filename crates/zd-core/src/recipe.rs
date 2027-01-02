//! A table's recipe and the library (decision 0111, workstream 2, the Build Plan's "Recipe and library plan"): the
//! dataflows and parameter tables a table runs on, which it owns (decision 1), and the library items they're added from
//! and saved to (decisions 3 to 7). A table's own objects stay project objects, so editors, drafts and undo work as they
//! did; an attribute says whose they are.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{AttrValue, Attributes, Dataflow, ObjectId, ParameterTable, Project, Script, Table};

/// The attribute naming the table an object belongs to, or the schedule a setup table or result belongs to (0130).
pub const OWNER: &str = "owner";
/// The library item a table's object was added from, and its revision: a note, not a link (decision 5).
pub const LIBRARY_ITEM: &str = "library_item";
pub const LIBRARY_REVISION: &str = "library_revision";
/// The table a table was copied from (decision 8), or the dataflow or parameter table a table's own copy was made from
/// (0112), so what the table's last run read can be found again in what it reads now.
pub const COPIED_FROM: &str = "copied_from";
/// Kept in the project's own library: an object no table owns, kept for adding from (decision 3, b).
pub const IN_LIBRARY: &str = "library";

/// The table or schedule an object belongs to, if any.
pub fn owner_of(attributes: &Attributes) -> Option<ObjectId> {
    match attributes.get(OWNER) {
        Some(AttrValue::Text(t)) => ObjectId::parse(t),
        _ => None,
    }
}

/// Whether an object is kept in the project's own library.
pub fn in_library(attributes: &Attributes) -> bool {
    matches!(attributes.get(IN_LIBRARY), Some(AttrValue::Text(t)) if t == "yes")
}

/// The objects a table's recipe names: its dataflows (the reserves one, its add-ons, its row dataflows) and the
/// parameter tables they and the table read, each once, in the order met. Scripts aren't in it: they stay shared
/// (decision 10).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeRefs {
    pub dataflows: Vec<ObjectId>,
    pub tables: Vec<ObjectId>,
}

impl RecipeRefs {
    pub fn all(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.dataflows.iter().chain(&self.tables).copied()
    }
}

fn push(list: &mut Vec<ObjectId>, id: ObjectId) {
    if !list.contains(&id) {
        list.push(id);
    }
}

/// A table's recipe as its setup and calculated columns name it, the dataflows' own parameter tables and lookups
/// included.
pub fn recipe_of(project: &Project, table: &Table) -> RecipeRefs {
    let mut r = RecipeRefs::default();
    let dataflow = |id: ObjectId| match project.object(id).map(|o| &o.body) {
        Some(crate::Body::Dataflow(d)) => Some(d.clone()),
        _ => None,
    };
    let read_flow = |r: &mut RecipeRefs, id: ObjectId| {
        push(&mut r.dataflows, id);
        if let Some(d) = dataflow(id) {
            for &t in d.parameters.iter().chain(&d.lookups) {
                push(&mut r.tables, t);
            }
            d.add_ons.clone()
        } else {
            Vec::new()
        }
    };
    if let Some(s) = &table.setup() {
        let own_add_ons = read_flow(&mut r, s.dataflow);
        for a in s.add_ons.clone().unwrap_or(own_add_ons) {
            read_flow(&mut r, a);
        }
        for &t in s.tables.iter().flatten() {
            push(&mut r.tables, t);
        }
        for row in &s.row_dataflows {
            read_flow(&mut r, row.dataflow);
            for &t in row.tables.iter().flatten() {
                push(&mut r.tables, t);
            }
        }
    }
    for c in &table.calculated {
        // A table of rows it looks up is the project's data, and so is a scenario it reads the run of: not part of the recipe.
        let data = |id: &ObjectId| matches!(project.object(*id).map(|o| &o.body), Some(crate::Body::Table(_) | crate::Body::Schedule(_)));
        for &t in c.parameters.iter().chain(&c.lookups).filter(|id| !data(id)) {
            push(&mut r.tables, t);
        }
    }
    r
}

/// Points a table's setup at new ids where `map` names them.
pub fn repoint_setup(s: &mut crate::TableSetup, map: &BTreeMap<ObjectId, ObjectId>) {
    let at = |id: &mut ObjectId| {
        if let Some(n) = map.get(id) {
            *id = *n;
        }
    };
    at(&mut s.dataflow);
    s.add_ons.iter_mut().flatten().for_each(at);
    s.tables.iter_mut().flatten().for_each(at);
    for row in &mut s.row_dataflows {
        at(&mut row.dataflow);
        row.tables.iter_mut().flatten().for_each(at);
    }
}

/// A table's own copies, each to what it was copied from: to read what the table's last run read in what it reads now.
pub fn copied_from(project: &Project, table: ObjectId) -> BTreeMap<ObjectId, ObjectId> {
    project
        .objects()
        .filter(|o| owner_of(&o.attributes) == Some(table) && matches!(o.body, crate::Body::Dataflow(_) | crate::Body::ParameterTable(_)))
        .filter_map(|o| match o.attributes.get(COPIED_FROM) {
            Some(AttrValue::Text(t)) => ObjectId::parse(t).map(|from| (o.id, from)),
            _ => None,
        })
        .collect()
}

/// Points a table's setup and calculated columns at new ids where `map` names them.
pub fn repoint_table(table: &mut Table, map: &BTreeMap<ObjectId, ObjectId>) {
    let at = |id: &mut ObjectId| {
        if let Some(n) = map.get(id) {
            *id = *n;
        }
    };
    if let Some(mut s) = table.setup() {
        repoint_setup(&mut s, map);
        table.set_setup(s);
    }
    for step in &mut table.steps {
        if let crate::RunStep::Script(script) = step {
            at(&mut script.script);
            script.parameters.iter_mut().for_each(at);
        }
    }
    for c in &mut table.calculated {
        repoint_formula(c, map);
    }
}

/// Points what a formula reads at new ids where `map` names them.
pub fn repoint_formula(c: &mut crate::CalculatedColumn, map: &BTreeMap<ObjectId, ObjectId>) {
    for id in c.parameters.iter_mut().chain(&mut c.lookups).chain(&mut c.scripts) {
        if let Some(n) = map.get(id) {
            *id = *n;
        }
    }
}

/// Points a dataflow's parameter tables, lookups, add-ons and scripts at new ids where `map` names them.
pub fn repoint_dataflow(d: &mut Dataflow, map: &BTreeMap<ObjectId, ObjectId>) {
    let at = |id: &mut ObjectId| {
        if let Some(n) = map.get(id) {
            *id = *n;
        }
    };
    d.parameters.iter_mut().for_each(at);
    d.lookups.iter_mut().for_each(at);
    d.add_ons.iter_mut().for_each(at);
    d.scripts.iter_mut().for_each(at);
}

/// Every table of the project and the recipe objects each names.
pub fn recipes(project: &Project) -> Vec<(ObjectId, RecipeRefs)> {
    project
        .objects()
        .filter_map(|o| match &o.body {
            crate::Body::Table(t) if t.has_setup() => Some((o.id, recipe_of(project, t))),
            _ => None,
        })
        .collect()
}

/// How many tables name each recipe object.
pub fn users(project: &Project) -> BTreeMap<ObjectId, BTreeSet<ObjectId>> {
    let mut out: BTreeMap<ObjectId, BTreeSet<ObjectId>> = BTreeMap::new();
    for (table, refs) in recipes(project) {
        for id in refs.all() {
            out.entry(id).or_default().insert(table);
        }
    }
    out
}

/// What a library item holds (decision 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LibraryBody {
    ParameterTable { table: ParameterTable },
    /// A dataflow with what it reads, by name, since ids differ from project to project: its parameter tables and
    /// lookups, its add-ons, and the scripts it loads.
    Dataflow { flow: Box<LibraryFlow> },
    /// A template: all a table is worked out and scheduled by. Its kind in the file is the one it had when it held only a
    /// table's recipe.
    Recipe(Box<Template>),
    /// A range (0113): its words, other ranges named by name, or the nodes it picked.
    Range { range: crate::Range },
}

/// A table's setup kept to add to another project (decision 0158): its dataflow and the parameter tables its setup reads in
/// order, its ranges, views, charts and checks, its formulas and measures, the tables they look up, and its scenarios. With
/// them its structure (decision 0160): its levels and fields, and what its run reads, so an empty table is built from it. Nothing
/// in it is the table's own data. Ids differ from project to project, so what one names is found again by what it stood for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Template {
    /// None for a table with no reserves dataflow: one read from a CSV or typed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<LibraryFlow>,
    #[serde(default)]
    pub tables: Vec<NamedTable>,
    /// The levels of the table it was saved from, top down: a Fixed one with its list, which is the record; any other's words
    /// are its blocks' own, and not kept.
    #[serde(default)]
    pub levels: Vec<crate::TableLevel>,
    /// Its fields beside its levels, each a column of no rows: a table built from it has them, as they are, before it's run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<crate::TableColumn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fraction_sets: Vec<crate::FractionSet>,
    /// Its Interrogate steps as they're set; which seam model they read is each pit's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interrogate: Vec<crate::InterrogateStep>,
    /// What its reserves step says beside its dataflow.
    #[serde(default, skip_serializing_if = "ReservesHeld::is_empty")]
    pub reserves: ReservesHeld,
    /// Its row dataflows, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<RowsHeld>,
    /// Its ranges (0113), their words naming other ranges by name, as its views, charts and checks do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<crate::Range>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<crate::TableView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<crate::TableChart>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<crate::TableCheck>,
    /// The table's formulas, its measures among them, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formulas: Vec<crate::CalculatedColumn>,
    /// What its formulas and scenarios read beside the table, each by the id they have for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<LibraryScenario>,
    /// The name of everything it has an id for, as it was where it was saved.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub called: BTreeMap<ObjectId, String>,
    /// The fields and levels of its table that it reads and doesn't make itself, to be matched to another table's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<FieldNeeded>,
    /// The table it was saved from, which its formulas and scenarios name as their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<(ObjectId, String)>,
}

/// A reserves step's own settings in a template: where fields come from in place of its dataflow's, its own parameter rows
/// (naming ranges by name), and the stack top down where no seam model gives it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReservesHeld {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, crate::FieldSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<ParameterTable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
}

impl ReservesHeld {
    fn is_empty(&self) -> bool {
        *self == ReservesHeld::default()
    }
}

/// A row dataflow in a template: the dataflow, the parameter tables its step reads in its own list's place, and its rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowsHeld {
    pub flow: LibraryFlow,
    /// What it was called where it was saved, which the fields it writes are named for.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub called: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<NamedTable>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub range: BTreeMap<String, String>,
}

/// A table or a script a template reads, by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub id: ObjectId,
    pub name: String,
    #[serde(rename = "as")]
    pub held_as: HeldAs,
    pub what: HeldBody,
}

/// How a template reads what it holds, which says what's done where the project has one of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldAs {
    /// Looked up by its name, as the project's prices are: the project's own is read where it has one.
    ByName,
    /// The table's own, read through `p`: always made for it.
    Own,
    /// A calendar, downtime or washability its scenarios read: the project's where it's the same, else made beside it.
    Input,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldBody {
    ParameterTable(ParameterTable),
    Table(Box<Table>),
    Script(Script),
}

/// A scenario in a template: its settings, and each table of its own by its part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryScenario {
    pub id: ObjectId,
    pub name: String,
    /// Its inputs' ids are those of what the template holds; its own tables are in `parts`.
    pub schedule: crate::Schedule,
    pub parts: BTreeMap<String, Table>,
}

/// A field or a level a template reads, and what reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldNeeded {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Words, as a level or a material is, rather than numbers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words: bool,
    /// Its dataflow writes it, so a table that takes the dataflow has it once it's run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
    /// What reads it, in words: `margin`, `LOM rates`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_by: Vec<String>,
}

/// A parameter table and its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedTable {
    /// The id it had where it was saved, for what else names it; none in an older file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub name: String,
    pub table: ParameterTable,
}

/// A dataflow with what it reads, each by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryFlow {
    pub name: String,
    pub dataflow: Dataflow,
    /// The names the dataflow's ids stood for, so they're found or made again where it's added.
    pub names: BTreeMap<ObjectId, String>,
    pub tables: Vec<NamedTable>,
    pub add_ons: Vec<LibraryFlow>,
    pub scripts: Vec<NamedScript>,
}

/// A script and its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedScript {
    pub name: String,
    pub script: Script,
}

/// One revision of a library item (decision 4): its name, what it's for, its revision and when it was saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryItem {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub revision: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub saved: String,
    /// It comes with the app, not from the site's library file (decision 0161).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shipped: bool,
    pub body: LibraryBody,
}

impl LibraryItem {
    pub fn kind(&self) -> &'static str {
        match self.body {
            LibraryBody::ParameterTable { .. } => "parameter table",
            LibraryBody::Dataflow { .. } => "dataflow",
            LibraryBody::Recipe(_) => "template",
            LibraryBody::Range { .. } => "range",
        }
    }
}

/// A library: every revision of every item (decision 3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub items: Vec<LibraryItem>,
}

impl Library {
    /// An item at a revision, or its latest.
    pub fn item(&self, name: &str, revision: Option<u32>) -> Option<&LibraryItem> {
        self.items.iter().filter(|i| i.name.eq_ignore_ascii_case(name) && revision.is_none_or(|r| i.revision == r)).max_by_key(|i| i.revision)
    }

    /// The latest revision of each item, by name.
    pub fn latest(&self) -> Vec<&LibraryItem> {
        let mut names: Vec<&str> = self.items.iter().map(|i| i.name.as_str()).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        names.iter().filter_map(|n| self.item(n, None)).collect()
    }

    /// Adds an item as the next revision of its name (the first is 1).
    pub fn add(&mut self, mut item: LibraryItem) -> u32 {
        item.revision = self.items.iter().filter(|i| i.name.eq_ignore_ascii_case(&item.name)).map(|i| i.revision).max().unwrap_or(0) + 1;
        let r = item.revision;
        self.items.push(item);
        r
    }
}
