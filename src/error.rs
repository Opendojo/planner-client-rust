//! Typed client and API errors (JSON:API + RFC 9457).

use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use crate::transport::{TransportError, TransportErrorKind};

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

    /// Return the retry delay as a duration, ready for a caller-owned sleep.
    ///
    /// The client never retries implicitly; retry policy belongs to the
    /// application (and must reuse the same `ETag` for conditional writes).
    pub fn retry_after(&self) -> Option<Duration> {
        self.retry_after_secs().map(Duration::from_secs)
    }

    /// Whether this is a TLS/certificate failure (a configuration problem).
    pub fn is_tls_error(&self) -> bool {
        matches!(self, Self::Transport(error) if error.kind() == TransportErrorKind::Tls)
    }

    /// Whether the server answered with a 5xx status.
    pub fn is_server_error(&self) -> bool {
        match self {
            Self::Api { status, .. } | Self::UnexpectedStatus { status, .. } => *status >= 500,
            _ => false,
        }
    }

    /// Whether this failure means the upstream is unavailable.
    ///
    /// Covers every 5xx status and every transport failure except TLS
    /// misconfiguration, so a tool-error mapper can use one predicate.
    pub fn is_upstream_unavailable(&self) -> bool {
        self.is_server_error()
            || matches!(self, Self::Transport(error) if error.kind() != TransportErrorKind::Tls)
    }

    /// Whether a bounded retry is reasonable.
    ///
    /// `429`, 5xx, and transient connection failures qualify. `409` / `412`
    /// deliberately do not: those need a different ETag or status transition.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Api { kind, .. } => *kind == ErrorKind::TooManyRequests || self.is_server_error(),
            Self::UnexpectedStatus { status, .. } => *status == 429 || *status >= 500,
            Self::Transport(error) => matches!(
                error.kind(),
                TransportErrorKind::Timeout
                    | TransportErrorKind::Dns
                    | TransportErrorKind::Connect
                    | TransportErrorKind::Other
            ),
            _ => false,
        }
    }

    /// Return the transport classification, if this is a transport failure.
    pub fn transport_kind(&self) -> Option<TransportErrorKind> {
        match self {
            Self::Transport(error) => Some(error.kind()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(status: u16) -> Error {
        Error::Api {
            status,
            kind: ErrorKind::from_status(status).unwrap_or(ErrorKind::Internal),
            problem: Problem {
                status,
                ..Problem::default()
            },
        }
    }

    #[test]
    fn helpers_cover_all_server_errors_and_transport_classes() {
        for status in [500, 501, 502, 503, 504, 599] {
            assert!(api(status).is_server_error(), "{status}");
            assert!(api(status).is_upstream_unavailable(), "{status}");
            assert!(api(status).is_retryable(), "{status}");
        }
        assert!(!api(404).is_upstream_unavailable());
        assert!(!api(409).is_retryable());
        assert!(!api(412).is_retryable());

        let unexpected = Error::UnexpectedStatus {
            status: 503,
            problem: None,
        };
        assert!(unexpected.is_upstream_unavailable());
        assert!(unexpected.is_server_error());

        let timeout = Error::Transport(TransportError::with_kind(
            TransportErrorKind::Timeout,
            "timeout",
        ));
        assert!(timeout.is_upstream_unavailable());
        assert!(timeout.is_retryable());
        assert!(!timeout.is_tls_error());

        let tls = Error::Transport(TransportError::with_kind(
            TransportErrorKind::Tls,
            "bad certificate",
        ));
        assert!(tls.is_tls_error());
        assert!(!tls.is_upstream_unavailable());
        assert!(!tls.is_retryable());
    }

    #[test]
    fn retry_after_is_a_typed_duration() {
        let rate_limited = Error::Api {
            status: 429,
            kind: ErrorKind::TooManyRequests,
            problem: Problem {
                retry_after_secs: Some(3),
                ..Problem::default()
            },
        };
        assert_eq!(
            rate_limited.retry_after(),
            Some(std::time::Duration::from_secs(3))
        );
        assert!(rate_limited.is_retryable());
        assert_eq!(api(500).retry_after(), None);
    }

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
