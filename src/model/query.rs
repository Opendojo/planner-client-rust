//! List filters, pagination and ordering (`GET /api/v1/tasks`).

use serde::Deserialize;

use super::status::TaskStatus;
use super::task::Task;

/// Maximum page size accepted by the server.
pub const MAX_PAGE_SIZE: u32 = 1000;

/// Ordering of a listing (JSON:API `sort` token).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// Oldest created first (`sort=created_at`, the server default).
    #[default]
    OldestFirst,
    /// Newest created first (`sort=-created_at`).
    NewestFirst,
}

impl Sort {
    /// The canonical wire token.
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::OldestFirst => "created_at",
            Self::NewestFirst => "-created_at",
        }
    }
}

/// Filters and pagination for `list_tasks`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListOptions {
    /// Match a lifecycle status.
    pub status: Option<TaskStatus>,
    /// Match an exact, case-sensitive assignee.
    pub assignee: Option<String>,
    /// Ordering; omitted means the server default.
    pub sort: Option<Sort>,
    /// 1-based page number.
    pub page_number: Option<u32>,
    /// Items per page, clamped to `1..=MAX_PAGE_SIZE`.
    pub page_size: Option<u32>,
}

impl ListOptions {
    /// Filter by status.
    pub fn status(mut self, value: TaskStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Filter by assignee.
    pub fn assignee(mut self, value: impl Into<String>) -> Self {
        self.assignee = Some(value.into());
        self
    }

    /// Set the ordering.
    pub fn sort(mut self, value: Sort) -> Self {
        self.sort = Some(value);
        self
    }

    /// Set page number and size (the server clamps the same way).
    pub fn page(mut self, number: u32, size: u32) -> Self {
        self.page_number = Some(number.max(1));
        self.page_size = Some(size.clamp(1, MAX_PAGE_SIZE));
        self
    }

    /// Build the raw query string used by the server's parser.
    ///
    /// The `page[number]` / `page[size]` key brackets are emitted literally:
    /// the server parses `RawQuery` and would reject percent-encoded keys.
    pub(crate) fn query_string(&self) -> String {
        let mut pairs: Vec<String> = Vec::new();
        if let Some(status) = self.status {
            pairs.push(format!("status={}", encode(status.as_token())));
        }
        if let Some(assignee) = self
            .assignee
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            pairs.push(format!("assignee={}", encode(assignee)));
        }
        if let Some(sort) = self.sort {
            pairs.push(format!("sort={}", encode(sort.as_token())));
        }
        if let Some(page) = self.page_number {
            pairs.push(format!("page[number]={}", page.max(1)));
        }
        if let Some(size) = self.page_size {
            pairs.push(format!("page[size]={}", size.clamp(1, MAX_PAGE_SIZE)));
        }
        pairs.join("&")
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
    fn query_keeps_literal_brackets_and_encodes_values() {
        let options = ListOptions::default()
            .status(TaskStatus::NeedsAction)
            .assignee("a b&c")
            .sort(Sort::NewestFirst)
            .page(2, 25);
        assert_eq!(
            options.query_string(),
            "status=NEEDS-ACTION&assignee=a%20b%26c&sort=-created_at&page[number]=2&page[size]=25"
        );
    }

    #[test]
    fn query_clamps_pages_and_skips_blank_assignee() {
        let options = ListOptions::default()
            .assignee("   ")
            .page(0, MAX_PAGE_SIZE + 10);
        assert_eq!(options.query_string(), "page[number]=1&page[size]=1000");
    }
}
