//! The server-generated task identifier (RFC 9562 UUIDv7).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A task identifier.
///
/// The server generates UUIDv7 identifiers; the client only parses and
/// round-trips them. Any syntactically valid UUID is accepted so that test
/// servers and future schemas remain usable. On the wire an ID is a plain
/// string, never a nested object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaskId(Uuid);

impl TaskId {
    /// Parse an ID from a string.
    ///
    /// # Errors
    ///
    /// Returns the parser's message when `raw` is not a UUID.
    pub fn parse(raw: &str) -> Result<Self, String> {
        Uuid::parse_str(raw)
            .map(Self)
            .map_err(|error| error.to_string())
    }

    /// Return the underlying UUID value.
    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for TaskId {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::parse(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "019963f0-1e4a-7d6b-8c12-2f5b6b7a9c01";

    #[test]
    fn parses_and_displays_as_text() {
        let id = TaskId::parse(ID).expect("valid uuid");
        assert_eq!(id.to_string(), ID);
        assert_eq!(id.as_uuid().to_string(), ID);
        assert!(TaskId::parse("not-a-uuid").is_err());
    }

    #[test]
    fn json_is_a_bare_string() {
        let id = TaskId::parse(ID).expect("valid uuid");
        let json = serde_json::to_string(&id).expect("serialize");
        assert_eq!(json, format!("\"{ID}\""));
        let back: TaskId = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, id);
    }
}
