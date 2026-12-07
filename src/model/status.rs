//! Task status vocabulary and transition graph (upstream AGENTS.md §7).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Task lifecycle status (RFC 5545 / RFC 10051 plus planner extensions).
///
/// Tokens are parsed case-insensitively and serialized in canonical
/// uppercase form. The transition graph mirrors the server so callers can
/// reject impossible updates locally; the server remains authoritative and
/// answers `409` on an illegal edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    /// Created, not yet planned (default for new tasks).
    Pending,
    /// Planned, waiting to start.
    NeedsAction,
    /// Actively in progress.
    InProcess,
    /// Done.
    Completed,
    /// Will not be done.
    Cancelled,
    /// Cannot be completed; needs follow-up.
    Failed,
    /// Output verified by a reviewer (planner extension).
    Checked,
    /// Action dispatched; terminal (planner extension).
    Acted,
}

impl TaskStatus {
    /// All status values.
    pub const fn all() -> [Self; 8] {
        [
            Self::Pending,
            Self::NeedsAction,
            Self::InProcess,
            Self::Completed,
            Self::Cancelled,
            Self::Failed,
            Self::Checked,
            Self::Acted,
        ]
    }

    /// The canonical iCalendar token (for example `"NEEDS-ACTION"`).
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::NeedsAction => "NEEDS-ACTION",
            Self::InProcess => "IN-PROCESS",
            Self::Completed => "COMPLETED",
            Self::Cancelled => "CANCELLED",
            Self::Failed => "FAILED",
            Self::Checked => "CHECKED",
            Self::Acted => "ACTED",
        }
    }

    /// Parse a token case-insensitively; `None` if it is unknown.
    pub fn parse(token: &str) -> Option<Self> {
        match token.trim().to_ascii_uppercase().as_str() {
            "PENDING" => Some(Self::Pending),
            "NEEDS-ACTION" => Some(Self::NeedsAction),
            "IN-PROCESS" => Some(Self::InProcess),
            "COMPLETED" => Some(Self::Completed),
            "CANCELLED" => Some(Self::Cancelled),
            "FAILED" => Some(Self::Failed),
            "CHECKED" => Some(Self::Checked),
            "ACTED" => Some(Self::Acted),
            _ => None,
        }
    }

    /// Whether this status has no outgoing edges.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Acted)
    }

    /// Whether `self → to` is a legal edge of the upstream graph.
    pub const fn can_transition_to(self, to: Self) -> bool {
        matches!(
            (self, to),
            (Self::Pending, Self::NeedsAction | Self::Cancelled)
                | (Self::NeedsAction, Self::InProcess | Self::Cancelled)
                | (
                    Self::InProcess,
                    Self::Completed | Self::Failed | Self::Cancelled
                )
                | (Self::Completed, Self::Checked | Self::InProcess)
                | (Self::Failed, Self::NeedsAction)
                | (Self::Checked, Self::Acted)
        )
    }
}

impl fmt::Display for TaskStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_token())
    }
}

impl Serialize for TaskStatus {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_token())
    }
}

impl<'de> Deserialize<'de> for TaskStatus {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let token = String::deserialize(deserializer)?;
        Self::parse(&token)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown status {token:?}")))
    }
}

/// Execution qualifier, orthogonal to [`TaskStatus`] (RFC 10051 `SUBSTATE`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Substate {
    /// Healthy (the default).
    #[default]
    Ok,
    /// Something went wrong; a `reason` should be present.
    Error,
    /// Paused; a `reason` should be present.
    Suspended,
}

impl Substate {
    /// The canonical iCalendar token.
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Error => "ERROR",
            Self::Suspended => "SUSPENDED",
        }
    }

    /// Parse a token case-insensitively; `None` if it is unknown.
    pub fn parse(token: &str) -> Option<Self> {
        match token.trim().to_ascii_uppercase().as_str() {
            "OK" => Some(Self::Ok),
            "ERROR" => Some(Self::Error),
            "SUSPENDED" => Some(Self::Suspended),
            _ => None,
        }
    }

    /// Whether this substate should carry a `reason`.
    pub const fn needs_reason(self) -> bool {
        !matches!(self, Self::Ok)
    }
}

impl fmt::Display for Substate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_token())
    }
}

impl Serialize for Substate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_token())
    }
}

impl<'de> Deserialize<'de> for Substate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let token = String::deserialize(deserializer)?;
        Self::parse(&token)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown substate {token:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_insensitive_parse_and_canonical_wire_form() {
        assert_eq!(
            TaskStatus::parse(" needs-action "),
            Some(TaskStatus::NeedsAction)
        );
        assert_eq!(TaskStatus::parse("IN_PROCESS"), None);
        assert_eq!(
            serde_json::to_string(&TaskStatus::NeedsAction).expect("serialize"),
            "\"NEEDS-ACTION\""
        );
        assert_eq!(Substate::parse("suspended"), Some(Substate::Suspended));
        assert_eq!(
            serde_json::to_string(&Substate::Suspended).expect("serialize"),
            "\"SUSPENDED\""
        );
    }

    #[test]
    fn graph_is_the_upstream_graph() {
        assert!(TaskStatus::Pending.can_transition_to(TaskStatus::NeedsAction));
        assert!(TaskStatus::InProcess.can_transition_to(TaskStatus::Failed));
        assert!(TaskStatus::Completed.can_transition_to(TaskStatus::InProcess));
        assert!(TaskStatus::Checked.can_transition_to(TaskStatus::Acted));
        assert!(!TaskStatus::Pending.can_transition_to(TaskStatus::Completed));
        for status in TaskStatus::all() {
            assert!(!TaskStatus::Acted.can_transition_to(status));
            assert!(!status.can_transition_to(status));
        }
    }
}
