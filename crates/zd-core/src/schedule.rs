//! A schedule (decision 0120, workstream 2): the table it schedules and the five setup tables it reads, each a table
//! of the project named by id, and the layer its results go on. Two schedules may share a fleet and differ in their
//! processes, or the other way round. It holds no rows of its own: what it reads is in its tables, edited as tables.

use serde::{Deserialize, Serialize};

use crate::ObjectId;

/// What a schedule reads, by id; a part not picked yet is none. Equipment and downtime may stay none for good.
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
    /// The layer its results are written on; empty is the schedule's own layer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
}

impl Schedule {
    /// Every table it names, with its part's name, in the setup's order.
    pub fn parts(&self) -> Vec<(&'static str, ObjectId)> {
        [("table", self.table), ("processes", self.processes), ("rates", self.rates), ("equipment", self.equipment), ("calendars", self.calendars), ("downtime", self.downtime)]
            .into_iter()
            .filter_map(|(k, id)| id.map(|id| (k, id)))
            .collect()
    }
}
