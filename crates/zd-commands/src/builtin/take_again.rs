//! Take in again (Table model workstream 4, decision 0114): a table's own solids set beside the design as it is now,
//! block by block by name, in five groups (added, gone, changed in the design, changed in the table, changed in both);
//! `table.take_in_again` applies what's picked as one undo; `table.take_blocks_in` puts a table made before 0110 onto a
//! layer of its own; and a solid of a table's own layer says its table and node.
//!
//! The groups need the log, which a command doesn't see: `take_in_changes` reads them, as `rerun_params` does for Run
//! again, and the command applies the ids it's given, checking each.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{attribute_ci, attribute_word, Attributes, Body, BlockPick, Change, ColumnValues, LayerId, Object, ObjectId, ObjectKind, Project, Table, TakenFrom};

use super::template_structure::filled;
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, LogEntry, Outcome};

/// The runs that take a table's solids in, each reading the design solids it took at their revisions.
const TAKES: [&str; 4] = [super::TakeIn::NAME, super::AddInput::NAME, TakeInAgain::NAME, TakeBlocksIn::NAME];

/// The runs that write on a table's solids and leave them the design's still: interrogating them, saying what fills its levels,
/// copying the table.
const NOT_EDITS: [&str; 4] = ["solid.interrogate", "solid.measure", super::InputLevels::NAME, super::CopyTable::NAME];

fn table_of(project: &Project, table: ObjectId) -> Result<(&Arc<Object>, &Table), CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() }),
    }
}

/// Where a table took its solids in from (decision 1): its setup's `taken_from`, or for one taken in before, its
/// `table.take_in` run's layers, filter and how.
pub fn taken_from(project: &Project, log: &[LogEntry], table: ObjectId) -> Option<TakenFrom> {
    let (_, t) = table_of(project, table).ok()?;
    let setup = t.solids_in()?;
    if let Some(from) = &setup.taken_from {
        return Some(from.clone());
    }
    setup.own_layer?;
    log.iter().rev().find_map(|e| match e {
        LogEntry::Run(r) if r.command == super::TakeIn::NAME && r.outputs.iter().any(|o| o.id == table) => {
            let p: super::TakeInParams = serde_json::from_value(r.params.clone()).ok()?;
            let mut layers: Vec<LayerId> = p.layers.iter().filter_map(|n| project.layers().iter().find(|l| l.name == *n).map(|l| l.id)).collect();
            if layers.is_empty() {
                // Taken by id: the design layers those solids were read on are their layers before the run.
                for i in &r.inputs {
                    if let Some(o) = project.revision(i.id, i.revision).or_else(|| project.object(i.id))
                        && matches!(o.body, Body::Solid(_))
                        && Some(o.layer) != setup.own_layer
                        && !layers.contains(&o.layer)
                    {
                        layers.push(o.layer);
                    }
                }
            }
            Some(TakenFrom { layers, filter: p.filter.into_iter().filter(|(_, v)| !v.trim().is_empty()).collect(), moved: p.how == super::TakeHow::Move })
        }
        _ => None,
    })
}

/// One block of the comparison, by name: the design's solid and the table's, with their volumes.
#[derive(Debug, Clone, Serialize)]
pub struct TakeItem {
    pub name: String,
    pub design: Option<ObjectId>,
    pub own: Option<ObjectId>,
    pub design_volume: Option<f64>,
    pub table_volume: Option<f64>,
}

/// A table's own solids set beside the design (decision 2): five groups by block name, and how many are the same.
#[derive(Debug, Clone, Serialize)]
pub struct TakeInChanges {
    pub table: ObjectId,
    /// What it compared with: the design layers by name, and the words (ranges by name).
    pub layers: Vec<String>,
    pub filter: BTreeMap<String, String>,
    pub moved: bool,
    pub added: Vec<TakeItem>,
    pub gone: Vec<TakeItem>,
    pub design: Vec<TakeItem>,
    pub table_changed: Vec<TakeItem>,
    pub both: Vec<TakeItem>,
    pub same: usize,
    /// Names the design has twice: the first is compared, the rest said here.
    pub twice: Vec<String>,
}

fn volume(o: &Object) -> Option<f64> {
    zd_core::measure(o, "volume")
}

/// Whether the table's solid is the design's: the same mesh, and every attribute the design's has the same on it, as it is or
/// with what fills the table's levels under their names.
fn same_as(own: &Object, design: &Object, levels: &BTreeMap<String, String>) -> bool {
    let mesh = match (&own.body, &design.body) {
        (Body::Solid(a), Body::Solid(b)) => Arc::ptr_eq(a.mesh_arc(), b.mesh_arc()) || a.mesh() == b.mesh(),
        _ => false,
    };
    let has = |a: &Attributes| a.iter().all(|(k, v)| own.attributes.get(k) == Some(v));
    mesh && (has(&design.attributes) || (!levels.is_empty() && has(&filled(&design.attributes, levels))))
}

/// The revision each design solid was read at by the last run that took it into this table.
fn revisions_taken(log: &[LogEntry], table: ObjectId) -> BTreeMap<ObjectId, u32> {
    let undone = super::case_state::undone(log);
    let mut out = BTreeMap::new();
    for e in log {
        if let LogEntry::Run(r) = e
            && TAKES.contains(&r.command.as_str())
            && !undone.contains(&r.run)
            && r.outputs.iter().any(|o| o.id == table)
        {
            for i in &r.inputs {
                out.insert(i.id, i.revision);
            }
        }
    }
    out
}

/// Which of these solids were edited since they were last taken in: written by any run but taking them in or [`NOT_EDITS`],
/// whatever has written on them since.
fn edited(log: &[LogEntry], own: &BTreeMap<String, &Arc<Object>>) -> BTreeSet<ObjectId> {
    let undone = super::case_state::undone(log);
    let own: BTreeSet<ObjectId> = own.values().map(|o| o.id).collect();
    let mut out = BTreeSet::new();
    for e in log {
        let LogEntry::Run(r) = e else { continue };
        if undone.contains(&r.run) || NOT_EDITS.contains(&r.command.as_str()) {
            continue;
        }
        let takes = TAKES.contains(&r.command.as_str());
        for o in r.outputs.iter().filter(|o| own.contains(&o.id)) {
            if takes {
                out.remove(&o.id);
            } else {
                out.insert(o.id);
            }
        }
    }
    out
}

/// The table's own solids set beside the design (decisions 1 and 2), from where it took them in, or `from` in its place.
pub fn take_in_changes(project: &Project, log: &[LogEntry], table: ObjectId, from: Option<TakenFrom>) -> Result<TakeInChanges, CommandError> {
    let (object, t) = table_of(project, table)?;
    let setup = t.solids_in().ok_or_else(|| CommandError::Invalid(format!("{} has no solids taken in", object.name)))?;
    let own_layer = setup.own_layer.ok_or_else(|| CommandError::Invalid(format!("{} follows a design layer: take its blocks in first", object.name)))?;
    let from = from.or_else(|| taken_from(project, log, table)).ok_or_else(|| CommandError::Invalid(format!("{} doesn't say where it took its solids in from: name the layers", object.name)))?;
    let ranges = zd_core::Ranges::of(t);
    let design_ids = BlockPick { layers: from.layers.clone(), filter: from.filter.clone(), ids: Vec::new() }.resolve_in(project.objects(), &ranges);
    let mut design: BTreeMap<String, &Arc<Object>> = BTreeMap::new();
    let mut twice = Vec::new();
    for id in design_ids {
        let Some(o) = project.object(id) else { continue };
        if o.layer == own_layer {
            continue;
        }
        if design.contains_key(&o.name) {
            twice.push(o.name.clone());
        } else {
            design.insert(o.name.clone(), o);
        }
    }
    let own: BTreeMap<String, &Arc<Object>> = project.objects().filter(|o| o.layer == own_layer && matches!(o.body, Body::Solid(_))).map(|o| (o.name.clone(), o)).collect();
    let taken = revisions_taken(log, table);
    let edited = edited(log, &own);
    let item = |name: &str, d: Option<&&Arc<Object>>, o: Option<&&Arc<Object>>| TakeItem { name: name.to_string(), design: d.map(|x| x.id), own: o.map(|x| x.id), design_volume: d.and_then(|x| volume(x)), table_volume: o.and_then(|x| volume(x)) };
    let mut out = TakeInChanges {
        table,
        layers: from.layers.iter().map(|l| project.layer(*l).map_or_else(|| "a layer since deleted".to_string(), |x| x.name.clone())).collect(),
        filter: zd_core::ranges::to_names(&t.ranges, &from.filter),
        moved: from.moved,
        added: Vec::new(),
        gone: Vec::new(),
        design: Vec::new(),
        table_changed: Vec::new(),
        both: Vec::new(),
        same: 0,
        twice,
    };
    for (name, d) in &design {
        let Some(o) = own.get(name) else {
            out.added.push(item(name, Some(d), None));
            continue;
        };
        if same_as(o, d, &setup.levels) {
            out.same += 1;
            continue;
        }
        // Changed in the design: read at another revision when it was taken in, or a solid it never took (one moved in,
        // the design cut again in its place).
        let design_changed = taken.get(&d.id).is_none_or(|&rev| rev != d.revision);
        match (design_changed, edited.contains(&o.id)) {
            (true, true) => out.both.push(item(name, Some(d), Some(o))),
            (true, false) => out.design.push(item(name, Some(d), Some(o))),
            (false, true) => out.table_changed.push(item(name, Some(d), Some(o))),
            // Neither: the table's own interrogation, say; it's the table's.
            (false, false) => out.same += 1,
        }
    }
    // A table that moved its solids in took them off the design: one the design hasn't now left it by that move, so none
    // is listed as gone, never taken off for it.
    if !from.moved {
        for (name, o) in &own {
            if !design.contains_key(name) {
                out.gone.push(item(name, None, Some(o)));
            }
        }
    }
    Ok(out)
}

/// `table.take_in_again`: what Take in again picked, applied as one undo (decision 3): the design's solids added, copied
/// in (or moved, where the table took its solids in by move); the table's own solids replaced by the design's mesh and
/// attributes, keeping those only the table's has; the table's solids gone from the design deleted.
pub struct TakeInAgain;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeInAgainParams {
    pub table: ObjectId,
    /// Design solids to take in.
    #[serde(default)]
    pub add: Vec<ObjectId>,
    /// The table's solid and the design's that replaces it, each pair.
    #[serde(default)]
    pub replace: Vec<[ObjectId; 2]>,
    /// The table's solids to take off it.
    #[serde(default)]
    pub remove: Vec<ObjectId>,
    /// Where it takes its solids in from from now on, where it's changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<TakenFrom>,
}

impl Command for TakeInAgain {
    type Params = TakeInAgainParams;
    const NAME: &'static str = "table.take_in_again";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take a table's solids in again: the design's added, replaced or removed on its own layer as picked, one undo",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("add", FieldType::Objects, "Design solids to take in"),
                Field::new("replace", FieldType::Text, "Pairs: the table's solid and the design's that replaces it"),
                Field::new("remove", FieldType::Objects, "The table's solids to take off"),
                Field::new("from", FieldType::Text, "Where it takes its solids from from now on"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, out of date until it runs")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::Table, found: object.kind() }) };
        let setup = t.solids_in().ok_or_else(|| CommandError::Invalid(format!("{} has no solids taken in", object.name)))?;
        let own_layer = setup.own_layer.ok_or_else(|| CommandError::Invalid(format!("{} follows a design layer: take its blocks in first", object.name)))?;
        let own_name = inputs.project().layer(own_layer).map(|l| l.name.clone()).ok_or_else(|| CommandError::Invalid("the table's own layer is gone".into()))?;
        let moved = p.from.as_ref().or(setup.taken_from.as_ref()).is_some_and(|f| f.moved);
        let design_solid = |id: ObjectId| -> Result<&Arc<Object>, CommandError> {
            let o = inputs.object(id)?;
            if !matches!(o.body, Body::Solid(_)) {
                return Err(CommandError::WrongKind { id, expected: ObjectKind::Solid, found: o.kind() });
            }
            if o.layer == own_layer {
                return Err(CommandError::Invalid(format!("{} is already the table's own", o.name)));
            }
            Ok(o)
        };
        let own_solid = |id: ObjectId| -> Result<&Arc<Object>, CommandError> {
            let o = inputs.object(id)?;
            if o.layer != own_layer {
                return Err(CommandError::Invalid(format!("{} isn't one of {}'s own solids", o.name, object.name)));
            }
            Ok(o)
        };
        let mut changes = Vec::new();
        let mut seen = BTreeSet::new();
        for &id in &p.add {
            let d = design_solid(id)?;
            seen.insert(d.id);
            changes.push(if moved {
                Change::Revise { id: d.id, base: d.revision, name: None, layer: Some(own_name.clone()), attributes: (!setup.levels.is_empty()).then(|| filled(&d.attributes, &setup.levels)), body: None }
            } else {
                Change::Create { name: d.name.clone(), layer: own_name.clone(), attributes: filled(&d.attributes, &setup.levels), body: d.body.clone() }
            });
        }
        for &[o_id, d_id] in &p.replace {
            let (o, d) = (own_solid(o_id)?, design_solid(d_id)?);
            if !seen.insert(d.id) {
                return Err(CommandError::Invalid(format!("{} is taken in twice", d.name)));
            }
            // The design's attributes, and those only the table's solid has (its interrogated qualities, say), but never what was
            // measured off a shape it no longer has: the next run measures it again (0161).
            let recut = !matches!((&o.body, &d.body), (Body::Solid(a), Body::Solid(b)) if Arc::ptr_eq(a.mesh_arc(), b.mesh_arc()) || a.mesh() == b.mesh());
            let mut attributes: Attributes = filled(&d.attributes, &setup.levels);
            for (k, v) in o.attributes.iter() {
                let stale = recut && super::MEASURES.iter().any(|m| m.eq_ignore_ascii_case(k));
                if !attributes.contains_key(k) && !stale {
                    attributes.insert(k.to_string(), v.clone());
                }
            }
            changes.push(Change::Revise { id: o.id, base: o.revision, name: Some(d.name.clone()), layer: None, attributes: Some(attributes), body: Some(d.body.clone()) });
            if moved {
                changes.push(Change::Delete { id: d.id, base: d.revision });
            }
        }
        for &id in &p.remove {
            let o = own_solid(id)?;
            changes.push(Change::Delete { id: o.id, base: o.revision });
        }
        let mut next = (**t).clone();
        let mut said_from = String::new();
        if let Some(from) = &p.from {
            if let Some(s) = next.solids_in_mut() {
                s.taken_from = Some(from.clone());
            }
            said_from = ", where it takes from changed".into();
        }
        // Every design solid it compared is read, so the next comparison knows the revision each was taken at.
        changes.push(Change::revise_body(object, Body::Table(Arc::new(next))));
        let (a, r, x) = (p.add.len(), p.replace.len(), p.remove.len());
        Ok(Outcome::new(changes).message(format!("{}: {a} block{} taken in, {r} replaced by the design's, {x} taken off{said_from}; out of date until it runs", object.name, plural(a))))
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `table.take_blocks_in`: a table made before 0110, which follows a design layer, put onto a layer of its own once
/// (decision 6): the blocks its setup picks copied there (sharing their meshes), its setup reading that layer alone, and
/// where it took them from kept.
pub struct TakeBlocksIn;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeBlocksInParams {
    pub table: ObjectId,
    /// Its own layer; `{table} solids` unless given. It mustn't exist yet.
    #[serde(default)]
    pub solids_layer: Option<String>,
}

impl Command for TakeBlocksIn {
    type Params = TakeBlocksInParams;
    const NAME: &'static str = "table.take_blocks_in";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take the blocks a table follows on a design layer onto a layer of its own, so a redesign no longer changes it",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("solids_layer", FieldType::Text, "Its own layer; {table} solids unless given")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its blocks its own")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::Table, found: object.kind() }) };
        if t.inputs.iter().any(|i| matches!(i, zd_core::TableIn::Table(_))) {
            return Err(CommandError::Invalid(format!("{} reads a table in place of blocks: there are none to take in", object.name)));
        }
        let setup = t.solids_in().ok_or_else(|| CommandError::Invalid(format!("{} has no blocks to take in: add solids to it", object.name)))?;
        if setup.own_layer.is_some() {
            return Err(CommandError::Invalid(format!("{}'s blocks are its own already", object.name)));
        }
        let own = p.solids_layer.as_deref().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("{} solids", object.name), str::to_string);
        if inputs.layer(&own).is_ok() {
            return Err(CommandError::Invalid(format!("the layer {own} is taken: name another")));
        }
        let ranges = zd_core::Ranges::of(t);
        let picked = setup.blocks.resolve_in(inputs.objects(), &ranges);
        if picked.is_empty() {
            return Err(CommandError::Invalid(format!("{}'s setup picks no blocks to take in", object.name)));
        }
        let layer = LayerId::new();
        let mut changes = vec![Change::CreateLayer { name: own.clone(), colour: None, id: Some(layer) }];
        let mut from_layers = Vec::new();
        for id in &picked {
            let o = inputs.object(*id)?;
            if !from_layers.contains(&o.layer) {
                from_layers.push(o.layer);
            }
            changes.push(Change::Create { name: o.name.clone(), layer: own.clone(), attributes: o.attributes.clone(), body: o.body.clone() });
        }
        let mut next = (**t).clone();
        let s = next.solids_in_mut().expect("its solids");
        let words = if s.blocks.ids.is_empty() { s.blocks.filter.clone() } else { BTreeMap::new() };
        s.taken_from = Some(TakenFrom { layers: if s.blocks.ids.is_empty() { s.blocks.layers.clone() } else { from_layers }, filter: words, moved: false });
        s.blocks = BlockPick { layers: vec![layer], ..BlockPick::default() };
        s.own_layer = Some(layer);
        changes.push(Change::revise_body(object, Body::Table(Arc::new(next))));
        let n = picked.len();
        Ok(Outcome::new(changes).message(format!("{}: {n} block{} copied onto {own}, the only ones it reads now; it's out of date until it runs, with the same numbers", object.name, plural(n))))
    }
}

/// A solid's table and node (decision 8): the table whose own layer it's on, and its leaf by that table's levels.
#[derive(Debug, Clone, Serialize)]
pub struct SolidTable {
    pub table: ObjectId,
    pub name: String,
    pub node: Vec<String>,
    /// The ROM coal its leaf holds at the table's last run (t), for the only coal solid on the leaf: with two of them the
    /// tonnes are neither's own, and a waste solid beside it has none (decision 0148).
    pub rom_t: Option<f64>,
}

fn is_coal(attributes: &Attributes) -> bool {
    attribute_ci(attributes, "material").is_some_and(|m| attribute_word(m).eq_ignore_ascii_case("coal"))
}

/// The ROM coal tonnes on `leaf`, if `solid` is coal and the only coal of its layer placed there.
fn rom_coal_of(project: &Project, table: &Table, levels: &[String], leaf: &[String], solid: &Object) -> Option<f64> {
    if !is_coal(&solid.attributes) {
        return None;
    }
    let ColumnValues::Number(tonnes) = &table.column("ROM\\Coal\\tonnes")?.values else { return None };
    let words: Vec<Option<&ColumnValues>> = levels.iter().map(|l| table.column(l).map(|c| &c.values)).collect();
    let on_leaf = |i: usize| {
        words.iter().zip(leaf).all(|(values, w)| match values {
            Some(ColumnValues::Text(v)) => v[i].as_deref().unwrap_or("") == w,
            _ => w.is_empty(),
        })
    };
    let rom: f64 = (0..table.rows()).filter(|&i| tonnes[i].is_some_and(|t| t > 0.0) && on_leaf(i)).filter_map(|i| tonnes[i]).sum();
    if rom <= 0.0 {
        return None;
    }
    let defaults = zd_core::leaves::level_defaults(table);
    let shared = project
        .objects()
        .any(|o| o.layer == solid.layer && o.id != solid.id && matches!(o.body, Body::Solid(_)) && is_coal(&o.attributes) && zd_core::leaves::leaf_of(levels, &defaults, &o.attributes) == leaf);
    (!shared).then_some(rom)
}

pub fn solid_table(project: &Project, solid: ObjectId) -> Option<SolidTable> {
    let o = project.object(solid)?;
    if !matches!(o.body, Body::Solid(_)) {
        return None;
    }
    project.objects().find_map(|x| match &x.body {
        Body::Table(t) if t.own_layer() == Some(o.layer) => {
            // Its levels, each with its default word: a table taken in with a dataflow has them before its first run
            // (decision 0129, workstream 3).
            let levels = zd_core::leaves::levels(t);
            let leaf = zd_core::leaves::leaf_of(&levels, &zd_core::leaves::level_defaults(t), &o.attributes);
            let rom_t = rom_coal_of(project, t, &levels, &leaf, o);
            Some(SolidTable { table: x.id, name: x.name.clone(), node: leaf.into_iter().filter(|w| !w.is_empty()).collect(), rom_t })
        }
        _ => None,
    })
}

/// The tables still following a design layer (decision 6), by name: what the open notes say.
pub fn tables_following_a_layer(project: &Project) -> Vec<String> {
    project
        .objects()
        .filter_map(|o| match &o.body {
            Body::Table(t) if !t.objects => t.solids_in().filter(|s| s.own_layer.is_none() && t.has_setup()).map(|_| o.name.clone()),
            _ => None,
        })
        .collect()
}
