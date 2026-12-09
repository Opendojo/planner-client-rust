//! Pure domain model for planned tasks (upstream AGENTS.md §7).
//!
//! This module performs no I/O and knows nothing about HTTP or transports.
//! It re-exports the types used by the client API.

mod filter;
mod id;
mod query;
mod search;
mod sort;
mod status;
mod task;
mod task_patch;
mod time;

pub use filter::{Filter, FilterField, FilterOp};
pub use id::TaskId;
pub use query::{ListOptions, MAX_FILTERS, MAX_PAGE_SIZE, PageMeta, TaskPage};
pub use search::{MAX_QUERY_CHARS, MAX_TOKEN_CHARS, MAX_TOKENS, TextSearch};
pub use sort::{Sort, SortField, SortKey, SortSpec};
pub use status::{Substate, TaskStatus};
pub use task::{Task, TaskAttributes, TaskDraft};
pub use task_patch::TaskPatch;

// Re-exported so callers do not need a direct `chrono` dependency when
// setting an optional due instant.
pub use chrono::{DateTime, Utc};
