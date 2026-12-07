//! Bundled `reqwest` adapter, built with rustls only (ADR-0002).

use reqwest::Client as InnerClient;
use reqwest::header::{HeaderName, HeaderValue};

use crate::transport::{Method, Request, Response, Transport, TransportError, TransportErrorKind};

/// Heuristic for TLS/certificate failures, whose reqwest error kind varies
/// across hyper/rustls versions. Never used to weaken verification.
fn is_tls_message(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    ["certificate", "tls", "rustls", "webpki"]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn classify(error: &reqwest::Error) -> TransportErrorKind {
    if error.is_timeout() {
        TransportErrorKind::Timeout
    } else if error.is_dns() {
        TransportErrorKind::Dns
    } else if is_tls_message(&error.to_string()) {
        TransportErrorKind::Tls
    } else if error.is_connect() {
        TransportErrorKind::Connect
    } else {
        TransportErrorKind::Other
    }
}

/// An async HTTP transport backed by `reqwest` with rustls (TLS 1.3).
///
/// No OpenSSL is linked and no plaintext restriction is imposed here: the
/// caller chooses the base URL, and should use `https://` outside loopback.
#[derive(Clone, Debug)]
pub struct ReqwestTransport {
    inner: InnerClient,
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestTransport {
    /// Create an adapter with reqwest's default settings.
    pub fn new() -> Self {
        Self {
            inner: InnerClient::new(),
        }
    }

    /// Use a preconfigured reqwest client (timeouts, proxies, TLS policy).
    pub fn with_client(inner: InnerClient) -> Self {
        Self { inner }
    }

    /// Return a reference to the underlying client.
    pub fn inner(&self) -> &InnerClient {
        &self.inner
    }
}

impl Transport for ReqwestTransport {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let mut outgoing = self.inner.request(method, &request.url);
        for (name, value) in &request.headers {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|error| TransportError::new(error.to_string()))?;
            let value = HeaderValue::from_str(value)
                .map_err(|error| TransportError::new(error.to_string()))?;
            outgoing = outgoing.header(name, value);
        }
        if let Some(body) = request.body {
            outgoing = outgoing.body(body);
        }
        let incoming = outgoing
            .send()
            .await
            .map_err(|error| TransportError::with_kind(classify(&error), error.to_string()))?;
        let status = incoming.status().as_u16();
        let headers = incoming
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_string(),
                    value.to_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let body = incoming
            .bytes()
            .await
            .map_err(|error| TransportError::new(error.to_string()))?
            .to_vec();
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_messages_are_recognized_without_disabling_verification() {
        assert!(is_tls_message("invalid peer certificate: UnknownIssuer"));
        assert!(is_tls_message("TLS handshake with rustls failed"));
        assert!(!is_tls_message("connection refused"));
        assert!(!is_tls_message("operation timed out"));
    }

    #[test]
    fn with_client_keeps_the_inner_client_available() {
        let transport = ReqwestTransport::with_client(InnerClient::new());
        let _ = transport.inner();
    }
}
