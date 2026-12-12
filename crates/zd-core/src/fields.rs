//! The fields a column's units carry, each declared once with how it adds up (decision 0070, point 4). They are part
//! of what a dataflow is, so they are kept here; the column engine in `zd-reserves` works on them.

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Why a set of fields doesn't hold together, or has no field of a name, said in full.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldsError {
    DuplicateField(String),
    UnknownField(String),
    /// The fields need exactly one of this kind.
    NeedsOne { kind: String, found: usize },
    /// The volume or thickness must add up by sum.
    NotSummed(String),
    /// A mass average names a density that isn't a field, or is itself a mass average.
    NoDensity { field: String, density: String },
    /// A field adding up as a ratio, which only a results table's summary does.
    RatioField(String),
}

impl fmt::Display for FieldsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateField(name) => write!(f, "the field {name} is declared twice"),
            Self::UnknownField(name) => write!(f, "there's no field {name}"),
            Self::NeedsOne { kind, found } => write!(f, "the fields need exactly one {kind} field; there are {found}"),
            Self::NotSummed(name) => write!(f, "{name} must add up by sum"),
            Self::NoDensity { field, density } => {
                write!(f, "{field} is averaged by mass with {density}, which isn't a field or is itself averaged by mass")
            }
            Self::RatioField(name) => write!(f, "{name} adds up as a ratio, which only a reserves table's summary does: give it sum, volume, mass, max or min"),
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

/// How a field adds up over a group of units, and so whether a split shares it out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "by")]
pub enum AddUp {
    /// Added; a split shares it out by the piece's fraction (volume, thickness, tonnes).
    Sum,
    /// Averaged by volume (density on its basis).
    Volume,
    /// Averaged by mass, volume × the named density field (raw qualities by tonnes).
    Mass { density: String },
    /// The largest (a threshold: the strictest of a group's plies).
    Max,
    /// The smallest (the ash cut-off).
    Min,
    /// A ratio of sums (decision 0086): the column `of` added up over the column `per`, both beside it in its folder, so
    /// a strip ratio or a yield adds up right over any group. For a results table's summary only; never a field's.
    Ratio { of: String, per: String },
}

/// One field: its name, what it is and how it adds up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub kind: FieldKind,
    pub add_up: AddUp,
}

impl Field {
    pub fn new(name: &str, kind: FieldKind, add_up: AddUp) -> Self {
        Self { name: name.to_string(), kind, add_up }
    }
}

/// How a field adds up, its density resolved to a place.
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
                [i] if list[i].add_up == AddUp::Sum => Ok(i),
                [i] => Err(FieldsError::NotSummed(list[i].name.clone())),
                _ => Err(FieldsError::NeedsOne { kind: word.to_string(), found: found.len() }),
            }
        };
        let volume = only(FieldKind::Volume, "volume")?;
        let thickness = only(FieldKind::Thickness, "thickness")?;
        let weights = list
            .iter()
            .map(|f| match &f.add_up {
                AddUp::Sum => Ok(Weight::Sum),
                AddUp::Volume => Ok(Weight::Volume),
                AddUp::Max => Ok(Weight::Max),
                AddUp::Min => Ok(Weight::Min),
                AddUp::Mass { density } => match index.get(density) {
                    Some(&d) if !matches!(list[d].add_up, AddUp::Mass { .. }) => Ok(Weight::Mass(d)),
                    _ => Err(FieldsError::NoDensity { field: f.name.clone(), density: density.clone() }),
                },
                AddUp::Ratio { .. } => Err(FieldsError::RatioField(f.name.clone())),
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
