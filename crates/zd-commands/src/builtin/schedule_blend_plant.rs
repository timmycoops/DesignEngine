//! A scenario's coal on its table's own plant (decision 0135, the Build Plan's "Plant step plan", PL3), for
//! `schedule.blend`: which plant that is, what it makes of each row at each density, the stone in what it's fed, and what the
//! blend says of it. Its yields are of the ROM coal with its losses, its fines and its stone in them, so the blend
//! puts none of those on again.

use serde::Serialize;
use zd_core::{Body, ColumnValues, ObjectId, Project, Table};
use zd_sched::amount;
use zd_sched::blend::{AtSet, SAME_CUT};
use zd_sched::blend_inputs::{Curve, Feed, PlantRows, ProductRows};

use super::plant::set_at;
use super::plant_made::{PlantOn, plants_on, sold_at, stone_fed};
use super::schedule_blend::same;

/// What a plant's yields come with.
pub(super) const ASH: &str = "ash";

/// The table's plant as the blend reads it.
pub(super) struct PlantYields {
    /// Its columns' folder.
    pub(super) name: String,
    /// The densities the blend may use, lightest first.
    pub(super) densities: Vec<f64>,
    /// What it makes of each row dug at each of them: the part of the ROM coal, and its ash. None where it gives no yield.
    of_row: Vec<Option<Vec<(f64, f64)>>>,
    /// The fraction set it washes, and each row's stone in its feed, as a part, with its ash; none where its formula was
    /// changed past following.
    stone: Option<(String, Vec<(f64, f64)>)>,
    /// The same as `of_row` by the curve each row was put on.
    by_curve: Vec<Vec<(f64, f64)>>,
}

fn list(densities: &[f64]) -> String {
    densities.iter().map(|d| set_at(*d)).collect::<Vec<_>>().join(", ")
}

fn numbers_in<'a>(t: &'a Table, name: &str) -> Option<&'a Vec<Option<f64>>> {
    match &t.column(name)?.values {
        ColumnValues::Number(v) => Some(v),
        ColumnValues::Text(_) => None,
    }
}

/// The densities a plant was worked out at when its table last ran.
fn worked(t: &Table, on: &PlantOn) -> Vec<f64> {
    let of = |d: f64, what: &str| numbers_in(t, &format!("{}\\{}\\{what}", on.name, set_at(d))).is_some();
    on.densities.iter().copied().filter(|d| of(*d, "yield") && of(*d, ASH)).collect()
}

/// The plant a scenario's table has, for the Blend page and a new Plant table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPlant {
    pub name: String,
    /// The densities it was worked out at, which the scenario's own are picked from.
    pub densities: Vec<f64>,
    /// Put on it since its table last ran.
    pub waiting: Vec<f64>,
    /// The product moistures its numbers have, %.
    pub sold: Vec<f64>,
    /// Whether the blend is of its yields: not where a product has a limit on what it doesn't give.
    pub used: bool,
    /// What the best at its densities washes at, by `BlendCoalAtPlant::washed`: `1.40`, `1.40 then 1.60`.
    pub washes: Vec<String>,
}

pub(super) fn plant_on(project: &Project, table: ObjectId) -> Option<BlendPlant> {
    let Body::Table(t) = &project.object(table)?.body else { return None };
    let on = plants_on(project, t).into_iter().next()?;
    let densities = worked(t, &on);
    let waiting = on.densities.iter().copied().filter(|d| !densities.contains(d)).collect();
    Some(BlendPlant { sold: sold_at(project, &on), name: on.name, densities, waiting, used: false, washes: Vec::new() })
}

/// What a scenario's table and its own tables say of a plant.
pub(super) struct Asked<'a> {
    pub(super) table: &'a Table,
    /// The table's name.
    pub(super) called: &'a str,
    /// The rows dug.
    pub(super) dug: &'a [bool],
    pub(super) feeds: &'a [Feed],
    pub(super) products: &'a [ProductRows],
    pub(super) plant: Option<&'a PlantRows>,
}

/// The table's plant, where it has one the blend can use, and what's to be said of it. A scenario's own densities are picks
/// from those it was worked at.
pub(super) fn plant_yields(project: &Project, asked: &Asked<'_>) -> Result<(Option<PlantYields>, Vec<String>), String> {
    let Asked { table, called, dug, feeds, products, plant } = asked;
    let plants = plants_on(project, table);
    let Some(on) = plants.first() else { return Ok((None, Vec::new())) };
    let mut said = Vec::new();
    if let Some((p, (q, _))) = products.iter().find_map(|p| p.specs.iter().find(|(q, _)| !same(q, ASH)).map(|s| (p, s))) {
        said.push(format!("{} has a limit on {q}, and {}'s plant gives a yield and an ash alone: this is blended by perfect cuts, without the plant", p.name, called));
        return Ok((None, said));
    }
    if plants.len() > 1 {
        said.push(format!("{called} has {} plants, {}: the first, {}, is used", plants.len(), plants.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "), on.name));
    }
    let of = |d: f64, what: &str| numbers_in(table, &format!("{}\\{}\\{what}", on.name, set_at(d)));
    let worked = worked(table, on);
    if worked.is_empty() {
        return Err(format!("{called} has a plant, {}, that hasn't been worked out: run {called} first", on.name));
    }
    let densities = match plant {
        None => worked.clone(),
        Some(p) => {
            for d in &p.plant.densities {
                if worked.iter().any(|w| (w - d).abs() <= SAME_CUT) {
                    continue;
                }
                let why = if on.densities.iter().any(|w| (w - d).abs() <= SAME_CUT) { format!("run {called} to work it out there") } else { "pick from those, or put it on the plant's densities".into() };
                return Err(format!("{} hasn't been worked out at {d}, only at {}: {why}", on.name, list(&worked)));
            }
            p.plant.densities.clone()
        }
    };
    let columns: Vec<_> = densities.iter().map(|d| (of(*d, "yield").expect("worked"), of(*d, ASH).expect("worked"))).collect();
    let mut of_row = vec![None; table.rows()];
    let mut rows = Vec::new();
    for r in (0..table.rows()).filter(|r| dug[*r]) {
        // A yield of nothing has no ash.
        let at: Option<Vec<(f64, f64)>> = columns.iter().map(|(y, a)| y[r].and_then(|y| a[r].or((y == 0.0).then_some(0.0)).map(|a| (y / 100.0, a)))).collect();
        if let Some(at) = at {
            of_row[r] = Some(at);
            rows.push(r);
        }
    }
    let stone = stone_fed(project, table, on, &rows).map(|(set, of)| {
        let mut all = vec![(0.0, 0.0); table.rows()];
        rows.iter().zip(of).for_each(|(r, s)| all[*r] = s);
        (set, all)
    });
    if stone.is_none() {
        said.push(format!("{}'s formula was changed, so the stone in its feed isn't known and the perfect cut beside it is of the coal without any", on.name));
    }
    if feeds.iter().any(|f| f.stone.is_some()) {
        said.push(format!("the feed's stone isn't put on again: {}'s yields are of the ROM coal, stone and all", on.name));
    }
    if products.iter().any(|p| p.efficiency < 1.0) {
        said.push(format!("the products' efficiency isn't taken off again: {}'s yields have its losses in them", on.name));
    }
    let sold = sold_at(project, on);
    let its = sold.iter().map(|x| format!("{x} %")).collect::<Vec<_>>().join(" and ");
    match plant.and_then(|p| p.moisture) {
        Some(m) if sold.iter().any(|x| (x - m.product * 100.0).abs() > 0.005) => {
            said.push(format!("product is at this scenario's moisture, {} %, not the {its} in {}'s numbers", (m.product * 1e6).round() / 1e4, on.name));
        }
        None if !sold.is_empty() => said.push(format!("product is at the moisture of the coal fed, as this scenario gives none: {}'s numbers have it at {its}", on.name)),
        _ => {}
    }
    Ok((Some(PlantYields { name: on.name.clone(), densities, of_row, stone, by_curve: Vec::new() }), said))
}

impl PlantYields {
    /// Whether the plant gives a row a yield at every density used.
    pub(super) fn washes(&self, r: usize) -> bool {
        self.of_row[r].is_some()
    }

    /// The fraction set it washes, where that's known.
    pub(super) fn set(&self) -> Option<&str> {
        self.stone.as_ref().map(|s| s.0.as_str())
    }

    /// Each row it washes on a curve of its own, in place of `list`'s and by its place there: its washability with the stone
    /// it's fed in the sinks, ash alone. `of_row` is the curve each row's washability is.
    pub(super) fn own_curves(&mut self, list: &mut Vec<Curve>, of_row: &[Option<usize>]) -> Vec<Option<usize>> {
        let mut out = vec![None; of_row.len()];
        let mut own = Vec::new();
        for (r, made) in self.of_row.iter().enumerate() {
            let (Some(made), Some(c)) = (made, of_row[r]) else { continue };
            let (stone, ash) = self.stone.as_ref().map_or((0.0, 0.0), |s| s.1[r]);
            let mut fractions = list[c].fractions.clone();
            fractions.iter_mut().for_each(|f| f.1 *= 1.0 - stone);
            if stone > 0.0 {
                match fractions.last_mut().filter(|f| f.0.is_none()) {
                    Some(sinks) => {
                        let mass = sinks.1 + stone;
                        sinks.2.iter_mut().for_each(|q| *q = q.or((sinks.1 <= 0.0).then_some(0.0)).map(|q| (q * sinks.1 + ash * stone) / mass));
                        sinks.1 = mass;
                    }
                    None => fractions.push((None, stone, vec![Some(ash)])),
                }
            }
            out[r] = Some(own.len());
            own.push(Curve { fractions });
            self.by_curve.push(made.clone());
        }
        *list = own;
        out
    }

    /// What it makes of coal on several curves: its yield by the coal fed, its ash by the product.
    pub(super) fn makes<'a>(&self, coal: impl Iterator<Item = (&'a usize, &'a f64)> + Clone) -> Vec<AtSet> {
        let fed: f64 = coal.clone().map(|(_, t)| t).sum();
        let at = |k: usize| {
            let (made, ash) = coal.clone().fold((0.0, 0.0), |s, (c, t)| {
                let (part, ash) = self.by_curve[*c][k];
                (s.0 + t * part, s.1 + t * part * ash)
            });
            AtSet { density: self.densities[k], part: if fed > 0.0 { made / fed } else { 0.0 }, qualities: vec![if made > 0.0 { ash / made } else { 0.0 }] }
        };
        (0..self.densities.len()).map(at).collect()
    }

    /// The plant and the densities it was given, in words: `Plant at 1.40, 1.50`.
    pub(super) fn words(&self) -> String {
        format!("{} at {}", self.name, list(&self.densities))
    }
}

/// What a blend says of coal its plant gives no yield: how much, in how many rows, and the first.
pub(super) fn no_yield_said(name: &str, tonnes: f64, fed: f64, rows: usize, first: &str) -> String {
    format!(
        "{} t of it ({:.0} %) has no yield from {name}, so it isn't placed, in the perfect cut either: {rows} row{}, first {first}",
        amount(tonnes),
        tonnes / fed * 100.0,
        if rows == 1 { "" } else { "s" }
    )
}

/// The plant's numbers on a table and a mark of what each says, for whether a blend has changed since.
pub(super) fn plant_numbers(project: &Project, table: ObjectId) -> Vec<(&zd_core::Object, String)> {
    let Some(Body::Table(t)) = project.object(table).map(|o| &o.body) else { return Vec::new() };
    let ids = plants_on(project, t).into_iter().take(1).filter_map(|p| p.numbers);
    ids.filter_map(|id| project.object(id)).filter_map(|o| if let Body::ParameterTable(p) = &o.body { Some((&**o, serde_json::to_string(&**p).ok()?)) } else { None }).collect()
}
