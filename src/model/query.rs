//! List filters and pagination (`GET /api/v1/tasks`).

use serde::Deserialize;

use super::filter::{Filter, FilterOp};
use super::search::TextSearch;
use super::sort::{Sort, SortSpec};
use super::status::TaskStatus;
use super::task::Task;

/// Maximum page size accepted by the server.
pub const MAX_PAGE_SIZE: u32 = 1000;
/// Maximum number of filter clauses accepted by the server.
pub const MAX_FILTERS: usize = 20;

/// Filters and pagination for `list_tasks`.
///
/// The `status` / `assignee` fields and [`Sort`] are the 0.2 legacy aliases;
/// [`Filter`] and [`SortSpec`] expose the 0.3 generic grammar. Mixing an
/// alias with a generic filter on the same field is rejected locally.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListOptions {
    /// Legacy exact status alias.
    pub status: Option<TaskStatus>,
    /// Legacy exact assignee alias.
    pub assignee: Option<String>,
    /// Legacy single-token ordering.
    pub sort: Option<Sort>,
    /// Generic filter clauses, ANDed by the server.
    pub filters: Vec<Filter>,
    /// Offline multi-term text search, ANDed with the filters.
    pub search: Option<TextSearch>,
    /// Generic multi-key ordering.
    pub sort_spec: Option<SortSpec>,
    /// 1-based page number.
    pub page_number: Option<u32>,
    /// Items per page, clamped to `1..=MAX_PAGE_SIZE`.
    pub page_size: Option<u32>,
}

impl ListOptions {
    /// Filter by status (legacy alias).
    pub fn status(mut self, value: TaskStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Filter by assignee (legacy alias).
    pub fn assignee(mut self, value: impl Into<String>) -> Self {
        self.assignee = Some(value.into());
        self
    }

    /// Set legacy single-token ordering.
    pub fn sort(mut self, value: Sort) -> Self {
        self.sort = Some(value);
        self
    }

    /// Add a generic filter clause.
    pub fn filter(mut self, value: Filter) -> Self {
        self.filters.push(value);
        self
    }

    /// Add several generic filter clauses.
    pub fn filters<I>(mut self, values: I) -> Self
    where
        I: IntoIterator<Item = Filter>,
    {
        self.filters.extend(values);
        self
    }

    /// Add an offline multi-term text search (`q`).
    pub fn search(mut self, value: TextSearch) -> Self {
        self.search = Some(value);
        self
    }

    /// Set generic multi-key ordering.
    pub fn sort_by(mut self, value: SortSpec) -> Self {
        self.sort_spec = Some(value);
        self
    }

    /// Set page number and size (the server clamps the same way).
    pub fn page(mut self, number: u32, size: u32) -> Self {
        self.page_number = Some(number.max(1));
        self.page_size = Some(size.clamp(1, MAX_PAGE_SIZE));
        self
    }

    /// Reject queries the server would answer with `400` before sending them.
    ///
    /// # Errors
    ///
    /// Returns a message for conflicting aliases, repeated keys, caps,
    /// invalid tokens/values, inverted bounds and null+value on one field.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.sort.is_some() && self.sort_spec.is_some() {
            return Err("legacy sort and sort spec cannot be combined".to_string());
        }
        if self.sort_spec.as_ref().is_some_and(SortSpec::uses_score) && self.search.is_none() {
            return Err("sort=score requires a text search".to_string());
        }
        let pairs = self.filter_pairs();
        if pairs.len() > MAX_FILTERS {
            return Err(format!("at most {MAX_FILTERS} filter keys are allowed"));
        }
        let mut keys = std::collections::HashSet::new();
        for (key, _) in &pairs {
            if !keys.insert(key.as_str()) {
                return Err(format!("repeated query key {key:?}"));
            }
        }
        if self.status.is_some()
            && pairs
                .iter()
                .any(|(key, _)| key.starts_with("filter[status]"))
        {
            return Err("status alias and filter[status] cannot be combined".to_string());
        }
        let alias_assignee = self
            .assignee
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        if alias_assignee
            && pairs
                .iter()
                .any(|(key, _)| key.starts_with("filter[assignee]"))
        {
            return Err("assignee alias and filter[assignee] cannot be combined".to_string());
        }
        let null_fields = self
            .filters
            .iter()
            .filter(|filter| matches!(filter.op, FilterOp::None))
            .map(|filter| filter.field)
            .collect::<std::collections::HashSet<_>>();
        if self.filters.iter().any(|filter| {
            null_fields.contains(&filter.field) && !matches!(filter.op, FilterOp::None)
        }) {
            return Err("null presence cannot combine with a value on one field".to_string());
        }
        for filter in &self.filters {
            filter.validate()?;
        }
        Ok(())
    }

    /// Build the raw query string. Call [`Self::validate`] first.
    pub(crate) fn query_string(&self) -> String {
        let mut encoded: Vec<String> = Vec::new();
        if let Some(status) = self.status {
            encoded.push(format!("status={}", encode(status.as_token())));
        }
        if let Some(assignee) = self
            .assignee
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            encoded.push(format!("assignee={}", encode(assignee)));
        }
        if let Some(search) = &self.search {
            // The server percent-decodes values before tokenizing (ADR-0022).
            encoded.push(format!("q={}", encode_value(search.as_str())));
        }
        for (key, values) in self.filter_pairs() {
            let value = values
                .iter()
                .map(|value| encode_value(value))
                .collect::<Vec<_>>()
                .join(",");
            encoded.push(format!("{key}={value}"));
        }
        if let Some(sort) = self.sort {
            encoded.push(format!("sort={}", sort.as_token()));
        }
        if let Some(spec) = &self.sort_spec {
            // Only `[a-z_, -]` occur here; a literal comma is required by the
            // server's raw-query parser.
            encoded.push(format!("sort={}", spec.as_token()));
        }
        if let Some(page) = self.page_number {
            encoded.push(format!("page[number]={}", page.max(1)));
        }
        if let Some(size) = self.page_size {
            encoded.push(format!("page[size]={}", size.clamp(1, MAX_PAGE_SIZE)));
        }
        encoded.join("&")
    }

    fn filter_pairs(&self) -> Vec<(String, Vec<String>)> {
        self.filters.iter().flat_map(Filter::pairs).collect()
    }
}

fn encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Like [`encode`], but keeps `:` so RFC 3339 bounds reach the server intact:
/// `RawQuery` is not percent-decoded upstream.
fn encode_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b':') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Pagination metadata returned in a JSON:API collection's `meta` member.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct PageMeta {
    /// Total number of tasks matching the filter.
    pub total: u64,
    /// The page number that was served.
    pub page: u32,
    /// The page size that was used.
    pub page_size: u32,
}

/// A page of tasks from `list_tasks`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskPage {
    /// The tasks on this page.
    pub tasks: Vec<Task>,
    /// Pagination metadata.
    pub meta: PageMeta,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_keeps_literal_brackets_and_encodes_alias_values() {
        let options = ListOptions::default()
            .status(TaskStatus::NeedsAction)
            .assignee("a b&c")
            .page(2, 25);
        assert_eq!(
            options.query_string(),
            "status=NEEDS-ACTION&assignee=a%20b%26c&page[number]=2&page[size]=25"
        );
    }

    #[test]
    fn query_clamps_pages_and_skips_blank_assignee() {
        let options = ListOptions::default()
            .assignee("   ")
            .page(0, MAX_PAGE_SIZE + 10);
        assert_eq!(options.query_string(), "page[number]=1&page[size]=1000");
    }

    #[test]
    fn timestamps_keep_colons_in_raw_query_values() {
        let when = chrono::DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z")
            .expect("timestamp")
            .with_timezone(&chrono::Utc);
        let options = ListOptions::default().filter(Filter::due_after(when));
        assert_eq!(
            options.query_string(),
            "filter[due][gte]=2026-12-08T22:00:00Z"
        );
    }
}
