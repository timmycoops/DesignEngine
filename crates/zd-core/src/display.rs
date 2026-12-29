//! How objects look in the viewport: colour by RL or the layer's colour, and how see-through they are
//! (decision 0043). Display state, as hiding is: saved with the project, never a revision, never undone,
//! and nothing a command works out depends on it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Colours, LayerId, ObjectId};

/// How a surface, grid or seam horizon is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colouring {
    /// In bands by RL, at the contour interval.
    #[default]
    ByRl,
    /// One colour, the layer's.
    Layer,
}

/// How one object looks. The default, colour by RL and solid, isn't stored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Look {
    #[serde(default)]
    pub colouring: Colouring,
    /// 1 is solid, 0 is not seen at all.
    #[serde(default = "solid")]
    pub opacity: f64,
}

impl Default for Look {
    fn default() -> Self {
        Look { colouring: Colouring::ByRl, opacity: 1.0 }
    }
}

fn solid() -> f64 {
    1.0
}

/// The bands of colour by RL, for every object coloured that way. By default, an interval picked from the RLs,
/// no contour lines, and each object over its own RLs.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Contours {
    /// Metres between band edges; `None` picks a round interval from the RL range.
    #[serde(default)]
    pub interval: Option<f64>,
    /// Thin lines at the band edges, off unless turned on (Tim, 2026-11-09: bands alone read cleaner). Saved
    /// as `edge_lines`: a project saved while lines were on by default wrote `lines: true` whether anyone chose
    /// them or not, so that key is passed over and such a project opens with them off.
    #[serde(default)]
    pub edge_lines: bool,
    /// One colour range across everything on show, so an RL is one colour on every surface. Off, each
    /// object takes the whole ramp over its own RLs.
    #[serde(default)]
    pub shared: bool,
}

impl Contours {
    /// Whether these can be drawn: an interval, if set, is a positive number of metres.
    pub fn is_valid(&self) -> bool {
        self.interval.is_none_or(|i| i.is_finite() && i > 0.0)
    }
}

/// Every object's and layer's look, as saved. Only what differs from the default is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Display {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<ObjectId, Look>,
    /// A layer's opacity, which multiplies its objects'. A layer's solids draw as one mesh, so for them
    /// it's the only opacity there is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<LayerId, f64>,
    #[serde(default)]
    pub contours: Contours,
    /// A layer's filter by attributes and measures (decision 0088, workstream 3): attribute name to the comma list it
    /// may hold. What doesn't fit, on the layer and the layers under it, isn't drawn, snapped to or cut by a section.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub filters: BTreeMap<LayerId, BTreeMap<String, String>>,
    /// A reserves table's leaves filter carried to the view (decision 0090): the solids on its leaves the filter leaves
    /// out, and with `coal_only` its waste, aren't drawn, snapped to or cut by a section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserves: Option<ReservesFilter>,
    /// The field sets a planner named for the Reserves case tab's units table (Reserves case plan, decision 12), in the
    /// order made: what's shown, saved with the project, not undone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_sets: Vec<FieldSet>,
    /// The Tables side's tabs (decision 0117, decision 4): the tables open and how their tabs lie, side by side or in
    /// a stack, as the app's dock writes them. Saved with the project, never a revision; the engine only keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_tabs: Option<serde_json::Value>,
    /// The side of the app whose list of what's on show is the live one, the layers' ticks and the objects hidden
    /// (decision 0123, SS5): `design` unless the Schedule side was in front when it was saved.
    #[serde(default = "design_side", skip_serializing_if = "is_design_side")]
    pub front: String,
    /// What each other side has on show, kept while it isn't in front, by the side's name (decision 0123, SS5).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sides: BTreeMap<String, OnShow>,
    /// What solids are coloured by, their legends and the looks saved by name (decision 0140).
    #[serde(default, skip_serializing_if = "Colours::is_empty")]
    pub colours: Colours,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            objects: BTreeMap::new(),
            layers: BTreeMap::new(),
            contours: Contours::default(),
            filters: BTreeMap::new(),
            reserves: None,
            field_sets: Vec::new(),
            table_tabs: None,
            front: design_side(),
            sides: BTreeMap::new(),
            colours: Colours::default(),
        }
    }
}

/// The side whose list of what's on show is live in a project saved before each side kept its own.
pub const DESIGN_SIDE: &str = "design";

fn design_side() -> String {
    DESIGN_SIDE.to_string()
}

fn is_design_side(side: &String) -> bool {
    side == DESIGN_SIDE
}

/// A side's list of what's on show while another side is in front (decision 0123, SS5): the layers ticked off and the
/// objects hidden one by one. A layer it doesn't name is on, so a layer made on another side shows here too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnShow {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub layers_off: BTreeSet<LayerId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<ObjectId>,
}

/// A field set of the units table (Reserves case plan, decision 12): its name and the fields it shows, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldSet {
    pub name: String,
    pub fields: Vec<String>,
}

/// The units table's own field sets, whose names a planner's can't take.
pub const BUILT_IN_FIELD_SETS: [&str; 5] = ["This step", "Quantities", "Qualities", "Class and audit", "All"];

/// A reserves table's filter in the view (decision 0090).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReservesFilter {
    /// The reserves table whose leaves it reads.
    pub table: ObjectId,
    /// The leaves it keeps, as the table's filter box types them (decision 0088): empty keeps them all.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
    /// Only the coal solids on the leaves kept, by their `material`: a bench's waste left out.
    #[serde(default)]
    pub coal_only: bool,
}

impl Display {
    pub fn look(&self, id: ObjectId) -> Look {
        self.objects.get(&id).copied().unwrap_or_default()
    }

    pub fn layer_opacity(&self, id: LayerId) -> f64 {
        self.layers.get(&id).copied().unwrap_or(1.0)
    }

    /// Sets one object's look; a default look is dropped rather than kept. Returns whether it changed.
    pub(crate) fn set_look(&mut self, id: ObjectId, look: Look) -> bool {
        if self.look(id) == look {
            return false;
        }
        if look == Look::default() {
            self.objects.remove(&id);
        } else {
            self.objects.insert(id, look);
        }
        true
    }

    pub(crate) fn set_layer_opacity(&mut self, id: LayerId, opacity: f64) -> bool {
        if self.layer_opacity(id) == opacity {
            return false;
        }
        if opacity == 1.0 {
            self.layers.remove(&id);
        } else {
            self.layers.insert(id, opacity);
        }
        true
    }
}

/// An opacity as asked for, held to 0 to 1. `None` for one that isn't a number.
pub(crate) fn opacity(asked: f64) -> Option<f64> {
    asked.is_finite().then(|| asked.clamp(0.0, 1.0))
}
