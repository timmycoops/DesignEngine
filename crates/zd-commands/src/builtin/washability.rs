//! Washability filled from the seam grids (decision 6 of `docs/decisions/0111-the-table-model.md`, and 0135): a yield and
//! an ash grid a cut point, cumulative floats as a laboratory gives them, averaged into each of a table's coal solids and
//! made into the fractions the table keeps. Added to a table in one action, out of what a table is already made of:
//!
//! - its Interrogate step weighs each floats ash by coal tonnes × the yield at its cut, not by coal tonnes alone;
//! - its reserves dataflow carries, for each cut, the yield and the ash in the floats as a % of the coal (yield × ash):
//!   both average by plain tonnes, so they stay exact where blocks, benches and seams are joined;
//! - a row dataflow after it makes them into the fraction set's tonnes and ash, one Starlark formula a site edits where
//!   its grids aren't cumulative.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_core::{Body, Dataflow, DataflowField, DataflowStep, FieldSource, FormulaStep, FractionSet, ObjectId, ObjectKind, RunStep};
use zd_reserves::{Field, FieldKind, FieldRule};

use crate::{CommandError, Session};

/// One cut point: its density, and the codes of its yield and ash grids in the seam model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WashCut {
    pub density: f64,
    /// The floats' yield, % of the coal.
    #[serde(rename = "yield")]
    pub floats: String,
    /// The floats' ash, %.
    pub ash: String,
}

/// Where a table's washability comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WashGrids {
    /// The fraction set's name.
    #[serde(default = "wash")]
    pub name: String,
    /// Lightest first.
    pub cuts: Vec<WashCut>,
    /// The raw ash's grid code: what the sinks' ash is worked out from.
    pub raw_ash: String,
}

fn wash() -> String {
    "Wash".into()
}

/// The formula step put in the reserves dataflow, after `initialise`.
pub const CARRY_STEP: &str = "washability_ash";

/// A cut in a field's name: 1.35 is `135`, 1.325 is `1325`.
fn tag(density: f64) -> String {
    let words = format!("{density:.3}").replace('.', "");
    words.strip_suffix('0').map(str::to_string).unwrap_or(words)
}

fn yield_field(density: f64) -> String {
    format!("floats_{}", tag(density))
}

fn ash_field(density: f64) -> String {
    format!("floats_ash_{}", tag(density))
}

/// Text as a Starlark string.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The reserves dataflow's formula: the ash in the floats at each cut, as a % of the coal.
fn carry_script(cuts: &[WashCut], prefix: &str) -> String {
    let mut out = String::from(
        "# The ash in the floats at each cut, as a % of the coal: yield x ash. It averages by plain tonnes, as the yield does,\n# so both stay right where blocks, benches or seams are joined. The Wash formula after final makes the fractions.\ndef ash_in(floats, ash):\n    if floats == None or ash == None:\n        return None\n    return floats * ash / 100\n\ndef formula(unit, p):\n",
    );
    for c in cuts {
        out.push_str(&format!("    unit.{} = ash_in(unit.{}, getattr(unit.block, {}, None))\n", ash_field(c.density), yield_field(c.density), quoted(&format!("{prefix}{}", c.ash))));
    }
    out
}

/// The row dataflow's formula: the cumulative floats made into fractions, the sinks what's left of the raw coal.
fn fractions_script(set: &FractionSet, cuts: &[WashCut], folder: &str, raw: &str) -> String {
    let labels = set.fractions();
    let column = |field: &str| quoted(&format!("{folder}\\{field}"));
    let own = |label: &str, what: &str| quoted(&format!("{}\\{label}\\{what}", set.name));
    let floats: String = cuts.iter().zip(&labels).map(|(c, l)| format!("        ({}, row[{}], row[{}]),\n", quoted(l), column(&yield_field(c.density)), column(&ash_field(c.density)))).collect();
    let writes: String = labels.iter().enumerate().map(|(k, l)| format!("    row[{}], row[{}] = made[{k}]\n", own(l, "tonnes"), own(l, "ash"))).collect();
    let sinks = &labels[labels.len() - 1];
    format!(
        r#"# Washability from cumulative floats: the yield at each cut (% of the coal) and the ash in those floats (% of the coal),
# as the seam grids gave them, made into each density fraction's tonnes and ash. The sinks are what's left of the raw coal.
SMALL = 0.000001  # % of the coal: arithmetic rounding, never a real difference

def running_total(fractions):
    out, y_so_far, a_so_far = [], 0, 0
    for name, y, a in fractions:
        if y == None or a == None:
            fail("no yield or ash at " + name)
        y_so_far, a_so_far = y_so_far + y, a_so_far + a
        out.append((name, y_so_far, a_so_far))
    return out

def formula(row, p):
    tonnes = row[{tonnes}]
    floats = [
{floats}    ]
    if tonnes == None or tonnes <= 0 or all([y == None for _, y, _ in floats]):
        return
    # The grids are cumulative: everything that floats at each cut. Where a site's give each fraction by itself, take the
    # # off the next line, which adds them up.
    # floats = running_total(floats)
    raw = row[{raw}]
    if raw == None:
        fail("no raw ash, so the sinks' ash can't be worked out")
    made = []
    yield_before, ash_before = 0, 0
    for name, y, a in floats + [({sinks}, 100, raw)]:
        if y == None or a == None:
            fail("no yield or ash at " + name)
        share, ash = y - yield_before, a - ash_before
        if share < -SMALL:
            fail("the yield falls at " + name + ", from " + str(yield_before) + " to " + str(y) + " %")
        if ash < -SMALL or ash > share + SMALL:
            fail("the ash of " + name + " works out under 0 or over 100 %")
        if share <= SMALL:
            made.append((0, None))
        else:
            made.append((tonnes * share / 100, ash / share * 100))
        yield_before, ash_before = y, a
{writes}"#,
        tonnes = column("tonnes"),
        raw = column(raw),
        sinks = quoted(sinks),
    )
}

/// The row dataflow that fills the set.
fn fractions_flow(set: &FractionSet, cuts: &[WashCut], folder: &str, raw: &str) -> Dataflow {
    let mut fields = Vec::new();
    let mut units = BTreeMap::new();
    for label in set.fractions() {
        let tonnes = format!("{}\\{label}\\tonnes", set.name);
        let ash = format!("{}\\{label}\\ash", set.name);
        units.insert(tonnes.clone(), "t".to_string());
        units.insert(ash.clone(), "%".to_string());
        fields.push(DataflowField { field: Field::new(&tonnes, FieldKind::Other, FieldRule::AddsUp), source: FieldSource::Worked });
        fields.push(DataflowField { field: Field::new(&ash, FieldKind::Quality, FieldRule::WeightedBy(zd_core::WeightBy::field("tonnes"))), source: FieldSource::Worked });
    }
    let step = formula_step("fractions", fractions_script(set, cuts, folder, raw), BTreeMap::new());
    Dataflow { rows: true, fields, units, steps: vec![step], ..Dataflow::default() }
}

fn formula_step(name: &str, script: String, when: BTreeMap<String, String>) -> DataflowStep {
    DataflowStep { formula: Some(FormulaStep { when, script, tests: Vec::new() }), ..DataflowStep::on(name) }
}

impl Session {
    /// Fills a table's washability from its seam model's grids (see the module's notes): the reserves dataflow and a new
    /// row dataflow saved, the fraction set put on the table, its Interrogate step's weights set and the row dataflow
    /// added after its steps. One undo; a refusal leaves the project as it was. Nothing is worked out until the table is
    /// run. Gives back the row dataflow's id.
    pub fn add_washability(&mut self, table: ObjectId, grids: &WashGrids) -> Result<ObjectId, CommandError> {
        let since = self.undo_steps();
        let own = json!({ "table": table });
        // The table's own copy of its dataflow is changed, never one another table runs on (0112).
        let done = self
            .run("table.own_recipe", own.clone())
            .and_then(|_| self.washability_added(table, grids))
            .and_then(|rows| self.run("table.own_recipe", own).map(|r| (rows, r.run)));
        match done {
            Ok((rows, run)) => {
                self.join_undo(since, run);
                Ok(rows)
            }
            Err(e) => {
                while self.undo_steps() > since {
                    self.undo();
                }
                Err(e)
            }
        }
    }

    /// The runs of [`Session::add_washability`], each an undo of its own.
    fn washability_added(&mut self, table: ObjectId, grids: &WashGrids) -> Result<ObjectId, CommandError> {
        let refused = |why: String| CommandError::Invalid(why);
        let object = self.project().object(table).cloned().ok_or(CommandError::MissingObject(table))?;
        let Body::Table(t) = &object.body else {
            return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() });
        };
        let set = FractionSet { name: grids.name.trim().to_string(), cuts: grids.cuts.iter().map(|c| c.density).collect(), qualities: vec!["ash".into()] };
        set.check().map_err(refused)?;
        let codes: Vec<&String> = grids.cuts.iter().flat_map(|c| [&c.floats, &c.ash]).chain([&grids.raw_ash]).collect();
        if codes.iter().any(|c| c.trim().is_empty()) {
            return Err(refused("every cut needs its yield grid and its ash grid, and the raw ash its own".into()));
        }
        if let Some((_, twice)) = codes.iter().enumerate().find(|(i, c)| codes[..*i].iter().any(|b| b.eq_ignore_ascii_case(c))) {
            return Err(refused(format!("the grid {twice} is picked twice: a grid a yield and an ash at each cut, and one for the raw ash")));
        }
        let Some(reserves) = t.reserves_step() else {
            return Err(refused(format!("{} has no reserves dataflow, whose rows the washability is worked out on: add one first", object.name)));
        };
        let Some(at) = t.steps.iter().position(|s| matches!(s, RunStep::Interrogate(_))) else {
            return Err(refused(format!("{} has no Interrogate step to read the grids into its solids: add one first", object.name)));
        };
        let RunStep::Interrogate(mut interrogate) = t.steps[at].clone() else { unreachable!("matched above") };
        let Some(Body::SeamModel(model)) = self.project().object(interrogate.model).map(|o| o.body.clone()) else {
            return Err(CommandError::MissingObject(interrogate.model));
        };
        if let Some(none) = codes.iter().find(|c| !model.horizons.iter().any(|h| h.grids.contains_key(c.as_str()))) {
            return Err(refused(format!("the seam model has no {none} grid on any seam")));
        }
        for c in &grids.cuts {
            interrogate.weights.insert(c.ash.clone(), vec![model.density.clone(), c.floats.clone()]);
        }
        if !interrogate.variables.is_empty() {
            for c in &codes {
                if !interrogate.variables.contains(c) {
                    interrogate.variables.push(c.to_string());
                }
            }
        }

        // The reserves dataflow: a yield a cut read off the block, and the ash in its floats worked from it.
        let flow_id = reserves.dataflow;
        let flow_object = self.project().object(flow_id).cloned().ok_or(CommandError::MissingObject(flow_id))?;
        let Body::Dataflow(d) = &flow_object.body else {
            return Err(CommandError::WrongKind { id: flow_id, expected: ObjectKind::Dataflow, found: flow_object.kind() });
        };
        let mut d = (**d).clone();
        if d.steps.iter().any(|s| s.step == CARRY_STEP) {
            return Err(refused(format!("{} carries washability already: change its {CARRY_STEP} step and the formula after it", flow_object.name)));
        }
        let quality = |name: &str| Field::new(name, FieldKind::Quality, FieldRule::AddsUp);
        // Averaged as the dataflow's own qualities are: by the volume × its density.
        let by_tonnes = d
            .fields
            .iter()
            .find(|f| f.field.kind == FieldKind::Quality && f.field.rule.weight().is_some_and(|w| w.times.is_some()))
            .map(|f| f.field.rule.clone())
            .or_else(|| {
                let volume = d.fields.iter().find(|f| f.field.kind == FieldKind::Volume)?;
                let density = d.fields.iter().find(|f| f.field.kind == FieldKind::Density)?;
                Some(FieldRule::WeightedBy(zd_core::WeightBy::times(&volume.field.name, &density.field.name)))
            })
            .ok_or_else(|| refused(format!("{} has no density to weigh a yield by", flow_object.name)))?;
        let attribute = |code: &str| format!("{}{code}", interrogate.prefix);
        let sources = reserves.sources.clone();
        let reads = |f: &DataflowField, code: &str| matches!(sources.get(&f.field.name).unwrap_or(&f.source), FieldSource::Attribute { attribute: a } if *a == attribute(code));
        let raw = match d.fields.iter().find(|f| reads(f, &grids.raw_ash)) {
            Some(f) if f.field.rule == by_tonnes => f.field.name.clone(),
            _ => {
                d.fields.push(DataflowField { field: Field { rule: by_tonnes.clone(), ..quality("raw_ash") }, source: FieldSource::Attribute { attribute: attribute(&grids.raw_ash) } });
                "raw_ash".to_string()
            }
        };
        for c in &grids.cuts {
            d.fields.push(DataflowField { field: Field { rule: by_tonnes.clone(), ..quality(&yield_field(c.density)) }, source: FieldSource::Attribute { attribute: attribute(&c.floats) } });
            d.fields.push(DataflowField { field: Field { rule: by_tonnes.clone(), ..quality(&ash_field(c.density)) }, source: FieldSource::Worked });
        }
        let after = d.steps.iter().position(|s| s.step == "initialise").map(|i| i + 1).ok_or_else(|| refused(format!("{} has no initialise step", flow_object.name)))?;
        d.steps.insert(after, formula_step(CARRY_STEP, carry_script(&grids.cuts, &interrogate.prefix), [("material".to_string(), "coal".to_string())].into_iter().collect()));
        // The coal in place, before any loss or dilution: the blend adds the stone itself (0135, decision 5).
        if !d.steps[after..].iter().any(|s| s.on && s.step == "in_situ") {
            return Err(refused(format!("{} has no in_situ step on after initialise, which writes the coal in place the washability is worked out on: turn it on first", flow_object.name)));
        }
        let rows = fractions_flow(&set, &grids.cuts, "Insitu\\Coal", &raw);

        self.run("dataflow.save", json!({ "dataflow": flow_id.to_string(), "name": flow_object.name, "content": d }))?;
        let base = format!("{} from grids", set.name);
        let taken = |n: &str| self.project().objects().any(|o| o.name.eq_ignore_ascii_case(n));
        let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a number not taken");
        let saved = self.run("dataflow.save", json!({ "name": name, "content": rows }))?;
        let rows = saved.outputs.first().map(|o| o.id).ok_or_else(|| refused("nothing was made".into()))?;
        self.run("table.fraction_set", json!({ "table": table, "set": set, "filled_by": rows }))?;
        self.run("table.set_step", json!({ "table": table, "at": at, "step": RunStep::Interrogate(interrogate) }))?;
        self.run("table.add_step", json!({ "table": table, "step": { "kind": "rows", "dataflow": rows } }))?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_names_its_fields() {
        assert_eq!([1.3, 1.35, 1.325, 2.0].map(tag), ["130", "135", "1325", "200"]);
    }
}
