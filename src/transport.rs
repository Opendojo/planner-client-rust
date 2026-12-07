//! Transport-agnostic HTTP seam for the client.

use std::future::Future;
use std::sync::Arc;

use thiserror::Error;

/// HTTP method used by a [`Request`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `GET`
    Get,
    /// `POST`
    Post,
    /// `PATCH`
    Patch,
    /// `DELETE`
    Delete,
}

impl Method {
    /// The canonical uppercase method name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// A fully described HTTP request.
///
/// Deliberately made of plain data so that any HTTP client can adapt it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// HTTP method.
    pub method: Method,
    /// Absolute URL, including any query string.
    pub url: String,
    /// Header name/value pairs, in insertion order.
    pub headers: Vec<(String, String)>,
    /// Serialized body, if any.
    pub body: Option<Vec<u8>>,
}

/// A fully described HTTP response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Header name/value pairs.
    pub headers: Vec<(String, String)>,
    /// Response body bytes (empty for `204`).
    pub body: Vec<u8>,
}

impl Response {
    /// Look up a header by name, case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A failure in the HTTP stack, before the API responded.
#[derive(Debug, Error)]
#[error("transport failure: {message}")]
pub struct TransportError {
    message: String,
}

impl TransportError {
    /// Create a transport error with a client-safe message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Return the message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The HTTP seam used by [`crate::Client`].
///
/// Implement this to use any HTTP stack or runtime. The bundled
/// [`ReqwestTransport`](crate::ReqwestTransport) is available with the
/// default `reqwest` feature.
pub trait Transport: Send + Sync {
    /// Send a request and return the response.
    fn send(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send;
}

impl<T: Transport + ?Sized> Transport for Arc<T> {
    fn send(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send {
        (**self).send(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_are_case_insensitive() {
        let response = Response {
            status: 200,
            headers: vec![("ETag".to_string(), "\"v1\"".to_string())],
            body: Vec::new(),
        };
        assert_eq!(response.header("etag"), Some("\"v1\""));
        assert_eq!(response.header("if-match"), None);
        assert_eq!(Method::Patch.as_str(), "PATCH");
    }

    #[test]
    fn transport_error_keeps_the_message() {
        let error = TransportError::new("connection refused");
        assert_eq!(error.message(), "connection refused");
    }
}
