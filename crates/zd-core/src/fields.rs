//! The fields a column's units carry, each declared once with how it adds up (decision 0070, point 4). They are part
//! of what a dataflow is, so they are kept here; the column engine in `zd-reserves` works on them.

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::table_model::{BlockTotal, FieldRule, SameTotal};

/// Why a set of fields doesn't hold together, or has no field of a name, said in full.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldsError {
    DuplicateField(String),
    UnknownField(String),
    /// The fields need exactly one of this kind.
    NeedsOne { kind: String, found: usize },
    /// The volume must add up, and the thickness add up or be stacked down a block.
    NotSummed(String),
    /// A field weighted by tonnes names a density that isn't a field, or is itself weighted by tonnes.
    NoDensity { field: String, density: String },
    /// A field weighted by something other than the volume field.
    NotByVolume { field: String, weight: String, volume: String },
    /// A rule a column of units can't work (a ratio, worked out again, approximate, same with no largest or smallest).
    NotForUnits { field: String, rule: String },
}

impl fmt::Display for FieldsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateField(name) => write!(f, "the field {name} is declared twice"),
            Self::UnknownField(name) => write!(f, "there's no field {name}"),
            Self::NeedsOne { kind, found } => write!(f, "the fields need exactly one {kind} field; there are {found}"),
            Self::NotSummed(name) => write!(f, "{name} must add up (a thickness may be stacked down a block)"),
            Self::NoDensity { field, density } => {
                write!(f, "{field} is weighted by tonnes with {density}, which isn't a field or is itself weighted by tonnes")
            }
            Self::NotByVolume { field, weight, volume } => write!(f, "{field} is weighted by {weight}; a dataflow's field is weighted by its volume, {volume}, or by {volume} × a density"),
            Self::NotForUnits { field, rule } => write!(
                f,
                "{field} is {rule}, which a column of units can't work: give it adds up, weighted by the volume or by the volume × a density, same with the largest or the smallest shown, or a by-block rule"
            ),
        }
    }
}

impl std::error::Error for FieldsError {}

/// What a field holds. The engine needs only the volume and the thickness; the rest say what a step may do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// The unit's volume (m³), the volume of record. Exactly one, adding up by sum.
    Volume,
    /// The unit's true thickness (m). Exactly one, adding up by sum down the column.
    Thickness,
    Area,
    /// A block's length in plan (m), as the interrogation measured it: what edge loss and dilution run along.
    Length,
    Density,
    Quality,
    /// A moisture (%): air dried, in situ or ROM, each averaged by the tonnes on its own basis.
    Moisture,
    MoistureFactor,
    /// A setting copied onto the units (a threshold, the ash cut-off), so a group's rule is its parts' aggregate.
    Setting,
    Other,
}

/// One field: its name, what it is and its rule, the one its column in a table shows (decision 0129, workstream 2).
/// A column of units works a rule so: adds up, added, and a split shares it out by the piece's fraction; weighted by
/// the volume field, averaged by volume; by the volume × a density field, averaged by tonnes; the same for all of it,
/// the largest or the smallest; a block's own measure, added where it's stacked down a block and the largest otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub kind: FieldKind,
    pub rule: FieldRule,
}

impl Field {
    pub fn new(name: &str, kind: FieldKind, rule: FieldRule) -> Self {
        Self { name: name.to_string(), kind, rule }
    }
}

/// How a field adds up over a group of units, its rule worked out once and its density resolved to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Sum,
    Volume,
    Mass(usize),
    Max,
    Min,
}

/// The fields of a dataflow, in order, checked once: names unique, one volume and one thickness both summed, every
/// density a mass average names a field of its own that isn't itself averaged by mass.
#[derive(Clone, Debug)]
pub struct Fields {
    list: Vec<Field>,
    index: HashMap<String, usize>,
    weights: Vec<Weight>,
    volume: usize,
    thickness: usize,
}

impl Fields {
    pub fn new(list: Vec<Field>) -> Result<Self, FieldsError> {
        let mut index = HashMap::new();
        for (i, f) in list.iter().enumerate() {
            if index.insert(f.name.clone(), i).is_some() {
                return Err(FieldsError::DuplicateField(f.name.clone()));
            }
        }
        let only = |kind: FieldKind, word: &str| -> Result<usize, FieldsError> {
            let found: Vec<usize> = (0..list.len()).filter(|&i| list[i].kind == kind).collect();
            match found[..] {
                [i] if list[i].rule == FieldRule::AddsUp || (kind == FieldKind::Thickness && list[i].rule == FieldRule::ByBlock(BlockTotal::Stacked)) => Ok(i),
                [i] => Err(FieldsError::NotSummed(list[i].name.clone())),
                _ => Err(FieldsError::NeedsOne { kind: word.to_string(), found: found.len() }),
            }
        };
        let volume = only(FieldKind::Volume, "volume")?;
        let thickness = only(FieldKind::Thickness, "thickness")?;
        let by_tonnes = |f: &Field| matches!(&f.rule, FieldRule::WeightedBy(w) if w.times.is_some());
        let weights = list
            .iter()
            .map(|f| match &f.rule {
                FieldRule::AddsUp | FieldRule::ByBlock(BlockTotal::Stacked) => Ok(Weight::Sum),
                FieldRule::Same(SameTotal::Largest) | FieldRule::ByBlock(_) => Ok(Weight::Max),
                FieldRule::Same(SameTotal::Smallest) => Ok(Weight::Min),
                FieldRule::WeightedBy(w) if w.field != list[volume].name => {
                    Err(FieldsError::NotByVolume { field: f.name.clone(), weight: w.field.clone(), volume: list[volume].name.clone() })
                }
                FieldRule::WeightedBy(w) => match &w.times {
                    None => Ok(Weight::Volume),
                    Some(density) => match index.get(density) {
                        Some(&d) if !by_tonnes(&list[d]) => Ok(Weight::Mass(d)),
                        _ => Err(FieldsError::NoDensity { field: f.name.clone(), density: density.clone() }),
                    },
                },
                rule @ (FieldRule::Same(_) | FieldRule::Ratio { .. } | FieldRule::FromInputs | FieldRule::Approximate(_)) => {
                    Err(FieldsError::NotForUnits { field: f.name.clone(), rule: rule.words() })
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { list, index, weights, volume, thickness })
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn list(&self) -> &[Field] {
        &self.list
    }

    /// A field's place, by name.
    pub fn at(&self, name: &str) -> Result<usize, FieldsError> {
        self.index.get(name).copied().ok_or_else(|| FieldsError::UnknownField(name.to_string()))
    }

    pub fn volume(&self) -> usize {
        self.volume
    }

    pub fn thickness(&self) -> usize {
        self.thickness
    }

    /// How the field at `i` adds up over a group.
    pub fn weight(&self, i: usize) -> Weight {
        self.weights[i]
    }

    /// Whether a split shares the field out by the piece's fraction.
    pub fn is_summed(&self, i: usize) -> bool {
        self.weights[i] == Weight::Sum
    }
}
