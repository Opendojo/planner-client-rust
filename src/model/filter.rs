//! Typed task-list filters (upstream ADR-0021).

use std::ops::Range;

use chrono::{DateTime, Utc};

use super::status::{Substate, TaskStatus};
use super::time::format_z;

/// A stored column that may be filtered in a task list.
///
/// The whitelist mirrors `planner-server/src/store/filter.rs`. `id` is
/// deliberately absent — use `get_task` for a single ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FilterField {
    /// Free-form title (exact match only).
    Title,
    /// Long-form description (exact and null-presence).
    Description,
    /// Free-form assignee (exact and null-presence).
    Assignee,
    /// iCalendar status token.
    Status,
    /// RFC 10051 substate token.
    Substate,
    /// Reason text (exact and null-presence).
    Reason,
    /// Priority, 1 (most urgent) through 9.
    Priority,
    /// RFC 3339 UTC due instant.
    Due,
    /// ISO 8601 duration estimate.
    EstimatedDuration,
    /// Optimistic-concurrency version.
    Version,
    /// Creation instant.
    CreatedAt,
    /// Last-mutation instant.
    UpdatedAt,
    /// Completion instant, when present.
    CompletedAt,
}

impl FilterField {
    /// The canonical wire token (the stored column name).
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
            Self::Assignee => "assignee",
            Self::Status => "status",
            Self::Substate => "substate",
            Self::Reason => "reason",
            Self::Priority => "priority",
            Self::Due => "due",
            Self::EstimatedDuration => "estimated_duration",
            Self::Version => "version",
            Self::CreatedAt => "created_at",
            Self::UpdatedAt => "updated_at",
            Self::CompletedAt => "completed_at",
        }
    }

    /// Parse a wire token case-insensitively.
    pub fn parse(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "title" => Some(Self::Title),
            "description" => Some(Self::Description),
            "assignee" => Some(Self::Assignee),
            "status" => Some(Self::Status),
            "substate" => Some(Self::Substate),
            "reason" => Some(Self::Reason),
            "priority" => Some(Self::Priority),
            "due" => Some(Self::Due),
            "estimated_duration" => Some(Self::EstimatedDuration),
            "version" => Some(Self::Version),
            "created_at" => Some(Self::CreatedAt),
            "updated_at" => Some(Self::UpdatedAt),
            "completed_at" => Some(Self::CompletedAt),
            _ => None,
        }
    }

    /// Whether the column can be `NULL` (and supports `[none]`).
    pub const fn nullable(self) -> bool {
        matches!(
            self,
            Self::Description
                | Self::Assignee
                | Self::Reason
                | Self::Due
                | Self::EstimatedDuration
                | Self::CompletedAt
        )
    }

    /// Whether the column supports `[contains]` text search (ADR-0022).
    pub const fn text(self) -> bool {
        matches!(
            self,
            Self::Title
                | Self::Description
                | Self::Assignee
                | Self::Reason
                | Self::EstimatedDuration
        )
    }

    /// Whether the column supports `[gte]` / `[lt]` ranges.
    pub const fn rangeable(self) -> bool {
        matches!(
            self,
            Self::Priority
                | Self::Due
                | Self::Version
                | Self::CreatedAt
                | Self::UpdatedAt
                | Self::CompletedAt
        )
    }
}

/// The operator and value(s) of one filter clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterOp {
    /// `filter[field]=value` — exact match.
    Eq(String),
    /// `filter[field][in]=a,b` — any of the values.
    In(Vec<String>),
    /// `filter[field][gte]=value` — inclusive lower bound.
    Gte(String),
    /// `filter[field][lt]=value` — exclusive upper bound.
    Lt(String),
    /// `filter[field][contains]=term` — case-insensitive substring.
    Contains(String),
    /// A half-open range: two wire keys, `gte` and `lt`.
    Range { from: String, to: String },
    /// `filter[field][none]=true` — `IS NULL`.
    None,
}

/// One filter clause for `list_tasks`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub(crate) field: FilterField,
    pub(crate) op: FilterOp,
}

impl Filter {
    /// Exact match on a field.
    pub fn eq(field: FilterField, value: impl Into<String>) -> Self {
        Self {
            field,
            op: FilterOp::Eq(value.into()),
        }
    }

    /// Match any of the listed values (`OR` within this field).
    pub fn in_values<I, V>(field: FilterField, values: I) -> Self
    where
        I: IntoIterator<Item = V>,
        V: Into<String>,
    {
        Self {
            field,
            op: FilterOp::In(values.into_iter().map(Into::into).collect()),
        }
    }

    /// Inclusive lower bound on a rangeable field.
    pub fn gte(field: FilterField, value: impl Into<String>) -> Self {
        Self {
            field,
            op: FilterOp::Gte(value.into()),
        }
    }

    /// Exclusive upper bound on a rangeable field.
    pub fn lt(field: FilterField, value: impl Into<String>) -> Self {
        Self {
            field,
            op: FilterOp::Lt(value.into()),
        }
    }

    /// Case-insensitive substring match on a text field (ADR-0022).
    pub fn contains(field: FilterField, term: impl Into<String>) -> Self {
        Self {
            field,
            op: FilterOp::Contains(term.into()),
        }
    }

    /// Only tasks where the nullable field is `NULL`.
    pub fn is_null(field: FilterField) -> Self {
        Self {
            field,
            op: FilterOp::None,
        }
    }

    /// Exact match on a canonical status token.
    pub fn status(status: TaskStatus) -> Self {
        Self::eq(FilterField::Status, status.as_token())
    }

    /// Match any of the given statuses.
    pub fn status_in<I>(statuses: I) -> Self
    where
        I: IntoIterator<Item = TaskStatus>,
    {
        Self::in_values(
            FilterField::Status,
            statuses.into_iter().map(|status| status.as_token()),
        )
    }

    /// Exact match on a canonical substate token.
    pub fn substate(substate: Substate) -> Self {
        Self::eq(FilterField::Substate, substate.as_token())
    }

    /// Half-open priority range (`start` inclusive, `end` exclusive).
    pub fn priority_range(range: Range<u8>) -> Self {
        Self {
            field: FilterField::Priority,
            op: FilterOp::Range {
                from: range.start.to_string(),
                to: range.end.to_string(),
            },
        }
    }

    /// Half-open due-instant window, serialized as RFC 3339 with `Z`.
    pub fn due_window(from: DateTime<Utc>, to: DateTime<Utc>) -> Self {
        Self {
            field: FilterField::Due,
            op: FilterOp::Range {
                from: format_z(from),
                to: format_z(to),
            },
        }
    }

    /// Due at or after `when`.
    pub fn due_after(when: DateTime<Utc>) -> Self {
        Self::gte(FilterField::Due, format_z(when))
    }

    /// Due strictly before `when`.
    pub fn due_before(when: DateTime<Utc>) -> Self {
        Self::lt(FilterField::Due, format_z(when))
    }

    /// Return the raw wire keys and values for this clause.
    pub(crate) fn pairs(&self) -> Vec<(String, Vec<String>)> {
        let base = format!("filter[{}]", self.field.as_token());
        match &self.op {
            FilterOp::Eq(value) => vec![(base, vec![canonical(self.field, value)])],
            FilterOp::In(values) => vec![(
                format!("{base}[in]"),
                values
                    .iter()
                    .map(|value| canonical(self.field, value))
                    .collect(),
            )],
            FilterOp::Gte(value) => {
                vec![(format!("{base}[gte]"), vec![canonical(self.field, value)])]
            }
            FilterOp::Lt(value) => {
                vec![(format!("{base}[lt]"), vec![canonical(self.field, value)])]
            }
            FilterOp::Contains(value) => vec![(
                format!("{base}[contains]"),
                vec![canonical(self.field, value)],
            )],
            FilterOp::Range { from, to } => vec![
                (format!("{base}[gte]"), vec![canonical(self.field, from)]),
                (format!("{base}[lt]"), vec![canonical(self.field, to)]),
            ],
            FilterOp::None => vec![(format!("{base}[none]"), vec!["true".to_string()])],
        }
    }

    /// Validate the field / operator combination and values locally.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let range = matches!(
            self.op,
            FilterOp::Gte(_) | FilterOp::Lt(_) | FilterOp::Range { .. }
        );
        if range && !self.field.rangeable() {
            return Err(format!(
                "filter[{}] does not support ranges",
                self.field.as_token()
            ));
        }
        if matches!(self.op, FilterOp::None) && !self.field.nullable() {
            return Err(format!("filter[{}] is not nullable", self.field.as_token()));
        }
        let values: Vec<&str> = match &self.op {
            FilterOp::Eq(value) => vec![value],
            FilterOp::In(values) => {
                if values.is_empty() {
                    return Err("filter in-list must not be empty".to_string());
                }
                for value in values {
                    if value.trim().is_empty() || value.contains(',') {
                        return Err(
                            "filter in-list values must not be blank or contain ','".to_string()
                        );
                    }
                }
                values.iter().map(String::as_str).collect()
            }
            FilterOp::Gte(value) | FilterOp::Lt(value) => vec![value],
            FilterOp::Contains(value) => {
                if !self.field.text() {
                    return Err(format!(
                        "filter[{}] does not support contains",
                        self.field.as_token()
                    ));
                }
                if value.trim().is_empty() {
                    return Err(format!(
                        "filter[{}][contains] must not be blank",
                        self.field.as_token()
                    ));
                }
                return Ok(());
            }
            FilterOp::Range { from, to } => {
                validate_value(self.field, from)?;
                validate_value(self.field, to)?;
                return validate_order(self.field, from, to);
            }
            FilterOp::None => return Ok(()),
        };
        for value in values {
            validate_value(self.field, value)?;
        }
        Ok(())
    }
}

fn canonical(field: FilterField, value: &str) -> String {
    let trimmed = value.trim();
    match field {
        FilterField::Status => TaskStatus::parse(trimmed)
            .map(TaskStatus::as_token)
            .unwrap_or(trimmed)
            .to_string(),
        FilterField::Substate => Substate::parse(trimmed)
            .map(Substate::as_token)
            .unwrap_or(trimmed)
            .to_string(),
        _ => trimmed.to_string(),
    }
}

fn validate_value(field: FilterField, value: &str) -> Result<(), String> {
    let name = field.as_token();
    if value.trim().is_empty() || value.contains(',') {
        return Err(format!(
            "filter[{name}] has an empty or comma-containing value"
        ));
    }
    match field {
        FilterField::Status if TaskStatus::parse(value).is_none() => {
            Err(format!("filter[{name}] has an unknown status {value:?}"))
        }
        FilterField::Substate if Substate::parse(value).is_none() => {
            Err(format!("filter[{name}] has an unknown substate {value:?}"))
        }
        FilterField::Priority => value
            .parse::<u8>()
            .ok()
            .filter(|number| (1..=9).contains(number))
            .map(|_| ())
            .ok_or_else(|| format!("filter[{name}] must be between 1 and 9")),
        FilterField::Version => value
            .parse::<u64>()
            .ok()
            .filter(|number| *number > 0)
            .map(|_| ())
            .ok_or_else(|| format!("filter[{name}] must be a positive version")),
        FilterField::Due
        | FilterField::CreatedAt
        | FilterField::UpdatedAt
        | FilterField::CompletedAt
            if !value.ends_with('Z') || DateTime::parse_from_rfc3339(value).is_err() =>
        {
            Err(format!("filter[{name}] must be RFC 3339 with a Z suffix"))
        }
        _ => Ok(()),
    }
}

fn validate_order(field: FilterField, from: &str, to: &str) -> Result<(), String> {
    let ordered = match field {
        FilterField::Priority | FilterField::Version => {
            match (from.parse::<u64>(), to.parse::<u64>()) {
                (Ok(a), Ok(b)) => a < b,
                _ => false,
            }
        }
        FilterField::Due
        | FilterField::CreatedAt
        | FilterField::UpdatedAt
        | FilterField::CompletedAt => match (
            DateTime::parse_from_rfc3339(from),
            DateTime::parse_from_rfc3339(to),
        ) {
            (Ok(a), Ok(b)) => a < b,
            _ => false,
        },
        _ => from < to,
    };
    if ordered {
        Ok(())
    } else {
        Err(format!("filter[{}] bounds are inverted", field.as_token()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelists_match_the_server() {
        assert!(FilterField::parse("DUE").is_some());
        assert!(FilterField::parse("id").is_none());
        assert!(FilterField::Due.rangeable());
        assert!(FilterField::Due.nullable());
        assert!(!FilterField::Status.rangeable());
        assert!(!FilterField::Status.nullable());
    }

    #[test]
    fn range_and_null_operators_are_checked_against_capabilities() {
        assert!(Filter::gte(FilterField::Priority, "3").validate().is_ok());
        assert!(
            Filter::gte(FilterField::Status, "PENDING")
                .validate()
                .is_err()
        );
        assert!(Filter::is_null(FilterField::Due).validate().is_ok());
        assert!(Filter::is_null(FilterField::Status).validate().is_err());
        let (from, to) = (9u8, 3u8);
        assert!(Filter::priority_range(from..to).validate().is_err());
        assert!(Filter::priority_range(0..10).validate().is_err());
    }

    #[test]
    fn pairs_emit_two_keys_for_a_range() {
        let filter = Filter::priority_range(3..9);
        let pairs = filter.pairs();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, "filter[priority][gte]");
        assert_eq!(pairs[1].0, "filter[priority][lt]");
    }

    #[test]
    fn text_fields_and_contains_are_whitelisted() {
        for field in [
            FilterField::Title,
            FilterField::Description,
            FilterField::Assignee,
            FilterField::Reason,
            FilterField::EstimatedDuration,
        ] {
            assert!(field.text(), "{field:?}");
            let pairs = Filter::contains(field, "TLS cert").pairs();
            assert_eq!(
                pairs[0].0,
                format!("filter[{}][contains]", field.as_token())
            );
            assert!(Filter::contains(field, "TLS cert").validate().is_ok());
        }
        for field in [
            FilterField::Status,
            FilterField::Substate,
            FilterField::Priority,
            FilterField::Due,
            FilterField::Version,
            FilterField::CreatedAt,
            FilterField::UpdatedAt,
            FilterField::CompletedAt,
        ] {
            assert!(!field.text(), "{field:?}");
            assert!(Filter::contains(field, "x").validate().is_err());
        }
        assert!(
            Filter::contains(FilterField::Title, "  ")
                .validate()
                .is_err()
        );
    }

    #[test]
    fn every_field_token_round_trips() {
        let fields = [
            FilterField::Title,
            FilterField::Description,
            FilterField::Assignee,
            FilterField::Status,
            FilterField::Substate,
            FilterField::Reason,
            FilterField::Priority,
            FilterField::Due,
            FilterField::EstimatedDuration,
            FilterField::Version,
            FilterField::CreatedAt,
            FilterField::UpdatedAt,
            FilterField::CompletedAt,
        ];
        for field in fields {
            assert_eq!(FilterField::parse(field.as_token()), Some(field));
            let upper = field.as_token().to_ascii_uppercase();
            assert_eq!(FilterField::parse(&upper), Some(field));
        }
        assert!(FilterField::parse("id").is_none());
    }

    #[test]
    fn capabilities_match_the_server_whitelist() {
        for field in [
            FilterField::Priority,
            FilterField::Due,
            FilterField::Version,
            FilterField::CreatedAt,
            FilterField::UpdatedAt,
            FilterField::CompletedAt,
        ] {
            assert!(field.rangeable(), "{field:?}");
        }
        for field in [
            FilterField::Description,
            FilterField::Assignee,
            FilterField::Reason,
            FilterField::Due,
            FilterField::EstimatedDuration,
            FilterField::CompletedAt,
        ] {
            assert!(field.nullable(), "{field:?}");
        }
        for field in [
            FilterField::Title,
            FilterField::Status,
            FilterField::Substate,
        ] {
            assert!(!field.rangeable() && !field.nullable(), "{field:?}");
        }
    }

    #[test]
    fn every_operator_has_a_wire_representation() {
        let eq = Filter::eq(FilterField::Title, "x").pairs();
        assert_eq!(
            eq,
            vec![("filter[title]".to_string(), vec!["x".to_string()])]
        );
        let list = Filter::in_values(FilterField::Status, ["PENDING", "COMPLETED"]).pairs();
        assert_eq!(list[0].0, "filter[status][in]");
        assert_eq!(list[0].1, vec!["PENDING", "COMPLETED"]);
        assert_eq!(
            Filter::gte(FilterField::Priority, "3").pairs()[0].0,
            "filter[priority][gte]"
        );
        assert_eq!(
            Filter::lt(FilterField::Version, "9").pairs()[0].0,
            "filter[version][lt]"
        );
        assert_eq!(Filter::is_null(FilterField::Due).pairs()[0].1, vec!["true"]);
        assert_eq!(
            Filter::status(TaskStatus::Pending).pairs()[0].1,
            vec!["PENDING"]
        );
        assert_eq!(
            Filter::status_in([TaskStatus::Pending, TaskStatus::Acted]).pairs()[0].1,
            vec!["PENDING", "ACTED"]
        );
        assert_eq!(
            Filter::substate(Substate::Error).pairs()[0].1,
            vec!["ERROR"]
        );
        assert_eq!(
            Filter::due_after(
                DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z")
                    .expect("timestamp")
                    .with_timezone(&Utc),
            )
            .pairs()[0]
                .1,
            vec!["2026-12-08T22:00:00Z"]
        );
        assert_eq!(
            Filter::due_before(
                DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z")
                    .expect("timestamp")
                    .with_timezone(&Utc),
            )
            .pairs()[0]
                .0,
            "filter[due][lt]"
        );
        let window = Filter::due_window(
            DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z")
                .expect("timestamp")
                .with_timezone(&Utc),
            DateTime::parse_from_rfc3339("2026-12-15T22:00:00Z")
                .expect("timestamp")
                .with_timezone(&Utc),
        );
        assert_eq!(window.pairs().len(), 2);
        assert!(window.validate().is_ok());
    }

    #[test]
    fn validation_rejects_malformed_values() {
        assert!(
            Filter::in_values(FilterField::Title, Vec::<String>::new())
                .validate()
                .is_err()
        );
        assert!(
            Filter::in_values(FilterField::Title, ["a,b"])
                .validate()
                .is_err()
        );
        assert!(Filter::eq(FilterField::Title, "").validate().is_err());
        assert!(Filter::eq(FilterField::Priority, "0").validate().is_err());
        assert!(Filter::eq(FilterField::Priority, "10").validate().is_err());
        assert!(Filter::eq(FilterField::Version, "0").validate().is_err());
        assert!(Filter::eq(FilterField::Status, "NOPE").validate().is_err());
        assert!(
            Filter::eq(FilterField::Substate, "NOPE")
                .validate()
                .is_err()
        );
        assert!(
            Filter::eq(FilterField::Due, "2026-12-08T22:00:00+00:00")
                .validate()
                .is_err()
        );
        assert!(
            Filter::eq(FilterField::Title, "a normal title")
                .validate()
                .is_ok()
        );
        let (from, to) = (
            DateTime::parse_from_rfc3339("2026-12-15T22:00:00Z")
                .expect("timestamp")
                .with_timezone(&Utc),
            DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z")
                .expect("timestamp")
                .with_timezone(&Utc),
        );
        assert!(Filter::due_window(from, to).validate().is_err());
    }
}
