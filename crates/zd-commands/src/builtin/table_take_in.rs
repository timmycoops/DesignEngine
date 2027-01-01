//! `table.take_in`: a table takes its solids in from the design (the Build Plan's "Table model", point 4 and its first
//! slice). The solids picked are copied or moved onto a layer of the table's own, and a new table is made whose setup
//! reads that layer alone. From then on cutting the design again changes nothing in the table: Tim, 29 November, "a
//! permanent link to the design is a trap". The table's solids are edited, copied and moved as any solid; a run reads
//! what is on its layer then.
//!
//! A copy shares the original's mesh, so it costs no memory or file space until one of them changes (the project file
//! writes a shared mesh once). A move is a new revision of each solid on the table's layer, undone as any. The run record
//! lists every solid read at its revision: that is where each one came from, and nothing reads it by itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Attributes, Body, BlockPick, Change, LayerId, ObjectId, ObjectKind, ReservesStep, RunStep, SolidsIn, Table, TableIn};

use super::template_structure::{checked_picks, filled};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// How the solids go onto the table's layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakeHow {
    /// Copies, the design left as it was, so one design can feed several tables.
    #[default]
    Copy,
    /// The solids themselves, off the design layer.
    Move,
}

pub struct TakeIn;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeInParams {
    /// The new table's name.
    pub name: String,
    /// The solids, exactly these; or every solid on `layers` that fits `filter`.
    #[serde(default)]
    pub solids: Vec<ObjectId>,
    #[serde(default)]
    pub layers: Vec<String>,
    /// In the bench rules' words, by attribute (`seam`: `U, M`).
    #[serde(default)]
    pub filter: BTreeMap<String, String>,
    #[serde(default)]
    pub how: TakeHow,
    /// The table's own layer; `{name} solids` unless given. It mustn't exist yet.
    #[serde(default)]
    pub solids_layer: Option<String>,
    /// The layer the table itself goes on.
    #[serde(default = "tables_layer")]
    pub layer: String,
    /// What fills it when it runs: the dataflow, and the seam model that orders each column or the stack where there's none.
    /// None makes a table of its solids alone, a row a solid, until steps are added (decision 0117).
    #[serde(default)]
    pub dataflow: Option<ObjectId>,
    #[serde(default)]
    pub model: Option<ObjectId>,
    #[serde(default)]
    pub stack: Vec<String>,
    /// Interrogate as its first step (decision 0117): the seam grids sampled into its solids each time it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrogate: Option<zd_core::InterrogateStep>,
}

fn tables_layer() -> String {
    "tables".into()
}

impl Command for TakeIn {
    type Params = TakeInParams;
    const NAME: &'static str = "table.take_in";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take solids into a new table: copied or moved onto its own layer, the only solids it reads, so cutting the design again changes nothing in it",
            inputs: vec![Field::new("solids", FieldType::Texts, "The solids, by id; or every solid on layers that fits a filter")],
            params: vec![
                Field::new("name", FieldType::Text, "The new table's name"),
                Field::new("layers", FieldType::Texts, "Layers whose solids it takes, by name"),
                Field::new("filter", FieldType::Text, "In the bench rules' words, by attribute"),
                Field::new("how", FieldType::Text, "copy (the design left as it was) or move"),
                Field::new("solids_layer", FieldType::Text, "The table's own layer; {name} solids unless given"),
                Field::new("layer", FieldType::Text, "Layer for the table"),
                Field::object("dataflow", ObjectKind::Dataflow, "The dataflow a run fills it by; none, a table of its solids alone"),
                Field::object("model", ObjectKind::SeamModel, "The seam model that orders each column"),
                Field::new("stack", FieldType::Texts, "The horizons top down, where no seam model is given"),
                Field::new("interrogate", FieldType::Text, "Interrogate as its first step: the seam model, and its settings"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The new table, empty until it runs"), Field::new("solids", FieldType::Objects, "Its solids, on its own layer")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let name = p.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("give the new table a name".into()));
        }
        let own = p.solids_layer.as_deref().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("{name} solids"), str::to_string);
        if inputs.layer(&own).is_ok() {
            return Err(CommandError::Invalid(format!("the layer {own} is taken: a table's own layer is new, so name another")));
        }
        // What fills it, checked as table.setup checks it, so a run can't be refused for it later.
        let dataflow = match p.dataflow {
            Some(id) => Some(reserves_dataflow(inputs, id)?),
            None => None,
        };
        if let Some(step) = &p.interrogate {
            let model = inputs.object(step.model)?;
            if !matches!(model.body, Body::SeamModel(_)) {
                return Err(CommandError::WrongKind { id: step.model, expected: ObjectKind::SeamModel, found: model.kind() });
            }
        }
        match p.model {
            _ if dataflow.is_none() => {}
            Some(id) => {
                let model = inputs.object(id)?;
                if !matches!(model.body, Body::SeamModel(_)) {
                    return Err(CommandError::WrongKind { id, expected: ObjectKind::SeamModel, found: model.kind() });
                }
            }
            None if p.stack.iter().all(|h| h.trim().is_empty()) => return Err(CommandError::Invalid("a table orders each column by a seam model, or by a stack of horizons top down: give one".into())),
            None => {}
        }
        let taken = take_solids(inputs, &p.solids, &p.layers, &p.filter, p.how, &own, None)?;
        let (picked, case, mut changes) = (taken.picked, taken.case, taken.changes);
        // Its solids an input (decision 0117), Interrogate and the dataflow its steps where given.
        let mut table = Table { ranges: taken.range.into_iter().collect(), ..Table::default() };
        table.inputs.push(TableIn::Solids(taken.input));
        if let Some(step) = &p.interrogate {
            table.steps.push(RunStep::Interrogate(step.clone()));
        }
        if let Some(id) = p.dataflow {
            table.steps.push(RunStep::Reserves(ReservesStep { dataflow: id, add_ons: None, tables: None, model: p.model, stack: p.stack.clone(), parameters: None, sources: BTreeMap::new() }));
        }
        // With no dataflow, its rows are its solids', a row each (decision 0117, decision 4).
        if dataflow.is_none() {
            let solids: Vec<&zd_core::Object> = picked.iter().map(|o| o.as_ref()).collect();
            table = super::merge_input_rows(&table, "solids", "solids", &super::solid_rows(&solids, "solids"), false).map_err(CommandError::Invalid)?.table;
        }
        // With one, its levels are the dataflow's, each with its default word: its solids are placed on them from now,
        // and its first run writes their words (decision 0129, workstream 3).
        if let Some(dataflow) = dataflow {
            table.levels = dataflow.table_levels();
        }
        let mut attributes = Attributes::new();
        if let Some(case) = case {
            attributes.insert("case".into(), AttrValue::Text(case));
        }
        changes.push(Change::Create { name: name.to_string(), layer: p.layer.clone(), attributes, body: Body::Table(Arc::new(table)) });
        let verb = match p.how {
            TakeHow::Copy => "copied",
            TakeHow::Move => "moved",
        };
        let n = picked.len();
        Ok(Outcome::new(changes).message(format!("took {n} solid{} into {name}, {verb} onto {own}: run it to fill it", if n == 1 { "" } else { "s" })))
    }
}

/// A reserves dataflow by id: a main dataflow, not an add-on or a row dataflow.
fn reserves_dataflow<'a>(inputs: &Inputs<'a>, id: ObjectId) -> Result<&'a zd_core::Dataflow, CommandError> {
    let flow = inputs.object(id)?;
    let Body::Dataflow(dataflow) = &flow.body else {
        return Err(CommandError::WrongKind { id, expected: ObjectKind::Dataflow, found: flow.kind() });
    };
    if dataflow.add_on || dataflow.rows {
        return Err(CommandError::Invalid(format!("{} isn't a reserves dataflow (it's an add-on or a row dataflow): a table is filled by a main dataflow", flow.name)));
    }
    Ok(dataflow)
}

/// Solids taken onto a table's own layer (decision 0110): the changes that make the layer and copy or move them there,
/// the input that reads them, the range Taken in their filter's words make, their case, and the solids picked.
pub(super) struct Taken<'a> {
    pub changes: Vec<Change>,
    pub input: SolidsIn,
    pub range: Option<zd_core::Range>,
    pub case: Option<String>,
    pub picked: Vec<&'a Arc<zd_core::Object>>,
}

/// Takes solids onto a new layer `own`: exactly `solids`, or every solid on `layers` that fits `filter`. `levels` says what fills
/// each level of the table whose name they don't share, put on the table's own solids under the level's name (decision 0160).
#[allow(clippy::too_many_arguments)]
pub(super) fn take_solids<'a>(inputs: &Inputs<'a>, solids: &[ObjectId], layers: &[String], filter: &BTreeMap<String, String>, how: TakeHow, own: &str, levels: Option<(&zd_core::Object, &zd_core::Table, &BTreeMap<String, String>)>) -> Result<Taken<'a>, CommandError> {
    if zd_core::ranges::names_a_range(filter) {
        return Err(CommandError::Invalid("take solids in by the filter's words, which the table keeps as its range Taken in, not by a range".into()));
    }
    let picked = picked_solids(inputs, solids, layers, filter)?;
    // Moving solids off another table's own layer would take them from that table: copy them instead.
    if how == TakeHow::Move {
        let owned = owned_layers(inputs);
        if let Some(o) = picked.iter().find(|o| owned.contains_key(&o.layer)) {
            return Err(CommandError::Invalid(format!("{} is one of {}'s own solids: copy it in, or the move would take it from that table", o.name, owned[&o.layer])));
        }
    }
    let case = case_of_solids(&picked)?;
    let levels = match levels {
        Some((o, t, picks)) => checked_picks(&o.name, t, picked.iter().map(|o| o.as_ref()), picks).map_err(CommandError::Invalid)?,
        None => BTreeMap::new(),
    };
    let layer = LayerId::new();
    let mut changes = vec![Change::CreateLayer { name: own.to_string(), colour: None, id: Some(layer) }];
    for o in &picked {
        changes.push(match how {
            TakeHow::Copy => Change::Create { name: o.name.clone(), layer: own.to_string(), attributes: filled(&o.attributes, &levels), body: o.body.clone() },
            TakeHow::Move => Change::Revise { id: o.id, base: o.revision, name: None, layer: Some(own.to_string()), attributes: (!levels.is_empty()).then(|| filled(&o.attributes, &levels)), body: None },
        });
    }
    // The words it took its solids in by, kept as its range Taken in (0113), and where they came from (0114), for Take in
    // again to set beside its own solids.
    let words: BTreeMap<String, String> = filter.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
    let range = (!words.is_empty()).then(|| zd_core::Range { id: ObjectId::new(), name: "Taken in".into(), words, nodes: Vec::new() });
    let mut from_layers: Vec<LayerId> = Vec::new();
    for l in picked.iter().map(|o| o.layer) {
        if !from_layers.contains(&l) {
            from_layers.push(l);
        }
    }
    let taken_from = zd_core::TakenFrom {
        layers: from_layers,
        filter: range.as_ref().map(|r| BTreeMap::from([(zd_core::ranges::RANGE_KEY.to_string(), r.id.to_string())])).unwrap_or_default(),
        moved: how == TakeHow::Move,
    };
    let input = SolidsIn { blocks: BlockPick { layers: vec![layer], ..BlockPick::default() }, own_layer: Some(layer), taken_from: Some(taken_from), levels };
    Ok(Taken { changes, input, range, case, picked })
}

/// The solids picked: exactly those named, or every solid on the layers that fits the filter; only solids.
fn picked_solids<'a>(inputs: &Inputs<'a>, solids: &[ObjectId], layers: &[String], filter: &BTreeMap<String, String>) -> Result<Vec<&'a Arc<zd_core::Object>>, CommandError> {
    let ids: Vec<ObjectId> = if !solids.is_empty() {
        solids.to_vec()
    } else if !layers.is_empty() {
        let layers = layers.iter().map(|n| inputs.layer(n).map(|l| l.id)).collect::<Result<Vec<_>, _>>()?;
        BlockPick { layers, filter: filter.clone(), ids: Vec::new() }.resolve(inputs.objects())
    } else {
        return Err(CommandError::Invalid("name the solids, or the layers (and a filter) whose solids it takes".into()));
    };
    if ids.is_empty() {
        return Err(CommandError::Invalid("no solids to take in: none on those layers fit the filter".into()));
    }
    let mut picked = Vec::with_capacity(ids.len());
    for id in ids {
        let o = inputs.object(id)?;
        if !matches!(o.body, Body::Solid(_)) {
            return Err(CommandError::WrongKind { id, expected: ObjectKind::Solid, found: o.kind() });
        }
        if !picked.iter().any(|q: &&Arc<zd_core::Object>| q.id == id) {
            picked.push(o);
        }
    }
    Ok(picked)
}

/// Every table's own layer, with the table's name.
fn owned_layers(inputs: &Inputs<'_>) -> BTreeMap<LayerId, String> {
    inputs
        .objects()
        .filter_map(|o| match &o.body {
            Body::Table(t) => t.own_layer().map(|l| (l, o.name.clone())),
            _ => None,
        })
        .collect()
}

/// The case the solids are of, which the table takes (a run reads only its own case's blocks): one case, or Base where
/// none says one. Solids of several cases go into a table each.
fn case_of_solids(picked: &[&Arc<zd_core::Object>]) -> Result<Option<String>, CommandError> {
    let mut cases: Vec<String> = picked.iter().map(|o| zd_core::leaves::case_of(&o.attributes)).collect();
    cases.sort();
    cases.dedup();
    match cases.as_slice() {
        [one] if one == zd_core::BASE_CASE => Ok(None),
        [one] => Ok(Some(one.clone())),
        _ => Err(CommandError::Invalid(format!("the solids are of {} cases ({}): take each case into a table of its own", cases.len(), cases.join(", ")))),
    }
}
