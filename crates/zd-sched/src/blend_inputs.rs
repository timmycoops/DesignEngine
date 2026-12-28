//! The blender's tables read (decision 0135): what each product must be (Products), which coal feeds the blender (Feed)
//! and how the coal washes (Washability); and curves mixed by mass into the one a source is washed by.
//!
//! - **Products**, a row a spec: `product`, `rank` (1 made first; products of one rank made together; none given
//!   anywhere, the order they're listed), `quality`, `at least`, `at most`, `efficiency` (the % of what floats that the
//!   plant recovers, 100 with none given), `highest cut` (the densest it may be washed at, any with none given), `least
//!   tonnes` and `most tonnes` (a month: the least made before anything else, the most that can be sold; none with none
//!   given). A product's rank, efficiency, highest cut and tonnes go on any one of its rows.
//! - **Feed**, a row a process that digs coal: `process`, `tonnes` (the field fed, the process's own with none given),
//!   `raw` (the fields holding the reserves' own qualities of it, `ash: rom_ash`, to check the curves by), `stone` (the
//!   field of dilution within those tonnes) and `stone qualities` (`ash: 80`), `clean` (the field of the reserves' own clean
//!   coal, to set beside what the blend makes), `source` (the levels, groupings or fields
//!   a source is kept apart by, the table's lowest level with none given), `feed group` (the levels, groupings or fields
//!   the plant washes coal together by, or the sources themselves, `Rider + Upper; Middle + Lower`, any left out washed
//!   on its own; each source its own with none given) and `bypass` (`yes`, or which coal in filter
//!   words, may be sold past the plant).
//! - **Plant** (CB3), a row a standard density: `density`; and on any one of its rows `shortest campaign` (days, none
//!   with none given), `most changes` (of density a month, any number with none given) and `products a wash` (1, or 2
//!   where the sinks are washed again at a heavier density). With a `feed rate` (t of coal fed an operating hour, CB4) it
//!   washes only what its hours allow: `calendar` is one of the scenario's (the only one with none given), and downtime
//!   that names it, or `Plant`, comes off. `rom moisture`, `product moisture` and `reject moisture` (total, %) put products
//!   and rejects in tonnes at their own. `wash cost` is $ a tonne of coal fed, for products made by price.
//! - **Prices** are read by `price_inputs`.
//! - **Stockpiles** (CB4), a row a pile: `pile`, a feed group or a source of one (a ROM pile) or a product; `kind` (`ROM`
//!   or `product`), needed only where a name is both; `start`, the tonnes on it as the run starts, 0 with none given;
//!   `room`, the most it holds, any with none given; and on any one row `trains`, the most railed a month, all products
//!   together.
//! - **Washability**, a row a density fraction, lightest first: the columns before `density` say which coal a curve is
//!   for, `density` is what the fraction floats at (none for the sinks, which end every curve), `mass` its % of the
//!   curve, and each column after it is a quality. Read top down, the first curve that fits a block is its; a curve for
//!   everything is a default, and the coal on one is counted.

use std::collections::BTreeMap;

use zd_core::{ColumnValues, Table};

use crate::blend::{Fraction, Limit, SAME_CUT, Water};
use crate::campaign::Plant;
use crate::inputs::{optional, words_or_empty};

pub const PRODUCT_COLUMNS: [&str; 10] = ["product", "rank#", "quality", "at least#", "at most#", "efficiency#", "highest cut#", "least tonnes#", "most tonnes#", "note"];
pub const FEED_COLUMNS: [&str; 10] = ["process", "tonnes", "raw", "stone", "stone qualities", "clean", "source", "feed group", "bypass", "note"];
pub const PLANT_COLUMNS: [&str; 11] = ["density#", "shortest campaign#", "most changes#", "products a wash#", "feed rate#", "calendar", "rom moisture#", "product moisture#", "reject moisture#", "wash cost#", "note"];
/// What a new Plant table starts with (Tim, 26 December 2026): one density, a day's campaign, four changes a month, 800 t/h
/// and usual moistures.
pub const PLANT_ROW: [&str; 11] = ["1.45", "1", "4", "1", "800", "", "9", "10", "20", "", ""];
pub const STOCKPILE_COLUMNS: [&str; 6] = ["pile", "kind", "start#", "room#", "trains#", "note"];
/// What downtime names for the plant alone, where others share its calendar.
pub const PLANT_WHO: &str = "Plant";
/// A new Washability table's: a site puts its own levels before `density` where it would rather, and more qualities after.
pub const WASHABILITY_COLUMNS: [&str; 4] = ["where", "density#", "mass#", "ash#"];

/// Curves are held to add up to 100 % within this, a lab's rounding; what's off is spread over the curve.
const ROUNDING: f64 = 0.5;

/// A quality that doesn't blend by simple averaging (0135, decision 10): averaged by mass all the same, and marked.
pub fn approximate(quality: &str) -> bool {
    let q = quality.to_ascii_lowercase();
    ["csn", "fsi", "swell", "fluidity", "dilatation", "hgi"].iter().any(|w| q.contains(w))
}

/// A product as its rows say it, its specs' qualities by name.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductRows {
    pub name: String,
    /// Its first row, from 1.
    pub row: usize,
    pub rank: u32,
    /// Over 0 to 1.
    pub efficiency: f64,
    /// The densest it may be washed at; none, any.
    pub highest_cut: Option<f64>,
    /// The least of it wanted a month and the most that can be sold; none, no limit.
    pub least: Option<f64>,
    pub most: Option<f64>,
    pub specs: Vec<(String, Limit)>,
}

/// A cell read as a number; `what` names it where it's words.
pub(crate) fn number(table: &Table, name: &str, r: usize, what: &str) -> Result<Option<f64>, String> {
    let Some(c) = optional(table, name) else { return Ok(None) };
    match &c.values {
        ColumnValues::Number(v) => Ok(v[r]),
        ColumnValues::Text(v) => match v[r].as_deref().map(str::trim).unwrap_or("") {
            "" => Ok(None),
            w => w.trim_end_matches('%').trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(Some).ok_or_else(|| format!("{what}: {name} is {w:?}, a number")),
        },
    }
}

/// Whether a number reads as a density in t/m³: 160 or 1,600 would limit nothing without a word.
fn density(x: f64) -> bool {
    (1.0..=3.0).contains(&x)
}

/// Total moistures as fractions: of the coal fed, the products and the rejects.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Moisture {
    pub rom: f64,
    pub product: f64,
    pub rejects: f64,
}

impl Moisture {
    /// What the same solids weigh in the products and in the rejects, for a tonne of the coal fed.
    pub fn water(&self) -> Water {
        Water { product: (1.0 - self.rom) / (1.0 - self.product), rejects: (1.0 - self.rom) / (1.0 - self.rejects) }
    }
}

/// The Plant table: what it's set to, and how fast it runs, when, and how wet its coal is.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantRows {
    pub plant: Plant,
    /// Tonnes fed an operating hour; none, and it washes a period's coal evenly through it.
    pub rate: Option<f64>,
    /// Its calendar's name; empty, the only one there is.
    pub calendar: String,
    /// None given, and tonnes are the coal's own moisture throughout.
    pub moisture: Option<Moisture>,
    /// $ a tonne of coal fed; 0 with none given.
    pub wash_cost: f64,
}

/// The Plant table read, empty rows passed over.
pub fn plant_from_table(table: &Table) -> Result<PlantRows, String> {
    let mut densities: Vec<f64> = Vec::new();
    let mut once: [(&str, Option<f64>); 8] = [("shortest campaign", None), ("most changes", None), ("products a wash", None), ("feed rate", None), ("rom moisture", None), ("product moisture", None), ("reject moisture", None), ("wash cost", None)];
    let calendars = words_or_empty(table, "calendar");
    let mut calendar = String::new();
    for (r, named) in calendars.iter().enumerate() {
        let at = format!("plant row {}", r + 1);
        if let Some(d) = number(table, "density", r, &at)? {
            if !density(d) {
                return Err(format!("{at}: density is {d}: from 1 to 3, like 1.45"));
            }
            if densities.iter().any(|x| (x - d).abs() <= SAME_CUT) {
                return Err(format!("{at}: density {d} is on a row above"));
            }
            densities.push(d);
        }
        for (name, held) in &mut once {
            match (number(table, name, r, &at)?, *held) {
                (Some(x), Some(h)) if x != h => return Err(format!("{at}: {name} is {x}, and {h} on a row above")),
                (Some(x), _) => *held = Some(x),
                _ => {}
            }
        }
        match named.as_str() {
            "" => {}
            c if calendar.is_empty() || c.eq_ignore_ascii_case(&calendar) => calendar = c.to_string(),
            c => return Err(format!("{at}: calendar is {c}, and {calendar} on a row above")),
        }
    }
    if densities.is_empty() {
        return Err("the plant table has no densities: a row a standard density, like 1.45".into());
    }
    densities.sort_by(f64::total_cmp);
    let [(_, shortest), (_, changes), (_, two), (_, rate), rom, product, rejects, (_, cost)] = once;
    if let Some(x) = shortest.filter(|x| *x < 0.0) {
        return Err(format!("the plant's shortest campaign is {x}: days, 0 or more"));
    }
    if let Some(x) = changes.filter(|x| *x < 0.0 || x.fract() != 0.0 || *x > 1e6) {
        return Err(format!("the plant's most changes is {x}: how many times a month its density may change, like 4"));
    }
    let two = match two {
        None => false,
        Some(x) if x == 1.0 || x == 2.0 => x == 2.0,
        Some(x) => return Err(format!("the plant's products a wash is {x}: 1 or 2")),
    };
    if two && densities.len() < 2 {
        return Err("the plant makes 2 products a wash and has one density: the second wash needs a heavier one".into());
    }
    if let Some(x) = rate.filter(|x| *x <= 0.0) {
        return Err(format!("the plant's feed rate is {x}: tonnes of coal fed an hour, like 800"));
    }
    if let Some(x) = cost.filter(|x| *x < 0.0) {
        return Err(format!("the plant's wash cost is {x}: $ a tonne of coal fed, 0 or more"));
    }
    // 0.09 meant as 9 % would be next to none without a word.
    if let Some((name, Some(x))) = [rom, product, rejects].into_iter().find(|(_, x)| x.is_some_and(|x| !(x == 0.0 || (1.0..=60.0).contains(&x)))) {
        return Err(format!("the plant's {name} is {x}: a percentage up to 60, like 9"));
    }
    let moisture = match (rom.1, product.1, rejects.1) {
        (None, None, None) => None,
        (Some(rom), Some(product), Some(rejects)) => Some(Moisture { rom: rom / 100.0, product: product / 100.0, rejects: rejects / 100.0 }),
        _ => return Err("the plant's moistures are needed together: rom moisture, product moisture and reject moisture, or none of them".into()),
    };
    Ok(PlantRows { plant: Plant { densities, two, shortest: shortest.unwrap_or(0.0), most_changes: changes.map(|x| x as u32) }, rate, calendar, moisture, wash_cost: cost.unwrap_or(0.0) })
}

/// What a pile holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PileKind {
    Rom,
    Product,
}

/// A row of the Stockpiles table.
#[derive(Debug, Clone, PartialEq)]
pub struct PileRow {
    /// Its row, from 1.
    pub row: usize,
    pub name: String,
    /// None, where the name says which it is.
    pub kind: Option<PileKind>,
    pub start: f64,
    pub room: Option<f64>,
}

/// The Stockpiles table: its piles, and the most railed a month.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stockpiles {
    pub piles: Vec<PileRow>,
    pub trains: Option<f64>,
}

/// The Stockpiles table read, empty rows passed over.
pub fn stockpiles_from_table(table: &Table) -> Result<Stockpiles, String> {
    let (names, kinds) = (words_or_empty(table, "pile"), words_or_empty(table, "kind"));
    let mut out = Stockpiles::default();
    for r in 0..table.rows() {
        let at = format!("stockpiles row {}", r + 1);
        let get = |name: &str| match number(table, name, r, &at)? {
            Some(x) if x < 0.0 => Err(format!("{at}: {name} is {x}: tonnes, 0 or more")),
            x => Ok(x),
        };
        let (start, room, trains) = (get("start")?, get("room")?, get("trains")?);
        match (trains, out.trains) {
            (Some(x), Some(h)) if x != h => return Err(format!("{at}: trains is {x}, and {h} on a row above: it's one limit for every product")),
            (Some(_), _) => out.trains = trains,
            _ => {}
        }
        let kind = match kinds[r].to_ascii_lowercase().as_str() {
            "" => None,
            "rom" => Some(PileKind::Rom),
            "product" => Some(PileKind::Product),
            w => return Err(format!("{at}: kind is {w:?}: ROM or product")),
        };
        let name = &names[r];
        if name.is_empty() {
            if start.or(room).is_some() {
                return Err(format!("{at}: say which pile it is, a feed group or a product"));
            }
            continue;
        }
        if let Some(p) = out.piles.iter().find(|p| p.name.eq_ignore_ascii_case(name) && (p.kind == kind || p.kind.is_none() || kind.is_none())) {
            return Err(format!("{at}: {name} is on row {} too", p.row));
        }
        out.piles.push(PileRow { row: r + 1, name: name.clone(), kind, start: start.unwrap_or(0.0), room });
    }
    Ok(out)
}

/// The Products table read, empty rows passed over.
pub fn products_from_table(table: &Table) -> Result<Vec<ProductRows>, String> {
    let (names, qualities) = (words_or_empty(table, "product"), words_or_empty(table, "quality"));
    let mut out: Vec<(ProductRows, Option<f64>, Option<f64>)> = Vec::new();
    for r in 0..table.rows() {
        let at = format!("products row {}", r + 1);
        let get = |name: &str| number(table, name, r, &at);
        let (rank, least, most, efficiency, cut) = (get("rank")?, get("at least")?, get("at most")?, get("efficiency")?, get("highest cut")?);
        let (made, sold) = (get("least tonnes")?, get("most tonnes")?);
        let (name, quality) = (&names[r], &qualities[r]);
        if name.is_empty() {
            if quality.is_empty() && [rank, least, most, efficiency, cut, made, sold].iter().all(Option::is_none) {
                continue;
            }
            return Err(format!("{at}: say which product it's a spec of"));
        }
        let k = out.iter().position(|(p, ..)| p.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| {
            out.push((ProductRows { name: name.clone(), row: r + 1, rank: 0, efficiency: 1.0, highest_cut: None, least: None, most: None, specs: Vec::new() }, None, None));
            out.len() - 1
        });
        let (p, ranked, efficient) = &mut out[k];
        if let Some(x) = cut.filter(|x| !density(*x)) {
            return Err(format!("{at}: {name}'s highest cut is {x}: a density from 1 to 3, like 1.6"));
        }
        if let Some((what, x)) = [("least", made), ("most", sold)].into_iter().find_map(|(w, x)| Some((w, x.filter(|x| *x < 0.0)?))) {
            return Err(format!("{at}: {name}'s {what} tonnes is {x}: tonnes a month, 0 or more"));
        }
        // What's said once for a product, on any one of its rows; two that differ are refused.
        for (what, given, held) in [("rank", rank, ranked), ("efficiency", efficiency, efficient), ("highest cut", cut, &mut p.highest_cut), ("least tonnes", made, &mut p.least), ("most tonnes", sold, &mut p.most)] {
            match (given, *held) {
                (Some(x), Some(h)) if x != h => return Err(format!("{at}: {name}'s {what} is {x}, and {h} on a row above")),
                (Some(x), _) => *held = Some(x),
                _ => {}
            }
        }
        if quality.is_empty() {
            if least.or(most).is_some() {
                return Err(format!("{at}: say which quality of {name} the limit is on"));
            }
            continue;
        }
        if least.or(most).is_none() {
            return Err(format!("{at}: {name}'s {quality} has no limit: give it an at least or an at most"));
        }
        if let (Some(l), Some(m)) = (least, most)
            && l > m
        {
            return Err(format!("{at}: {name}'s {quality} can't be at least {l} and at most {m}"));
        }
        p.specs.extend(least.map(|x| (quality.clone(), Limit::AtLeast(x))));
        p.specs.extend(most.map(|x| (quality.clone(), Limit::AtMost(x))));
    }
    if out.is_empty() {
        return Err("the products table has no products: a row a spec, like Coking, ash, at most 10".into());
    }
    let none_ranked = out.iter().all(|(_, rank, _)| rank.is_none());
    out.into_iter()
        .enumerate()
        .map(|(k, (mut p, rank, efficiency))| {
            let at = format!("products row {}", p.row);
            p.rank = match rank {
                Some(x) if x >= 1.0 && x.fract() == 0.0 && x < 1e6 => x as u32,
                Some(x) => return Err(format!("{at}: {}'s rank is {x}: 1 is made first, then 2", p.name)),
                None if none_ranked => k as u32 + 1,
                None => return Err(format!("{at}: {} has no rank and other products have: give it one too", p.name)),
            };
            if let (Some(least), Some(most)) = (p.least, p.most)
                && least > most
            {
                return Err(format!("{at}: {}'s least tonnes is {least}, over its most of {most}", p.name));
            }
            p.efficiency = match efficiency {
                None => 1.0,
                // 0.95 meant as 95 % would lose nearly all of it without a word.
                Some(x) if x > 1.0 && x <= 100.0 => x / 100.0,
                Some(x) => return Err(format!("{at}: {}'s efficiency is {x}: a percentage, like 95", p.name)),
            };
            Ok(p)
        })
        .collect()
}

/// Which coal may be sold past the plant.
#[derive(Debug, Clone, PartialEq)]
pub enum Bypass {
    No,
    All,
    Where(BTreeMap<String, String>),
}

/// A row of the Feed table.
#[derive(Debug, Clone, PartialEq)]
pub struct Feed {
    /// Its row, from 1.
    pub row: usize,
    pub process: String,
    /// The field fed; the process's own with none given.
    pub tonnes: Option<String>,
    /// The reserves' own fields of it, by quality.
    pub raw: BTreeMap<String, String>,
    pub stone: Option<String>,
    pub stone_qualities: BTreeMap<String, f64>,
    /// The reserves' own clean-coal field.
    pub clean: Option<String>,
    pub source: Vec<String>,
    /// What the plant washes together; empty, each source is its own.
    pub group: Vec<String>,
    /// The same with its sources named, a list a feed group.
    pub together: Vec<Vec<String>>,
    pub bypass: Bypass,
}

/// `Rider + Upper; Middle + Lower`: the sources washed together, a list a feed group. None without a `+`, as the cell
/// then names levels, fields or groupings.
fn sources_together(cell: &str) -> Result<Vec<Vec<String>>, String> {
    if !cell.contains('+') {
        return Ok(Vec::new());
    }
    let mut out: Vec<Vec<String>> = Vec::new();
    for part in cell.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let mut list: Vec<String> = Vec::new();
        for w in part.split('+').map(str::trim) {
            if w.is_empty() {
                return Err(format!("feed group {part:?} has a + with nothing beside it: write it like Rider + Upper; Middle + Lower"));
            }
            if out.iter().flatten().chain(&list).any(|x| x.eq_ignore_ascii_case(w)) {
                return Err(format!("feed group names {w} twice, and its coal is washed once"));
            }
            list.push(w.to_string());
        }
        out.push(list);
    }
    Ok(out)
}

/// The Feed table read, empty rows passed over.
pub fn feed_from_table(table: &Table) -> Result<Vec<Feed>, String> {
    let col = |name: &str| words_or_empty(table, name);
    let (process, tonnes, raw, stone, stone_q, clean, source, group, bypass) = (col("process"), col("tonnes"), col("raw"), col("stone"), col("stone qualities"), col("clean"), col("source"), col("feed group"), col("bypass"));
    let listed = |cell: &str| cell.split(',').map(str::trim).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let mut out: Vec<Feed> = Vec::new();
    for r in 0..table.rows() {
        let say = |e: String| format!("feed row {}: {e}", r + 1);
        let cells = [&process[r], &tonnes[r], &raw[r], &stone[r], &stone_q[r], &clean[r], &source[r], &group[r], &bypass[r]];
        if cells.iter().all(|c| c.is_empty()) {
            continue;
        }
        if process[r].is_empty() {
            return Err(say("say which process digs the coal".into()));
        }
        if let Some(same) = out.iter().find(|f| f.process.eq_ignore_ascii_case(&process[r])) {
            return Err(say(format!("{} is on row {} too, and its coal would be fed twice", process[r], same.row)));
        }
        let pairs = |cell: &str, what: &str| zd_core::filter_from_words(cell).map_err(|e| say(format!("{what}: {e}")));
        let stone_qualities = pairs(&stone_q[r], "stone qualities")?
            .into_iter()
            .map(|(q, w)| w.trim_end_matches('%').trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| (q.clone(), x)).ok_or_else(|| say(format!("stone qualities: {q} is {w:?}, a number"))))
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let bypass = match bypass[r].to_ascii_lowercase().as_str() {
            "" | "no" => Bypass::No,
            "yes" | "all" => Bypass::All,
            _ => Bypass::Where(zd_core::filter_from_words(&bypass[r]).map_err(|e| say(format!("bypass is yes, or which coal may: {e}")))?),
        };
        let some = |w: &String| Some(w.clone()).filter(|w| !w.is_empty());
        let together = sources_together(&group[r]).map_err(say)?;
        if stone[r].is_empty() && !stone_qualities.is_empty() {
            return Err(say("stone qualities are given and no field of stone tonnes".into()));
        }
        out.push(Feed {
            row: r + 1,
            process: process[r].clone(),
            tonnes: some(&tonnes[r]),
            raw: pairs(&raw[r], "raw")?,
            stone: some(&stone[r]),
            stone_qualities,
            clean: some(&clean[r]),
            source: listed(&source[r]),
            group: if together.is_empty() { listed(&group[r]) } else { Vec::new() },
            together,
            bypass,
        });
    }
    if out.is_empty() {
        return Err("the feed table has no rows: a row a process that digs coal".into());
    }
    Ok(out)
}

/// A curve: its fractions lightest first, the sinks last. Masses are parts of the whole; a quality it doesn't give is none.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub fractions: Vec<(Option<f64>, f64, Vec<Option<f64>>)>,
}

/// A curve of the Washability table and the coal it's for.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveRows {
    /// Its first row, from 1.
    pub row: usize,
    /// Empty is everything: a default.
    pub when: BTreeMap<String, String>,
    pub curve: Curve,
    /// What its masses added up to, where that wasn't 100 %.
    pub added_to: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Washability {
    pub qualities: Vec<String>,
    pub curves: Vec<CurveRows>,
}

/// The Washability table read.
pub fn washability_from_table(table: &Table) -> Result<Washability, String> {
    let columns: Vec<&zd_core::TableColumn> = table.columns.iter().filter(|c| c.name != zd_core::INPUT_COLUMN && !c.name.eq_ignore_ascii_case("note")).collect();
    let place = |name: &str| columns.iter().position(|c| c.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("the washability table has no {name} column"));
    let (density, mass) = (place("density")?, place("mass")?);
    let filters: Vec<(&str, Vec<String>)> = columns[..density].iter().filter(|c| !c.name.eq_ignore_ascii_case("mass")).map(|c| (c.name.as_str(), crate::inputs::words(c))).collect();
    let qualities: Vec<String> = columns.iter().skip(density.max(mass) + 1).map(|c| c.name.clone()).collect();
    if mass != density + 1 {
        return Err("the washability table's columns are which coal it's for, then density, mass and the qualities".into());
    }
    let mut out = Washability { qualities, curves: Vec::new() };
    let mut open: Option<CurveRows> = None;
    for r in 0..table.rows() {
        let at = format!("washability row {}", r + 1);
        let get = |name: &str| number(table, name, r, &at);
        let (to, mass) = (get("density")?, get("mass")?);
        let values = out.qualities.iter().map(|q| get(q)).collect::<Result<Vec<_>, _>>()?;
        let when = coal_of(&filters, r).map_err(|e| format!("{at}: {e}"))?;
        if to.is_none() && mass.is_none() && values.iter().all(Option::is_none) && when.is_empty() {
            continue;
        }
        let mass = mass.filter(|m| (0.0..=100.0).contains(m)).ok_or_else(|| format!("{at}: mass is the fraction's % of the curve, from 0 to 100"))?;
        if to.is_some_and(|t| t <= 0.0) {
            return Err(format!("{at}: a density is over 0"));
        }
        let curve = open.get_or_insert_with(|| CurveRows { row: r + 1, when: when.clone(), curve: Curve { fractions: Vec::new() }, added_to: None });
        // Which coal it's for may be on its first row alone.
        if !when.is_empty() && when != curve.when {
            return Err(format!("{at}: another curve starts before the one from row {} has its sinks: end a curve with a row with no density", curve.row));
        }
        if let (Some(t), Some((Some(before), ..))) = (to, curve.curve.fractions.last())
            && t <= *before
        {
            return Err(format!("{at}: density {t} is after {before}: lightest first, and a curve ends with a row with no density, its sinks"));
        }
        curve.curve.fractions.push((to, mass, values));
        if to.is_none() {
            let mut done = open.take().expect("open");
            let sum: f64 = done.curve.fractions.iter().map(|f| f.1).sum();
            if (sum - 100.0).abs() > ROUNDING {
                return Err(format!("the washability curve from row {} adds up to {sum:.2} %, not 100 %", done.row));
            }
            done.added_to = ((sum - 100.0).abs() > 1e-9).then_some(sum);
            done.curve.fractions.iter_mut().for_each(|f| f.1 /= sum);
            out.curves.push(done);
        }
    }
    if let Some(c) = open {
        return Err(format!("the washability curve from row {} has no sinks: end it with a row with no density", c.row));
    }
    Ok(out)
}

/// Which coal a row is for: a column named `where` holds filter words, any other is named for what it filters.
fn coal_of(filters: &[(&str, Vec<String>)], r: usize) -> Result<BTreeMap<String, String>, String> {
    let mut when = BTreeMap::new();
    for (name, cells) in filters {
        let cell = &cells[r];
        if cell.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("where") {
            when.extend(zd_core::filter_from_words(cell).map_err(|e| format!("where: {e}"))?);
        } else {
            when.insert((*name).to_string(), cell.clone());
        }
    }
    Ok(when)
}

/// Curves mixed by mass (0135, decision 3): each with its tonnes of coal, then stone, tonnes at its own qualities, as a
/// last fraction heavier than any sinks. They're mixed on the cuts they all have, as nothing says how a coarse curve's
/// fraction splits at a finer one's cut. Gives the fractions, and how many cuts of some curve were lost to that. A
/// quality is given for each of `qualities`; a curve without one of them must not come here.
pub fn mix(curves: &[(f64, &Curve)], stone: Option<(f64, &[f64])>, qualities: usize) -> (Vec<Fraction>, usize) {
    let coal: Vec<&(f64, &Curve)> = curves.iter().filter(|(t, _)| *t > 0.0).collect();
    let cuts_of = |c: &Curve| c.fractions.iter().filter_map(|f| f.0).collect::<Vec<f64>>();
    let has = |cuts: &[f64], x: f64| cuts.iter().any(|c| (c - x).abs() <= SAME_CUT);
    let all: Vec<Vec<f64>> = coal.iter().map(|(_, c)| cuts_of(c)).collect();
    let shared: Vec<f64> = all.first().map(|first| first.iter().copied().filter(|x| all.iter().all(|c| has(c, *x))).collect()).unwrap_or_default();
    let mut any: Vec<f64> = Vec::new();
    for x in all.iter().flatten() {
        if !has(&any, *x) {
            any.push(*x);
        }
    }
    let n = if coal.is_empty() { 0 } else { shared.len() + 1 };
    let mut sums = vec![(0.0, vec![0.0; qualities]); n];
    for (tonnes, curve) in coal {
        let mut k = 0;
        for (to, mass, values) in &curve.fractions {
            let t = tonnes * mass;
            sums[k].0 += t;
            sums[k].1.iter_mut().zip(values).for_each(|(s, v)| *s += t * v.unwrap_or(0.0));
            if to.is_some_and(|to| has(&shared, to)) {
                k += 1;
            }
        }
    }
    let mut out: Vec<(Option<f64>, f64, Vec<f64>)> = sums.into_iter().enumerate().map(|(k, (t, q))| (shared.get(k).copied(), t, q)).collect();
    if let Some((tonnes, values)) = stone.filter(|s| s.0 > 0.0) {
        out.push((None, tonnes, values.iter().map(|v| v * tonnes).collect()));
    }
    let total: f64 = out.iter().map(|f| f.1).sum();
    let fractions = out.into_iter().map(|(to, t, q)| Fraction { to, mass: if total > 0.0 { t / total } else { 0.0 }, qualities: q.into_iter().map(|x| if t > 0.0 { x / t } else { 0.0 }).collect() }).collect();
    (fractions, any.len() - shared.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::TableColumn;

    /// A table from words, as a setup table holds them; `#` a column of numbers.
    fn table(columns: &[&str], rows: &[&[&str]]) -> Table {
        let cell = |r: &[&str], c: usize| r.get(c).map(|w| w.to_string()).filter(|w| !w.is_empty());
        let columns = columns
            .iter()
            .enumerate()
            .map(|(c, n)| match n.strip_suffix('#') {
                Some(n) => TableColumn::number(n, "", rows.iter().map(|r| cell(r, c).map(|w| w.parse().unwrap())).collect()),
                None => TableColumn::text(n, rows.iter().map(|r| cell(r, c)).collect()),
            })
            .collect();
        Table { columns, ..Table::default() }
    }

    #[test]
    fn products_are_read_a_row_a_spec() {
        let t = table(&["product", "rank#", "quality", "at least#", "at most#", "efficiency#", "highest cut#"], &[&["Coking", "1", "ash", "", "10", "95"], &["", "", "", "", "", ""], &["coking", "", "csn", "6", "", "", "1.6"], &["Thermal", "2", "ash", "12", "25", ""]]);
        let p = products_from_table(&t).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].name.as_str(), p[0].rank, p[0].efficiency), ("Coking", 1, 0.95));
        assert_eq!(p[0].specs, [("ash".to_string(), Limit::AtMost(10.0)), ("csn".to_string(), Limit::AtLeast(6.0))]);
        assert_eq!(p[1].specs, [("ash".to_string(), Limit::AtLeast(12.0)), ("ash".to_string(), Limit::AtMost(25.0))]);
        assert_eq!((p[1].rank, p[1].efficiency, p[1].row), (2, 1.0, 4));
        assert_eq!((p[0].highest_cut, p[1].highest_cut), (Some(1.6), None), "on any one of its rows");
        assert_eq!((p[0].least, p[0].most), (None, None));
        // Tonnes a month on any one of its rows, and on one with no spec.
        let p = products_from_table(&table(&["product", "quality", "at most#", "least tonnes#", "most tonnes#"], &[&["A", "ash", "10", "", "50000"], &["A", "", "", "20000"], &["B", "ash", "20"]])).unwrap();
        assert_eq!(p.iter().map(|p| (p.least, p.most)).collect::<Vec<_>>(), [(Some(20_000.0), Some(50_000.0)), (None, None)]);
        // No ranks anywhere: the order they're listed.
        let p = products_from_table(&table(&["product", "quality", "at most#"], &[&["B", "ash", "10"], &["A", "ash", "20"]])).unwrap();
        assert_eq!(p.iter().map(|p| (p.name.as_str(), p.rank)).collect::<Vec<_>>(), [("B", 1), ("A", 2)]);
    }

    #[test]
    fn a_product_row_that_does_not_read_is_refused_by_its_row() {
        let refused = |rows: &[&[&str]]| products_from_table(&table(&["product", "rank", "quality", "at least", "at most", "efficiency", "highest cut", "least tonnes", "most tonnes"], rows)).unwrap_err();
        assert!(refused(&[]).contains("has no products"));
        assert_eq!(refused(&[&["", "", "ash", "", "10"]]), "products row 1: say which product it's a spec of");
        assert_eq!(refused(&[&["A", "", "ash"]]), "products row 1: A's ash has no limit: give it an at least or an at most");
        assert_eq!(refused(&[&["A", "", "ash", "12", "10"]]), "products row 1: A's ash can't be at least 12 and at most 10");
        assert_eq!(refused(&[&["A", "1", "ash", "", "10"], &["A", "2", "s", "", "1"]]), "products row 2: A's rank is 2, and 1 on a row above");
        assert_eq!(refused(&[&["A", "1", "ash", "", "10"], &["B", "", "ash", "", "20"]]), "products row 2: B has no rank and other products have: give it one too");
        assert_eq!(refused(&[&["A", "", "ash", "", "ten"]]), "products row 1: at most is \"ten\", a number");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "0.95"]]), "products row 1: A's efficiency is 0.95: a percentage, like 95");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "", "1600"]]), "products row 1: A's highest cut is 1600: a density from 1 to 3, like 1.6");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "", "1.6"], &["A", "", "s", "", "1", "", "1.7"]]), "products row 2: A's highest cut is 1.7, and 1.6 on a row above");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "", "", "-1"]]), "products row 1: A's least tonnes is -1: tonnes a month, 0 or more");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "", "", "5", ""], &["A", "", "s", "", "1", "", "", "6", ""]]), "products row 2: A's least tonnes is 6, and 5 on a row above");
        assert_eq!(refused(&[&["A", "", "ash", "", "10", "", "", "5"], &["A", "", "s", "", "1", "", "", "", "4"]]), "products row 1: A's least tonnes is 5, over its most of 4");
    }

    #[test]
    fn the_feed_says_which_coal_and_its_stone() {
        let t = table(
            &["process", "tonnes", "raw", "stone", "stone qualities", "source", "bypass"],
            &[&["Coal dig", "rom_t", "ash: rom_ash", "loss_t", "ash: 80; sulphur: 0.1", "Pit, Seam", "seam: L"], &["Truck shovel", "", "", "", "", "", "yes"]],
        );
        let f = feed_from_table(&t).unwrap();
        assert_eq!(f[0].tonnes.as_deref(), Some("rom_t"));
        assert_eq!(f[0].stone_qualities.values().copied().collect::<Vec<_>>(), [80.0, 0.1]);
        assert_eq!(f[0].source, ["Pit", "Seam"]);
        assert!(matches!(&f[0].bypass, Bypass::Where(w) if w.values().next().unwrap() == "L"));
        assert_eq!((f[1].bypass.clone(), f[1].tonnes.clone(), f[1].row), (Bypass::All, None, 2));

        let refused = |rows: &[&[&str]]| feed_from_table(&table(&["process", "stone qualities"], rows)).unwrap_err();
        assert!(refused(&[]).contains("no rows"));
        assert_eq!(refused(&[&["Dig"], &["dig"]]), "feed row 2: dig is on row 1 too, and its coal would be fed twice");
        assert_eq!(refused(&[&["Dig", "ash: 80"]]), "feed row 1: stone qualities are given and no field of stone tonnes");
        assert_eq!(refused(&[&["Dig", "ash: lots"]]), "feed row 1: stone qualities: ash is \"lots\", a number");
    }

    #[test]
    fn the_coal_washed_together_is_levels_or_the_sources_by_name() {
        let read = |cell: &str| feed_from_table(&table(&["process", "feed group"], &[&["Dig", cell]])).map(|f| (f[0].group.clone(), f[0].together.clone()));
        let list = |l: &[&str]| l.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(read("Pit, Seam").unwrap(), (list(&["Pit", "Seam"]), vec![]));
        assert_eq!(read("Rider+Upper ; Middle + Lower;").unwrap(), (vec![], vec![list(&["Rider", "Upper"]), list(&["Middle", "Lower"])]));
        assert_eq!(read("Rider + ").unwrap_err(), "feed row 1: feed group \"Rider +\" has a + with nothing beside it: write it like Rider + Upper; Middle + Lower");
        assert_eq!(read("Rider + Upper; Lower + rider").unwrap_err(), "feed row 1: feed group names rider twice, and its coal is washed once");
    }

    #[test]
    fn the_plant_is_its_densities_and_rules() {
        let columns = ["density#", "shortest campaign#", "most changes#", "products a wash#"];
        let read = |rows: &[&[&str]]| plant_from_table(&table(&columns, rows)).map(|p| p.plant);
        // What a new one starts with.
        assert_eq!(read(&[&PLANT_ROW[..4]]).unwrap(), Plant { densities: vec![1.45], two: false, shortest: 1.0, most_changes: Some(4) });
        // Any order, its rules on any row; none given is no rule.
        assert_eq!(read(&[&["1.6"], &["1.4", "", "2", "2"], &[]]).unwrap(), Plant { densities: vec![1.4, 1.6], two: true, shortest: 0.0, most_changes: Some(2) });
        assert_eq!(read(&[&["1.6"]]).unwrap().most_changes, None);
        let refused = |rows: &[&[&str]]| read(rows).unwrap_err();
        assert!(refused(&[&["", "1"]]).contains("no densities"));
        assert_eq!(refused(&[&["1450"]]), "plant row 1: density is 1450: from 1 to 3, like 1.45");
        assert_eq!(refused(&[&["1.4"], &["1.4"]]), "plant row 2: density 1.4 is on a row above");
        assert_eq!(refused(&[&["1.4", "1"], &["1.5", "2"]]), "plant row 2: shortest campaign is 2, and 1 on a row above");
        assert_eq!(refused(&[&["1.4", "", "1.5"]]), "the plant's most changes is 1.5: how many times a month its density may change, like 4");
        assert_eq!(refused(&[&["1.4", "", "", "3"]]), "the plant's products a wash is 3: 1 or 2");
        assert!(refused(&[&["1.4", "", "", "2"]]).contains("has one density"));
    }

    /// 9 % in the coal has 0.91 t of solids a tonne, which weigh 0.91 / 0.9 at 10 % and 0.91 / 0.8 at 20 %.
    #[test]
    fn the_plant_s_rate_calendar_and_moistures() {
        let read = |rows: &[&[&str]]| plant_from_table(&table(&PLANT_COLUMNS, rows));
        let new = read(&[&PLANT_ROW]).unwrap();
        assert_eq!((new.rate, new.calendar.as_str(), new.moisture), (Some(800.0), "", Some(Moisture { rom: 0.09, product: 0.1, rejects: 0.2 })));
        let w = new.moisture.unwrap().water();
        assert!((w.product - 0.91 / 0.9).abs() < 1e-12 && (w.rejects - 0.91 / 0.8).abs() < 1e-12);
        // On any row, as its other rules; none given is as it was before there was a rate.
        let p = read(&[&["1.4"], &["1.6", "", "", "", "650", "Wash plant"]]).unwrap();
        assert_eq!((p.rate, p.calendar.as_str(), p.moisture), (Some(650.0), "Wash plant", None));
        assert_eq!(read(&[&["1.4"]]).unwrap().rate, None);
        assert_eq!((new.wash_cost, read(&[&["1.4"], &["1.6", "", "", "", "", "", "", "", "", "8.5"]]).unwrap().wash_cost), (0.0, 8.5));
        let refused = |rows: &[&[&str]]| read(rows).unwrap_err();
        assert_eq!(refused(&[&["1.4", "", "", "", "0"]]), "the plant's feed rate is 0: tonnes of coal fed an hour, like 800");
        assert_eq!(refused(&[&["1.4", "", "", "", "", "Site"], &["", "", "", "", "", "Night"]]), "plant row 2: calendar is Night, and Site on a row above");
        assert_eq!(refused(&[&["1.4", "", "", "", "", "", "0.09", "10", "20"]]), "the plant's rom moisture is 0.09: a percentage up to 60, like 9");
        assert!(refused(&[&["1.4", "", "", "", "", "", "9", "10"]]).contains("needed together"));
        assert_eq!(refused(&[&["1.4", "", "", "", "", "", "", "", "", "-8"]]), "the plant's wash cost is -8: $ a tonne of coal fed, 0 or more");
    }

    #[test]
    fn stockpiles_are_a_row_a_pile_and_one_limit_on_the_trains() {
        let read = |rows: &[&[&str]]| stockpiles_from_table(&table(&STOCKPILE_COLUMNS, rows));
        let s = read(&[&["Rider + Upper", "", "5000", "60000"], &[], &["Coking", "product", "", "", "240000"], &["Lower", "ROM"], &["Lower", "Product", "10"]]).unwrap();
        assert_eq!(s.trains, Some(240_000.0));
        assert_eq!(s.piles.iter().map(|p| (p.row, p.name.as_str(), p.kind, p.start, p.room)).collect::<Vec<_>>(), [(1, "Rider + Upper", None, 5_000.0, Some(60_000.0)), (3, "Coking", Some(PileKind::Product), 0.0, None), (4, "Lower", Some(PileKind::Rom), 0.0, None), (5, "Lower", Some(PileKind::Product), 10.0, None)]);
        assert_eq!(read(&[&["", "", "", "", "9"]]).unwrap(), Stockpiles { piles: Vec::new(), trains: Some(9.0) });
        let refused = |rows: &[&[&str]]| read(rows).unwrap_err();
        assert_eq!(refused(&[&["Lower"], &["lower", "ROM"]]), "stockpiles row 2: lower is on row 1 too");
        assert_eq!(refused(&[&["Lower", "", "-5"]]), "stockpiles row 1: start is -5: tonnes, 0 or more");
        assert_eq!(refused(&[&["Lower", "coal"]]), "stockpiles row 1: kind is \"coal\": ROM or product");
        assert!(refused(&[&["", "", "5"]]).contains("say which pile it is"));
        assert!(refused(&[&["A", "", "", "", "5"], &["B", "", "", "", "6"]]).contains("one limit for every product"));
    }

    #[test]
    fn washability_is_read_a_curve_at_a_time() {
        let t = table(
            &["Seam", "density#", "mass#", "ash#", "cv#"],
            &[&["U", "1.4", "60", "8", "30"], &["", "1.6", "10", "20", "25"], &["", "", "30.3", "60", ""], &["", "1.4", "50", "10", "29"], &["", "", "50", "50", "10"]],
        );
        let w = washability_from_table(&t).unwrap();
        assert_eq!(w.qualities, ["ash", "cv"]);
        assert_eq!(w.curves.len(), 2);
        let c = &w.curves[0];
        assert_eq!((c.row, c.when.len(), c.added_to.map(|x| (x * 10.0).round() / 10.0)), (1, 1, Some(100.3)));
        // 30.3 of 100.3.
        assert!((c.curve.fractions[2].1 - 0.302_093_719).abs() < 1e-9 && c.curve.fractions[2].0.is_none() && c.curve.fractions[2].2[1].is_none());
        assert!(w.curves[1].when.is_empty() && w.curves[1].added_to.is_none());

        // Its filter words in one column named where.
        let t = table(&["where", "density#", "mass#", "ash#"], &[&["pit: North; seam: U", "1.4", "60", "8"], &["", "", "40", "50"]]);
        assert_eq!(washability_from_table(&t).unwrap().curves[0].when.len(), 2);

        let refused = |rows: &[&[&str]]| washability_from_table(&table(&["Seam", "density#", "mass#", "ash#"], rows)).unwrap_err();
        assert_eq!(refused(&[&["U", "1.4", "60", "8"]]), "the washability curve from row 1 has no sinks: end it with a row with no density");
        assert_eq!(refused(&[&["U", "1.4", "60", "8"], &["", "", "30", "50"]]), "the washability curve from row 1 adds up to 90.00 %, not 100 %");
        assert!(refused(&[&["U", "1.6", "60", "8"], &["", "1.4", "10", "9"]]).starts_with("washability row 2: density 1.4 is after 1.6"));
        assert!(refused(&[&["U", "1.4", "60", "8"], &["L", "1.4", "10", "9"]]).starts_with("washability row 2: another curve starts before the one from row 1"));
        assert!(washability_from_table(&table(&["density#", "ash#"], &[])).unwrap_err().contains("no mass column"));
    }

    /// 100 t cut at 1.3 and 1.4, 100 t cut at 1.4 alone and 50 t of stone. They share 1.4: 70 + 50 t float there at
    /// (40 x 5 + 30 x 10 + 50 x 8) / 120 = 7.5 % ash, 30 + 50 t sink at (30 x 60 + 50 x 50) / 80 = 53.75 %, and the
    /// stone is its own. Of 250 t: 0.48, 0.32 and 0.2; raw ash (900 + 4,300 + 4,000) / 250 = 36.8 %. Within 1e-12.
    #[test]
    fn curves_mix_by_mass_on_the_cuts_they_share() {
        let f = |to: Option<f64>, mass: f64, ash: f64| (to, mass, vec![Some(ash)]);
        let fine = Curve { fractions: vec![f(Some(1.3), 0.4, 5.0), f(Some(1.4), 0.3, 10.0), f(None, 0.3, 60.0)] };
        let coarse = Curve { fractions: vec![f(Some(1.4), 0.5, 8.0), f(None, 0.5, 50.0)] };
        let (got, lost) = mix(&[(100.0, &fine), (100.0, &coarse)], Some((50.0, &[80.0])), 1);
        assert_eq!(lost, 1, "the cut at 1.3");
        assert_eq!(got.iter().map(|f| f.to).collect::<Vec<_>>(), [Some(1.4), None, None]);
        for (f, (mass, ash)) in got.iter().zip([(0.48, 7.5), (0.32, 53.75), (0.2, 80.0)]) {
            assert!((f.mass - mass).abs() < 1e-12 && (f.qualities[0] - ash).abs() < 1e-12, "{f:?}");
        }
        assert!((got.iter().map(|f| f.mass * f.qualities[0]).sum::<f64>() - 36.8).abs() < 1e-12);
        // One curve is itself; stone alone is stone.
        assert_eq!(mix(&[(10.0, &fine)], None, 1).0.len(), 3);
        assert_eq!(mix(&[], Some((5.0, &[80.0])), 1).0, [Fraction { to: None, mass: 1.0, qualities: vec![80.0] }]);
    }
}
