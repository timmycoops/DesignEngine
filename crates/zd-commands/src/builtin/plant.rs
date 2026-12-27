//! What a site's plant makes of each record's coal (the Build Plan's "Plant step plan", decisions 1 to 8, and 0135): a
//! yield and an ash at each density the plant can be set to, from a table's washability and one parameter table, Plant
//! numbers. Added to a table in one action, out of what a table is already made of: a parameter table, a row dataflow of
//! one Starlark formula a site edits, and a step that runs it after the table's others.
//!
//! The coarse coal is cut at the set density plus the plant's offset, held between its lowest and highest cut and spread by
//! Ep; the fines' yield is an ash balance between their product and tailings; the stone in the ROM coal is washed with it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_core::{Body, Dataflow, DataflowField, DataflowStep, FieldSource, FormulaStep, FractionSet, ObjectId, ObjectKind, ParamValue, ParameterRow, ParameterTable, ValueColumn, WeightBy};
use zd_reserves::{Field, FieldKind, FieldRule};

use super::washability::quoted;
use crate::{CommandError, Session};

/// A plant put on a table: the densities it can be set to, the washability it washes and the coal it's fed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantStep {
    /// The step's name, and its columns' folder.
    #[serde(default = "plant")]
    pub name: String,
    /// The densities it can be set to, lightest first.
    pub densities: Vec<f64>,
    /// The fraction set washed; the table's only one where not given.
    #[serde(default)]
    pub wash: Option<String>,
    /// The column of coal fed, in air-dried tonnes, stone and all.
    #[serde(default = "feed")]
    pub feed: String,
    /// The column of the coal in that feed without its stone, in air-dried tonnes.
    #[serde(default = "clean")]
    pub clean: String,
}

fn plant() -> String {
    "Plant".into()
}

fn feed() -> String {
    "ROM\\Coal\\tonnes_ad".into()
}

fn clean() -> String {
    "ROM\\Clean coal\\tonnes_ad".into()
}

impl PlantStep {
    /// A plant of these densities, the rest as they start.
    pub fn at(densities: &[f64]) -> Self {
        PlantStep { name: plant(), densities: densities.to_vec(), wash: None, feed: feed(), clean: clean() }
    }

    /// Whether it holds together by itself: a name for a folder, and densities a plant can be set to, rising, each with a
    /// name of its own.
    fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.contains('\\') {
            return Err("a plant needs a name without a \\".into());
        }
        check_densities(&self.densities)
    }
}

/// Densities a plant can be set to: rising, each with a name of its own.
pub(super) fn check_densities(densities: &[f64]) -> Result<(), String> {
    if densities.is_empty() {
        return Err("a plant needs a density it can be set to, such as 1.40".into());
    }
    if let Some(d) = densities.iter().find(|d| !(1.0..=3.0).contains(*d)) {
        return Err(format!("{d} isn't a density a plant can be set to: they run from 1 to 3"));
    }
    if let Some(d) = densities.iter().find(|d| (*d * 1000.0 - (*d * 1000.0).round()).abs() > 1e-6) {
        return Err(format!("{d} has more than three decimals, finer than a plant can be set"));
    }
    if densities.windows(2).any(|w| w[1] <= w[0]) {
        return Err("the plant's densities must rise from the lightest, each once".into());
    }
    Ok(())
}

/// A set density as its columns' folder has it: `1.40`, `1.425`.
pub(super) fn set_at(density: f64) -> String {
    let words = format!("{density:.3}");
    words.strip_suffix('0').map(str::to_string).unwrap_or(words)
}

/// What each density writes: its name, unit and how it adds up. Ash by the tonnes made, never by the coal fed.
pub(super) fn writes(feed: &str) -> [(&'static str, &'static str, FieldRule); 6] {
    let by = |field: &str| FieldRule::WeightedBy(WeightBy::field(field));
    [
        ("yield", "%", by(feed)),
        ("ash", "%", by("product")),
        ("product", "t", FieldRule::AddsUp),
        ("product_ar", "t", FieldRule::AddsUp),
        ("rejects", "t", FieldRule::AddsUp),
        ("near_gravity", "%", by(feed)),
    ]
}

/// The numbers a plant starts with, to be changed to the site's own: (name, unit, what it is, value). `cuts` are the
/// washability's: its lightest coal is taken 0.05 under the first, and its sinks at 2.00 or past the last.
fn numbers(cuts: &[f64]) -> Vec<(&'static str, &'static str, &'static str, f64)> {
    let tidy = |x: f64| (x * 1000.0).round() / 1000.0;
    vec![
        ("offset", "", "The plant cuts this much denser than its set density", 0.15),
        ("ep", "", "How spread the cut is: 0 is a perfect one", 0.04),
        ("lowest_cut", "", "The bath can't cut lighter than this", 1.3),
        ("highest_cut", "", "The bath can't cut denser than this", 1.8),
        ("coarse_share", "%", "Of the feed; the rest is fines", 70.0),
        ("fines_ash", "%", "Ash of the fines product, the filter cake", 8.0),
        ("tailings_ash", "%", "Ash of the fines tailings: the fines yield comes from the two", 60.0),
        ("dilution", "%", "Stone in the feed, where a record has no dilution of its own", 5.0),
        ("stone_ash", "%", "Ash of the stone in the feed", 80.0),
        ("yield_factor", "", "Plant yield over modelled yield, from your reconciliation", 0.98),
        ("breaker_reject", "%", "Taken off the feed before the plant", 1.0),
        ("moisture_ad", "%", "Product moisture, air dried", 2.0),
        ("moisture_ar", "%", "Product moisture as received: the total, as sold", 10.0),
        ("lightest_rd", "", "Density of the coal that floats at the first cut", tidy(cuts[0] - 0.05)),
        ("sinks_rd", "", "Density of the sinks and the stone", tidy((cuts[cuts.len() - 1] + 0.1).max(2.0))),
        ("near_gravity_band", "", "Near-gravity coal is within this of the cut", 0.1),
    ]
}

/// Plant numbers: a row that serves every seam, with the seam column a row of a seam's own fits on.
fn numbers_table(cuts: &[f64], seam: Option<&str>) -> ParameterTable {
    let numbers = numbers(cuts);
    ParameterTable {
        filters: seam.map(str::to_string).into_iter().collect(),
        columns: numbers.iter().map(|(name, unit, note, _)| ValueColumn { note: note.to_string(), ..ValueColumn::number(name, unit) }).collect(),
        rows: vec![ParameterRow { when: BTreeMap::new(), values: numbers.iter().map(|(name, _, _, x)| (name.to_string(), ParamValue::Number(*x))).collect() }],
    }
}

/// The formula's lines for one density. A density put on or taken off later is these lines, the rest left as a site has them.
pub(super) fn density_lines(name: &str, density: f64) -> String {
    let own = |what: &str| format!("row[{}]", quoted(&format!("{name}\\{}\\{what}", set_at(density))));
    format!(
        "    {}, {}, {} = made({}, shares, ash, densities, fines, fines_ash, p)\n    {}, {}, {} = tonnes_of(rom, {}, p)\n",
        own("yield"),
        own("ash"),
        own("near_gravity"),
        set_at(density),
        own("product"),
        own("product_ar"),
        own("rejects"),
        own("yield")
    )
}

/// The formula: what each density makes of a record.
fn plant_script(step: &PlantStep, set: &FractionSet) -> String {
    let labels = set.fractions();
    let of = |label: &str, what: &str| format!("row[{}]", quoted(&format!("{}\\{label}\\{what}", set.name)));
    let list = |what: &str| labels.iter().map(|l| of(l, what)).collect::<Vec<_>>().join(", ");
    let between: String = set.cuts.windows(2).map(|w| format!("{:?}, ", ((w[0] + w[1]) / 2.0 * 1e6).round() / 1e6)).collect();
    let made: String = step.densities.iter().map(|&d| density_lines(step.name.trim(), d)).collect();
    let named: String = numbers(&set.cuts).iter().map(|(n, ..)| quoted(n)).collect::<Vec<_>>().join(", ");
    format!(
        r#"# What the plant makes of each record's coal at each density it can be set to, from its washability. Every number is in
# the plant's numbers table. Yields are % of the ROM coal, air dried, with the stone in it washed as well.
NUMBERS = [{named}]

def made(density, shares, ash, densities, fines, fines_ash, p):
    # The coarse coal: cut denser than the set density by the offset, inside what the bath can do, and spread by Ep.
    cut = clamp(density + p.offset, p.lowest_cut, p.highest_cut)
    if abs(cut - density - p.offset) > 0.000001:
        print("set at " + fixed(density, 3) + " it cuts at " + fixed(cut, 3) + ", a limit of the plant's")
    floats, floats_ash = floats_at(shares, ash, densities, cut, p.ep)
    # Coarse and fines together, each on its share of the feed.
    coarse, fine = floats * p.coarse_share / 100, fines * (100 - p.coarse_share) / 100
    both = coarse + fine
    near = near_cut(shares, densities, cut, p.near_gravity_band)
    if both <= 0:
        return 0, None, near
    # Breaker reject never reaches the plant. No factor makes more than what does.
    fed = 1 - p.breaker_reject / 100
    plant_yield = both * p.yield_factor * fed
    if plant_yield > 100 * fed:
        print("the yield factor takes the yield at " + fixed(density, 3) + " past all the coal fed, so it's held there")
        plant_yield = 100 * fed
    return plant_yield, (coarse * (floats_ash or 0) + fine * fines_ash) / both, near

def tonnes_of(rom, plant_yield, p):
    product = rom * plant_yield / 100
    # Product air dried, product as sold at its total moisture, and rejects.
    return product, product * (100 - p.moisture_ad) / (100 - p.moisture_ar), rom - product

def formula(row, p):
    rom, clean = row[{feed}], row[{clean}]
    if rom == None or rom <= 0:
        return
    tonnes = [{tonnes}]
    ash = [{ash}]
    if any([t == None for t in tonnes]) or not any([t > 0 for t in tonnes]):
        print("no washability, so no plant yield")
        return
    missing = [n for n in NUMBERS if getattr(p, n) == None]
    if missing:
        fail("the plant's numbers have no " + ", ".join(missing) + " for this coal")
    if p.tailings_ash <= p.fines_ash:
        fail("the fines' tailings ash must be over their product's: their yield comes from the two")
    if any([a == None and t > 0 for t, a in zip(tonnes, ash)]):
        fail("a density fraction has tonnes and no ash")
    # The stone in the feed, % of it: the record's own ROM less its clean coal.
    if clean != None and clean < rom * (1 - 0.000000001):
        stone = 100 * (rom - max(clean, 0)) / rom
    else:
        stone = p.dilution
        print("no dilution of its own, so the plant numbers' is used")
    # The feed as % of the ROM coal: each density fraction, then the stone, with the density each is taken at.
    coal = 0
    for t in tonnes:
        coal += t
    shares = [t / coal * (100 - stone) for t in tonnes] + [stone]
    ash = [a or 0 for a in ash] + [p.stone_ash]
    densities = [p.lightest_rd, {between}p.sinks_rd, p.sinks_rd]
    # The fines, by ash: what of them is product for the two ashes to make the feed's. Feed cleaner than the fines product
    # all passes, at its own ash.
    feed_ash = weighted(ash, shares)
    fines = 100 * clamp((p.tailings_ash - feed_ash) / (p.tailings_ash - p.fines_ash), 0, 1)
    fines_ash = min(feed_ash, p.fines_ash)
{made}"#,
        feed = quoted(&step.feed),
        clean = quoted(&step.clean),
        tonnes = list("tonnes"),
        ash = list("ash"),
    )
}

/// The row dataflow: its fields, a folder a density, and its one formula, reading Plant numbers.
fn plant_flow(step: &PlantStep, set: &FractionSet, numbers: ObjectId) -> Dataflow {
    let (mut fields, mut units) = (Vec::new(), BTreeMap::new());
    for &d in &step.densities {
        for (what, unit, rule) in writes(&step.feed) {
            let name = format!("{}\\{}\\{what}", step.name.trim(), set_at(d));
            units.insert(name.clone(), unit.to_string());
            let kind = if what == "ash" { FieldKind::Quality } else { FieldKind::Other };
            fields.push(DataflowField { field: Field::new(&name, kind, rule), source: FieldSource::Worked });
        }
    }
    let formula = FormulaStep { when: BTreeMap::new(), script: plant_script(step, set), tests: Vec::new() };
    Dataflow { rows: true, fields, units, parameters: vec![numbers], steps: vec![DataflowStep { formula: Some(formula), ..DataflowStep::on("plant") }], ..Dataflow::default() }
}

impl Session {
    /// Puts a plant on a table (see the module's notes): Plant numbers and a row dataflow saved as the table's own, and the
    /// dataflow added after its steps. One undo; a refusal leaves the project as it was. Nothing is worked out until the
    /// table is run. Gives back the ids of the row dataflow and of Plant numbers.
    pub fn add_plant(&mut self, table: ObjectId, step: &PlantStep) -> Result<(ObjectId, ObjectId), CommandError> {
        let since = self.undo_steps();
        let done = self.plant_added(table, step).and_then(|ids| self.run("table.own_recipe", json!({ "table": table })).map(|r| (ids, r.run)));
        match done {
            Ok((ids, run)) => {
                self.join_undo(since, run);
                Ok(ids)
            }
            Err(e) => {
                while self.undo_steps() > since {
                    self.undo();
                }
                Err(e)
            }
        }
    }

    /// The runs of [`Session::add_plant`], each an undo of its own.
    fn plant_added(&mut self, table: ObjectId, step: &PlantStep) -> Result<(ObjectId, ObjectId), CommandError> {
        let refused = |why: String| CommandError::Invalid(why);
        let object = self.project().object(table).cloned().ok_or(CommandError::MissingObject(table))?;
        let Body::Table(t) = &object.body else {
            return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() });
        };
        step.check().map_err(refused)?;
        let washed: Vec<&FractionSet> = t.fraction_sets.iter().filter(|s| step.wash.as_ref().is_none_or(|w| s.name.eq_ignore_ascii_case(w.trim()))).collect();
        let set = match (&washed[..], &step.wash) {
            ([one], _) => *one,
            ([], Some(w)) => return Err(refused(format!("{} has no washability called {w}", object.name))),
            ([], None) => return Err(refused(format!("{} has no washability, which the plant's yields are worked out from: add it first", object.name))),
            (many, _) => return Err(refused(format!("{} has {} sets of washability: say which the plant washes, {}", object.name, many.len(), many.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(" or ")))),
        };
        if !set.qualities.iter().any(|q| q == "ash") {
            return Err(refused(format!("the washability {} carries no ash, which the plant's ash is worked out from", set.name)));
        }
        let folder = format!("{}\\", step.name.trim()).to_lowercase();
        let has = |column: &str| t.columns.iter().any(|c| c.name.to_lowercase().starts_with(column));
        let adds = |f: &Dataflow| f.rows && f.fields.iter().any(|f| f.field.name.to_lowercase().starts_with(&folder));
        let listed = t.steps.iter().filter_map(|s| if let zd_core::RunStep::Rows(r) = s { self.project().object(r.dataflow) } else { None });
        if has(&folder) || listed.into_iter().any(|o| matches!(&o.body, Body::Dataflow(d) if adds(d))) {
            return Err(refused(format!("{} has a {} already: change its formula and its numbers, or give this one another name", object.name, step.name.trim())));
        }
        for (column, what) in [(&step.feed, "the ROM coal fed to the plant"), (&step.clean, "the coal in it without its stone")] {
            if !t.column(column).is_some_and(|c| matches!(c.values, zd_core::ColumnValues::Number(_))) {
                return Err(refused(format!("{} has no column of numbers {column}, {what} in air-dried tonnes: run the table if it hasn't been, or pick the column", object.name)));
            }
        }
        let seam = t.level_names().into_iter().find(|l| zd_core::table_model::is_seam_level(l));
        let set = set.clone();

        let taken: Vec<String> = self.project().objects().map(|o| o.name.to_lowercase()).collect();
        let free = |base: String| std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken.contains(&n.to_lowercase())).expect("a number not taken");
        let made = |r: crate::RunRecord| r.outputs.first().map(|o| o.id).ok_or_else(|| CommandError::Invalid("nothing was made".into()));
        let (flow_name, numbers_name) = (free(step.name.trim().to_string()), free(format!("{} numbers", step.name.trim())));
        let numbers = made(self.run("parameters.save", json!({ "name": numbers_name, "content": numbers_table(&set.cuts, seam.as_deref()) }))?)?;
        let flow = made(self.run("dataflow.save", json!({ "name": flow_name, "content": plant_flow(step, &set, numbers) }))?)?;
        self.run("table.add_step", json!({ "table": table, "step": { "kind": "rows", "dataflow": flow } }))?;
        Ok((flow, numbers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_density_names_its_folder() {
        assert_eq!([1.4, 1.35, 1.425, 2.0].map(set_at), ["1.40", "1.35", "1.425", "2.00"]);
    }

    #[test]
    fn densities_a_plant_can_t_be_set_to_are_refused() {
        for (densities, why) in [(&[][..], "needs a density"), (&[1.4, 1.4], "rise from the lightest"), (&[1.5, 1.4], "rise from the lightest"), (&[0.4], "from 1 to 3"), (&[1.40625], "three decimals"), (&[f64::NAN], "from 1 to 3")] {
            assert!(PlantStep::at(densities).check().unwrap_err().contains(why), "{densities:?}");
        }
        assert!(PlantStep::at(&[1.3, 1.425, 1.6]).check().is_ok());
    }

    use std::sync::Arc;
    use zd_core::{ColumnKind, ColumnValues, Table, TableColumn};
    use super::super::row_dataflows::{RowFlow, RowsRan, run_row_flow};

    /// Every answer is by hand, held to a part in a billion.
    const TOLERANCE: f64 = 1e-9;

    /// A record: its seam, ROM and clean coal (t, air dried), and each fraction's (tonnes, ash).
    type Record<'a> = (&'a str, Option<f64>, Option<f64>, Vec<(Option<f64>, Option<f64>)>);

    /// 100 t: 40 % floats at 1.40 at 5 % ash, 30 % from 1.40 to 1.60 at 15 % and 30 % sinks at 60 %: 24.5 % raw.
    fn coal() -> Vec<(Option<f64>, Option<f64>)> {
        vec![(Some(40.0), Some(5.0)), (Some(30.0), Some(15.0)), (Some(30.0), Some(60.0))]
    }

    fn set() -> FractionSet {
        FractionSet { name: "Wash".into(), cuts: vec![1.4, 1.6], qualities: vec!["ash".into()] }
    }

    fn table(records: &[Record<'_>], set: &FractionSet) -> Table {
        let number = |name: &str, v: Vec<Option<f64>>| TableColumn { name: name.into(), unit: String::new(), rule: Some(FieldRule::AddsUp), basis: None, kind: ColumnKind::Written, values: ColumnValues::Number(v) };
        let seams = ColumnValues::Text(records.iter().map(|r| Some(r.0.to_string())).collect());
        let mut columns = vec![TableColumn { name: "seam".into(), unit: String::new(), rule: None, basis: None, kind: ColumnKind::Written, values: seams }];
        columns.push(number(&feed(), records.iter().map(|r| r.1).collect()));
        columns.push(number(&clean(), records.iter().map(|r| r.2).collect()));
        for (k, label) in set.fractions().iter().enumerate() {
            columns.push(number(&format!("Wash\\{label}\\tonnes"), records.iter().map(|r| r.3[k].0).collect()));
            columns.push(number(&format!("Wash\\{label}\\ash"), records.iter().map(|r| r.3[k].1).collect()));
        }
        Table { columns, ..Table::default() }
    }

    /// A plant with nothing between it and the coal, cut perfectly, all of it coarse; then as `changed`.
    fn plain(changed: &[(&str, f64)]) -> ParameterTable {
        let mut t = numbers_table(&set().cuts, Some("seam"));
        let start = [("offset", 0.0), ("ep", 0.0), ("lowest_cut", 1.0), ("highest_cut", 3.0), ("coarse_share", 100.0), ("dilution", 0.0), ("yield_factor", 1.0), ("breaker_reject", 0.0)];
        for (name, x) in start.iter().chain(changed) {
            assert!(t.rows[0].values.insert(name.to_string(), ParamValue::Number(*x)).is_some(), "no {name}");
        }
        t
    }

    fn ran(t: &Table, set: &FractionSet, densities: &[f64], numbers: ParameterTable) -> (Table, RowsRan) {
        let step = PlantStep::at(densities);
        let id = ObjectId::new();
        let flow = plant_flow(&step, set, id);
        flow.check().unwrap();
        numbers.check().unwrap();
        let columns = flow.row_columns("Plant");
        let f = RowFlow { id: ObjectId::new(), name: "Plant".into(), flow: Arc::new(flow), table_ids: vec![id], tables: vec![Arc::new(numbers)], range: BTreeMap::new(), columns };
        run_row_flow(t, &f, zd_script::Libraries::default(), Arc::default(), &[]).unwrap()
    }

    fn at(t: &Table, column: &str, row: usize) -> Option<f64> {
        let ColumnValues::Number(v) = &t.column(&format!("Plant\\{column}")).unwrap_or_else(|| panic!("no {column}")).values else { panic!("words") };
        v[row]
    }

    fn near(got: Option<f64>, want: f64, what: &str) {
        let got = got.unwrap_or_else(|| panic!("{what}: no value"));
        assert!((got - want).abs() <= TOLERANCE * want.abs().max(1.0), "{what}: {got}, not {want}");
    }

    fn total(t: &Table, column: &str) -> Option<f64> {
        crate::reserves_view::add_up_column(t, &format!("Plant\\{column}"), &(0..t.rows()).collect::<Vec<_>>())
    }

    /// One record of `coal()`, 100 t of it fed.
    fn one(densities: &[f64], changed: &[(&str, f64)]) -> (Table, RowsRan) {
        ran(&table(&[("U", Some(100.0), Some(100.0), coal())], &set()), &set(), densities, plain(changed))
    }

    /// The parts of each fraction that float at 1.50 with an Ep of 0.05: 1 / (1 + 3^-3), a half and 1 / (1 + 3^10).
    #[test]
    fn a_spread_cut_and_its_fines_are_as_worked_by_hand() {
        let kept = [40.0 * 27.0 / 28.0, 15.0, 30.0 / 59_050.0];
        let coarse: f64 = kept.iter().sum();
        let ash = (kept[0] * 5.0 + kept[1] * 15.0 + kept[2] * 60.0) / coarse;
        assert!((coarse - 53.571_937).abs() < 1e-6 && (ash - 7.800_495).abs() < 1e-6, "as the plan has them");
        let (t, said) = one(&[1.5], &[("ep", 0.05)]);
        near(at(&t, "1.50\\yield", 0), coarse, "yield");
        near(at(&t, "1.50\\ash", 0), ash, "ash");
        near(at(&t, "1.50\\near_gravity", 0), 30.0, "within 0.1 of the cut");
        assert_eq!(said.said, ["plant said: no dilution of its own, so the plant numbers' is used"]);
        // The offset cuts as much denser: set at 1.35 it's the same cut.
        let (t, _) = one(&[1.35], &[("ep", 0.05), ("offset", 0.15)]);
        near(at(&t, "1.35\\yield", 0), coarse, "cut by its offset");
        // 30 % fines: a product of 8 % and tailings of 60 % made from 24.5 % take (60 - 24.5) / 52 of them.
        let (t, _) = one(&[1.5], &[("ep", 0.05), ("coarse_share", 70.0)]);
        let fines = 35.5 / 52.0 * 30.0;
        near(at(&t, "1.50\\yield", 0), 0.7 * coarse + fines, "with fines");
        near(at(&t, "1.50\\ash", 0), (0.7 * coarse * ash + fines * 8.0) / (0.7 * coarse + fines), "with fines, ash");
        assert!((at(&t, "1.50\\yield", 0).unwrap() - 57.981_125).abs() < 1e-6);
        // Coal cleaner than the fines product all passes, at its own ash.
        let clean = vec![(Some(100.0), Some(5.0)), (Some(0.0), None), (Some(0.0), None)];
        let (t, _) = ran(&table(&[("U", Some(100.0), Some(100.0), clean)], &set()), &set(), &[1.5], plain(&[("coarse_share", 70.0)]));
        near(at(&t, "1.50\\yield", 0), 100.0, "clean coal");
        near(at(&t, "1.50\\ash", 0), 5.0, "clean coal's ash");
    }

    /// An Ep of 0 is the cut the blender makes today: 40 t at 5 % at 1.40, 70 t at 650 / 70 = 9.29 % at 1.60 (CB3's test).
    /// Under the coal it makes nothing, with no ash.
    #[test]
    fn an_ep_of_none_is_a_perfect_cut() {
        let (t, _) = one(&[1.3, 1.4, 1.6], &[]);
        for (d, y, ash) in [("1.40", 40.0, 5.0), ("1.60", 70.0, 650.0 / 70.0)] {
            near(at(&t, &format!("{d}\\yield"), 0), y, d);
            near(at(&t, &format!("{d}\\ash"), 0), ash, d);
            near(at(&t, &format!("{d}\\rejects"), 0), 100.0 - y, d);
        }
        assert_eq!((at(&t, "1.30\\yield", 0), at(&t, "1.30\\ash", 0), at(&t, "1.30\\rejects", 0)), (Some(0.0), None, Some(100.0)));
    }

    /// The stone is the record's own: 100 t of ROM with 80 t of clean coal. Its floats are 80 % of the coal's, and the
    /// fines see it: 0.8 x 24.5 + 0.2 x 80 = 35.6 % ash fed.
    #[test]
    fn stone_is_the_record_s_own_and_the_plant_s_only_where_it_has_none() {
        let records = [("U", Some(100.0), Some(80.0), coal()), ("U", Some(100.0), None, coal()), ("U", Some(100.0), Some(100.0), coal())];
        let (t, said) = ran(&table(&records, &set()), &set(), &[1.6], plain(&[("coarse_share", 70.0), ("dilution", 10.0)]));
        for (row, stone) in [(0, 20.0), (1, 10.0), (2, 10.0)] {
            let share = (100.0 - stone) / 100.0;
            let (coarse, fed) = (0.7 * 70.0 * share, 24.5 * share + 80.0 * stone / 100.0);
            let fines = (60.0 - fed) / 52.0 * 30.0;
            near(at(&t, "1.60\\yield", row), coarse + fines, "yield");
            near(at(&t, "1.60\\ash", row), (coarse * 650.0 / 70.0 + fines * 8.0) / (coarse + fines), "ash");
        }
        assert_eq!(said.said.iter().filter(|s| s.contains("no dilution of its own")).count(), 2);
    }

    /// 100 t at a 10 % yield and 10 % ash with 100 t at 30 % and 5 %: 20 % of 200 t, at (10 x 10 + 30 x 5) / 40 = 6.25 %.
    #[test]
    fn ash_rolls_up_by_what_is_made() {
        let coal = |floats: f64, ash: f64| vec![(Some(floats), Some(ash)), (Some(0.0), None), (Some(100.0 - floats), Some(60.0))];
        let (t, _) = ran(&table(&[("U", Some(100.0), Some(100.0), coal(10.0, 10.0)), ("U", Some(100.0), Some(100.0), coal(30.0, 5.0))], &set()), &set(), &[1.4], plain(&[]));
        near(total(&t, "1.40\\ash"), 6.25, "ash of both");
        near(total(&t, "1.40\\yield"), 20.0, "yield of both");
        near(total(&t, "1.40\\product"), 40.0, "product of both");
        near(total(&t, "1.40\\product").zip(total(&t, "1.40\\rejects")).map(|(p, r)| p + r), 200.0, "it all adds up");
    }

    /// 100 t of product at 2 % moisture sold at 10 % in total are 98 / 0.9 = 108.89 t; the breaker and yield factor both take off.
    #[test]
    fn moisture_factors_and_the_breaker() {
        let half = vec![(Some(50.0), Some(5.0)), (Some(0.0), None), (Some(50.0), Some(60.0))];
        let (t, _) = ran(&table(&[("U", Some(200.0), Some(200.0), half)], &set()), &set(), &[1.4], plain(&[]));
        near(at(&t, "1.40\\product", 0), 100.0, "air dried");
        near(at(&t, "1.40\\product_ar", 0), 98.0 / 0.9, "as received");
        let (t, _) = one(&[1.6], &[("yield_factor", 0.9), ("breaker_reject", 2.0)]);
        near(at(&t, "1.60\\yield", 0), 70.0 * 0.9 * 0.98, "both off");
        let (t, said) = one(&[1.6], &[("yield_factor", 1.6), ("breaker_reject", 2.0)]);
        near(at(&t, "1.60\\yield", 0), 98.0, "held at the coal that reaches the plant");
        near(at(&t, "1.60\\rejects", 0), 2.0, "the breaker's");
        assert!(said.said.iter().any(|s| s.contains("at 1.600 past all the coal fed")), "{:?}", said.said);
    }

    #[test]
    fn a_cut_held_at_the_plant_s_limit_is_said() {
        let (t, said) = one(&[1.5, 1.7], &[("offset", 0.15), ("highest_cut", 1.65), ("ep", 0.05)]);
        assert_eq!(at(&t, "1.50\\yield", 0), at(&t, "1.70\\yield", 0), "one cut");
        let limits: Vec<&String> = said.said.iter().filter(|s| s.contains("a limit of the plant's")).collect();
        assert_eq!(limits, ["plant said: set at 1.700 it cuts at 1.650, a limit of the plant's"], "1.50 is at it, not past it");
    }

    /// A seam's own row where it differs, and the first row for the rest.
    #[test]
    fn a_seam_has_its_own_number_where_it_differs() {
        let mut numbers = plain(&[]);
        numbers.rows.insert(0, ParameterRow { when: [("seam".to_string(), "L".to_string())].into(), values: [("yield_factor".to_string(), ParamValue::Number(0.5))].into() });
        let (t, _) = ran(&table(&[("U", Some(100.0), Some(100.0), coal()), ("L", Some(100.0), Some(100.0), coal())], &set()), &set(), &[1.6], numbers);
        near(at(&t, "1.60\\yield", 0), 70.0, "U");
        near(at(&t, "1.60\\yield", 1), 35.0, "L");
    }

    /// What can't be worked out is left empty and said: no washability, ash or number. Waste isn't, as it's no coal.
    #[test]
    fn a_record_that_can_t_be_washed_is_empty_and_said() {
        let none = vec![(None, None); 3];
        let no_ash = vec![(Some(40.0), Some(5.0)), (Some(30.0), None), (Some(30.0), Some(60.0))];
        let records = [("U", None, None, none.clone()), ("U", Some(100.0), Some(100.0), none), ("U", Some(100.0), Some(100.0), no_ash), ("U", Some(100.0), Some(100.0), coal())];
        let (t, said) = ran(&table(&records, &set()), &set(), &[1.6], plain(&[]));
        for what in ["yield", "ash", "product", "product_ar", "rejects", "near_gravity"] {
            for row in 0..3 {
                assert_eq!(at(&t, &format!("1.60\\{what}"), row), None, "{what} of {row}");
            }
        }
        near(at(&t, "1.60\\yield", 3), 70.0, "the good one");
        assert_eq!(said.said.iter().filter(|s| s.contains("no washability")).count(), 1);
        assert_eq!(said.stopped.len(), 1);
        assert!(said.stopped[0].1 == 1 && said.stopped[0].2.contains("tonnes and no ash"), "{:?}", said.stopped);
        let mut numbers = plain(&[]);
        numbers.rows[0].values.remove("ep");
        let (_, said) = ran(&table(&records, &set()), &set(), &[1.6], numbers);
        assert!(said.stopped[0].2.contains("the plant's numbers have no ep for this coal"), "{:?}", said.stopped);
        let (_, said) = ran(&table(&records, &set()), &set(), &[1.6], plain(&[("tailings_ash", 8.0)]));
        assert!(said.stopped[0].2.contains("must be over their product's"), "{:?}", said.stopped);
    }

    /// The big made-up mine's coal: 48,000 records washed at seven densities, on a table as wide as a reserves run's. Run with
    /// `cargo test --release -p zd-commands --lib timing_the_plant -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing"]
    fn timing_the_plant() {
        let set = FractionSet { cuts: vec![1.3, 1.4, 1.5, 1.6, 1.7, 1.8], ..set() };
        let records: Vec<Record<'_>> = (0..48_000)
            .map(|i| {
                let x = (i % 97) as f64 / 97.0;
                let coal = [30.0 + 20.0 * x, 20.0, 10.0, 5.0, 4.0, 3.0, 28.0 - 20.0 * x].iter().zip([3.0, 8.0, 15.0, 25.0, 35.0, 45.0, 75.0]).map(|(t, a)| (Some(t * 100.0), Some(a))).collect();
                (["U", "M", "L"][i % 3], Some(11_000.0), Some(10_000.0), coal)
            })
            .collect();
        let mut t = table(&records, &set);
        for k in 0..60 {
            t.columns.push(TableColumn { name: format!("Other\\n{k}"), ..t.columns[1].clone() });
        }
        for _ in 0..3 {
            let started = std::time::Instant::now();
            let (out, _) = ran(&t, &set, &[1.3, 1.35, 1.4, 1.45, 1.5, 1.55, 1.6], numbers_table(&set.cuts, Some("seam")));
            println!("48,000 records at 7 densities in {:.2} s; yield at 1.40 {:.2} %", started.elapsed().as_secs_f64(), total(&out, "1.40\\yield").unwrap());
        }
        // What it makes of them, as the app shows it: read again at every pick, so it has to be quick.
        let densities = [1.3, 1.35, 1.4, 1.45, 1.5, 1.55, 1.6];
        let (mut out, _) = ran(&t, &set, &densities, numbers_table(&set.cuts, Some("seam")));
        let mut project = zd_core::Project::new();
        let mut put = |name: &str, body: Body| {
            project.apply(zd_core::RunId::new(), vec![zd_core::Change::Create { name: name.into(), layer: "tables".into(), attributes: Default::default(), body }]).unwrap();
            project.objects().find(|o| o.name == name).unwrap().id
        };
        let numbers = put("Plant numbers", Body::ParameterTable(Arc::new(numbers_table(&set.cuts, Some("seam")))));
        let flow = put("Plant", Body::Dataflow(Arc::new(plant_flow(&PlantStep::at(&densities), &set, numbers))));
        out.fraction_sets = vec![set.clone()];
        out.steps = vec![serde_json::from_value(json!({ "kind": "rows", "dataflow": flow })).unwrap()];
        let id = put("Big", Body::Table(Arc::new(out)));
        for _ in 0..3 {
            let started = std::time::Instant::now();
            let made = super::super::plant_made(&project, id, flow, &[], &BTreeMap::new()).unwrap();
            println!("what it makes of {} records in {:.0} ms; {} fractions, {} of a perfect cut", made.records, started.elapsed().as_secs_f64() * 1e3, made.fractions.len(), made.perfect.len());
        }
    }
}
