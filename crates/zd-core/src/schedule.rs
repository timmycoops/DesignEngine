//! A schedule (decision 0120, workstream 2): the table it schedules and the six setup tables it reads, each a table
//! of the project named by id, and the layer its results go on. Two schedules may share a fleet and differ in their
//! processes, or the other way round. It holds no rows of its own: what it reads is in its tables, edited as tables.

use serde::{Deserialize, Serialize};

use crate::ObjectId;

/// What a schedule reads, by id; a part not picked yet is none. Equipment, downtime, dependencies and groups may stay
/// none for good: with no dependencies table a schedule links its tasks by the three rules (process order, down the
/// stack, along the strip), and with no groups a block is its own group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    /// The table scheduled, ready for a schedule (0117).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processes: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rates: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendars: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downtime: Option<ObjectId>,
    /// The dependencies (D1): a row a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependencies: Option<ObjectId>,
    /// The groups (0122): a row a way to make groups of the table's leaves the rules read as levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<ObjectId>,
    /// The starting surface (decision 0123, SS3): the ground its mined-out topography starts from, a surface of the
    /// project. A copy may start from another survey.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<ObjectId>,
    /// The layer its results are written on; empty is the schedule's own layer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
}

impl Schedule {
    /// Every table it names, with its part's name, in the setup's order.
    pub fn parts(&self) -> Vec<(&'static str, ObjectId)> {
        [("table", self.table), ("processes", self.processes), ("rates", self.rates), ("equipment", self.equipment), ("calendars", self.calendars), ("downtime", self.downtime), ("dependencies", self.dependencies), ("groups", self.groups)]
            .into_iter()
            .filter_map(|(k, id)| id.map(|id| (k, id)))
            .collect()
    }
}
