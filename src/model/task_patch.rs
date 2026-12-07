//! Partial update payload (`PATCH /api/v1/tasks/{id}`).

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::status::{Substate, TaskStatus};
use super::task::{validate_description, validate_priority, validate_reason, validate_title};

/// Input for `PATCH /api/v1/tasks/{id}` — the JSON:API `data.attributes`.
///
/// Only present fields change on the server. `None` fields are omitted from
/// the request, so callers never accidentally clear a field with `null`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TaskPatch {
    /// New title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// New description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New assignee.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// New status (must be a legal edge from the current one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<TaskStatus>,
    /// New substate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub substate: Option<Substate>,
    /// New reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// New priority (1–9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// New RFC 3339 UTC due instant.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "super::time::serde_rfc3339_z::option"
    )]
    pub due: Option<DateTime<Utc>>,
    /// New ISO 8601 duration estimate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_duration: Option<String>,
}

impl TaskPatch {
    /// Create an empty patch (still bumps the version on the server).
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the new title.
    pub fn title(mut self, value: impl Into<String>) -> Self {
        self.title = Some(value.into());
        self
    }

    /// Set the new description.
    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = Some(value.into());
        self
    }

    /// Set the new assignee.
    pub fn assignee(mut self, value: impl Into<String>) -> Self {
        self.assignee = Some(value.into());
        self
    }

    /// Set the new status.
    pub fn status(mut self, value: TaskStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Set the new substate.
    pub fn substate(mut self, value: Substate) -> Self {
        self.substate = Some(value);
        self
    }

    /// Set the new reason.
    pub fn reason(mut self, value: impl Into<String>) -> Self {
        self.reason = Some(value.into());
        self
    }

    /// Set the new priority.
    pub fn priority(mut self, value: u8) -> Self {
        self.priority = Some(value);
        self
    }

    /// Set the new due instant.
    pub fn due(mut self, value: DateTime<Utc>) -> Self {
        self.due = Some(value);
        self
    }

    /// Set the new estimated duration.
    pub fn estimated_duration(mut self, value: impl Into<String>) -> Self {
        self.estimated_duration = Some(value.into());
        self
    }

    /// Validate fields locally before sending; the server remains authoritative.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if let Some(title) = self.title.as_deref() {
            validate_title(title)?;
        }
        validate_description(self.description.as_ref())?;
        if let Some(priority) = self.priority {
            validate_priority(priority)?;
        }
        validate_reason(self.substate.unwrap_or_default(), self.reason.as_ref())
    }
}
