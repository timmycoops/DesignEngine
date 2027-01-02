//! A table's own recipe and the library (decision 0111, workstream 2, the Build Plan's "Recipe and library plan"):
//! `table.own_recipe` makes every dataflow and parameter table a table runs on its own (decisions 1 and 2),
//! `library.add` and `library.update` bring library items in (5 and 6), `table.copy` copies a table with its recipe (8);
//! `library_save`, `library_changes` and `table_compare` read or write without changing the project.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::recipe::{self, COPIED_FROM, HeldBody, IN_LIBRARY, LIBRARY_ITEM, LIBRARY_REVISION, Library, LibraryBody, LibraryFlow, LibraryItem, NamedScript, NamedTable, OWNER, RecipeRefs};
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, Dataflow, LayerId, Object, ObjectId, ObjectKind, ParameterTable, Project, Table};

use super::template::{Ask, FieldChoice, FieldMatch, Newer, TEMPLATES, TemplateAdded, TemplatePart, base_name, field_choices, field_matches, holds, newer, parts_of, place, template_of, templates_on};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// A library file read and written, for Python and the shell, which reach the engine through this crate.
pub use super::app_library::read_library;
pub use zd_io::write_library;

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

fn layer_name(project: &Project, object: &Object) -> String {
    project.layer(object.layer).map(|l| l.name.clone()).unwrap_or_else(|| "tables".into())
}

/// An object's attributes as one a table owns: the owner set, the project library's mark taken off.
pub(super) fn owned(attributes: &Attributes, owner: ObjectId) -> Attributes {
    let mut a = attributes.clone();
    a.remove(IN_LIBRARY);
    a.insert(OWNER.into(), AttrValue::Text(owner.to_string()));
    a
}

/// A name no object of this kind has and none chosen in this run: `wanted`, else `wanted (2)` and so on.
pub(super) fn unique_name(project: &Project, kind: ObjectKind, wanted: &str, chosen: &mut BTreeSet<String>) -> String {
    let taken = |n: &str| chosen.contains(&n.to_lowercase()) || project.objects().any(|o| o.kind() == kind && o.name.eq_ignore_ascii_case(n));
    let mut name = wanted.to_string();
    let mut k = 2;
    while taken(&name) {
        name = format!("{wanted} ({k})");
        k += 1;
    }
    chosen.insert(name.to_lowercase());
    name
}

/// The changes giving a table its own copy of every recipe object it doesn't own: one only it names is kept as its
/// own; one others name too is copied for it (decision 2). `owner` is the table they'll belong to (the table itself, or
/// a copy being made); `ids` maps the copies' ids, filled in here.
fn own_changes(project: &Project, table: &Object, refs: &RecipeRefs, owner: ObjectId, copy_all: bool, shared: &[ObjectId], ids: &mut BTreeMap<ObjectId, ObjectId>) -> (Vec<Change>, usize, usize) {
    let users = recipe::users(project);
    let mut chosen = BTreeSet::new();
    let (mut creates, mut revises, mut copied, mut kept) = (Vec::new(), Vec::new(), 0, 0);
    let mut kept_ids = Vec::new();
    for id in refs.all() {
        let Some(o) = project.object(id) else { continue };
        if !copy_all && recipe::owner_of(&o.attributes) == Some(owner) {
            continue;
        }
        let only_this = !shared.contains(&id) && users.get(&id).is_some_and(|u| u.len() == 1 && u.contains(&table.id));
        if !copy_all && only_this && recipe::owner_of(&o.attributes).is_none() {
            kept_ids.push(id);
            kept += 1;
        } else {
            ids.insert(id, ObjectId::new());
            copied += 1;
        }
    }
    let label = project.object(owner).map_or_else(|| table.name.clone(), |o| o.name.clone());
    for (&from, &to) in ids.iter() {
        let o = project.object(from).expect("a recipe object");
        let body = match &o.body {
            Body::Dataflow(d) => {
                let mut d = (**d).clone();
                recipe::repoint_dataflow(&mut d, ids);
                Body::Dataflow(Arc::new(d))
            }
            other => other.clone(),
        };
        let name = unique_name(project, o.kind(), &format!("{} ({label})", o.name), &mut chosen);
        // Where it came from, so the table's last run, which read the original, is judged against it (0112).
        let mut attributes = owned(&o.attributes, owner);
        attributes.insert(COPIED_FROM.into(), AttrValue::Text(from.to_string()));
        creates.push(Change::CreateAs { id: to, name, layer: layer_name(project, o), attributes, body });
    }
    for id in kept_ids {
        let o = project.object(id).expect("a recipe object");
        let body = match &o.body {
            Body::Dataflow(d) => {
                let mut d2 = (**d).clone();
                recipe::repoint_dataflow(&mut d2, ids);
                (d2 != **d).then(|| Body::Dataflow(Arc::new(d2)))
            }
            _ => None,
        };
        revises.push(Change::Revise { id, base: o.revision, name: None, layer: None, attributes: Some(owned(&o.attributes, owner)), body });
    }
    creates.extend(revises);
    (creates, copied, kept)
}

/// `table.own_recipe`: a table's dataflows and parameter tables made its own (decisions 1 and 2).
pub struct OwnRecipe;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnRecipeParams {
    pub table: ObjectId,
    /// Objects to copy even where this table is now the only one naming them: what was shared when a project opened,
    /// so every table that shared it gets its own and the original goes to the library (decision 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<ObjectId>,
}

impl Command for OwnRecipe {
    type Params = OwnRecipeParams;
    const NAME: &'static str = "table.own_recipe";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make a table's dataflows and parameter tables its own: one only it uses is kept as its own, one others use too is copied for it",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its recipe its own")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let project = inputs.project();
        let refs = recipe::recipe_of(project, table);
        let mut ids = BTreeMap::new();
        let (mut changes, copied, kept) = own_changes(project, object, &refs, object.id, false, &p.shared, &mut ids);
        if changes.is_empty() {
            return Ok(Outcome::new(Vec::new()).message(format!("{}'s recipe is its own already", object.name)));
        }
        if !ids.is_empty() {
            let mut next = table.clone();
            recipe::repoint_table(&mut next, &ids);
            changes.push(Change::revise_body(object, Body::Table(Arc::new(next))));
        }
        Ok(Outcome::new(changes).message(format!("{}: its own recipe, {copied} copied for it and {kept} kept as its own", object.name)))
    }
}

/// A library item's parameter table with its keys mapped to a table's (decision 5): each filter renamed, or `None`,
/// not in this table, its rows keyed by it left out and returned in words.
pub fn map_keys(t: &ParameterTable, map: &BTreeMap<String, Option<String>>) -> (ParameterTable, Vec<String>) {
    let target = |k: &str| -> Option<Option<String>> { map.iter().find(|(m, _)| m.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()) };
    let mut out = t.clone();
    let mut left = Vec::new();
    out.filters = t.filters.iter().filter_map(|f| match target(f) { Some(None) => None, Some(Some(n)) => Some(n), None => Some(f.clone()) }).collect();
    out.rows = Vec::new();
    for row in &t.rows {
        let gone: Vec<(&String, &String)> = row.when.iter().filter(|(k, v)| !v.trim().is_empty() && matches!(target(k), Some(None))).collect();
        if !gone.is_empty() {
            left.push(gone.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "));
            continue;
        }
        let mut r = row.clone();
        r.when = row.when.iter().filter_map(|(k, v)| match target(k) { Some(None) => None, Some(Some(n)) => Some((n, v.clone())), None => Some((k.clone(), v.clone())) }).collect();
        out.rows.push(r);
    }
    (out, left)
}

/// The changes making a library flow's objects in the project for `owner`: its parameter tables (keys mapped), its
/// add-ons, its scripts (one missing added, shared; one differing left as the project has it and said), and the
/// dataflow pointing at them. Returns the dataflow's new id and the add-ons'; `all` takes the new id of each.
#[allow(clippy::too_many_arguments)]
pub(super) fn flow_changes(project: &Project, flow: &LibraryFlow, owner: ObjectId, from: &LibraryItem, map: &BTreeMap<String, Option<String>>, ranges: &[zd_core::Range], chosen: &mut BTreeSet<String>, changes: &mut Vec<Change>, said: &mut Vec<String>, all: &mut BTreeMap<ObjectId, ObjectId>) -> (ObjectId, Vec<ObjectId>) {
    let mut ids: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let by_name = |name: &str| flow.names.iter().filter(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(id, _)| *id).collect::<Vec<_>>();
    let mark = |a: &mut Attributes| {
        a.insert(LIBRARY_ITEM.into(), AttrValue::Text(from.name.clone()));
        a.insert(LIBRARY_REVISION.into(), AttrValue::Number(from.revision as f64));
    };
    for t in &flow.tables {
        let (mapped, left) = map_keys(&t.table, map);
        let (mapped, unknown) = mapped.with_range_ids(ranges);
        said.extend(unknown.into_iter().map(|u| format!("{}: {u}", t.name)));
        if !left.is_empty() {
            said.push(format!("{}: {} row{} keyed by something this table hasn't, left out ({})", t.name, left.len(), if left.len() == 1 { "" } else { "s" }, left.join("; ")));
        }
        let id = ObjectId::new();
        for old in by_name(&t.name) {
            ids.insert(old, id);
        }
        let mut a = owned(&Attributes::new(), owner);
        mark(&mut a);
        changes.push(Change::CreateAs { id, name: unique_name(project, ObjectKind::ParameterTable, &t.name, chosen), layer: "tables".into(), attributes: a, body: Body::ParameterTable(Arc::new(mapped)) });
    }
    for s in &flow.scripts {
        let have = project.objects().find(|o| o.kind() == ObjectKind::Script && o.name.eq_ignore_ascii_case(&s.name));
        let id = match have {
            Some(o) => {
                if matches!(&o.body, Body::Script(x) if **x != s.script) {
                    said.push(format!("the script {} differs from the library's: the project's is kept", s.name));
                }
                o.id
            }
            None => {
                let id = ObjectId::new();
                changes.push(Change::CreateAs { id, name: s.name.clone(), layer: "scripts".into(), attributes: Attributes::new(), body: Body::Script(Arc::new(s.script.clone())) });
                id
            }
        };
        for old in by_name(&s.name) {
            ids.insert(old, id);
        }
    }
    let mut add_ons = Vec::new();
    for a in &flow.add_ons {
        let (id, _) = flow_changes(project, a, owner, from, map, ranges, chosen, changes, said, all);
        for old in by_name(&a.name) {
            ids.insert(old, id);
        }
        add_ons.push(id);
    }
    let mut d = flow.dataflow.clone();
    recipe::repoint_dataflow(&mut d, &ids);
    all.append(&mut ids);
    // A library item saved before 0115 names the built-in steps the starter steps replaced: theirs in their place.
    zd_core::starter_steps::with_starter_steps(&mut d);
    // Its steps' filters name ranges by name in the library (0113): the table's by id here; one it hasn't is said, and
    // a run refuses the step until the table has it.
    for step in &mut d.steps {
        if let Some(f) = &mut step.formula {
            match zd_core::ranges::to_ids(ranges, &f.when) {
                Ok(w) => f.when = w,
                Err(e) => said.push(format!("{}'s step {}: {e}", flow.name, step.step)),
            }
        }
    }
    let id = ObjectId::new();
    let mut a = owned(&Attributes::new(), owner);
    mark(&mut a);
    changes.push(Change::CreateAs { id, name: unique_name(project, ObjectKind::Dataflow, &flow.name, chosen), layer: "dataflows".into(), attributes: a, body: Body::Dataflow(Arc::new(d)) });
    (id, add_ons)
}

/// A library dataflow's add-ons folded into the dataflow made for it (decision 0115, 5c-1: one list of steps): its body in
/// `changes` the merge, and the add-ons not made. Where they won't fold (a step named twice), said, and the add-ons made
/// and listed, as a run still puts them in: the list to keep on the setup, none when folded.
pub(super) fn fold_made(changes: &mut Vec<Change>, main: ObjectId, add_ons: &[ObjectId], said: &mut Vec<String>) -> Option<Vec<ObjectId>> {
    if add_ons.is_empty() {
        return None;
    }
    let body_of = |changes: &Vec<Change>, want: ObjectId| {
        changes.iter().find_map(|c| match c {
            Change::CreateAs { id, name, body: Body::Dataflow(d), .. } if *id == want => Some((name.clone(), d.clone())),
            _ => None,
        })
    };
    let Some((_, d)) = body_of(changes, main) else { return Some(add_ons.to_vec()) };
    let found: Vec<(String, Arc<zd_core::Dataflow>)> = add_ons.iter().filter_map(|&a| body_of(changes, a)).collect();
    let pairs: Vec<(&str, &zd_core::Dataflow)> = found.iter().map(|(n, d)| (n.as_str(), d.as_ref())).collect();
    match d.with_add_ons(&pairs) {
        Ok(merged) => {
            for c in changes.iter_mut() {
                if let Change::CreateAs { id, body, .. } = c
                    && *id == main
                {
                    *body = Body::Dataflow(Arc::new(merged.clone()));
                }
            }
            changes.retain(|c| !matches!(c, Change::CreateAs { id, .. } if add_ons.contains(id)));
            None
        }
        Err(e) => {
            said.push(format!("its add-ons couldn't be folded into its dataflow ({e}): they're kept, and a run puts them in"));
            Some(add_ons.to_vec())
        }
    }
}

/// `library.add`: a library item copied into a table, its keys mapped (decision 5).
pub struct LibraryAdd;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryAddParams {
    pub table: ObjectId,
    /// The library file.
    pub library: String,
    pub item: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// Each key of the item's parameter tables, and each field a template reads, to a level or field of the table, or `null`:
    /// not in this table. A key not named keeps its name; a field not named goes to the table's own of that name.
    #[serde(default)]
    pub map: BTreeMap<String, Option<String>>,
    /// The parts of a template to take: `structure` (its levels and fields, for a table with no rows), `dataflow`, `formulas`, `analysis` (its views, charts and checks), `scenarios`. All of them
    /// where none is named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<TemplatePart>,
    /// The seam model a template's blocks are interrogated on and stacked by, where the table is built from it (decision 0160).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ObjectId>,
    /// What this pit's blocks or seam model call each attribute a template's dataflow reads, where that's another name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reads: BTreeMap<String, String>,
}

impl Command for LibraryAdd {
    type Params = LibraryAddParams;
    const NAME: &'static str = "library.add";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Copy a library item into a table: a parameter table, a dataflow, or a template with its formulas, measures and scenarios, its keys and fields matched to the table's own; rows that can't be mapped are listed, not dropped",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("library", FieldType::Text, "The library file"),
                Field::new("item", FieldType::Text, "The item's name"),
                Field::new("map", FieldType::Text, "Each key, and each field a template reads, to the table's level or field, or null when it isn't in this table"),
                Field::new("parts", FieldType::Text, "The parts of a template to take: structure, dataflow, formulas, analysis, scenarios; all where none is named"),
                Field::object("model", ObjectKind::SeamModel, "The seam model its blocks are interrogated on and stacked by, where the table is built from it"),
                Field::new("reads", FieldType::Text, "{attribute: what this pit calls it}, for each the template's dataflow reads off a block by another name"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the item its own")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let project = inputs.project();
        let library = read_library(&p.library).map_err(|e| CommandError::Invalid(e.to_string()))?;
        let item = library.item(&p.item, p.revision).ok_or_else(|| CommandError::Invalid(format!("the library has no {}", p.item)))?;
        let (mut changes, mut said, mut chosen) = (Vec::new(), Vec::new(), BTreeSet::new());
        let mut next = table.clone();
        let mut noted = None;
        let no_setup = || CommandError::Invalid(format!("{} has no setup to add to: run it from a dataflow first", object.name));
        let added = match &item.body {
            LibraryBody::ParameterTable { table: t } => {
                let (mapped, left) = map_keys(t, &p.map);
                let (mapped, unknown) = mapped.with_range_ids(&table.ranges);
                said.extend(unknown.into_iter().map(|u| format!("{}: {u}", item.name)));
                if !left.is_empty() {
                    said.push(format!("{} row{} keyed by something this table hasn't, left out ({})", left.len(), if left.len() == 1 { "" } else { "s" }, left.join("; ")));
                }
                let id = ObjectId::new();
                let mut a = owned(&Attributes::new(), object.id);
                a.insert(LIBRARY_ITEM.into(), AttrValue::Text(item.name.clone()));
                a.insert(LIBRARY_REVISION.into(), AttrValue::Number(item.revision as f64));
                let rows = mapped.rows.len();
                changes.push(Change::CreateAs { id, name: unique_name(project, ObjectKind::ParameterTable, &item.name, &mut chosen), layer: "tables".into(), attributes: a, body: Body::ParameterTable(Arc::new(mapped)) });
                let setup = table.setup().ok_or_else(no_setup)?;
                let s = next.reserves_step_mut().ok_or_else(no_setup)?;
                let mut list = s.tables.clone().unwrap_or_else(|| match project.object(setup.dataflow).map(|o| &o.body) {
                    Some(Body::Dataflow(d)) => d.parameters.clone(),
                    _ => Vec::new(),
                });
                list.push(id);
                s.tables = Some(list);
                format!("{rows} rows as its own parameter table")
            }
            LibraryBody::Dataflow { flow } => {
                let (id, add_ons) = flow_changes(project, flow, object.id, item, &p.map, &table.ranges, &mut chosen, &mut changes, &mut said, &mut BTreeMap::new());
                let s = next.reserves_step_mut().ok_or_else(no_setup)?;
                s.dataflow = id;
                s.add_ons = fold_made(&mut changes, id, &add_ons, &mut said);
                "as its dataflow".to_string()
            }
            LibraryBody::Recipe(t) => {
                let placed = place(project, object, table, item, t, &Ask { map: p.map.clone(), parts: &p.parts, model: p.model, reads: p.reads.clone(), ..Ask::default() })?;
                noted = Some(TemplateAdded { item: item.name.clone(), revision: item.revision, map: placed.map, parts: p.parts.clone(), made: placed.ids });
                next = placed.table;
                changes = placed.changes;
                said = placed.said;
                placed.added.join(", ")
            }
            LibraryBody::Range { range } => {
                let (name, left) = add_range(&mut next.ranges, range, &p.map);
                said.extend(left);
                format!("as its range {name}")
            }
        };
        let runs = next.reserves_step() != table.reserves_step();
        let mut change = Change::revise_body(object, Body::Table(Arc::new(next)));
        if let Some(added) = noted
            && let Change::Revise { attributes, .. } = &mut change
        {
            let mut on = templates_on(&object.attributes);
            on.push(added);
            *attributes = Some(with_templates(&object.attributes, &on)?);
        }
        changes.push(change);
        let mut out = Outcome::new(changes).message(format!("{}: {} rev {} added {added}{}", object.name, item.name, item.revision, if runs { "; it's out of date until it runs" } else { "" }));
        for s in said {
            out = out.message(s);
        }
        Ok(out)
    }
}

/// A table's attributes with the templates on it noted.
fn with_templates(attributes: &Attributes, on: &[TemplateAdded]) -> Result<Attributes, CommandError> {
    let mut a = attributes.clone();
    a.insert(TEMPLATES.into(), AttrValue::Text(serde_json::to_string(on).map_err(|e| CommandError::Invalid(e.to_string()))?));
    Ok(a)
}

/// A table's template held against the library's latest revision of it: of the templates on it, the one named, else the first
/// with a newer one, else the last. Which it is, and what would change.
fn template_newer(project: &Project, o: &Object, t: &Table, item: Option<&str>, library: &Library) -> Result<(usize, u32, Newer), CommandError> {
    let on = templates_on(&o.attributes);
    let behind = |a: &TemplateAdded| library.item(&a.item, None).is_some_and(|i| i.revision > a.revision);
    let at = match item {
        Some(n) => on.iter().rposition(|a| a.item.eq_ignore_ascii_case(n)).ok_or_else(|| CommandError::Invalid(format!("{} has no template {n} on it", o.name)))?,
        None => on.iter().position(behind).or(on.len().checked_sub(1)).ok_or_else(|| CommandError::Invalid(format!("{} has no template from the library on it", o.name)))?,
    };
    let a = &on[at];
    let was = library.item(&a.item, Some(a.revision)).ok_or_else(|| CommandError::Invalid(format!("the library hasn't {} rev {}", a.item, a.revision)))?;
    let latest = library.item(&a.item, None).ok_or_else(|| CommandError::Invalid(format!("the library hasn't {}", a.item)))?;
    Ok((at, a.revision, newer(project, o, t, a, was, latest)?))
}

/// A row's key: its `when` in words, so rows match across revisions.
fn row_key(r: &zd_core::ParameterRow) -> String {
    r.when.iter().map(|(k, v)| format!("{}={}", k.to_lowercase(), v.trim())).collect::<Vec<_>>().join(";")
}

/// What Update from library would do (decision 6): the library's changes since the revision the object came from, the
/// table's own, and where both changed a row (the table's kept).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LibraryChanges {
    pub item: String,
    pub from: u32,
    pub to: u32,
    pub library: Vec<String>,
    pub local: Vec<String>,
    pub both: Vec<String>,
    /// A template's: what else there is to say of taking it, such as a field of the newer one this table hasn't.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<String>,
}

fn table_rows(t: &ParameterTable) -> BTreeMap<String, zd_core::ParameterRow> {
    t.rows.iter().map(|r| (row_key(r), r.clone())).collect()
}

fn library_table(item: &LibraryItem, name: &str) -> Option<ParameterTable> {
    match &item.body {
        LibraryBody::ParameterTable { table } => Some(table.clone()),
        LibraryBody::Range { .. } => None,
        // One kept under its table's name, `Loss (Base)`, is made here under its own.
        _ => named_tables(item).into_iter().find(|(n, _)| name.to_lowercase().starts_with(&base_name(n).to_lowercase())).map(|(_, t)| t.clone()),
    }
}

/// The changes for one of a table's parameter tables against the library it came from, or for a table's template (`item`, where it
/// has several).
pub fn library_changes(project: &Project, object: ObjectId, item: Option<&str>, library: &Library) -> Result<(LibraryChanges, Option<ParameterTable>), String> {
    let o = project.object(object).ok_or("no such object")?;
    if let Body::Table(t) = &o.body {
        let (_, from, n) = template_newer(project, o, t, item, library).map_err(|e| e.to_string())?;
        return Ok((LibraryChanges { item: n.added.item, from, to: n.added.revision, library: n.library, local: n.local, both: n.both, said: n.said }, None));
    }
    let Body::ParameterTable(local) = &o.body else { return Err(format!("{} isn't a parameter table: only a parameter table updates row by row", o.name)) };
    let Some(AttrValue::Text(name)) = o.attributes.get(LIBRARY_ITEM) else { return Err(format!("{} didn't come from the library", o.name)) };
    let from = match o.attributes.get(LIBRARY_REVISION) {
        Some(AttrValue::Number(r)) => *r as u32,
        _ => 0,
    };
    let base_item = library.item(name, Some(from)).ok_or_else(|| format!("the library hasn't {name} rev {from}"))?;
    let latest = library.item(name, None).ok_or_else(|| format!("the library hasn't {name}"))?;
    let (base, lib) = (library_table(base_item, &o.name).ok_or("no table in the item")?, library_table(latest, &o.name).ok_or("no table in the item")?);
    let ranges = owner_ranges(project, o);
    let local = &local.with_range_names(ranges);
    let (b, l, here) = (table_rows(&base), table_rows(&lib), table_rows(local));
    let mut out = LibraryChanges { item: name.clone(), from, to: latest.revision, ..Default::default() };
    let keys: BTreeSet<&String> = b.keys().chain(l.keys()).chain(here.keys()).collect();
    let mut rows: Vec<zd_core::ParameterRow> = local.rows.clone();
    for k in keys {
        let (bk, lk, hk) = (b.get(k), l.get(k), here.get(k));
        let label = if k.is_empty() { "the row for everything".to_string() } else { k.clone() };
        let lib_changed = bk != lk;
        let local_changed = bk != hk;
        if lib_changed && local_changed && lk != hk {
            out.both.push(label);
        } else if lib_changed {
            out.library.push(match (bk, lk) {
                (None, Some(_)) => format!("{label} added"),
                (Some(_), None) => format!("{label} taken out"),
                _ => format!("{label} changed"),
            });
            match lk {
                Some(r) => match rows.iter_mut().find(|x| row_key(x) == *k) {
                    Some(x) => *x = r.clone(),
                    None => rows.push(r.clone()),
                },
                None => rows.retain(|x| row_key(x) != *k),
            }
        } else if local_changed {
            out.local.push(label);
        }
    }
    let mut updated = local.clone();
    for c in &lib.columns {
        if !updated.columns.iter().any(|d| d.name.eq_ignore_ascii_case(&c.name)) {
            updated.columns.push(c.clone());
        }
    }
    for f in &lib.filters {
        if !updated.filters.iter().any(|g| g.eq_ignore_ascii_case(f)) {
            updated.filters.push(f.clone());
        }
    }
    updated.rows = rows;
    let changed = updated != *local;
    Ok((out, changed.then(|| updated.with_range_ids(ranges).0)))
}

/// `library.update`: one of a table's parameter tables brought up to the library's latest revision, the table's own
/// changes kept (decision 6).
pub struct LibraryUpdate;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryUpdateParams {
    /// One of a table's parameter tables, or a table a template was put on.
    pub object: ObjectId,
    pub library: String,
    /// Which template, where the table has several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

impl Command for LibraryUpdate {
    type Params = LibraryUpdateParams;
    const NAME: &'static str = "library.update";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Bring a table's parameter table, or the template put on a table, up to the library's latest revision: what the library changed taken, the table's own changes kept",
            inputs: vec![Field::object("object", ObjectKind::ParameterTable, "The table's parameter table from the library, or the table with the template")],
            params: vec![Field::new("library", FieldType::Text, "The library file"), Field::new("item", FieldType::Text, "Which template, where the table has several")],
            outputs: vec![Field::object("object", ObjectKind::ParameterTable, "The parameter table, updated")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let o = inputs.object(p.object)?;
        let library = read_library(&p.library).map_err(|e| CommandError::Invalid(e.to_string()))?;
        if let Body::Table(t) = &o.body {
            let (at, from, n) = template_newer(inputs.project(), o, t, p.item.as_deref(), &library)?;
            let (kept, both) = (n.local.len() + n.both.len(), n.both.len());
            let mut on = templates_on(&o.attributes);
            let said = format!(
                "{}: {} rev {from} to {}, {} from the library{}, {kept} of its own kept{}",
                o.name,
                n.added.item,
                n.added.revision,
                n.library.len(),
                if n.library.is_empty() { String::new() } else { format!(" ({})", n.library.join("; ")) },
                if both == 0 { String::new() } else { format!(" ({both} changed in both, the table's kept: {})", n.both.join("; ")) }
            );
            on[at] = n.added;
            let mut changes = n.changes;
            let body = (n.table != **t).then(|| Body::Table(Arc::new(n.table)));
            changes.push(Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(with_templates(&o.attributes, &on)?), body });
            return Ok(n.said.into_iter().fold(Outcome::new(changes).message(said), Outcome::message));
        }
        let (changes, updated) = library_changes(inputs.project(), p.object, None, &library).map_err(CommandError::Invalid)?;
        let mut attributes = o.attributes.clone();
        attributes.insert(LIBRARY_REVISION.into(), AttrValue::Number(changes.to as f64));
        let body = updated.map(|t| Body::ParameterTable(Arc::new(t)));
        let said = format!(
            "{}: {} rev {} to {}, {} row{} from the library, {} of its own kept{}",
            o.name,
            changes.item,
            changes.from,
            changes.to,
            changes.library.len(),
            if changes.library.len() == 1 { "" } else { "s" },
            changes.local.len() + changes.both.len(),
            if changes.both.is_empty() { String::new() } else { format!(" ({} changed in both, the table's kept: {})", changes.both.len(), changes.both.join("; ")) }
        );
        Ok(Outcome::new(vec![Change::Revise { id: o.id, base: o.revision, name: None, layer: None, attributes: Some(attributes), body }]).message(said))
    }
}

/// The ranges of the table an object belongs to; none where it belongs to none.
pub(super) fn owner_ranges<'a>(project: &'a Project, o: &Object) -> &'a [zd_core::Range] {
    match recipe::owner_of(&o.attributes).and_then(|t| project.object(t)).map(|t| &t.body) {
        Some(Body::Table(t)) => &t.ranges,
        _ => &[],
    }
}

/// A dataflow as a library flow: what it reads by name, their bodies beside it.
pub(super) fn flow_of(project: &Project, id: ObjectId) -> Result<LibraryFlow, String> {
    let o = project.object(id).ok_or("no such dataflow")?;
    let Body::Dataflow(d) = &o.body else { return Err(format!("{} isn't a dataflow", o.name)) };
    let mut names = BTreeMap::new();
    let (mut tables, mut scripts, mut add_ons) = (Vec::new(), Vec::new(), Vec::new());
    // Ranges by name in the library, since ids differ from table to table (0113, 0157).
    let owner_ranges = owner_ranges(project, o);
    let base = |n: &str| base_name(n).to_string();
    for &t in d.parameters.iter().chain(&d.lookups) {
        if let Some(x) = project.object(t)
            && let Body::ParameterTable(pt) = &x.body
        {
            names.insert(t, base(&x.name));
            if !tables.iter().any(|n: &NamedTable| n.name == base(&x.name)) {
                tables.push(NamedTable { id: None, name: base(&x.name), table: pt.with_range_names(owner_ranges) });
            }
        }
    }
    for &s in &d.scripts {
        if let Some(x) = project.object(s)
            && let Body::Script(sc) = &x.body
        {
            names.insert(s, x.name.clone());
            scripts.push(NamedScript { name: x.name.clone(), script: (**sc).clone() });
        }
    }
    for &a in &d.add_ons {
        let f = flow_of(project, a)?;
        names.insert(a, f.name.clone());
        add_ons.push(f);
    }
    // Its steps' filters naming its table's ranges by name, since ids differ from table to table (0113).
    let mut dataflow = (**d).clone();
    if let Some(Body::Table(t)) = recipe::owner_of(&o.attributes).and_then(|t| project.object(t)).map(|t| &t.body) {
        for f in dataflow.steps.iter_mut().filter_map(|s| s.formula.as_mut()) {
            f.when = zd_core::ranges::to_names(&t.ranges, &f.when);
        }
    }
    Ok(LibraryFlow { name: base(&o.name), dataflow, names, tables, add_ons, scripts })
}

/// Save to library (decision 7): one of a table's parameter tables or its dataflow, or with `object` none all of it
/// as a template, saved as the next revision of `name`. Returns that revision. The project isn't changed.
pub fn library_save(project: &Project, path: &str, table: ObjectId, object: Option<ObjectId>, name: &str, note: &str) -> Result<u32, String> {
    let t = project.object(table).ok_or("no such table")?;
    let Body::Table(tb) = &t.body else { return Err(format!("{} isn't a table", t.name)) };
    if name.trim().is_empty() {
        return Err("a library item needs a name".into());
    }
    // A range by name: its words naming other ranges by name, as the library keeps them (0113).
    let portable = |r: &zd_core::Range| zd_core::Range { words: zd_core::ranges::to_names(&tb.ranges, &r.words), ..r.clone() };
    let body = match object {
        Some(id) if tb.ranges.iter().any(|r| r.id == id) => LibraryBody::Range { range: portable(tb.ranges.iter().find(|r| r.id == id).expect("found")) },
        Some(id) => {
            let o = project.object(id).ok_or("no such object")?;
            match &o.body {
                Body::ParameterTable(pt) => LibraryBody::ParameterTable { table: pt.with_range_names(&tb.ranges) },
                Body::Dataflow(_) => LibraryBody::Dataflow { flow: Box::new(flow_of(project, id)?) },
                _ => return Err(format!("{} isn't a parameter table or dataflow", o.name)),
            }
        }
        None => {
            let (template, _) = template_of(project, t, tb)?;
            LibraryBody::Recipe(Box::new(template))
        }
    };
    let mut library = zd_io::read_library(path).map_err(|e| e.to_string())?;
    if let (Some(own), None) = (super::app_library::shipped_name(name), library.item(name.trim(), None)) {
        return Err(format!("{own} is the app's own template: give yours another name"));
    }
    let r = library.add(LibraryItem { name: name.trim().to_string(), note: note.trim().to_string(), revision: 0, saved: String::new(), shipped: false, body });
    zd_io::write_library(path, &library).map_err(|e| e.to_string())?;
    Ok(r)
}

/// `table.copy`: a table copied with its own solids and its recipe, remembering where it came from (decision 8).
pub struct CopyTable;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyTableParams {
    pub table: ObjectId,
    pub name: String,
}

impl Command for CopyTable {
    type Params = CopyTableParams;
    const NAME: &'static str = "table.copy";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Copy a table with its own solids and its own recipe, to change one and compare: it remembers where it came from",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("name", FieldType::Text, "The copy's name")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The copy")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let project = inputs.project();
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("the copy needs a name".into()));
        }
        if project.objects().any(|o| o.kind() == ObjectKind::Table && o.name.eq_ignore_ascii_case(name)) {
            return Err(CommandError::Invalid(format!("a table is named {name} already")));
        }
        let new = ObjectId::new();
        let refs = with_owned(project, object.id, recipe::recipe_of(project, table));
        let mut ids = BTreeMap::new();
        // The copy's recipe is named for it, so the project's objects are named for the copy before it exists.
        let stand_in = Object { id: object.id, revision: object.revision, name: name.to_string(), layer: object.layer, provenance: object.provenance, attributes: object.attributes.clone(), body: object.body.clone() };
        let (mut changes, _, _) = own_changes(project, &stand_in, &refs, new, true, &[], &mut ids);
        let mut next = table.clone();
        recipe::repoint_table(&mut next, &ids);
        let mut solids = 0;
        if let Some(s) = next.solids_in_mut()
            && let Some(own) = s.own_layer
        {
            let layer = LayerId::new();
            let layer_name = format!("{name} solids");
            if project.layer_named(&layer_name).is_some() {
                return Err(CommandError::Invalid(format!("the layer {layer_name} is taken: name the copy something else")));
            }
            changes.insert(0, Change::CreateLayer { name: layer_name.clone(), colour: None, id: Some(layer) });
            let mut solid_ids = BTreeMap::new();
            for o in project.objects().filter(|o| o.layer == own) {
                let id = ObjectId::new();
                solid_ids.insert(o.id, id);
                changes.push(Change::CreateAs { id, name: o.name.clone(), layer: layer_name.clone(), attributes: o.attributes.clone(), body: o.body.clone() });
                solids += 1;
            }
            s.own_layer = Some(layer);
            s.blocks.layers = s.blocks.layers.iter().map(|l| if *l == own { layer } else { *l }).collect();
            s.blocks.ids = s.blocks.ids.iter().map(|i| solid_ids.get(i).copied().unwrap_or(*i)).collect();
        }
        let mut attributes = object.attributes.clone();
        attributes.insert(COPIED_FROM.into(), AttrValue::Text(object.id.to_string()));
        // A copy of a scenario's own table is a table of the project, in the Library, not the scenario's (0130).
        attributes.remove(OWNER);
        if attributes.contains_key("case") {
            attributes.insert("case".into(), AttrValue::Text(name.to_string()));
        }
        changes.push(Change::CreateAs { id: new, name: name.to_string(), layer: layer_name(project, object), attributes, body: Body::Table(Arc::new(next)) });
        Ok(Outcome::new(changes).message(format!("{name}: a copy of {} with its own recipe ({} objects) and {solids} solids", object.name, ids.len())))
    }
}

/// What differs between two tables (decision 8): the recipes first, then the totals.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TableComparison {
    pub recipe: Vec<String>,
    pub totals: Vec<TotalDiff>,
}

/// A field whose total differs: over every row of each table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TotalDiff {
    pub field: String,
    pub a: Option<f64>,
    pub b: Option<f64>,
}

fn rows_said(label: &str, a: &ParameterTable, b: &ParameterTable, out: &mut Vec<String>) {
    let (x, y) = (table_rows(a), table_rows(b));
    for k in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
        let key = if k.is_empty() { "the row for everything".to_string() } else { k.clone() };
        match (x.get(k), y.get(k)) {
            (Some(_), None) => out.push(format!("{label}: {key} only in the first")),
            (None, Some(_)) => out.push(format!("{label}: {key} only in the second")),
            (Some(r), Some(s)) if r != s => {
                for c in r.values.keys().chain(s.values.keys()).collect::<BTreeSet<_>>() {
                    let (v, w) = (r.values.get(c), s.values.get(c));
                    if v != w {
                        let show = |p: Option<&zd_core::ParamValue>| p.map_or("—".to_string(), |p| serde_json::to_string(p).unwrap_or_default().trim_matches('"').to_string());
                        out.push(format!("{label}: {key}, {c} {} → {}", show(v), show(w)));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Two tables compared: their recipes' parameter tables (paired in their setup's order, else by name), their
/// dataflows' steps, their levels, then the totals that differ.
pub fn table_compare(project: &Project, a: ObjectId, b: ObjectId) -> Result<TableComparison, String> {
    let get = |id: ObjectId| -> Result<(&Object, &Table), String> {
        let o = project.object(id).ok_or("no such table")?;
        match &o.body {
            Body::Table(t) => Ok((o, t.as_ref())),
            _ => Err(format!("{} isn't a table", o.name)),
        }
    };
    let ((oa, ta), (ob, tb)) = (get(a)?, get(b)?);
    let mut out = TableComparison::default();
    // Its ranges first (0113, decision 2), by name: one only on one table, or one whose words or nodes differ.
    for x in &ta.ranges {
        match tb.ranges.iter().find(|y| y.name.eq_ignore_ascii_case(&x.name)) {
            Some(y) if x.words_said(&ta.ranges) != y.words_said(&tb.ranges) || x.nodes != y.nodes => {
                out.recipe.push(format!("range {}: {} against {}", x.name, x.words_said(&ta.ranges), y.words_said(&tb.ranges)));
            }
            Some(_) => {}
            None => out.recipe.push(format!("range {} only in {}", x.name, oa.name)),
        }
    }
    for y in tb.ranges.iter().filter(|y| !ta.ranges.iter().any(|x| x.name.eq_ignore_ascii_case(&y.name))) {
        out.recipe.push(format!("range {} only in {}", y.name, ob.name));
    }
    // Its views and charts (0117, workstream 3), by name: one only on one table, or one set differently.
    let view = |t: &Table, v: &zd_core::TableView| zd_core::TableView { id: ObjectId::from_u128(0), when: zd_core::ranges::to_names(&t.ranges, &v.when), ..v.clone() };
    for x in &ta.views {
        match tb.views.iter().find(|y| y.name.eq_ignore_ascii_case(&x.name)) {
            Some(y) if view(ta, x) != view(tb, y) => out.recipe.push(format!("view {} set differently", x.name)),
            Some(_) => {}
            None => out.recipe.push(format!("view {} only in {}", x.name, oa.name)),
        }
    }
    for y in tb.views.iter().filter(|y| !ta.views.iter().any(|x| x.name.eq_ignore_ascii_case(&y.name))) {
        out.recipe.push(format!("view {} only in {}", y.name, ob.name));
    }
    let chart = |t: &Table, c: &zd_core::TableChart| zd_core::TableChart { id: ObjectId::from_u128(0), when: zd_core::ranges::to_names(&t.ranges, &c.when), ..c.clone() };
    for x in &ta.charts {
        match tb.charts.iter().find(|y| y.name.eq_ignore_ascii_case(&x.name)) {
            Some(y) if chart(ta, x) != chart(tb, y) => out.recipe.push(format!("chart {} set differently", x.name)),
            Some(_) => {}
            None => out.recipe.push(format!("chart {} only in {}", x.name, oa.name)),
        }
    }
    for y in tb.charts.iter().filter(|y| !ta.charts.iter().any(|x| x.name.eq_ignore_ascii_case(&y.name))) {
        out.recipe.push(format!("chart {} only in {}", y.name, ob.name));
    }
    // Its checks (workstream 4), the same way, words and the other table's by name.
    let check = |t: &Table, c: &zd_core::TableCheck| zd_core::TableCheck { id: ObjectId::from_u128(0), ..crate::table_checks::portable(project, t, c) };
    for x in &ta.checks {
        match tb.checks.iter().find(|y| y.name.eq_ignore_ascii_case(&x.name)) {
            Some(y) if check(ta, x) != check(tb, y) => out.recipe.push(format!("check {} set differently", x.name)),
            Some(_) => {}
            None => out.recipe.push(format!("check {} only in {}", x.name, oa.name)),
        }
    }
    for y in tb.checks.iter().filter(|y| !ta.checks.iter().any(|x| x.name.eq_ignore_ascii_case(&y.name))) {
        out.recipe.push(format!("check {} only in {}", y.name, ob.name));
    }
    let (ra, rb) = (recipe::recipe_of(project, ta), recipe::recipe_of(project, tb));
    let pt = |id: ObjectId, of: &Table| match project.object(id).map(|o| (&o.name, &o.body)) {
        Some((n, Body::ParameterTable(t))) => Some((n.clone(), t.with_range_names(&of.ranges))),
        _ => None,
    };
    let base = |n: &str| n.find(" (").map_or(n, |i| &n[..i]).to_lowercase();
    for &x in &ra.tables {
        let Some((na, xa)) = pt(x, ta) else { continue };
        match rb.tables.iter().filter_map(|&y| pt(y, tb)).find(|(nb, _)| base(nb) == base(&na)) {
            Some((_, xb)) => rows_said(&base(&na), &xa, &xb, &mut out.recipe),
            None => out.recipe.push(format!("{} only in {}", na, oa.name)),
        }
    }
    for &y in &rb.tables {
        if let Some((nb, _)) = pt(y, tb)
            && !ra.tables.iter().filter_map(|&x| pt(x, ta)).any(|(na, _)| base(&na) == base(&nb))
        {
            out.recipe.push(format!("{} only in {}", nb, ob.name));
        }
    }
    let flow = |id: Option<&ObjectId>| id.and_then(|&i| match project.object(i).map(|o| &o.body) {
        Some(Body::Dataflow(d)) => Some((**d).clone()),
        _ => None,
    });
    if let (Some(fa), Some(fb)) = (flow(ra.dataflows.first()), flow(rb.dataflows.first())) {
        let steps = |d: &Dataflow| d.steps.iter().map(|s| serde_json::to_value(s).unwrap_or_default()).collect::<Vec<_>>();
        let (sa, sb) = (steps(&fa), steps(&fb));
        for (k, (x, y)) in sa.iter().zip(&sb).enumerate() {
            if x != y {
                out.recipe.push(format!("step {}: {} differs", k + 1, x.get("step").and_then(|s| s.as_str()).unwrap_or("?")));
            }
        }
        if sa.len() != sb.len() {
            out.recipe.push(format!("{} steps against {}", sa.len(), sb.len()));
        }
    }
    if ta.level_names() != tb.level_names() {
        out.recipe.push(format!("levels {} against {}", ta.level_names().join(" › "), tb.level_names().join(" › ")));
    }
    let total = |t: &Table, c: &zd_core::TableColumn| -> Option<f64> {
        let (Some(rule), ColumnValues::Number(v)) = (&c.rule, &c.values) else { return None };
        let rows: Vec<usize> = (0..t.rows()).collect();
        zd_core::table_model::total(t, &c.name, rule, v, &rows)
    };
    for c in &ta.columns {
        let Some(d) = tb.column(&c.name) else { continue };
        let (x, y) = (total(ta, c), total(tb, d));
        let differs = match (x, y) {
            (Some(p), Some(q)) => (p - q).abs() > 1e-9 * p.abs().max(q.abs()).max(1.0),
            (None, None) => false,
            _ => true,
        };
        if differs {
            out.totals.push(TotalDiff { field: c.name.clone(), a: x, b: y });
        }
    }
    Ok(out)
}

/// One key of a library item's parameter tables and where Add from library would put it (decision 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyMap {
    pub key: String,
    /// The table's level or field it goes to, or none: not in this table.
    pub to: Option<String>,
}

/// What Add from library would do (decision 5): the item, its keys and where each goes, what the table could take them
/// as, the rows that would come in and those that would be left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AddPreview {
    pub item: String,
    pub revision: u32,
    pub kind: String,
    pub note: String,
    pub keys: Vec<KeyMap>,
    pub choices: Vec<String>,
    pub rows_in: usize,
    pub rows_left: Vec<String>,
    /// A template's own: what it holds a line each, the parts it has to take, the fields it reads beside its keys with where each
    /// goes, and what of this table's they may go to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<TemplatePart>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldMatch>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub field_choices: Vec<FieldChoice>,
}

/// The words a table's parameter rows can be keyed by: its levels, its words columns and what a run labels a unit by.
fn key_choices(table: &Table) -> Vec<String> {
    let mut out: Vec<String> = table.level_names();
    for c in &table.columns {
        if matches!(c.values, ColumnValues::Text(_)) && !c.name.contains('\\') && !out.iter().any(|o| o.eq_ignore_ascii_case(&c.name)) {
            out.push(c.name.clone());
        }
    }
    for l in zd_core::UNIT_LABELS {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(l)) {
            out.push(l.to_string());
        }
    }
    out
}

/// The parameter tables a library item holds, by name.
fn named_tables(item: &LibraryItem) -> Vec<(&str, &ParameterTable)> {
    fn of(t: &[NamedTable]) -> Vec<(&str, &ParameterTable)> {
        t.iter().map(|t| (t.name.as_str(), &t.table)).collect()
    }
    match &item.body {
        LibraryBody::ParameterTable { table } => vec![(item.name.as_str(), table)],
        LibraryBody::Dataflow { flow } => of(&flow.tables),
        LibraryBody::Recipe(t) => {
            let held = t.held.iter().filter_map(|h| if let HeldBody::ParameterTable(x) = &h.what { Some((h.name.as_str(), x)) } else { None });
            t.flow.iter().flat_map(|f| of(&f.tables)).chain(of(&t.tables)).chain(held).collect()
        }
        LibraryBody::Range { .. } => Vec::new(),
    }
}

/// The ranges a library item holds (0113).
fn item_ranges(item: &LibraryItem) -> Vec<&zd_core::Range> {
    match &item.body {
        LibraryBody::Range { range } => vec![range],
        LibraryBody::Recipe(t) => t.ranges.iter().collect(),
        _ => Vec::new(),
    }
}

/// A library range added to a table's ranges (0113, decision 2): its words' keys mapped as Add from library maps a
/// parameter table's, a word for a key not in this table left out and said; the ranges it names found by name; a name
/// the table has already given a number. Returns its name and what was left out.
pub(super) fn add_range(ranges: &mut Vec<zd_core::Range>, from: &zd_core::Range, map: &BTreeMap<String, Option<String>>) -> (String, Vec<String>) {
    let (words, left) = map_words(ranges, &from.words, map);
    let name = unused_name(ranges.iter().map(|r| r.name.as_str()), &from.name);
    ranges.push(zd_core::Range { id: ObjectId::new(), name: name.clone(), words, nodes: from.nodes.clone() });
    (name, left)
}

/// A name none of `taken` has, case aside: the name, else it with a number.
pub(super) fn unused_name<'a>(taken: impl Iterator<Item = &'a str> + Clone, from: &str) -> String {
    let mut name = from.to_string();
    let mut n = 2;
    while taken.clone().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{from} ({n})");
        n += 1;
    }
    name
}

/// Library words put on a table: their keys mapped as Add from library maps a parameter table's, a word for a key not in
/// this table left out and said; the ranges they name found by name and kept by id. Returns the words and what was left.
pub(super) fn map_words(ranges: &[zd_core::Range], from: &BTreeMap<String, String>, map: &BTreeMap<String, Option<String>>) -> (BTreeMap<String, String>, Vec<String>) {
    let mut left = Vec::new();
    let mut words = BTreeMap::new();
    for (k, v) in from {
        if k.eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY) {
            match zd_core::ranges::to_ids(ranges, &BTreeMap::from([(k.clone(), v.clone())])) {
                Ok(w) => words.extend(w),
                Err(e) => left.push(format!("{e}, so it names none")),
            }
            continue;
        }
        match map.iter().find(|(m, _)| m.eq_ignore_ascii_case(k)) {
            Some((_, Some(to))) => {
                words.insert(to.clone(), v.clone());
            }
            Some((_, None)) => left.push(format!("{k}: {v} left out, not in this table")),
            None => {
                words.insert(k.clone(), v.clone());
            }
        }
    }
    (words, left)
}

/// Add from library previewed: each key put where `map` says, else where the table has it by name, else not in this
/// table; the rows that would come in and those left out.
pub fn library_add_preview(project: &Project, table: ObjectId, library: &Library, item: &str, revision: Option<u32>, map: &BTreeMap<String, Option<String>>, parts: &[TemplatePart]) -> Result<AddPreview, String> {
    let o = project.object(table).ok_or("no such table")?;
    let Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let it = library.item(item, revision).ok_or_else(|| format!("the library has no {item}"))?;
    // A table it's built on is matched as it becomes, with the template's levels and fields.
    let lays = matches!(&it.body, LibraryBody::Recipe(x) if super::template_structure::takes_structure(t, x));
    let built;
    let t = match &it.body {
        LibraryBody::Recipe(x) if lays && (parts.is_empty() || parts.contains(&TemplatePart::Structure)) => {
            built = super::template_structure::built(t, x, &BTreeMap::new())?;
            &built
        }
        _ => t,
    };
    let choices = key_choices(t);
    let mut keys: Vec<KeyMap> = Vec::new();
    for (_, pt) in named_tables(it) {
        for f in &pt.filters {
            if keys.iter().any(|k| k.key.eq_ignore_ascii_case(f)) {
                continue;
            }
            let to = match map.iter().find(|(k, _)| k.eq_ignore_ascii_case(f)) {
                Some((_, v)) => v.clone(),
                None => choices.iter().find(|c| c.eq_ignore_ascii_case(f)).cloned(),
            };
            keys.push(KeyMap { key: f.clone(), to });
        }
    }
    for r in item_ranges(it) {
        for f in r.words.keys().filter(|k| !k.eq_ignore_ascii_case(zd_core::ranges::RANGE_KEY)) {
            if keys.iter().any(|k| k.key.eq_ignore_ascii_case(f)) {
                continue;
            }
            let to = match map.iter().find(|(k, _)| k.eq_ignore_ascii_case(f)) {
                Some((_, v)) => v.clone(),
                None => choices.iter().find(|c| c.eq_ignore_ascii_case(f)).cloned(),
            };
            keys.push(KeyMap { key: f.clone(), to });
        }
    }
    let mapped: BTreeMap<String, Option<String>> = keys.iter().map(|k| (k.key.clone(), k.to.clone())).collect();
    let (mut rows_in, mut rows_left) = (0, Vec::new());
    for (_, pt) in named_tables(it) {
        let (m, left) = map_keys(pt, &mapped);
        rows_in += m.rows.len();
        rows_left.extend(left);
    }
    let mut out = AddPreview { item: it.name.clone(), revision: it.revision, kind: it.kind().to_string(), note: it.note.clone(), keys, choices, rows_in, rows_left, ..AddPreview::default() };
    if let LibraryBody::Recipe(template) = &it.body {
        let mut has = parts_of(template, &[]);
        has.retain(|p| match p {
            TemplatePart::Structure => lays,
            TemplatePart::Dataflow => t.reserves_step().is_some() || super::template_structure::has_its_own("", t).is_none(),
            _ => true,
        });
        let with_flow = has.contains(&TemplatePart::Dataflow) && (parts.is_empty() || parts.contains(&TemplatePart::Dataflow));
        out.holds = holds(template);
        out.field_choices = field_choices(t);
        out.fields = field_matches(template, &out.field_choices, map, with_flow).into_iter().filter(|f| !out.keys.iter().any(|k| k.key.eq_ignore_ascii_case(&f.field.name))).collect();
        out.parts = has;
    }
    Ok(out)
}

/// What a library template reads off a pit's blocks, matched to these solids and this seam model: as `asked`, else by name
/// (decision 0160).
pub fn template_reads(project: &Project, library: &Library, item: &str, solids: &[ObjectId], model: Option<ObjectId>, asked: &BTreeMap<String, String>) -> Result<super::BlockReads, String> {
    let it = library.item(item, None).ok_or_else(|| format!("the library has no {item}"))?;
    let LibraryBody::Recipe(t) = &it.body else { return Err(format!("{item} isn't a template")) };
    super::template_structure::block_reads(project, t, solids, model, asked)
}

/// One of a table's own recipe objects, for its Recipe and Parameters (decision 1): where it came from in the library,
/// if it did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnObject {
    pub id: ObjectId,
    pub name: String,
    pub kind: String,
    pub library_item: Option<String>,
    pub library_revision: Option<u32>,
    pub owned: bool,
    /// A parameter's rows and columns, and the folder it's kept in (decision 0157).
    pub rows: Option<usize>,
    pub columns: Option<usize>,
    pub folder: Option<String>,
}

/// A table's recipe with the parameters that belong to it and nothing reads yet (decision 0157): a new one on a table with
/// no dataflow, or one taken off its list.
fn with_owned(project: &Project, table: ObjectId, mut refs: RecipeRefs) -> RecipeRefs {
    let unread: Vec<ObjectId> = project.objects().filter(|o| matches!(o.body, Body::ParameterTable(_)) && recipe::owner_of(&o.attributes) == Some(table) && !refs.tables.contains(&o.id)).map(|o| o.id).collect();
    refs.tables.extend(unread);
    refs
}

/// A table's recipe objects, its own first, each with its library note.
pub fn table_recipe(project: &Project, table: ObjectId) -> Result<Vec<OwnObject>, String> {
    let o = project.object(table).ok_or("no such table")?;
    let Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let refs = with_owned(project, table, recipe::recipe_of(project, t));
    Ok(refs
        .all()
        .filter_map(|id| project.object(id))
        .map(|x| OwnObject {
            id: x.id,
            name: x.name.clone(),
            kind: match x.kind() {
                ObjectKind::Dataflow => "dataflow".into(),
                ObjectKind::ParameterTable => "parameter table".into(),
                other => format!("{other:?}").to_lowercase(),
            },
            library_item: match x.attributes.get(LIBRARY_ITEM) {
                Some(AttrValue::Text(t)) => Some(t.clone()),
                _ => None,
            },
            library_revision: match x.attributes.get(LIBRARY_REVISION) {
                Some(AttrValue::Number(r)) => Some(*r as u32),
                _ => None,
            },
            owned: recipe::owner_of(&x.attributes) == Some(table),
            rows: if let Body::ParameterTable(p) = &x.body { Some(p.rows.len()) } else { None },
            columns: if let Body::ParameterTable(p) = &x.body { Some(p.columns.len()) } else { None },
            folder: match x.attributes.get(super::parameters_split::FOLDER) {
                Some(AttrValue::Text(t)) => Some(t.clone()),
                _ => None,
            },
        })
        .collect())
}

