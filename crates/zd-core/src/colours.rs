//! What solids are coloured by, the legends and the saved looks (decision 0140). Display state, as a look is: saved with
//! the project, never a revision, never undone, and nothing a command works out depends on it.
//!
//! A layer's solids are coloured by a field: something on the solid, a field of a table, a result of a scenario's last
//! run. A legend belongs to the field, one for the whole project, so ash is the same colours wherever it's read from.
//! Reading the values is `zd-commands`' `solid_values`; here is what's asked for and how a value finds its colour.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{LayerId, ObjectId};

/// A colour as sRGB bytes.
pub type Rgb = [u8; 3];

/// Where a colouring reads each solid's value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum ColourBy {
    /// On the solid: its attribute of this name, case aside, or else its measure (`volume`, `rl_min`, `rl_max`).
    Solid { name: String },
    /// A table's column, a level, a field or a calculated one, on the row the solid is on. With `block`, the field added
    /// up by its own rule over the block the solid is in.
    Field {
        table: ObjectId,
        column: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        block: bool,
    },
    /// A result of a scenario's last run. `level` is the dump's or the pit's level that [`RunField::WentTo`] and
    /// [`RunField::CameFrom`] read; blank, the whole place.
    Run {
        schedule: ObjectId,
        what: RunField,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        level: String,
        /// When [`RunField::RatioLeft`] is read: a day, `2027-03-31`, is its end, or a time on it, `2027-03-31 14:30`;
        /// blank, before anything is dug.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        date: String,
    },
    /// The group a scenario's grouping puts the solid's row in (Area).
    Grouping { schedule: ObjectId, name: String },
}

/// What a scenario's last run says of a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunField {
    /// The unit that worked it longest.
    Digger,
    /// The trucks it was loaded into.
    TruckFleet,
    DateDug,
    DateStarted,
    /// The month, quarter or year it was finished in, the finest the scenario is reported by that can be told apart.
    Period,
    Process,
    /// Dug, Part dug, Not dug or Nowhere to tip; a dump's Full, Part full or Empty.
    State,
    /// The dump its waste went to, and on a dump solid its own place.
    WentTo,
    /// Where a dump solid's waste came from, and on a pit solid its own place.
    CameFrom,
    Rate,
    /// Its rate as a share of the one its unit works that process at most.
    RateShare,
    CycleTime,
    /// Whether its cycle time was typed or worked out from the roads.
    CycleFrom,
    TrucksWanted,
    TruckWait,
    TipWait,
    /// What moving it cost, a BCM of its waste.
    CostBcm,
    /// What moving it cost, a tonne of its coal.
    CostTonne,
    /// Its block's waste not yet dug at a date over its coal not yet dug.
    RatioLeft,
}

/// What a solid holds, by its `material`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Coal,
    Waste,
}

/// One line of what's coloured by what. The one nearest a solid counts: the deepest layer named over it, then the one that
/// names its material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourRule {
    /// The layer, and those under it by name (`Pit` over `Pit\Strips`); none, every solid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<LayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// None, its layer's own colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ColourBy>,
}

/// How a field's values are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadAs {
    Words,
    Numbers,
}

/// How long each of a date's bands is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateStep {
    Month,
    Quarter,
    HalfYear,
    Year,
}

impl DateStep {
    pub const ALL: [DateStep; 4] = [DateStep::Month, DateStep::Quarter, DateStep::HalfYear, DateStep::Year];

    pub fn months(self) -> u32 {
        match self {
            DateStep::Month => 1,
            DateStep::Quarter => 3,
            DateStep::HalfYear => 6,
            DateStep::Year => 12,
        }
    }
}

/// The colours numbers and dates run over, low to high.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourRamp {
    /// ColorBrewer's Spectral (Brewer, Apache 2.0), reversed: purple and blue low, red high.
    #[default]
    Spectral,
    /// Crameri's batlow: its lightness rises evenly, so it reads without its hues.
    Batlow,
    /// Google's turbo (Mikhailov, Apache 2.0): the blue to red rainbow, smoothed.
    Turbo,
    /// Tints of a topographic map.
    Terrain,
}

/// Evenly spaced stops, low first: the app's own (`rlPalettes.ts`), so an RL and a field are on the same colours.
const SPECTRAL: [Rgb; 11] = [[94, 79, 162], [50, 136, 189], [102, 194, 165], [171, 221, 164], [230, 245, 152], [255, 255, 191], [254, 224, 139], [253, 174, 97], [244, 109, 67], [213, 62, 79], [158, 1, 66]];
const BATLOW: [Rgb; 9] = [[16, 63, 96], [28, 90, 98], [60, 109, 86], [104, 123, 62], [157, 137, 43], [210, 147, 67], [248, 161, 123], [253, 183, 188], [250, 204, 250]];
const TURBO: [Rgb; 13] = [[73, 61, 171], [66, 112, 242], [45, 162, 243], [37, 205, 208], [54, 237, 160], [95, 252, 115], [150, 250, 80], [206, 231, 56], [248, 196, 42], [255, 149, 32], [247, 97, 24], [206, 49, 13], [160, 17, 1]];
const TERRAIN: [Rgb; 9] = [[38, 115, 77], [92, 150, 80], [158, 186, 98], [222, 214, 140], [214, 172, 104], [178, 124, 74], [140, 98, 76], [178, 160, 150], [245, 242, 238]];

impl ColourRamp {
    /// The colour `t` of the way along it, 0 to 1.
    pub fn at(self, t: f64) -> Rgb {
        let stops: &[Rgb] = match self {
            ColourRamp::Spectral => &SPECTRAL,
            ColourRamp::Batlow => &BATLOW,
            ColourRamp::Turbo => &TURBO,
            ColourRamp::Terrain => &TERRAIN,
        };
        let x = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
        let i = (x as usize).min(stops.len() - 2);
        mix(stops[i], stops[i + 1], x - i as f64)
    }

    /// The colour of band `k` of `n`, its ends the ramp's own.
    pub fn band(self, k: usize, n: usize, reversed: bool) -> Rgb {
        let t = if n > 1 { k as f64 / (n - 1) as f64 } else { 0.5 };
        self.at(if reversed { 1.0 - t } else { t })
    }
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|k| (f64::from(a[k]) + (f64::from(b[k]) - f64::from(a[k])) * t).round() as u8)
}

/// The colours words take, in this order: each is told from the next with any of the common colour blindnesses.
const WORD_COLOURS: [Rgb; 8] = [[0x25, 0x7d, 0xe0], [0xf4, 0x72, 0x30], [0x00, 0xb8, 0x94], [0xf2, 0xa6, 0x00], [0xee, 0x7f, 0xac], [0x00, 0x8a, 0x17], [0x6a, 0x4c, 0xe2], [0xec, 0x46, 0x47]];

/// How many colours words have before they start again: the eight, then lighter, then darker.
pub const MOST_WORD_COLOURS: usize = 3 * WORD_COLOURS.len();

/// The colour of the `k`th word.
pub fn word_colour(k: usize) -> Rgb {
    let base = WORD_COLOURS[k % WORD_COLOURS.len()];
    match (k / WORD_COLOURS.len()) % 3 {
        0 => base,
        1 => mix(base, [255, 255, 255], 0.5),
        _ => mix(base, [0, 0, 0], 0.4),
    }
}

/// What a solid with no value is painted, unless its legend says otherwise.
pub const NO_VALUE: Rgb = [0xc9, 0xcd, 0xd2];

/// A field's legend: only what a planner chose, and the colour each word was first given, so a word met later never
/// changes one that's there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldLegend {
    /// The field, the last part of a column's name (`ash` of `ROM\Coal\ash`), read case aside.
    pub field: String,
    /// Whether its values are read as words or numbers; none, as they come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_as: Option<ReadAs>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, Rgb>,
    /// The numbers its bands are cut at, low to high. None typed, round ones over the values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<f64>,
    /// A band's own colour, by its place from the lowest (0, under the first cut-off).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bands: BTreeMap<u32, Rgb>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ramp: ColourRamp,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
    /// How long a date's bands are; none, the shortest that gives 24 or fewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dates: Option<DateStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_value: Option<Rgb>,
}

fn is_default<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

/// The most cut-offs a legend takes.
pub const MOST_CUTS: usize = 100;

impl FieldLegend {
    pub fn new(field: &str) -> FieldLegend {
        FieldLegend { field: field.trim().to_string(), ..FieldLegend::default() }
    }

    /// The legend set right: its cut-offs in order, each once. Refused where it has no field, a cut-off that isn't a
    /// number, or a colour for a band it hasn't got.
    fn checked(mut self) -> Result<FieldLegend, String> {
        self.field = self.field.trim().to_string();
        if self.field.is_empty() {
            return Err("a legend has no field".into());
        }
        if self.cuts.iter().any(|c| !c.is_finite()) {
            return Err(format!("a cut-off of {} isn't a number", self.field));
        }
        self.cuts.sort_by(f64::total_cmp);
        self.cuts.dedup();
        if self.cuts.len() > MOST_CUTS {
            return Err(format!("{} has {} cut-offs: {MOST_CUTS} is the most", self.field, self.cuts.len()));
        }
        if let Some((band, _)) = self.bands.last_key_value().filter(|(k, _)| self.cuts.is_empty() || **k as usize > self.cuts.len()) {
            return Err(if self.cuts.is_empty() { format!("type {}'s cut-offs before giving a band its own colour", self.field) } else { format!("{} has {} bands, so none is band {}", self.field, self.cuts.len() + 1, band + 1) });
        }
        self.words = std::mem::take(&mut self.words).into_iter().map(|(w, c)| (w.trim().to_string(), c)).filter(|(w, _)| !w.is_empty()).collect();
        Ok(self)
    }

    /// A word's colour, case aside, where it has one.
    pub fn word(&self, word: &str) -> Option<Rgb> {
        self.words.get(word).copied().or_else(|| self.words.iter().find(|(w, _)| w.eq_ignore_ascii_case(word)).map(|(_, c)| *c))
    }
}

/// About this many bands at most over a field's values where no cut-offs are typed.
const MOST_ROUND_BANDS: f64 = 12.0;

/// Round cut-offs over a field's values: steps of 1, 2 or 5 times a power of ten, 12 or fewer. None where they're all one.
pub fn round_cuts(low: f64, high: f64) -> Vec<f64> {
    let span = high - low;
    if !(span.is_finite() && span > 0.0) {
        return Vec::new();
    }
    let mut power = (span / MOST_ROUND_BANDS).log10().floor() as i32;
    let step = loop {
        if let Some(s) = [1.0, 2.0, 5.0].into_iter().find(|s| span / scaled(*s, power) <= MOST_ROUND_BANDS) {
            break (s, power);
        }
        power += 1;
    };
    let each = scaled(step.0, step.1);
    // By whole steps from zero, so a cut-off is 0.3 and not 0.30000000000000004. One the lowest value is on cuts nothing off.
    let first = (low / each + 1e-6).floor() + 1.0;
    let last = (high / each + 1e-6).floor();
    (0..).map(|k| first + f64::from(k)).take_while(|n| *n <= last).map(|n| scaled(n * step.0, step.1)).collect()
}

fn scaled(x: f64, power: i32) -> f64 {
    if power < 0 { x / 10f64.powi(-power) } else { x * 10f64.powi(power) }
}

/// The band a value is in, from the lowest (0, under the first cut-off). One on a cut-off is in the band above it, and so is
/// one a billionth part under, since an average worked out from tonnes comes back a hair off the number it is.
pub fn band_of(value: f64, cuts: &[f64]) -> usize {
    cuts.partition_point(|c| value >= c - c.abs() * 1e-9)
}

/// A legend's row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowKey {
    /// A word, or a date's band by its name (`2027 Q1`).
    Word(String),
    /// The band from this cut-off up to the next.
    From(f64),
    /// The band under the first cut-off.
    Under,
    NoValue,
}

impl RowKey {
    pub fn is(&self, other: &RowKey) -> bool {
        match (self, other) {
            (RowKey::Word(a), RowKey::Word(b)) => a.eq_ignore_ascii_case(b),
            _ => self == other,
        }
    }
}

/// A legend's row hidden: its solids aren't drawn, snapped to or cut by a section. A blank field is the solids left in
/// their layer's colour, whose rows are the words Coal, Waste and Other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HiddenRow {
    #[serde(default)]
    pub field: String,
    pub row: RowKey,
}

/// A look saved by name: what each layer is coloured by, and the rows hidden. The legends are the project's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColourLook {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<ColourRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<HiddenRow>,
}

/// Everything a project keeps of its solids' colours. Nothing kept, every solid is its layer's colour.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Colours {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<ColourRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<HiddenRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legends: Vec<FieldLegend>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<ColourLook>,
}

impl Colours {
    pub fn is_empty(&self) -> bool {
        *self == Colours::default()
    }

    pub fn legend(&self, field: &str) -> Option<&FieldLegend> {
        self.legends.iter().find(|l| l.field.eq_ignore_ascii_case(field.trim()))
    }

    /// Whether a row is hidden.
    pub fn is_hidden(&self, field: &str, row: &RowKey) -> bool {
        self.hidden.iter().any(|h| h.field.eq_ignore_ascii_case(field) && h.row.is(row))
    }

    /// Sets a field's legend, in place of its last.
    pub(crate) fn set_legend(&mut self, legend: FieldLegend) -> Result<bool, String> {
        let legend = legend.checked()?;
        match self.legends.iter_mut().find(|l| l.field.eq_ignore_ascii_case(&legend.field)) {
            Some(l) if *l == legend => return Ok(false),
            Some(l) => *l = legend,
            None => self.legends.push(legend),
        }
        Ok(true)
    }

    pub(crate) fn set_looks(&mut self, looks: Vec<ColourLook>, live: &dyn Fn(LayerId) -> bool) -> Result<bool, String> {
        let mut out: Vec<ColourLook> = Vec::with_capacity(looks.len());
        for look in looks {
            let name = look.name.trim().to_string();
            if name.is_empty() {
                return Err("a look has no name".into());
            }
            if out.iter().any(|l| l.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("two looks are named {name}"));
            }
            check_rules(&look.rules, live)?;
            out.push(ColourLook { name, ..look });
        }
        let changed = self.looks != out;
        self.looks = out;
        Ok(changed)
    }

    /// As it's saved: what reads a layer, a table or a scenario since deleted left out.
    pub fn of_the_live(&self, layer: &dyn Fn(LayerId) -> bool, object: &dyn Fn(ObjectId) -> bool) -> Colours {
        let kept = |rules: &[ColourRule]| {
            rules
                .iter()
                .filter(|r| r.on.is_none_or(layer))
                .filter(|r| match &r.by {
                    Some(ColourBy::Field { table: id, .. } | ColourBy::Run { schedule: id, .. } | ColourBy::Grouping { schedule: id, .. }) => object(*id),
                    Some(ColourBy::Solid { .. }) | None => true,
                })
                .cloned()
                .collect()
        };
        Colours { rules: kept(&self.rules), hidden: self.hidden.clone(), legends: self.legends.clone(), looks: self.looks.iter().map(|l| ColourLook { rules: kept(&l.rules), ..l.clone() }).collect() }
    }
}

/// Refuses rules that name a layer that isn't there, colour by nothing named, or say two things of the same solids.
pub(crate) fn check_rules(rules: &[ColourRule], live: &dyn Fn(LayerId) -> bool) -> Result<(), String> {
    for (k, r) in rules.iter().enumerate() {
        if r.on.is_some_and(|l| !live(l)) {
            return Err("a layer to colour isn't in the project".into());
        }
        if rules[..k].iter().any(|x| (x.on, x.material) == (r.on, r.material)) {
            return Err("a layer is coloured by two things at once: give it one, or its coal one and its waste another".into());
        }
        let unnamed = match &r.by {
            Some(ColourBy::Solid { name } | ColourBy::Grouping { name, .. }) => name.trim().is_empty(),
            Some(ColourBy::Field { column, .. }) => column.trim().is_empty(),
            Some(ColourBy::Run { .. }) | None => false,
        };
        if unnamed {
            return Err("pick what to colour by".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_cut_offs_run_over_the_values_and_no_further() {
        assert_eq!(round_cuts(9.0, 13.0), [9.5, 10.0, 10.5, 11.0, 11.5, 12.0, 12.5, 13.0]);
        assert_eq!(round_cuts(0.0, 100.0), [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0]);
        assert_eq!(round_cuts(0.05, 0.42), [0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4], "each the number a planner would type");
        assert_eq!(round_cuts(-3.0, 3.0), [-2.5, -2.0, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0]);
        assert!(round_cuts(7.0, 7.0).is_empty() && round_cuts(f64::INFINITY, f64::NEG_INFINITY).is_empty());
        for (low, high) in [(1.3e-7, 9.2e-6), (12_345.0, 98_765_432.0), (199.0, 201.0)] {
            let cuts = round_cuts(low, high);
            assert!((3..=12).contains(&cuts.len()) && cuts.iter().all(|c| *c > low && *c <= high), "{low} to {high}: {cuts:?}");
        }
    }

    #[test]
    fn a_value_on_a_cut_off_is_in_the_band_above() {
        let cuts = [10.0, 12.0];
        assert_eq!([9.99, 10.0, 11.99, 12.0, 40.0].map(|v| band_of(v, &cuts)), [0, 1, 1, 2, 2]);
        // An ash of 10 averaged by tonnes, as arithmetic leaves it.
        let averaged = (0.1 * 3.0 + 0.7) * 10.0 - 4e-15;
        assert!(averaged < 10.0 && band_of(averaged, &cuts) == 1);
        assert_eq!(band_of(9.9999, &cuts), 0, "a value that is under stays under");
        assert_eq!([-0.1, 0.0].map(|v| band_of(v, &[0.0])), [0, 1]);
    }

    #[test]
    fn every_word_colour_is_its_own_before_they_start_again() {
        let all: std::collections::HashSet<Rgb> = (0..MOST_WORD_COLOURS).map(word_colour).collect();
        assert_eq!(all.len(), MOST_WORD_COLOURS);
        assert_eq!(word_colour(MOST_WORD_COLOURS), word_colour(0));
        assert_eq!((ColourRamp::Spectral.band(0, 3, false), ColourRamp::Spectral.band(2, 3, false), ColourRamp::Spectral.band(0, 3, true)), ([94, 79, 162], [158, 1, 66], [158, 1, 66]));
    }

    #[test]
    fn a_legend_is_put_right_or_refused() {
        let mut c = Colours::default();
        assert!(c.set_legend(FieldLegend { cuts: vec![12.0, 10.0, 12.0], ..FieldLegend::new(" ash ") }).unwrap());
        assert_eq!((c.legends[0].field.as_str(), c.legends[0].cuts.as_slice()), ("ash", &[10.0, 12.0][..]));
        assert!(!c.set_legend(FieldLegend { cuts: vec![10.0, 12.0], ..FieldLegend::new("ash") }).unwrap(), "the same again changes nothing");
        assert!(c.set_legend(FieldLegend { cuts: vec![11.0], ..FieldLegend::new("ASH") }).unwrap() && c.legends.len() == 1, "one a field, case aside");
        assert!(c.set_legend(FieldLegend::new("  ")).unwrap_err().contains("no field"));
        assert!(c.set_legend(FieldLegend { cuts: vec![f64::NAN], ..FieldLegend::new("ash") }).unwrap_err().contains("isn't a number"));
        assert!(c.set_legend(FieldLegend { bands: [(0, [1, 2, 3])].into(), ..FieldLegend::new("ash") }).unwrap_err().contains("type ash's cut-offs"));
        assert!(c.set_legend(FieldLegend { cuts: vec![10.0], bands: [(2, [1, 2, 3])].into(), ..FieldLegend::new("ash") }).unwrap_err().contains("2 bands, so none is band 3"));
        assert_eq!(c.legends[0].cuts, [11.0], "a refusal leaves it as it was");
    }
}
