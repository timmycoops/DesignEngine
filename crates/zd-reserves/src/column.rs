//! A block column and what a step can do to it (decision 0070, points 1 to 3 and 6): sort by the stack order, split a
//! unit from its top or bottom, relabel, group runs of units and add a group up by the fields' rules. There is no way to
//! take a unit out: a piece is set aside by saying what it became, so every summed field balances to the column's
//! inputs at every step.
//!
//! Benches (decision 0071, point 8): an input unit may be one bench of its horizon. The sort puts a horizon's benches top
//! down; `join_benches` joins each horizon's benches into one unit, noting each bench's in situ share of its volume, so
//! working sections, loss and dilution see the whole seam; `by_bench` puts any units back on the benches by those shares
//! at a write, as Spry's Import to ROM does.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ColumnError;
use crate::fields::{Fields, Weight};

/// A unit's id, unique in its column.
pub type UnitId = u32;

/// Which block a column is: one case's values of the dataflow's levels above the seam (pit, strip and block by default,
/// decision 0074), top down.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ColumnKey {
    pub case: String,
    pub path: Vec<String>,
}

impl ColumnKey {
    pub fn new(case: &str, path: &[&str]) -> Self {
        ColumnKey { case: case.to_string(), path: path.iter().map(|s| s.to_string()).collect() }
    }

    /// The path in a few words: `Pit/3/B1`.
    pub fn words(&self) -> String {
        self.path.join("/")
    }
}

/// What a column's input unit was made from: the solid (its object id and name) the cuts made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub object: String,
    pub name: String,
}

/// One layer of a unit's labels: in situ, working section or ROM.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Labels {
    pub material: String,
    pub seam: String,
    /// The section's or ROM piece's number in the column, once formed.
    pub id: Option<u32>,
}

impl Labels {
    pub fn new(material: &str, seam: &str) -> Self {
        Self { material: material.to_string(), seam: seam.to_string(), id: None }
    }
}

/// What a piece became, the fourth layer of labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BecameKind {
    /// Coal lost from a section (roof, floor, edge or other), set aside.
    Loss,
    /// Waste or coal taken into a section's ROM (roof, floor, edge, other or a parting).
    Dilution,
    /// A section too thin to mine, or one that couldn't supply its loss, set aside.
    ThinLoss,
    /// A section the ROM ash cut-off rejected, set aside.
    HighAshLoss,
    /// Below the smallest volume worth carrying, set aside.
    SmallVolume,
    /// Coal not worked (outside the working section), carried as waste.
    Discarded,
}

impl BecameKind {
    /// Its name in words, as a formula reads `unit.became` and a step's filter matches it (`high_ash_loss`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Loss => "loss",
            Self::Dilution => "dilution",
            Self::ThinLoss => "thin_loss",
            Self::HighAshLoss => "high_ash_loss",
            Self::SmallVolume => "small_volume",
            Self::Discarded => "discarded",
        }
    }

    /// Whether a piece so labelled is out of the ROM: kept in the column and in its balance, never in the ROM.
    pub fn is_set_aside(self) -> bool {
        matches!(self, Self::Loss | Self::ThinLoss | Self::HighAshLoss | Self::SmallVolume)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Became {
    pub kind: BecameKind,
    /// Which (roof, floor, edge, other, parting), or a discarded coal's type.
    pub detail: String,
}

/// Which bench an input unit is (decision 0071): its label as the cut wrote it (`170`, `below 0`, `above 500`) and the RL
/// that puts it in order, its floor (minus infinity for the ground below the levels).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bench {
    pub label: String,
    pub floor: f64,
}

impl Bench {
    pub fn new(label: &str, floor: f64) -> Self {
        Self { label: label.to_string(), floor }
    }
}

/// One bench of a joined horizon: the input unit it was, its in situ values and its share of the horizon's volume.
#[derive(Clone, Debug, PartialEq)]
pub struct JoinedBench {
    pub bench: Bench,
    /// The input unit it was, an index into the column's origins.
    pub origin: u32,
    /// Its in situ values, as input, for the in situ rows written by bench.
    pub values: Vec<f64>,
    /// Its share of the joined unit's volume; a joined horizon's shares add up to 1.
    pub share: f64,
}

/// A horizon's benches joined into one unit, top down.
#[derive(Clone, Debug, PartialEq)]
pub struct Join {
    pub stack: u32,
    pub in_situ: Labels,
    pub benches: Vec<JoinedBench>,
}

/// A piece of the column: where it sits, its four layers of labels, the input unit it came from and its values.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: UnitId,
    /// The input unit it came from, an index into the column's origins; for a joined unit, its top bench's.
    pub origin: u32,
    /// Its place in the seam model's stack order, top down (decision 0070, point 2).
    pub stack: u32,
    /// The bench it is, for an input unit cut into benches; a joined unit's bench is `None` and its `joined` says.
    pub bench: Option<Bench>,
    /// The join it was made by, an index into the column's joins: its pieces go back on those benches by their shares.
    pub joined: Option<u32>,
    pub in_situ: Labels,
    pub section: Option<Labels>,
    pub rom: Option<Labels>,
    pub became: Option<Became>,
    values: Vec<f64>,
    /// Its words by word field (the Waste allocation plan, decision 2): a process, a method, a zone. A piece split off
    /// keeps them; a join keeps a word its benches agree on, and joins those that differ (`Dragline; Poststrip`).
    pub words: BTreeMap<String, String>,
}

/// Words from several units as one: each word field's words in order, each once, joined by `; `.
pub fn joined_words<'a>(units: impl IntoIterator<Item = &'a BTreeMap<String, String>>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for words in units {
        for (field, word) in words {
            let held = out.entry(field.clone()).or_default();
            if held.is_empty() {
                *held = word.clone();
            } else if !held.split("; ").any(|w| w == word) {
                held.push_str("; ");
                held.push_str(word);
            }
        }
    }
    out
}

impl Unit {
    /// A word field's word, none where it has none.
    pub fn word(&self, field: &str) -> Option<&str> {
        self.words.get(field).map(String::as_str).filter(|w| !w.is_empty())
    }

    /// Sets a word field's word; none, or empty, clears it.
    pub fn set_word(&mut self, field: &str, word: Option<String>) {
        match word.filter(|w| !w.is_empty()) {
            Some(w) => {
                self.words.insert(field.to_string(), w);
            }
            None => {
                self.words.remove(field);
            }
        }
    }

    pub fn value(&self, field: usize) -> f64 {
        self.values[field]
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Sets a field. A summed field changed by hand no longer balances; the steps change only the others.
    pub fn set(&mut self, field: usize, value: f64) {
        self.values[field] = value;
    }

    pub fn is_set_aside(&self) -> bool {
        self.became.as_ref().is_some_and(|b| b.kind.is_set_aside())
    }

    /// Its place among its horizon's benches, top down: a bench's floor, an unbenched unit above any bench.
    fn bench_floor(&self) -> f64 {
        self.bench.as_ref().map_or(f64::INFINITY, |b| b.floor)
    }

    /// Whether it's an input bench as cut, nothing done to it yet, so it can join its neighbours.
    fn is_fresh_bench(&self) -> bool {
        self.bench.is_some() && self.joined.is_none() && self.section.is_none() && self.rom.is_none() && self.became.is_none()
    }
}

/// A working section a piece is sent into (decision 0115): its number in the column, its seam, and whether it's coal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionAt {
    pub id: u32,
    pub seam: String,
    pub coal: bool,
}

impl SectionAt {
    /// The section a unit's working section label names, none where it's in none.
    pub fn of(unit: &Unit) -> Option<SectionAt> {
        let s = unit.section.as_ref()?;
        Some(SectionAt { id: s.id?, seam: s.seam.clone(), coal: s.material == "coal" })
    }

    /// `3 coal B`, as a unit's ROM label reads.
    pub fn words(&self) -> String {
        format!("{} {}{}", self.id, if self.coal { "coal" } else { "waste" }, if self.seam.is_empty() { String::new() } else { format!(" {}", self.seam) })
    }
}

/// Where a move sends a piece (decision 0115, the Steps plan's decision 2): left in the ground (where it is, mined with
/// what it lies in), or what it becomes, one of the engine's fixed list, of a kind the site names in words (`roof`), into a
/// working section where it goes into one: dilution into a coal section, a loss into the section beside it. `final`
/// writes each where it ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    /// What it becomes; none, left in the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub became: Option<Became>,
    /// The section it goes into, for dilution and a loss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<SectionAt>,
}

impl Destination {
    /// The destinations by name, as a step names them: `ground` and what a piece may become.
    pub const NAMES: [&'static str; 7] = ["ground", "loss", "dilution", "thin_loss", "high_ash_loss", "small_volume", "discarded"];

    pub fn ground() -> Self {
        Destination { became: None, into: None }
    }

    /// A destination from its name (one of [`Destination::NAMES`]), its kind in words and the section it goes into,
    /// refused where the name isn't one, where dilution goes into no coal section, or where something other than dilution
    /// or a loss names a section.
    pub fn named(name: &str, kind: &str, into: Option<SectionAt>) -> Result<Self, String> {
        let kind_of = match name {
            "ground" => None,
            "loss" => Some(BecameKind::Loss),
            "dilution" => Some(BecameKind::Dilution),
            "thin_loss" => Some(BecameKind::ThinLoss),
            "high_ash_loss" => Some(BecameKind::HighAshLoss),
            "small_volume" => Some(BecameKind::SmallVolume),
            "discarded" => Some(BecameKind::Discarded),
            other => return Err(format!("{other:?} isn't a destination: it's one of {}", Self::NAMES.join(", "))),
        };
        match (kind_of, &into) {
            (Some(BecameKind::Dilution), Some(s)) if !s.coal => return Err(format!("dilution goes into a coal section, not {}", s.words())),
            (Some(BecameKind::Dilution), None) => return Err("dilution goes into a coal section: name a unit of it with into=".into()),
            (Some(BecameKind::Loss) | Some(BecameKind::Dilution), _) => {}
            (_, Some(_)) => return Err(format!("{name} goes into no section: only dilution and a loss take into=")),
            _ => {}
        }
        if kind_of.is_none() && !kind.is_empty() {
            return Err(format!("ground takes no kind, not {kind:?}"));
        }
        Ok(Destination { became: kind_of.map(|k| Became { kind: k, detail: kind.to_string() }), into })
    }

    /// Where a unit is now, read from its labels: what it became and, for dilution and a loss, the section its ROM label
    /// names. Pieces labelled by the built-in steps read the same as moved ones.
    pub fn of(unit: &Unit) -> Self {
        let into = match &unit.became {
            Some(b) if matches!(b.kind, BecameKind::Loss | BecameKind::Dilution) => unit.rom.as_ref().and_then(|r| Some(SectionAt { id: r.id?, seam: r.seam.clone(), coal: r.material == "coal" })),
            _ => None,
        };
        Destination { became: unit.became.clone(), into }
    }

    /// In words: `ground`, `loss (roof) into 1 waste A`, `thin loss`.
    pub fn words(&self) -> String {
        let Some(b) = &self.became else { return "ground".into() };
        let name = b.kind.word().replace('_', " ");
        let kind = if b.detail.is_empty() { String::new() } else { format!(" ({})", b.detail) };
        let into = self.into.as_ref().map_or(String::new(), |s| format!(" into {}", s.words()));
        format!("{name}{kind}{into}")
    }
}

/// The units at a write put back on their benches, added up a bench (decision 0071, point 8).
#[derive(Clone, Debug, PartialEq)]
pub struct BenchRow {
    /// The bench, `None` for units never benched.
    pub bench: Option<Bench>,
    /// The units with a share in this bench.
    pub units: Vec<UnitId>,
    /// Their shares added up by each field's rule.
    pub values: Vec<f64>,
}

/// How much a split takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Volume(f64),
    Thickness(f64),
    Fraction(f64),
}

/// Which end of a unit a split takes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Top,
    Bottom,
}

/// Where a split's pieces now sit: the piece taken and what's left of the unit, `None` when the piece was all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub piece: usize,
    pub rest: Option<usize>,
}

/// How far past what a unit holds a split may ask, relative, before it's short: rounding, not a shortfall.
const SPLIT_TOLERANCE: f64 = 1e-12;

/// The units of one block column, in stack order.
#[derive(Clone, Debug)]
pub struct Column {
    pub key: ColumnKey,
    fields: Arc<Fields>,
    units: Vec<Unit>,
    origins: Vec<Origin>,
    joins: Vec<Join>,
    next_id: UnitId,
}

impl Column {
    pub fn new(key: ColumnKey, fields: Arc<Fields>) -> Self {
        Self { key, fields, units: Vec::new(), origins: Vec::new(), joins: Vec::new(), next_id: 0 }
    }

    pub fn fields(&self) -> &Fields {
        &self.fields
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn unit_mut(&mut self, at: usize) -> &mut Unit {
        &mut self.units[at]
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn origins(&self) -> &[Origin] {
        &self.origins
    }

    /// The horizons whose benches were joined, each with its benches' in situ values and shares, top down.
    pub fn joins(&self) -> &[Join] {
        &self.joins
    }

    /// Where the unit with this id sits now.
    pub fn position(&self, id: UnitId) -> Option<usize> {
        self.units.iter().position(|u| u.id == id)
    }

    /// Adds an input unit at the foot of the column: one value a field, its volume and thickness not negative.
    pub fn push_input(&mut self, origin: Origin, stack: u32, in_situ: Labels, values: Vec<f64>) -> Result<UnitId, ColumnError> {
        self.push_bench_input(origin, stack, in_situ, None, values)
    }

    /// Adds an input unit that is one bench of its horizon (or `None`, a horizon not benched). A bench needs an RL to
    /// put it in order: its floor, minus infinity for the ground below the levels.
    pub fn push_bench_input(
        &mut self,
        origin: Origin,
        stack: u32,
        in_situ: Labels,
        bench: Option<Bench>,
        values: Vec<f64>,
    ) -> Result<UnitId, ColumnError> {
        if let Some(b) = &bench
            && (b.floor.is_nan() || b.floor == f64::INFINITY)
        {
            return Err(ColumnError::BadBench { unit: origin.name, bench: b.label.clone() });
        }
        if values.len() != self.fields.len() {
            return Err(ColumnError::Values { name: origin.name, expected: self.fields.len(), got: values.len() });
        }
        for field in [self.fields.volume(), self.fields.thickness()] {
            let v = values[field];
            if !(v >= 0.0 && v.is_finite()) {
                let name = self.fields.list()[field].name.clone();
                return Err(ColumnError::BadSize { unit: origin.name, field: name, value: v });
            }
        }
        let id = self.take_id();
        self.origins.push(origin);
        let origin = (self.origins.len() - 1) as u32;
        self.units.push(Unit { id, origin, stack, bench, joined: None, in_situ, section: None, rom: None, became: None, values, words: BTreeMap::new() });
        Ok(id)
    }

    fn take_id(&mut self) -> UnitId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Puts the units in the seam model's stack order, top down, and a horizon's benches top down by their floors, as
    /// Spry sorts by seam, material and bench. Stable: the pieces of one place and bench keep their order.
    pub fn sort(&mut self) {
        self.units.sort_by(|a, b| a.stack.cmp(&b.stack).then_with(|| b.bench_floor().total_cmp(&a.bench_floor())));
    }

    /// Joins each horizon's benches into one unit (decision 0071, point 8, Spry's way): every run of two or more
    /// neighbouring input benches of one stack place and in situ labels, nothing done to them yet, becomes one unit, its
    /// fields added up by their rules, so the summed fields balance as before. The join keeps each bench's in situ values
    /// and its share of the volume (by thickness where the horizon has no volume, equal where it has neither), and a
    /// piece split from the joined unit keeps the join, so a write puts it back on the benches. Sort first. Says how many
    /// horizons were joined.
    pub fn join_benches(&mut self) -> usize {
        let same = |a: &Unit, b: &Unit| a.is_fresh_bench() && b.is_fresh_bench() && a.stack == b.stack && a.in_situ == b.in_situ;
        let runs = self.runs(same);
        let units = std::mem::take(&mut self.units);
        let mut joined = 0;
        for run in runs {
            let parts = &units[run];
            if parts.len() < 2 || !parts[0].is_fresh_bench() {
                self.units.extend(parts.iter().cloned());
                continue;
            }
            let values: Vec<&[f64]> = parts.iter().map(|u| u.values.as_slice()).collect();
            let values = add_up_values(&self.fields, &values);
            let benches = parts
                .iter()
                .zip(shares(&self.fields, parts))
                .map(|(u, share)| JoinedBench {
                    bench: u.bench.clone().expect("a fresh bench"),
                    origin: u.origin,
                    values: u.values.clone(),
                    share,
                })
                .collect();
            let top = &parts[0];
            self.joins.push(Join { stack: top.stack, in_situ: top.in_situ.clone(), benches });
            let id = self.take_id();
            self.units.push(Unit {
                id,
                origin: top.origin,
                stack: top.stack,
                bench: None,
                joined: Some((self.joins.len() - 1) as u32),
                in_situ: top.in_situ.clone(),
                section: None,
                rom: None,
                became: None,
                values,
                words: joined_words(parts.iter().map(|u| &u.words)),
            });
            joined += 1;
        }
        joined
    }

    /// The units at these places put back on their benches and added up a bench, top down (decision 0071, point 8): a
    /// unit of a join shared out by its benches' in situ shares, its summed fields in proportion and every other value as
    /// it is; a bench as input on its own bench; units never benched in a row of their own, last. The rows' summed fields
    /// add up to the units'.
    pub fn by_bench(&self, at: impl IntoIterator<Item = usize>) -> Vec<BenchRow> {
        // A bench, the units with a share in it and their shares' values.
        type Gathered = (Option<Bench>, Vec<UnitId>, Vec<Vec<f64>>);
        let mut rows: Vec<Gathered> = Vec::new();
        let mut put = |bench: Option<&Bench>, id: UnitId, values: Vec<f64>| {
            let at = match rows.iter().position(|(b, _, _)| b.as_ref() == bench) {
                Some(at) => at,
                None => {
                    rows.push((bench.cloned(), Vec::new(), Vec::new()));
                    rows.len() - 1
                }
            };
            if !rows[at].1.contains(&id) {
                rows[at].1.push(id);
            }
            rows[at].2.push(values);
        };
        for i in at {
            let u = &self.units[i];
            match u.joined {
                Some(j) => {
                    for b in &self.joins[j as usize].benches {
                        let values = (0..self.fields.len())
                            .map(|f| if self.fields.is_summed(f) { u.values[f] * b.share } else { u.values[f] })
                            .collect();
                        put(Some(&b.bench), u.id, values);
                    }
                }
                None => put(u.bench.as_ref(), u.id, u.values.clone()),
            }
        }
        // Top down by floor; a bench of the same floor and another label (by top on one rule, bottom on another) by
        // label; units never benched last.
        rows.sort_by(|(a, _, _), (b, _, _)| match (a, b) {
            (Some(a), Some(b)) => b.floor.total_cmp(&a.floor).then_with(|| a.label.cmp(&b.label)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        rows.into_iter()
            .map(|(bench, units, values)| {
                let values: Vec<&[f64]> = values.iter().map(Vec::as_slice).collect();
                BenchRow { bench, units, values: add_up_values(&self.fields, &values) }
            })
            .collect()
    }

    /// Splits a piece off the top or bottom of the unit at `at`. The piece is a new unit with the unit's labels and
    /// origin, placed above the rest when taken from the top and below it when from the bottom; the rest keeps the
    /// unit's id. Summed fields are shared out so the two add up exactly to the unit; every other value is kept. Asking
    /// for more than the unit holds is a shortfall, refused with how much was asked and how much there was.
    pub fn split(&mut self, at: usize, amount: Amount, end: End) -> Result<Split, ColumnError> {
        let (volume, thickness) = (self.fields.volume(), self.fields.thickness());
        let unit = &self.units[at];
        let (asked, had, field) = match amount {
            Amount::Volume(v) => (v, unit.values[volume], volume),
            Amount::Thickness(t) => (t, unit.values[thickness], thickness),
            Amount::Fraction(f) => (f, 1.0, usize::MAX),
        };
        if !(asked > 0.0 && asked.is_finite()) {
            return Err(ColumnError::BadAmount { unit: unit.id, asked });
        }
        if asked > had * (1.0 + SPLIT_TOLERANCE) {
            return Err(ColumnError::ShortOf { unit: unit.id, asked, had });
        }
        if asked >= had {
            return Ok(Split { piece: at, rest: None });
        }
        let fraction = asked / had;
        let mut piece = unit.clone();
        piece.id = self.take_id();
        let rest = &mut self.units[at];
        for i in 0..self.fields.len() {
            if !self.fields.is_summed(i) {
                continue;
            }
            let share = if i == field { asked } else { rest.values[i] * fraction };
            piece.values[i] = share;
            rest.values[i] -= share;
        }
        Ok(match end {
            End::Top => {
                self.units.insert(at, piece);
                Split { piece: at, rest: Some(at + 1) }
            }
            End::Bottom => {
                self.units.insert(at + 1, piece);
                Split { piece: at + 1, rest: Some(at) }
            }
        })
    }

    /// Labels the unit at `at` as what it became. A piece set aside stays in the column and in its balance.
    pub fn label_became(&mut self, at: usize, became: Became) {
        self.units[at].became = Some(became);
    }

    /// Sends the unit at `at` where `to` says (decision 0115), by the labels `final` reads: what it became, and the ROM
    /// section it goes into (none where it goes into none, so nothing left from an earlier send takes it into a section).
    /// Its working section and in situ labels stay: they say where it lay.
    pub fn send(&mut self, at: usize, to: &Destination) {
        let u = &mut self.units[at];
        u.became = to.became.clone();
        u.rom = to.into.as_ref().map(|s| Labels { material: if s.coal { "coal".into() } else { "waste".into() }, seam: s.seam.clone(), id: Some(s.id) });
    }

    /// The runs of neighbouring units `same` holds between, top down, covering the column.
    pub fn runs(&self, same: impl Fn(&Unit, &Unit) -> bool) -> Vec<Range<usize>> {
        let mut runs = Vec::new();
        let mut start = 0;
        for i in 1..=self.units.len() {
            if i == self.units.len() || !same(&self.units[i - 1], &self.units[i]) {
                if i > start {
                    runs.push(start..i);
                }
                start = i;
            }
        }
        runs
    }

    /// The units at these places added up by each field's rule.
    pub fn add_up(&self, at: impl IntoIterator<Item = usize>) -> Vec<f64> {
        let values: Vec<&[f64]> = at.into_iter().map(|i| self.units[i].values.as_slice()).collect();
        add_up_values(&self.fields, &values)
    }

    /// Every unit, set aside or not, added up: its summed fields are the inputs' at every step.
    pub fn balance(&self) -> Vec<f64> {
        self.add_up(0..self.units.len())
    }
}

/// Each bench's share of its joined horizon: by volume; by thickness where the horizon has no volume; equal where it has
/// neither. The shares add up to 1.
fn shares(fields: &Fields, benches: &[Unit]) -> Vec<f64> {
    for field in [fields.volume(), fields.thickness()] {
        let total: f64 = benches.iter().map(|u| u.values[field]).sum();
        if total > 0.0 {
            return benches.iter().map(|u| u.values[field] / total).collect();
        }
    }
    vec![1.0 / benches.len() as f64; benches.len()]
}

/// Values added up by each field's rule. A sum adds; a volume or mass average weighs by volume or volume × density,
/// leaving out values of no weight; the largest and smallest are of all. Nothing missing is hidden: a missing value
/// (NaN) among values that weigh gives a missing answer. No values, or no weight, gives NaN for an average.
pub fn add_up_values(fields: &Fields, units: &[&[f64]]) -> Vec<f64> {
    let volume = fields.volume();
    (0..fields.len())
        .map(|i| match fields.weight(i) {
            Weight::Sum => units.iter().map(|u| u[i]).sum(),
            Weight::Volume => weighted(units, i, |u| u[volume]),
            Weight::Mass(d) => weighted(units, i, |u| u[volume] * u[d]),
            Weight::Max => extreme(units, i, f64::max),
            Weight::Min => extreme(units, i, f64::min),
        })
        .collect()
}

fn weighted(units: &[&[f64]], i: usize, weight: impl Fn(&[f64]) -> f64) -> f64 {
    let (mut sum, mut total) = (0.0, 0.0);
    for u in units {
        let w = weight(u);
        if w != 0.0 {
            sum += w * u[i];
            total += w;
        }
    }
    if total == 0.0 { f64::NAN } else { sum / total }
}

fn extreme(units: &[&[f64]], i: usize, pick: fn(f64, f64) -> f64) -> f64 {
    let mut values = units.iter().map(|u| u[i]);
    let Some(first) = values.next() else { return f64::NAN };
    values.fold(first, |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { pick(a, b) })
}
