//! Typed Rust client for the `planner-server` v1 HTTP API.
//!
//! The crate speaks the upstream wire contract exactly: JSON:API 1.1
//! envelopes (`application/vnd.api+json`), Bearer API keys, `ETag` /
//! `If-Match` conditional writes, and RFC 9457 problem details nested in
//! JSON:API `errors` objects. The domain types in [`model`] mirror
//! `planner-server/AGENTS.md` §7 and `openapi/planner.openapi.yaml`.
//!
//! # Example
//!
//! ```
//! use planner_client::{TaskDraft, TaskStatus};
//!
//! let draft = TaskDraft::new("Write the report")
//!     .priority(1)
//!     .status(TaskStatus::NeedsAction);
//! assert_eq!(draft.title, "Write the report");
//! ```
//!
//! # Transports
//!
//! `Client<T>` is generic over [`Transport`]. With the default `reqwest`
//! feature, `Client::builder` builds an HTTPS client backed by rustls.
//! Disable default features and implement [`Transport`] yourself to use a
//! different HTTP stack or runtime.
//!
//! The API key is only ever placed in an `Authorization` header; its `Debug`
//! representation is redacted. A self-signed upstream can be trusted through
//! `ClientBuilder::ca_file` / `ca_pem` — TLS verification is never disabled.
//!
//! `ListOptions` supports the upstream 0.3 filter/sort grammar through the
//! typed `Filter` and `SortSpec` APIs; invalid queries are rejected locally
//! before a request is sent, and the 0.2 aliases remain available. Server 0.4
//! text search is available through `Filter::contains` and `TextSearch` (with
//! `SortField::Score` for relevance ordering).
//!
//! Errors expose consumer-friendly predicates: `Error::is_server_error`,
//! `Error::is_upstream_unavailable`, `Error::is_tls_error`,
//! `Error::is_retryable`, and `Error::retry_after`. The library never retries
//! implicitly; retry policy belongs to the calling application.

pub mod model;

mod client;
mod client_builder;
mod error;
mod etag;
mod wire;

pub mod transport;

#[cfg(feature = "reqwest")]
pub mod reqwest_transport;

pub use client::Client;
pub use client_builder::ClientBuilder;
pub use error::{Error, ErrorKind, Problem};
pub use etag::ETag;
pub use model::{
    Filter, FilterField, FilterOp, ListOptions, MAX_FILTERS, MAX_PAGE_SIZE, MAX_QUERY_CHARS,
    MAX_TOKEN_CHARS, MAX_TOKENS, PageMeta, Sort, SortField, SortKey, SortSpec, Substate, Task,
    TaskAttributes, TaskDraft, TaskId, TaskPage, TaskPatch, TaskStatus, TextSearch,
};
#[cfg(feature = "reqwest")]
pub use reqwest_transport::ReqwestTransport;
pub use transport::{Method, Request, Response, Transport, TransportError, TransportErrorKind};
