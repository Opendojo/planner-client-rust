//! Sort keys for task lists (legacy alias and upstream ADR-0021 spec).

/// Legacy single-token ordering, kept for 0.2 compatibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// Oldest created first — the server default (`sort=created_at`).
    #[default]
    OldestFirst,
    /// Newest created first (`sort=-created_at`).
    NewestFirst,
}

impl Sort {
    /// The canonical legacy wire token.
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::OldestFirst => "created_at",
            Self::NewestFirst => "-created_at",
        }
    }
}

/// A stored column that may be used as a sort key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortField {
    /// Title (lexicographic).
    Title,
    /// Free-form assignee.
    Assignee,
    /// iCalendar status token.
    Status,
    /// RFC 10051 substate token.
    Substate,
    /// Priority.
    Priority,
    /// RFC 3339 UTC due instant (`NULLS LAST`).
    Due,
    /// Optimistic-concurrency version.
    Version,
    /// Creation instant.
    CreatedAt,
    /// Last-mutation instant.
    UpdatedAt,
    /// Completion instant (`NULLS LAST`).
    CompletedAt,
    /// Server-generated UUIDv7 id.
    Id,
    /// Relevance score from `q` (only valid with a text search, ADR-0022).
    Score,
}

impl SortField {
    /// The canonical wire token (the stored column name).
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Assignee => "assignee",
            Self::Status => "status",
            Self::Substate => "substate",
            Self::Priority => "priority",
            Self::Due => "due",
            Self::Version => "version",
            Self::CreatedAt => "created_at",
            Self::UpdatedAt => "updated_at",
            Self::CompletedAt => "completed_at",
            Self::Id => "id",
            Self::Score => "score",
        }
    }

    /// Parse a wire token case-insensitively.
    pub fn parse(token: &str) -> Option<Self> {
        match token
            .trim()
            .trim_start_matches('-')
            .to_ascii_lowercase()
            .as_str()
        {
            "title" => Some(Self::Title),
            "assignee" => Some(Self::Assignee),
            "status" => Some(Self::Status),
            "substate" => Some(Self::Substate),
            "priority" => Some(Self::Priority),
            "due" => Some(Self::Due),
            "version" => Some(Self::Version),
            "created_at" => Some(Self::CreatedAt),
            "updated_at" => Some(Self::UpdatedAt),
            "completed_at" => Some(Self::CompletedAt),
            "id" => Some(Self::Id),
            "score" => Some(Self::Score),
            _ => None,
        }
    }
}

/// One ordered sort key and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortKey {
    pub(crate) field: SortField,
    pub(crate) descending: bool,
}

impl SortKey {
    /// Ascending sort by `field`.
    pub const fn asc(field: SortField) -> Self {
        Self {
            field,
            descending: false,
        }
    }

    /// Descending sort by `field`.
    pub const fn desc(field: SortField) -> Self {
        Self {
            field,
            descending: true,
        }
    }
}

/// An ordered list of sort keys (at most [`Self::MAX_KEYS`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortSpec(Vec<SortKey>);

impl SortSpec {
    /// Maximum number of keys the server accepts.
    pub const MAX_KEYS: usize = 3;

    /// Build a sort specification.
    ///
    /// # Errors
    ///
    /// Returns a message for an empty list or more than [`Self::MAX_KEYS`].
    pub fn new(keys: impl IntoIterator<Item = SortKey>) -> Result<Self, String> {
        let keys: Vec<SortKey> = keys.into_iter().collect();
        if keys.is_empty() {
            return Err("sort specification must have at least one key".to_string());
        }
        if keys.len() > Self::MAX_KEYS {
            return Err(format!(
                "sort specification allows at most {} keys",
                Self::MAX_KEYS
            ));
        }
        Ok(Self(keys))
    }

    /// Whether `score` is one of the keys (only valid with `q`).
    pub(crate) fn uses_score(&self) -> bool {
        self.0.iter().any(|key| key.field == SortField::Score)
    }

    /// The comma-separated server token (`-field` means descending).
    pub(crate) fn as_token(&self) -> String {
        self.0
            .iter()
            .map(|key| {
                let token = key.field.as_token();
                if key.descending {
                    format!("-{token}")
                } else {
                    token.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_fields_parse_and_render() {
        assert_eq!(SortField::parse("-CREATED_AT"), Some(SortField::CreatedAt));
        assert_eq!(SortField::parse("nope"), None);
        assert_eq!(Sort::NewestFirst.as_token(), "-created_at");
    }

    #[test]
    fn every_sort_field_token_round_trips() {
        let fields = [
            SortField::Title,
            SortField::Assignee,
            SortField::Status,
            SortField::Substate,
            SortField::Priority,
            SortField::Due,
            SortField::Version,
            SortField::CreatedAt,
            SortField::UpdatedAt,
            SortField::CompletedAt,
            SortField::Id,
            SortField::Score,
        ];
        for field in fields {
            assert_eq!(SortField::parse(field.as_token()), Some(field));
            let descending = format!("-{}", field.as_token());
            assert_eq!(SortField::parse(&descending), Some(field));
        }
        assert_eq!(Sort::OldestFirst.as_token(), "created_at");
    }

    #[test]
    fn descending_keys_render_with_a_minus() {
        let spec = SortSpec::new([SortKey::desc(SortField::Due), SortKey::asc(SortField::Id)])
            .expect("spec");
        assert_eq!(spec.as_token(), "-due,id");
    }

    #[test]
    fn spec_renders_multiple_keys_and_enforces_the_cap() {
        let spec = SortSpec::new([
            SortKey::asc(SortField::Due),
            SortKey::desc(SortField::CreatedAt),
        ])
        .expect("spec");
        assert_eq!(spec.as_token(), "due,-created_at");
        assert!(SortSpec::new([]).is_err());
        assert!(
            SortSpec::new([
                SortKey::asc(SortField::Title),
                SortKey::asc(SortField::Priority),
                SortKey::asc(SortField::Due),
                SortKey::asc(SortField::Version),
            ])
            .is_err()
        );
    }
}
