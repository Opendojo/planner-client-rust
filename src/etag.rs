//! The `ETag` grammar used by planner-server (`"v{n}"`).

use std::fmt;
use std::str::FromStr;

/// An optimistic-concurrency tag for one task version.
///
/// The server emits `"v{n}"` (quotes included) as a response header and
/// expects the same value back in `If-Match` on PATCH/DELETE. Instances can
/// only hold a positive version, so a caller cannot accidentally send a
/// placeholder value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ETag {
    raw: String,
    version: u64,
}

impl ETag {
    /// Build an ETag from a task version.
    pub fn from_version(version: u64) -> Self {
        Self {
            raw: format!("\"v{version}\""),
            version,
        }
    }

    /// Parse an `ETag` or `If-Match` header value.
    ///
    /// Quotes are optional on input so that proxies which strip them do not
    /// break conditional writes; the canonical stored form always has them.
    ///
    /// # Errors
    ///
    /// Returns a message when the value is not `"v{n}"` with `n > 0`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let body = trimmed
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or(trimmed);
        let digits = body
            .strip_prefix('v')
            .ok_or_else(|| format!("invalid ETag {raw:?}"))?;
        let version: u64 = digits
            .parse()
            .map_err(|_| format!("invalid ETag {raw:?}"))?;
        if version == 0 {
            return Err(format!("invalid ETag {raw:?}: version must be positive"));
        }
        Ok(Self::from_version(version))
    }

    /// Return the canonical header value, including quotes.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Return the version this tag pins.
    pub fn version(&self) -> u64 {
        self.version
    }
}

impl fmt::Display for ETag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.raw)
    }
}

impl FromStr for ETag {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::parse(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_and_bare_tags() {
        let quoted = ETag::parse("\"v12\"").expect("valid etag");
        assert_eq!(quoted.as_str(), "\"v12\"");
        assert_eq!(quoted.version(), 12);
        assert_eq!(quoted, ETag::from_version(12));
        assert_eq!(
            ETag::parse("v7").expect("valid etag"),
            ETag::from_version(7)
        );
        assert_eq!(quoted.to_string(), "\"v12\"");
    }

    #[test]
    fn rejects_malformed_tags() {
        for raw in ["", "v0", "\"v0\"", "12", "v-1", "W/\"v1\"", "vx", "\"v1\"x"] {
            assert!(ETag::parse(raw).is_err(), "{raw:?} should be rejected");
        }
    }
}
