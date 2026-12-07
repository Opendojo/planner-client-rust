//! Client construction and secret-safe configuration.

use std::fmt;
use std::time::Duration;

#[cfg(feature = "reqwest")]
use crate::ReqwestTransport;
#[cfg(feature = "reqwest")]
use crate::client::Client;
use crate::error::Error;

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
#[derive(Clone, Debug)]
pub struct ClientBuilder {
    pub(super) base_url: String,
    pub(super) api_key: Secret,
    timeout: Option<Duration>,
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
        })
    }

    /// Set the HTTP request timeout used by the bundled adapter.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Build a client using `reqwest` over rustls.
    #[cfg(feature = "reqwest")]
    pub fn build(self) -> Result<Client<ReqwestTransport>, Error> {
        let mut builder = reqwest::Client::builder().user_agent(USER_AGENT);
        if let Some(timeout) = self.timeout {
            builder = builder.timeout(timeout);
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
}
