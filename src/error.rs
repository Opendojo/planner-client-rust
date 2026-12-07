//! Typed client and API errors (JSON:API + RFC 9457).

use serde::Deserialize;
use thiserror::Error;

use crate::transport::TransportError;

/// Problem-detail members carried inside a JSON:API `errors` object.
///
/// `status` is a JSON **number** in the upstream contract. `retry_after_secs`
/// has no JSON member — it is captured from the `Retry-After` response
/// header on `429`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Problem {
    /// Machine-readable problem type URI.
    #[serde(rename = "type", default)]
    pub type_uri: String,
    /// Short human title.
    #[serde(default)]
    pub title: String,
    /// HTTP status code as sent on the wire.
    #[serde(default)]
    pub status: u16,
    /// Safe, client-facing detail.
    #[serde(default)]
    pub detail: String,
    /// Request URI that produced the problem.
    #[serde(default)]
    pub instance: String,
    /// Delay in seconds from `Retry-After`, when present.
    #[serde(skip)]
    pub retry_after_secs: Option<u64>,
}

/// The typed kind of an API error, derived from the HTTP status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// `400` — malformed request or invalid query.
    BadRequest,
    /// `401` — missing or invalid Bearer key.
    Unauthorized,
    /// `403` — the key lacks the required scope.
    Forbidden,
    /// `404` — unknown task.
    NotFound,
    /// `409` — illegal status transition.
    Conflict,
    /// `412` — ETag / `If-Match` mismatch.
    PreconditionFailed,
    /// `429` — rate limited; see `Problem::retry_after_secs`.
    TooManyRequests,
    /// `415` — wrong request media type.
    UnsupportedMediaType,
    /// `501` — endpoint not implemented by the server.
    NotImplemented,
    /// `500` — server-side internal error.
    Internal,
}

impl ErrorKind {
    /// Map an HTTP status to a typed kind; `None` for unmapped statuses.
    pub fn from_status(status: u16) -> Option<Self> {
        match status {
            400 => Some(Self::BadRequest),
            401 => Some(Self::Unauthorized),
            403 => Some(Self::Forbidden),
            404 => Some(Self::NotFound),
            409 => Some(Self::Conflict),
            412 => Some(Self::PreconditionFailed),
            429 => Some(Self::TooManyRequests),
            415 => Some(Self::UnsupportedMediaType),
            501 => Some(Self::NotImplemented),
            500 => Some(Self::Internal),
            _ => None,
        }
    }
}

/// Every failure mode of a client call.
#[derive(Debug, Error)]
pub enum Error {
    /// Invalid client configuration (base URL or API key).
    #[error("invalid client configuration: {0}")]
    Config(String),
    /// A task identifier could not be parsed.
    #[error("invalid task id: {0}")]
    InvalidTaskId(String),
    /// Local field validation failed before a request was sent.
    #[error("request validation failed: {0}")]
    Validation(String),
    /// The HTTP transport failed.
    #[error("transport failure: {0}")]
    Transport(#[from] TransportError),
    /// A response body could not be decoded.
    #[error("malformed response: {0}")]
    Decode(String),
    /// A status code with no typed mapping and no usable problem body.
    #[error("unexpected HTTP status {status}")]
    UnexpectedStatus {
        /// The observed status code.
        status: u16,
        /// Problem members, when the body was a valid `errors` object.
        problem: Option<Problem>,
    },
    /// A typed API error from the server.
    #[error("API error {status} ({kind:?}): {}", problem.detail)]
    Api {
        /// The observed status code.
        status: u16,
        /// The mapped error kind.
        kind: ErrorKind,
        /// Problem-detail members from the response.
        problem: Problem,
    },
}

impl Error {
    /// Return the typed API kind, if this is a server error response.
    pub fn kind(&self) -> Option<ErrorKind> {
        match self {
            Self::Api { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    /// Return the problem members, if any.
    pub fn problem(&self) -> Option<&Problem> {
        match self {
            Self::Api { problem, .. } => Some(problem),
            Self::UnexpectedStatus {
                problem: Some(problem),
                ..
            } => Some(problem),
            _ => None,
        }
    }

    /// Return the `Retry-After` delay in seconds, if the server sent one.
    pub fn retry_after_secs(&self) -> Option<u64> {
        self.problem().and_then(|problem| problem.retry_after_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_documented_status() {
        for (status, expected) in [
            (400, ErrorKind::BadRequest),
            (401, ErrorKind::Unauthorized),
            (403, ErrorKind::Forbidden),
            (404, ErrorKind::NotFound),
            (409, ErrorKind::Conflict),
            (412, ErrorKind::PreconditionFailed),
            (429, ErrorKind::TooManyRequests),
            (415, ErrorKind::UnsupportedMediaType),
            (501, ErrorKind::NotImplemented),
            (500, ErrorKind::Internal),
        ] {
            assert_eq!(ErrorKind::from_status(status), Some(expected));
        }
        assert_eq!(ErrorKind::from_status(302), None);
    }

    #[test]
    fn problem_status_is_a_number_and_retry_after_is_captured() {
        let problem: Problem = serde_json::from_str(
            r#"{"type":"https://planner.example/errors/too-many-requests",
                "title":"Too Many Requests","status":429,
                "detail":"Rate limit exceeded","instance":"/api/v1/tasks"}"#,
        )
        .expect("deserialize problem");
        assert_eq!(problem.status, 429);
        assert_eq!(problem.detail, "Rate limit exceeded");
        assert!(problem.retry_after_secs.is_none());

        let error = Error::Api {
            status: 429,
            kind: ErrorKind::TooManyRequests,
            problem: Problem {
                retry_after_secs: Some(2),
                ..problem
            },
        };
        assert_eq!(error.kind(), Some(ErrorKind::TooManyRequests));
        assert_eq!(error.retry_after_secs(), Some(2));
        assert!(error.to_string().contains("Rate limit exceeded"));
    }
}
