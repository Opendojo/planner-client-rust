//! Client construction and secret-safe configuration.

use std::fmt;
use std::time::Duration;

#[cfg(feature = "reqwest")]
use crate::ReqwestTransport;
#[cfg(feature = "reqwest")]
use crate::client::Client;
use crate::error::Error;
#[cfg(feature = "reqwest")]
use reqwest::Certificate;

pub(super) const USER_AGENT: &str = concat!("planner-client-rust/", env!("CARGO_PKG_VERSION"));

/// An API key whose `Debug` representation never leaks the plaintext.
#[derive(Clone)]
pub(super) struct Secret(pub(super) String);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<redacted>")
    }
}

/// Builder for the bundled reqwest-backed client.
#[derive(Clone)]
pub struct ClientBuilder {
    pub(super) base_url: String,
    pub(super) api_key: Secret,
    timeout: Option<Duration>,
    ca_pem: Option<Vec<u8>>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientBuilder")
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key)
            .field("timeout", &self.timeout)
            .field("ca_certificate", &self.ca_pem.is_some())
            .finish()
    }
}

impl ClientBuilder {
    /// Validate a base URL and API key.
    ///
    /// The base URL should be the server origin (for example
    /// `https://planner.example`); the client appends `/api/v1/...` itself.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] for a missing scheme/host or an empty key.
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self, Error> {
        let base_url = normalize_base_url(base_url.into())?;
        let api_key = api_key.into();
        if api_key.trim().is_empty() {
            return Err(Error::Config("API key must not be empty".to_string()));
        }
        Ok(Self {
            base_url,
            api_key: Secret(api_key),
            timeout: None,
            ca_pem: None,
        })
    }

    /// Set the HTTP request timeout used by the bundled adapter.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Trust an additional PEM certificate authority.
    ///
    /// Use this for a self-signed local planner-server. TLS verification
    /// remains enabled — there is no insecure fallback.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the file cannot be read or the PEM is
    /// not a valid certificate.
    #[cfg(feature = "reqwest")]
    pub fn ca_file(self, path: impl AsRef<std::path::Path>) -> Result<Self, Error> {
        let pem = std::fs::read(path.as_ref())
            .map_err(|error| Error::Config(format!("cannot read CA file: {error}")))?;
        self.ca_pem(&pem)
    }

    /// Trust an additional PEM certificate authority held in memory.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when `pem` is not a valid certificate.
    #[cfg(feature = "reqwest")]
    pub fn ca_pem(mut self, pem: &[u8]) -> Result<Self, Error> {
        let text = std::str::from_utf8(pem)
            .map_err(|_| Error::Config("CA certificate must be UTF-8 PEM".to_string()))?;
        if !text.contains("-----BEGIN CERTIFICATE-----") {
            return Err(Error::Config("CA PEM has no certificate block".to_string()));
        }
        Certificate::from_pem(pem)
            .map_err(|error| Error::Config(format!("invalid CA certificate: {error}")))?;
        self.ca_pem = Some(pem.to_vec());
        Ok(self)
    }

    /// Build a client using `reqwest` over rustls.
    #[cfg(feature = "reqwest")]
    pub fn build(self) -> Result<Client<ReqwestTransport>, Error> {
        let mut builder = reqwest::Client::builder().user_agent(USER_AGENT);
        if let Some(timeout) = self.timeout {
            builder = builder.timeout(timeout);
        }
        if let Some(pem) = self.ca_pem.as_ref() {
            let certificate = Certificate::from_pem(pem)
                .map_err(|error| Error::Config(format!("invalid CA certificate: {error}")))?;
            builder = builder.add_root_certificate(certificate);
        }
        let inner = builder
            .build()
            .map_err(|error| Error::Config(error.to_string()))?;
        Client::new(
            ReqwestTransport::with_client(inner),
            self.base_url,
            self.api_key.0,
        )
    }
}

fn normalize_base_url(base_url: String) -> Result<String, Error> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let (scheme, host) = trimmed
        .split_once("://")
        .ok_or_else(|| Error::Config("base URL must start with http:// or https://".to_string()))?;
    if !matches!(scheme, "http" | "https") || host.is_empty() {
        return Err(Error::Config(
            "base URL must be http(s)://host[:port]".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_is_validated_and_normalized() {
        assert_eq!(
            normalize_base_url(" https://planner.example/api/ ".to_string()).expect("url"),
            "https://planner.example/api"
        );
        assert!(normalize_base_url("planner.example".to_string()).is_err());
        assert!(normalize_base_url("ftp://planner.example".to_string()).is_err());
        assert!(ClientBuilder::new("https://planner.example", " ").is_err());
    }

    #[test]
    fn api_key_is_redacted_in_debug() {
        let builder =
            ClientBuilder::new("https://planner.example", "planner_secret").expect("builder");
        let debug = format!("{builder:?}");
        assert!(!debug.contains("planner_secret"));
        assert!(debug.contains("<redacted>"));
    }

    #[cfg(feature = "reqwest")]
    #[test]
    fn ca_file_rejects_missing_or_invalid_pem() {
        let builder =
            ClientBuilder::new("https://planner.example", "planner_key").expect("builder");
        assert!(matches!(
            builder.clone().ca_file("/no/such/ca.pem"),
            Err(Error::Config(_))
        ));
        assert!(matches!(
            builder.ca_pem(b"not a certificate"),
            Err(Error::Config(_))
        ));
    }

    #[cfg(feature = "reqwest")]
    #[test]
    fn ca_file_accepts_a_valid_pem() {
        let pem = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ca.pem"
        ))
        .expect("fixture");
        let builder = ClientBuilder::new("https://planner.example", "planner_key")
            .expect("builder")
            .ca_pem(&pem)
            .expect("valid CA");
        let _ = format!("{builder:?}");
    }
}
