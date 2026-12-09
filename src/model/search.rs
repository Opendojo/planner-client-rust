//! Offline multi-term text search (`q`), mirroring upstream ADR-0022.

/// Maximum length of one `q` value.
pub const MAX_QUERY_CHARS: usize = 256;
/// Maximum number of whitespace-separated tokens in `q`.
pub const MAX_TOKENS: usize = 10;
/// Maximum length of one token.
pub const MAX_TOKEN_CHARS: usize = 64;

/// A validated `q` query string.
///
/// The server lowercases and splits tokens on whitespace, and requires every
/// token to match at least one text field. The client keeps the caller's
/// spelling and validates the same caps locally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSearch(String);

impl TextSearch {
    /// Validate a text search query.
    ///
    /// # Errors
    ///
    /// Returns a message for an empty query, more than [`MAX_QUERY_CHARS`]
    /// characters, more than [`MAX_TOKENS`] tokens, or a token longer than
    /// [`MAX_TOKEN_CHARS`].
    pub fn new(raw: impl Into<String>) -> Result<Self, String> {
        let raw = raw.into();
        let trimmed = raw.trim();
        if trimmed.chars().count() > MAX_QUERY_CHARS {
            return Err(format!("q must be at most {MAX_QUERY_CHARS} characters"));
        }
        let tokens = trimmed.split_whitespace().collect::<Vec<_>>();
        if tokens.is_empty() {
            return Err("q must not be empty".to_string());
        }
        if tokens.len() > MAX_TOKENS {
            return Err(format!("q allows at most {MAX_TOKENS} tokens"));
        }
        if let Some(long) = tokens
            .iter()
            .find(|token| token.chars().count() > MAX_TOKEN_CHARS)
        {
            return Err(format!(
                "q token must be at most {MAX_TOKEN_CHARS} characters: {long:?}"
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// The query value, ready for URL encoding.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_the_server_and_trims_outer_space() {
        let search = TextSearch::new("  Rotate   CERTificates ").expect("search");
        assert_eq!(search.as_str(), "Rotate   CERTificates");
        assert_eq!(
            search.as_str().split_whitespace().collect::<Vec<_>>(),
            ["Rotate", "CERTificates"]
        );
    }

    #[test]
    fn enforces_the_server_caps() {
        assert!(TextSearch::new("").is_err());
        assert!(TextSearch::new("   ").is_err());
        assert!(TextSearch::new("x".repeat(MAX_QUERY_CHARS + 1)).is_err());
        assert!(TextSearch::new(["x"; MAX_TOKENS + 1].join(" ")).is_err());
        assert!(TextSearch::new("x".repeat(MAX_TOKEN_CHARS + 1)).is_err());
        assert!(TextSearch::new(["x"; MAX_TOKENS].join(" ")).is_ok());
        assert!(TextSearch::new("x".repeat(MAX_TOKEN_CHARS)).is_ok());
    }
}
