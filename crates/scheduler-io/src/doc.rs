//! Workspace documents: the JSON shapes stored in `.ssched` files by both the native store and
//! the browser (SQLite WASM), so the two stay interchangeable.

use scheduler_core::{Dataset, Period, Schedule};
use scheduler_rules::{HistoryEntry, Rule};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

/// Everything about one department: data, rules and fairness history.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct DepartmentDoc {
    pub dataset: Dataset,
    pub rules: Vec<Rule>,
    pub history: Vec<HistoryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub enum ScheduleStatus {
    Draft,
    Published,
    Archived,
}

/// A saved schedule version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ScheduleRecord {
    /// Assigned by the store; 0 for new records.
    pub id: u32,
    pub department: String,
    pub period: Period,
    pub status: ScheduleStatus,
    /// Increments per publish within (department, period).
    pub version: u32,
    pub name: String,
    /// ISO 8601, supplied by the host (WASM has no clock).
    pub created_at: String,
    pub note: String,
    pub schedule: Schedule,
    pub composite: Option<f64>,
}
