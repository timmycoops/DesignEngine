//! A plant already on a table (the Build Plan's "Plant step plan", PL2): which plants a table has, the densities one can
//! be set to changed, and what one makes beside a perfect cut. Which of a table's steps is a plant is read off the columns
//! it writes, a folder a density with a plant's six in it, so nothing more is saved.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::leaves::{levels, rows_fitting};
use zd_core::{Body, Change, ColumnValues, Dataflow, DataflowField, FieldRule, FieldSource, FractionSet, Object, ObjectId, ObjectKind, ParamValue, ParameterTable, Project, RunStep, Table, WeightBy};
use zd_reserves::{Field, FieldKind};

use super::plant::{check_densities, set_at, writes};
use super::washability::quoted;
use crate::reserves_view::add_up_column;
use crate::row_units::{names_in_quotes, parameters_for, row_attributes};
use super::dataflow::{SaveDataflow, SaveDataflowParams};
use crate::{Command, CommandError, CommandSpec, Field as Schema, FieldType, Inputs, Outcome};

/// A plant on a table: its step's dataflow, its numbers and the densities it can be set to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlantOn {
    /// Its columns' folder.
    pub name: String,
    pub dataflow: ObjectId,
    /// Its numbers, where its dataflow still reads a table of them.
    pub numbers: Option<ObjectId>,
    pub densities: Vec<f64>,
}

/// The plant a row dataflow is, if it is one: every density with all six columns.
fn plant_in(id: ObjectId, flow: &Dataflow) -> Option<PlantOn> {
    if !flow.rows {
        return None;
    }
    let mut folders: BTreeMap<(String, String), usize> = BTreeMap::new();
    for f in &flow.fields {
        if let [name, density, what] = f.field.name.split('\\').collect::<Vec<_>>()[..]
            && writes("").iter().any(|w| w.0 == what)
        {
            *folders.entry((name.to_string(), density.to_string())).or_default() += 1;
        }
    }
    let mut found: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for ((name, density), columns) in folders {
        if let Some(d) = density.parse::<f64>().ok().filter(|d| columns == writes("").len() && set_at(*d) == density) {
            found.entry(name).or_default().push(d);
        }
    }
    let (name, mut densities) = found.into_iter().next()?;
    densities.sort_by(f64::total_cmp);
    Some(PlantOn { name, dataflow: id, numbers: flow.parameters.first().copied(), densities })
}

/// The plants on a table, in its steps' order.
pub fn plants_on(project: &Project, table: &Table) -> Vec<PlantOn> {
    let rows = table.steps.iter().filter_map(|s| if let RunStep::Rows(r) = s { project.object(r.dataflow) } else { None });
    rows.filter_map(|o| if let Body::Dataflow(d) = &o.body { plant_in(o.id, d) } else { None }).collect()
}

fn table_of(project: &Project, id: ObjectId) -> Result<(&Arc<Object>, &Table), String> {
    let object = project.object(id).ok_or("the table isn't in the project")?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(format!("{} isn't a table", object.name)),
    }
}

/// One of a table's plants, with its dataflow.
fn plant_of<'a>(project: &'a Project, table: &Table, dataflow: ObjectId) -> Result<(PlantOn, &'a Arc<Object>, &'a Dataflow), String> {
    let plant = plants_on(project, table).into_iter().find(|p| p.dataflow == dataflow).ok_or("that step isn't a plant of this table")?;
    let object = project.object(dataflow).ok_or("the plant's dataflow isn't in the project")?;
    let Body::Dataflow(flow) = &object.body else { return Err("the plant's step has no dataflow".into()) };
    Ok((plant, object, flow))
}

/// A plant's formula with its densities changed. A density put on copies the lines of the one nearest it, so a change a
/// site made to them holds for it too; one taken off loses its lines. Every other line is left as it is. Refused, saying the
/// line, where a density's name is anywhere but in lines of its own.
fn script_with(script: &str, name: &str, had: &[f64], wanted: &[f64]) -> Result<String, String> {
    let folder = |d: f64| quoted(&format!("{name}\\{}\\", set_at(d))).trim_end_matches('"').to_string();
    let starts = |line: &str, d: f64| line.trim_start().starts_with(&format!("row[{}", folder(d)));
    let mut lines: Vec<(Option<f64>, String)> = script.lines().map(|l| (had.iter().copied().find(|&d| starts(l, d)), l.to_string())).collect();
    for &d in had {
        if !lines.iter().any(|(of, _)| *of == Some(d)) {
            return Err(format!("the plant's formula has no lines of its own for {}: change its densities in the formula", set_at(d)));
        }
    }
    for &d in had.iter().filter(|d| !wanted.contains(d)) {
        if let Some(k) = lines.iter().position(|(of, l)| *of != Some(d) && l.contains(&folder(d))) {
            return Err(format!("line {} of the plant's formula uses {} as well: change that line first, then take the density off", k + 1, set_at(d)));
        }
    }
    let mut on: Vec<f64> = had.to_vec();
    for &d in wanted.iter().filter(|d| !had.contains(d)) {
        let near = *on.iter().min_by(|a, b| (*a - d).abs().total_cmp(&(*b - d).abs())).ok_or("the plant has no density to go by")?;
        let copied: Vec<(Option<f64>, String)> = lines
            .iter()
            .filter(|(of, _)| *of == Some(near))
            .map(|(_, l)| (Some(d), l.replace(&folder(near), &folder(d)).replace(&format!("({},", set_at(near)), &format!("({},", set_at(d)))))
            .collect();
        // One whose lines never name its density to a call would give the other's numbers under this one's name.
        if !copied.iter().any(|(_, l)| l.contains(&format!("({},", set_at(d)))) {
            return Err(format!("the plant's formula doesn't hand {} on as it was written to, so {} can't be put on: change its densities in the formula", set_at(near), set_at(d)));
        }
        let at = match lines.iter().position(|(of, _)| of.is_some_and(|x| x > d)) {
            Some(k) => k,
            None => lines.iter().rposition(|(of, _)| of.is_some()).map_or(lines.len(), |k| k + 1),
        };
        lines.splice(at..at, copied);
        on.push(d);
    }
    let mut out: String = lines.into_iter().filter(|(of, _)| of.is_none_or(|d| wanted.contains(&d))).map(|(_, l)| l + "\n").collect();
    if !script.ends_with('\n') {
        out.pop();
    }
    Ok(out)
}

/// `table.plant_densities`: the densities a plant on a table can be set to, changed.
pub struct PlantDensities;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantDensitiesParams {
    pub table: ObjectId,
    /// The plant's step, by its dataflow.
    pub dataflow: ObjectId,
    /// Lightest first.
    pub densities: Vec<f64>,
}

impl Command for PlantDensities {
    type Params = PlantDensitiesParams;
    const NAME: &'static str = "table.plant_densities";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Change the densities a table's plant can be set to: its columns and its formula's lines for each",
            inputs: vec![Schema::object("table", ObjectKind::Table, "The table"), Schema::object("dataflow", ObjectKind::Dataflow, "The plant's step")],
            params: vec![Schema::new("densities", FieldType::Text, "The densities, lightest first")],
            outputs: vec![Schema::object("dataflow", ObjectKind::Dataflow, "The plant's step"), Schema::object("table", ObjectKind::Table, "The table, a density taken off gone from it")],
        }
    }

    /// A site's own changes to the formula and to the numbers stay. Refused, with nothing changed, where the formula can't be
    /// followed, or where something else of the table reads a density taken off. The next run works the new ones out.
    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let refused = CommandError::Invalid;
        let densities = &p.densities[..];
        check_densities(densities).map_err(refused)?;
        inputs.object(p.table)?;
        let project = inputs.project();
        let (object, t) = table_of(project, p.table).map_err(refused)?;
        let (plant, flow_object, flow) = plant_of(project, t, p.dataflow).map_err(refused)?;
        inputs.object(p.dataflow)?;
        if plant.densities == densities {
            return Err(refused(format!("{} can be set to those densities already", plant.name)));
        }
        let words = |ds: &[f64]| ds.iter().map(|&d| set_at(d)).collect::<Vec<_>>().join(", ");
        let off: Vec<f64> = plant.densities.iter().copied().filter(|d| !densities.contains(d)).collect();
        let on: Vec<f64> = densities.iter().copied().filter(|d| !plant.densities.contains(d)).collect();
        // Ash first: it's weighted by the product beside it, which can't go before it.
        let whats = ["ash", "yield", "product", "product_ar", "rejects", "near_gravity"];
        let columns: Vec<String> = off.iter().flat_map(|&d| whats.map(|what| format!("{}\\{}\\{what}", plant.name, set_at(d)))).collect();
        for step in &t.steps {
            let RunStep::Rows(r) = step else { continue };
            let Some(o) = project.object(r.dataflow).filter(|o| o.id != p.dataflow) else { continue };
            let Body::Dataflow(d) = &o.body else { continue };
            if let Some(c) = columns.iter().find(|c| d.steps.iter().filter_map(|s| s.script()).any(|s| names_in_quotes(s, c))) {
                return Err(refused(format!("{} reads {c}: change it first, then take the density off", o.name)));
            }
        }
        let mut next = t.clone();
        for c in columns.iter().filter(|c| t.column(c).is_some()) {
            next.take_out_column(c).map_err(refused)?;
        }

        let content = with_densities(flow, &plant, densities).map_err(refused)?;
        let save = SaveDataflowParams { dataflow: Some(p.dataflow), name: flow_object.name.clone(), content };
        let mut out = SaveDataflow.run(inputs, &save)?;
        if next != *t {
            out.changes.push(Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(next))) });
        }
        let mut said = Vec::new();
        if !on.is_empty() {
            said.push(format!("{} put on, worked out when the table is run", words(&on)));
        }
        if !off.is_empty() {
            said.push(format!("{} taken off", words(&off)));
        }
        Ok(out.message(format!("{} of {}: {}", plant.name, object.name, said.join("; "))))
    }
}

/// A plant's dataflow at other densities: its columns in their order, its formula's lines for each, the rest as it is.
fn with_densities(flow: &Dataflow, plant: &PlantOn, densities: &[f64]) -> Result<Dataflow, String> {
    let mut changed = flow.clone();
    let folder = quoted(&format!("{}\\", plant.name)).trim_end_matches('"').to_string();
    let formula = changed.steps.iter_mut().filter_map(|s| s.formula.as_mut()).find(|f| f.script.contains(&format!("row[{folder}")));
    let formula = formula.ok_or("the plant's formula doesn't write its columns by name: change its densities in the formula")?;
    formula.script = script_with(&formula.script, &plant.name, &plant.densities, densities)?;

    let of = |f: &DataflowField| -> Option<f64> {
        let density = f.field.name.strip_prefix(&plant.name)?.strip_prefix('\\')?.split('\\').next()?;
        plant.densities.iter().copied().find(|&d| set_at(d) == density)
    };
    let feed = feed_of(flow, plant).ok_or(UNWEIGHTED)?;
    let (had, others): (Vec<_>, Vec<_>) = std::mem::take(&mut changed.fields).into_iter().partition(|f| of(f).is_some());
    for &d in densities {
        if plant.densities.contains(&d) {
            changed.fields.extend(had.iter().filter(|f| of(f) == Some(d)).cloned());
            continue;
        }
        for (what, unit, rule) in writes(&feed) {
            let name = format!("{}\\{}\\{what}", plant.name, set_at(d));
            changed.units.insert(name.clone(), unit.to_string());
            let kind = if what == "ash" { FieldKind::Quality } else { FieldKind::Other };
            changed.fields.push(DataflowField { field: Field::new(&name, kind, rule), source: FieldSource::Worked });
        }
    }
    for f in had.iter().filter(|f| of(f).is_some_and(|d| !densities.contains(&d))) {
        changed.units.remove(&f.field.name);
    }
    changed.fields.extend(others);
    Ok(changed)
}

const UNWEIGHTED: &str = "the plant's yields aren't weighted by the coal it's fed, so they can't be added up: put the rule back in its dataflow";

/// The column of coal a plant is fed: what its yields are weighted by.
fn feed_of(flow: &Dataflow, plant: &PlantOn) -> Option<String> {
    let name = format!("{}\\{}\\yield", plant.name, set_at(*plant.densities.first()?));
    flow.fields.iter().find(|f| f.field.name == name).and_then(|f| match &f.field.rule {
        FieldRule::WeightedBy(WeightBy { field, .. }) => Some(field.clone()),
        _ => None,
    })
}

/// The words in double quotes on a line of a formula.
fn words_on(line: &str) -> Vec<String> {
    let (mut out, mut rest) = (Vec::new(), line);
    while let Some(at) = rest.find('"') {
        let mut words = serde_json::Deserializer::from_str(&rest[at..]).into_iter::<String>();
        let Some(Ok(w)) = words.next() else { break };
        rest = &rest[at + words.byte_offset()..];
        out.push(w);
    }
    out
}

/// What a plant makes of the coal under a node at one density, added up by its columns' own rules.
#[derive(Clone, Debug, Serialize)]
pub struct SetAt {
    pub density: f64,
    /// Where it cuts: the lightest and densest over the records, as their seams' numbers differ.
    pub cuts: Option<[f64; 2]>,
    /// The records whose cut a limit of the plant holds.
    pub held: usize,
    #[serde(rename = "yield")]
    pub yields: Option<f64>,
    pub ash: Option<f64>,
    pub product: Option<f64>,
    pub product_ar: Option<f64>,
    pub rejects: Option<f64>,
    pub near_gravity: Option<f64>,
    /// How much of each fraction fed the coarse circuit keeps, %, in `PlantMade::fractions`' order.
    pub kept: Vec<Option<f64>>,
}

/// A perfect cut of the same coal at one of its washability's own cuts: % of the ROM coal, and ash.
#[derive(Clone, Debug, Serialize)]
pub struct PerfectCut {
    pub density: f64,
    #[serde(rename = "yield")]
    pub yields: f64,
    pub ash: f64,
}

/// A density fraction of the feed, % of it; the stone is with the sinks.
#[derive(Clone, Debug, Serialize)]
pub struct Fed {
    pub label: String,
    pub share: f64,
}

/// What a plant makes of the coal under a node, a density at a time, beside a perfect cut.
#[derive(Clone, Debug, Serialize)]
pub struct PlantMade {
    pub plant: PlantOn,
    /// Records with ROM coal, and its tonnes, air dried.
    pub records: usize,
    pub rom: f64,
    /// Those the plant gives no yield, and their tonnes.
    pub without: usize,
    pub without_tonnes: f64,
    /// Those with no dilution of their own, the plant's used.
    pub undiluted: usize,
    /// Whether its columns are worked out: not until the table is run.
    pub ran: bool,
    /// The densities it has been given since the table was run, not worked out yet.
    pub waiting: Vec<f64>,
    pub at: Vec<SetAt>,
    pub perfect: Vec<PerfectCut>,
    pub fractions: Vec<Fed>,
    /// Why the perfect cut and the fractions aren't there, where its formula was changed past following.
    pub said: Option<String>,
}

/// The columns a plant's formula feeds it from: its washability, and the coal without its stone.
fn fed_from<'a>(table: &'a Table, flow: &Dataflow, feed: &str) -> Option<(&'a FractionSet, String)> {
    let scripts: Vec<&str> = flow.steps.iter().filter_map(|s| s.script()).collect();
    let set = table.fraction_sets.iter().find(|s| s.fractions().iter().all(|l| scripts.iter().any(|x| names_in_quotes(x, &format!("{}\\{l}\\tonnes", s.name)))))?;
    let line = scripts.iter().flat_map(|s| s.lines()).find(|l| l.trim_start().starts_with("rom, clean = "))?;
    match &words_on(line)[..] {
        [f, clean] if f == feed => Some((set, clean.clone())),
        _ => None,
    }
}

fn numbers_in<'a>(table: &'a Table, name: &str) -> Option<&'a [Option<f64>]> {
    match &table.column(name)?.values {
        ColumnValues::Number(v) => Some(v),
        ColumnValues::Text(_) => None,
    }
}

/// What a table's plant makes of the coal under `node` that fits `when`. The plant's own columns are added up as the table
/// adds them; the perfect cut and what each fraction keeps come from the same washability and the plant's numbers now.
pub fn plant_made(project: &Project, table: ObjectId, dataflow: ObjectId, node: &[String], when: &BTreeMap<String, String>) -> Result<PlantMade, String> {
    let (_, t) = table_of(project, table)?;
    let (plant, _, flow) = plant_of(project, t, dataflow)?;
    let feed = feed_of(flow, &plant).ok_or(UNWEIGHTED)?;
    let rom = numbers_in(t, &feed).ok_or_else(|| format!("the table has no column of numbers {feed}, the coal the plant is fed: run the table"))?;
    let words: Vec<Option<&Vec<Option<String>>>> = levels(t).iter().map(|l| match t.column(l).map(|c| &c.values) {
        Some(ColumnValues::Text(v)) => Some(v),
        _ => None,
    }).collect();
    let under = |r: usize| node.iter().enumerate().all(|(d, w)| words.get(d).copied().flatten().and_then(|v| v[r].as_deref()).unwrap_or("") == w);
    let rows: Vec<usize> = rows_fitting(t, when).into_iter().filter(|&r| under(r) && rom[r].is_some_and(|x| x > 0.0)).collect();
    let own = |d: f64, what: &str| format!("{}\\{}\\{what}", plant.name, set_at(d));
    let waiting: Vec<f64> = plant.densities.iter().copied().filter(|&d| t.column(&own(d, "yield")).is_none()).collect();
    let worked: Vec<f64> = plant.densities.iter().copied().filter(|d| !waiting.contains(d)).collect();
    let tonnes = |rows: &[usize]| rows.iter().filter_map(|&r| rom[r]).sum::<f64>();
    let without: Vec<usize> = match worked.first().and_then(|&d| numbers_in(t, &own(d, "yield"))) {
        Some(y) => rows.iter().copied().filter(|&r| y[r].is_none()).collect(),
        None => Vec::new(),
    };
    let mut made = PlantMade {
        records: rows.len(),
        rom: tonnes(&rows),
        without: without.len(),
        without_tonnes: tonnes(&without),
        undiluted: 0,
        ran: !worked.is_empty(),
        waiting,
        at: worked
            .iter()
            .map(|&d| {
                let total = |what: &str| add_up_column(t, &own(d, what), &rows);
                SetAt { density: d, cuts: None, held: 0, yields: total("yield"), ash: total("ash"), product: total("product"), product_ar: total("product_ar"), rejects: total("rejects"), near_gravity: total("near_gravity"), kept: Vec::new() }
            })
            .collect(),
        perfect: Vec::new(),
        fractions: Vec::new(),
        said: None,
        plant,
    };
    beside_a_perfect_cut(project, t, flow, &feed, &rows, &mut made);
    Ok(made)
}

/// A plant's numbers by row: rows alike in what they go by, a seam's, have the same.
struct Numbers<'a> {
    table: &'a Table,
    tables: Vec<Arc<ParameterTable>>,
    keys: HashSet<String>,
    by: Vec<&'a ColumnValues>,
}

impl<'a> Numbers<'a> {
    fn of(project: &Project, table: &'a Table, flow: &Dataflow) -> Self {
        let tables: Vec<Arc<ParameterTable>> = flow.parameters.iter().filter_map(|&id| project.object(id)).filter_map(|o| if let Body::ParameterTable(p) = &o.body { Some(p.clone()) } else { None }).collect();
        let keys: HashSet<String> = tables.iter().flat_map(|p| p.rows.iter().flat_map(|r| r.when.keys()).map(|k| k.to_lowercase())).collect();
        // A row that names a range is told apart by what the table's ranges read (0157).
        let ranged = if keys.contains(zd_core::ranges::RANGE_KEY) { zd_core::Ranges::of(table).read_by() } else { Default::default() };
        let by = table.columns.iter().filter(|c| keys.contains(&c.name.to_lowercase()) || ranged.contains(&c.name.to_lowercase())).map(|c| &c.values).collect();
        Numbers { table, tables, keys, by }
    }

    /// What tells the rows of one lot from another's.
    fn alike(&self, r: usize) -> Vec<Result<&'a str, u64>> {
        let word = |v: &'a ColumnValues| match v {
            ColumnValues::Text(v) => Ok(v[r].as_deref().unwrap_or("")),
            ColumnValues::Number(v) => Err(v[r].map_or(u64::MAX, f64::to_bits)),
        };
        self.by.iter().map(|v| word(v)).collect()
    }

    /// Some of a row's numbers; none unless it has them all.
    fn at<const N: usize>(&self, r: usize, names: [&str; N]) -> Option<[f64; N]> {
        let values = parameters_for(&self.tables, &row_attributes(self.table, r, Some(&self.keys)));
        let number = |name: &str| values.iter().find(|(n, _)| n == name).and_then(|(_, v)| if let zd_script::ScriptValue::Number(x) = v { Some(*x) } else { None });
        let found: Option<Vec<f64>> = names.iter().map(|n| number(n)).collect();
        found?.try_into().ok()
    }
}

/// The part of a record's ROM coal that's stone, by its own clean coal; none where it has no dilution of its own.
fn stone_in(rom: f64, clean: Option<f64>) -> Option<f64> {
    clean.filter(|c| *c < rom * (1.0 - 1e-9)).map(|c| (rom - c.max(0.0)) / rom)
}

/// The fraction set a plant washes, and the stone in each row's feed as its formula takes it: the part of it, and its ash.
/// None where the formula was changed past following or a number is missing.
pub(super) fn stone_fed(project: &Project, t: &Table, plant: &PlantOn, rows: &[usize]) -> Option<(String, Vec<(f64, f64)>)> {
    let Body::Dataflow(flow) = &project.object(plant.dataflow)?.body else { return None };
    let feed = feed_of(flow, plant)?;
    let (set, clean) = fed_from(t, flow, &feed)?;
    let (rom, clean) = (numbers_in(t, &feed)?, numbers_in(t, &clean)?);
    let numbers = Numbers::of(project, t, flow);
    let mut lots: HashMap<Vec<Result<&str, u64>>, Option<[f64; 2]>> = HashMap::new();
    let of = |r: usize| {
        let [dilution, ash] = (*lots.entry(numbers.alike(r)).or_insert_with(|| numbers.at(r, ["dilution", "stone_ash"])))?;
        Some((stone_in(rom[r]?, clean[r]).unwrap_or(dilution / 100.0), ash))
    };
    Some((set.name.clone(), rows.iter().copied().map(of).collect::<Option<Vec<_>>>()?))
}

/// The product moistures as sold a plant's numbers have, each once.
pub(super) fn sold_at(project: &Project, plant: &PlantOn) -> Vec<f64> {
    let Some(Body::ParameterTable(p)) = plant.numbers.and_then(|id| project.object(id)).map(|o| &o.body) else { return Vec::new() };
    let mut out: Vec<f64> = p.rows.iter().filter_map(|r| if let Some(ParamValue::Number(x)) = r.values.get("moisture_ar") { Some(*x) } else { None }).collect();
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

/// The perfect cut, the feed's fractions and what the coarse circuit keeps of each, where the formula can still be followed.
fn beside_a_perfect_cut(project: &Project, t: &Table, flow: &Dataflow, feed: &str, rows: &[usize], made: &mut PlantMade) {
    const CHANGED: &str = "the plant's formula was changed, so a perfect cut of the same coal can't be drawn beside it";
    let Some((set, clean)) = fed_from(t, flow, feed) else {
        made.said = Some(CHANGED.into());
        return;
    };
    let labels = set.fractions();
    let of = |what: &str| labels.iter().map(|l| numbers_in(t, &format!("{}\\{l}\\{what}", set.name))).collect::<Option<Vec<_>>>();
    let (Some(rom), Some(clean), Some(tonnes), Some(ash)) = (numbers_in(t, feed), numbers_in(t, &clean), of("tonnes"), of("ash")) else {
        made.said = Some(CHANGED.into());
        return;
    };
    let numbers = Numbers::of(project, t, flow);
    const READ: [&str; 7] = ["offset", "ep", "lowest_cut", "highest_cut", "dilution", "lightest_rd", "sinks_rd"];
    let last = labels.len() - 1;
    // What a lot of rows alike in what the numbers go by, a seam's, are washed at: read and worked out once a lot.
    struct Lot {
        dilution: f64,
        /// Each density's cut, whether a limit holds it, and how much of each fraction it keeps.
        at: Vec<(f64, bool, Vec<f64>)>,
    }
    let densities: Vec<f64> = made.at.iter().map(|s| s.density).collect();
    let lot_of = |r: usize| -> Option<Lot> {
        let [offset, ep, lowest, highest, dilution, lightest, sinks] = numbers.at(r, READ)?;
        let at = |k: usize| if k == 0 { lightest } else if k == last { sinks } else { (set.cuts[k - 1] + set.cuts[k]) / 2.0 };
        let cuts = densities.iter().map(|d| {
            let cut = (d + offset).clamp(lowest.min(highest), highest);
            (cut, (cut - d - offset).abs() > 1e-6, (0..=last).map(|k| zd_script::library::floats_at(&[1.0], &[0.0], &[at(k)], cut, ep).0).collect())
        });
        Some(Lot { dilution, at: cuts.collect() })
    };
    let mut lots: HashMap<Vec<Result<&str, u64>>, Option<Lot>> = HashMap::new();
    let (mut fed, mut fed_all) = (vec![0.0; labels.len()], 0.0);
    let mut kept = vec![vec![0.0; labels.len()]; made.at.len()];
    let mut perfect = vec![(0.0, 0.0); set.cuts.len()];
    for &r in rows {
        let (rom, coal) = (rom[r].unwrap_or(0.0), tonnes.iter().map(|v| v[r]).collect::<Option<Vec<f64>>>());
        let Some(coal) = coal.filter(|c| c.iter().any(|x| *x > 0.0)) else { continue };
        let Some(lot) = lots.entry(numbers.alike(r)).or_insert_with(|| lot_of(r)) else { continue };
        let stone = stone_in(rom, clean[r]).unwrap_or_else(|| {
            made.undiluted += 1;
            lot.dilution / 100.0
        });
        let all: f64 = coal.iter().sum();
        let share = |k: usize| rom * (1.0 - stone) * coal[k] / all;
        fed_all += rom;
        let (mut floats, mut held) = (0.0, 0.0);
        for k in 0..labels.len() {
            fed[k] += share(k);
            floats += share(k);
            held += share(k) * ash[k][r].unwrap_or(0.0);
            if let Some(p) = perfect.get_mut(k) {
                p.0 += floats;
                p.1 += held;
            }
        }
        fed[last] += rom * stone;
        for ((s, kept), (cut, held, part)) in made.at.iter_mut().zip(&mut kept).zip(&lot.at) {
            s.held += usize::from(*held);
            s.cuts = Some(s.cuts.map_or([*cut, *cut], |[a, b]| [a.min(*cut), b.max(*cut)]));
            for (k, kept) in kept.iter_mut().enumerate() {
                *kept += part[k] * (share(k) + if k == last { rom * stone } else { 0.0 });
            }
        }
    }
    if fed_all <= 0.0 {
        return;
    }
    made.fractions = labels.into_iter().zip(&fed).map(|(label, x)| Fed { label, share: 100.0 * x / fed_all }).collect();
    made.perfect = set.cuts.iter().zip(&perfect).filter(|(_, p)| p.0 > 0.0).map(|(&density, p)| PerfectCut { density, yields: 100.0 * p.0 / fed_all, ash: p.1 / p.0 }).collect();
    for (s, kept) in made.at.iter_mut().zip(&kept) {
        s.kept = kept.iter().zip(&fed).map(|(k, f)| (*f > 0.0).then(|| 100.0 * k / f)).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::plant::density_lines;

    const SCRIPT: fn(&[f64]) -> String = |ds| format!("def formula(row, p):\n    x = 1\n{}    # the end\n", ds.iter().map(|&d| density_lines("Plant", d)).collect::<String>());

    /// Densities put on and taken off give the formula they'd have been added with, whatever the order they change in.
    #[test]
    fn a_formula_s_densities_change_line_by_line() {
        for (had, wanted) in [(&[1.4][..], &[1.35, 1.4, 1.5][..]), (&[1.3, 1.4, 1.5], &[1.4]), (&[1.3, 1.4], &[1.5, 1.6]), (&[1.4, 1.6], &[1.425, 1.5, 1.6])] {
            assert_eq!(script_with(&SCRIPT(had), "Plant", had, wanted).unwrap(), SCRIPT(wanted), "{had:?} to {wanted:?}");
        }
    }

    /// A site's own change to a density's lines goes with the density copied from it; the rest of the formula is untouched.
    #[test]
    fn a_site_s_own_lines_are_kept() {
        let own = SCRIPT(&[1.4]).replace("fines_ash, p)\n", "fines_ash, p, spirals)\n").replace("x = 1", "spirals = 1  # ours");
        let changed = script_with(&own, "Plant", &[1.4], &[1.4, 1.5]).unwrap();
        assert!(changed.contains("made(1.50, shares, ash, densities, fines, fines_ash, p, spirals)") && changed.contains("spirals = 1  # ours"), "{changed}");
        assert_eq!(script_with(&changed, "Plant", &[1.4, 1.5], &[1.4]).unwrap(), own, "and back");
    }

    #[test]
    fn a_formula_that_can_t_be_followed_is_refused() {
        let used = SCRIPT(&[1.4, 1.5]).replace("    # the end\n", "    row[\"Best\"] = row[\"Plant\\\\1.40\\\\yield\"]\n");
        assert!(script_with(&used, "Plant", &[1.4, 1.5], &[1.5]).unwrap_err().contains("line 7 of the plant's formula uses 1.40 as well"));
        assert!(script_with(&used, "Plant", &[1.4, 1.5], &[1.4]).is_ok(), "the other isn't used");
        assert!(script_with("def formula(row, p):\n    return\n", "Plant", &[1.4], &[1.5]).unwrap_err().contains("no lines of its own for 1.40"));
        let by_name = SCRIPT(&[1.4]).replace("made(1.40,", "made(light,");
        assert!(script_with(&by_name, "Plant", &[1.4], &[1.4, 1.5]).unwrap_err().contains("doesn't hand 1.40 on"));
    }

    #[test]
    fn words_in_quotes_are_read_off_a_line() {
        assert_eq!(words_on(r#"    rom, clean = row["ROM\\Coal\\tonnes_ad"], row["ROM\\Clean coal\\tonnes_ad"]"#), ["ROM\\Coal\\tonnes_ad", "ROM\\Clean coal\\tonnes_ad"]);
    }
}
