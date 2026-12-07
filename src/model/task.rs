//! Task entity, create draft and update patch (upstream AGENTS.md §7).

use std::ops::Deref;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::id::TaskId;
use super::status::{Substate, TaskStatus};
use crate::etag::ETag;

/// Maximum title length in characters.
pub const TITLE_MAX: usize = 200;
/// Maximum description length in characters.
pub const DESCRIPTION_MAX: usize = 20_000;
const PRIORITY_MIN: u8 = 1;
const PRIORITY_MAX: u8 = 9;

/// The task fields carried inside a JSON:API `attributes` member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskAttributes {
    /// Required, 1–200 characters, not blank.
    pub title: String,
    /// Optional long-form description (≤ 20 000 characters).
    #[serde(default)]
    pub description: Option<String>,
    /// Optional free-form assignee.
    #[serde(default)]
    pub assignee: Option<String>,
    /// Lifecycle status.
    pub status: TaskStatus,
    /// Execution qualifier (default `OK`).
    #[serde(default)]
    pub substate: Substate,
    /// Reason for a non-`OK` substate.
    #[serde(default)]
    pub reason: Option<String>,
    /// 1 (most urgent) through 9 (least).
    pub priority: u8,
    /// Optional RFC 3339 UTC due instant.
    #[serde(default, with = "super::time::serde_rfc3339_z::option")]
    pub due: Option<DateTime<Utc>>,
    /// Optional ISO 8601 duration estimate.
    #[serde(default)]
    pub estimated_duration: Option<String>,
    /// Optimistic-concurrency version; the source of the `ETag`.
    pub version: u64,
    /// Creation instant.
    #[serde(with = "super::time::serde_rfc3339_z")]
    pub created_at: DateTime<Utc>,
    /// Last mutation instant.
    #[serde(with = "super::time::serde_rfc3339_z")]
    pub updated_at: DateTime<Utc>,
    /// Set when entering `COMPLETED` or `FAILED`.
    #[serde(default, with = "super::time::serde_rfc3339_z::option")]
    pub completed_at: Option<DateTime<Utc>>,
}

/// A server-managed task returned by the API.
///
/// Attribute fields are available directly through [`Deref`], so
/// `task.title` and `task.status` work as expected. Instances are produced
/// by the client; callers never construct one with a guessed ID or version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Server-generated UUIDv7 identifier.
    pub id: TaskId,
    attributes: TaskAttributes,
}

impl Task {
    /// Wrap a parsed resource (crate-internal construction).
    pub(crate) fn new(id: TaskId, attributes: TaskAttributes) -> Self {
        Self { id, attributes }
    }

    /// Return the task identifier.
    pub fn id(&self) -> TaskId {
        self.id
    }

    /// Return the storage version.
    pub fn version(&self) -> u64 {
        self.attributes.version
    }

    /// Return the `ETag` of this version (`"v{version}"`).
    pub fn etag(&self) -> ETag {
        ETag::from_version(self.attributes.version)
    }
}

impl Deref for Task {
    type Target = TaskAttributes;

    fn deref(&self) -> &Self::Target {
        &self.attributes
    }
}

pub(super) fn validate_title(title: &str) -> Result<(), String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("title must not be blank".to_string());
    }
    if trimmed.chars().count() > TITLE_MAX {
        return Err(format!("title must be at most {TITLE_MAX} characters"));
    }
    Ok(())
}

pub(super) fn validate_description(description: Option<&String>) -> Result<(), String> {
    if description.is_some_and(|value| value.chars().count() > DESCRIPTION_MAX) {
        return Err(format!(
            "description must be at most {DESCRIPTION_MAX} characters"
        ));
    }
    Ok(())
}

pub(super) fn validate_priority(priority: u8) -> Result<(), String> {
    if (PRIORITY_MIN..=PRIORITY_MAX).contains(&priority) {
        Ok(())
    } else {
        Err(format!(
            "priority must be between {PRIORITY_MIN} and {PRIORITY_MAX}"
        ))
    }
}

pub(super) fn validate_reason(substate: Substate, reason: Option<&String>) -> Result<(), String> {
    let missing = reason.is_none_or(|value| value.trim().is_empty());
    if substate.needs_reason() && missing {
        Err(format!(
            "reason is required when substate is {}",
            substate.as_token()
        ))
    } else {
        Ok(())
    }
}

/// Input for `POST /api/v1/tasks` — the JSON:API `data.attributes` member.
///
/// Only `title` is required. `None` fields are omitted from the request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TaskDraft {
    /// Required, 1–200 characters, not blank.
    pub title: String,
    /// Optional long-form description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Optional assignee.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// Optional initial status (anything but the terminal `ACTED`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<TaskStatus>,
    /// Optional substate (default `OK`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub substate: Option<Substate>,
    /// Optional reason for a non-`OK` substate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Optional priority (1–9, default 5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// Optional RFC 3339 UTC due instant.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "super::time::serde_rfc3339_z::option"
    )]
    pub due: Option<DateTime<Utc>>,
    /// Optional ISO 8601 duration estimate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_duration: Option<String>,
}

impl TaskDraft {
    /// Create a draft with the required title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Set the description.
    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = Some(value.into());
        self
    }

    /// Set the assignee.
    pub fn assignee(mut self, value: impl Into<String>) -> Self {
        self.assignee = Some(value.into());
        self
    }

    /// Set the initial status.
    pub fn status(mut self, value: TaskStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Set the substate.
    pub fn substate(mut self, value: Substate) -> Self {
        self.substate = Some(value);
        self
    }

    /// Set the reason.
    pub fn reason(mut self, value: impl Into<String>) -> Self {
        self.reason = Some(value.into());
        self
    }

    /// Set the priority.
    pub fn priority(mut self, value: u8) -> Self {
        self.priority = Some(value);
        self
    }

    /// Set the due instant.
    pub fn due(mut self, value: DateTime<Utc>) -> Self {
        self.due = Some(value);
        self
    }

    /// Set the estimated duration (ISO 8601 text).
    pub fn estimated_duration(mut self, value: impl Into<String>) -> Self {
        self.estimated_duration = Some(value.into());
        self
    }

    /// Validate fields locally before sending; the server remains authoritative.
    pub(crate) fn validate(&self) -> Result<(), String> {
        validate_title(&self.title)?;
        validate_description(self.description.as_ref())?;
        if let Some(priority) = self.priority {
            validate_priority(priority)?;
        }
        validate_reason(self.substate.unwrap_or_default(), self.reason.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::status::Substate;

    #[test]
    fn draft_omits_unset_fields_from_json() {
        let draft = TaskDraft::new("Write the report").priority(1);
        let json = serde_json::to_string(&draft).expect("serialize");
        assert_eq!(json, r#"{"title":"Write the report","priority":1}"#);
    }

    #[test]
    fn draft_validates_before_sending() {
        assert!(TaskDraft::new("  ").validate().is_err());
        assert!(
            TaskDraft::new("x".repeat(TITLE_MAX + 1))
                .validate()
                .is_err()
        );
        assert!(TaskDraft::new("ok").priority(0).validate().is_err());
        assert!(TaskDraft::new("ok").priority(10).validate().is_err());
        assert!(
            TaskDraft::new("ok")
                .status(TaskStatus::Acted)
                .validate()
                .is_ok()
        );
        assert!(
            TaskDraft::new("ok")
                .substate(Substate::Suspended)
                .validate()
                .is_err()
        );
        assert!(
            TaskDraft::new("ok")
                .substate(Substate::Suspended)
                .reason("blocked")
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn task_derefs_to_attributes_and_derives_etag() {
        let attributes: TaskAttributes = serde_json::from_str(
            r#"{
                "title":"t","status":"PENDING","substate":"OK","priority":5,
                "version":3,"created_at":"2026-12-01T09:00:00Z",
                "updated_at":"2026-12-01T09:00:00Z"
            }"#,
        )
        .expect("deserialize attributes");
        let task = Task::new(
            TaskId::parse("019963f0-1e4a-7d6b-8c12-2f5b6b7a9c01").expect("id"),
            attributes,
        );
        assert_eq!(task.title, "t");
        assert_eq!(task.status, TaskStatus::Pending);
        assert_eq!(task.version(), 3);
        assert_eq!(task.etag().as_str(), "\"v3\"");
    }
}
