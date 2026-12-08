//! The typed client for the planner-server v1 API.

use serde::de::DeserializeOwned;

#[cfg(feature = "reqwest")]
use crate::ReqwestTransport;
use crate::client_builder::{ClientBuilder, Secret, USER_AGENT};
use crate::error::{Error, ErrorKind};
use crate::etag::ETag;
use crate::model::{ListOptions, Task, TaskDraft, TaskId, TaskPage, TaskPatch};
use crate::transport::{Method, Request, Response, Transport};
use crate::wire;

const TASKS_PATH: &str = "/api/v1/tasks";

/// A client for one planner-server installation.
///
/// All methods take typed inputs and return typed results; HTTP failures
/// become [`Error::Api`] with the problem-detail members preserved.
#[derive(Clone, Debug)]
pub struct Client<T> {
    transport: T,
    base_url: String,
    api_key: Secret,
}

#[cfg(feature = "reqwest")]
impl Client<ReqwestTransport> {
    /// Start building a client with the bundled reqwest transport.
    pub fn builder(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Result<ClientBuilder, Error> {
        ClientBuilder::new(base_url, api_key)
    }
}

impl<T: Transport> Client<T> {
    /// Build a client with a custom transport.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the base URL or API key is invalid.
    pub fn new(
        transport: T,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Result<Self, Error> {
        let builder = ClientBuilder::new(base_url, api_key)?;
        Ok(Self {
            transport,
            base_url: builder.base_url,
            api_key: builder.api_key,
        })
    }

    /// Liveness probe (`GET /healthz`).
    pub async fn health(&self) -> Result<(), Error> {
        self.probe("/healthz").await
    }

    /// Readiness probe (`GET /readyz`); the server checks storage.
    pub async fn ready(&self) -> Result<(), Error> {
        self.probe("/readyz").await
    }

    /// Fetch the generated OpenAPI document (`GET /api/v1/openapi.json`).
    pub async fn openapi_document(&self) -> Result<serde_json::Value, Error> {
        let response = self
            .send(Method::Get, "/api/v1/openapi.json", "", None, None, true)
            .await?;
        self.decode(&response)
    }

    /// List tasks with optional filters and pagination.
    ///
    /// Invalid queries are rejected locally as [`Error::Validation`] before
    /// any request is sent (AGENTS.md §9 / upstream ADR-0021).
    pub async fn list_tasks(&self, options: &ListOptions) -> Result<TaskPage, Error> {
        options.validate().map_err(Error::Validation)?;
        let response = self
            .send(
                Method::Get,
                TASKS_PATH,
                &options.query_string(),
                None,
                None,
                true,
            )
            .await?;
        let document: wire::CollectionDoc = self.decode(&response)?;
        document.into_page()
    }

    /// Create a task (`POST /api/v1/tasks`).
    pub async fn create_task(&self, draft: &TaskDraft) -> Result<Task, Error> {
        draft.validate().map_err(Error::Validation)?;
        let body = serde_json::to_vec(&wire::CreateEnvelope::new(draft))
            .map_err(|error| Error::Decode(error.to_string()))?;
        let response = self
            .send(Method::Post, TASKS_PATH, "", Some(body), None, true)
            .await?;
        let document: wire::SingleDoc = self.decode(&response)?;
        document.into_task()
    }

    /// Fetch one task (`GET /api/v1/tasks/{id}`).
    pub async fn get_task(&self, id: &TaskId) -> Result<Task, Error> {
        let path = format!("{TASKS_PATH}/{id}");
        let response = self.send(Method::Get, &path, "", None, None, true).await?;
        let document: wire::SingleDoc = self.decode(&response)?;
        document.into_task()
    }

    /// Partially update a task (`PATCH /api/v1/tasks/{id}`, `If-Match` required).
    pub async fn update_task(
        &self,
        id: &TaskId,
        patch: &TaskPatch,
        etag: &ETag,
    ) -> Result<Task, Error> {
        patch.validate().map_err(Error::Validation)?;
        let body = serde_json::to_vec(&wire::PatchEnvelope::new(*id, patch))
            .map_err(|error| Error::Decode(error.to_string()))?;
        let path = format!("{TASKS_PATH}/{id}");
        let response = self
            .send(Method::Patch, &path, "", Some(body), Some(etag), true)
            .await?;
        let document: wire::SingleDoc = self.decode(&response)?;
        document.into_task()
    }

    /// Delete a task (`DELETE /api/v1/tasks/{id}`, `If-Match` required).
    pub async fn delete_task(&self, id: &TaskId, etag: &ETag) -> Result<(), Error> {
        let path = format!("{TASKS_PATH}/{id}");
        let _ = self
            .send(Method::Delete, &path, "", None, Some(etag), true)
            .await?;
        Ok(())
    }

    async fn probe(&self, path: &str) -> Result<(), Error> {
        let _ = self.send(Method::Get, path, "", None, None, false).await?;
        Ok(())
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        query: &str,
        body: Option<Vec<u8>>,
        if_match: Option<&ETag>,
        authenticated: bool,
    ) -> Result<Response, Error> {
        let suffix = if query.is_empty() {
            String::new()
        } else {
            format!("?{query}")
        };
        let mut headers = vec![
            ("Accept".to_string(), wire::JSONAPI_MEDIA_TYPE.to_string()),
            ("User-Agent".to_string(), USER_AGENT.to_string()),
        ];
        if authenticated {
            headers.push((
                "Authorization".to_string(),
                format!("Bearer {}", self.api_key.0),
            ));
        }
        if body.is_some() {
            headers.push((
                "Content-Type".to_string(),
                wire::JSONAPI_MEDIA_TYPE.to_string(),
            ));
        }
        if let Some(etag) = if_match {
            headers.push(("If-Match".to_string(), etag.as_str().to_string()));
        }
        let response = self
            .transport
            .send(Request {
                method,
                url: format!("{}{path}{suffix}", self.base_url),
                headers,
                body,
            })
            .await?;
        if (200..300).contains(&response.status) {
            Ok(response)
        } else {
            Err(Self::api_error(&response))
        }
    }

    fn api_error(response: &Response) -> Error {
        let mut problem = wire::parse_problem(&response.body).unwrap_or_default();
        if response.status == 429 {
            problem.retry_after_secs = response
                .header("retry-after")
                .and_then(|value| value.trim().parse::<u64>().ok());
        }
        let status = response.status;
        match ErrorKind::from_status(status) {
            Some(kind) => Error::Api {
                status,
                kind,
                problem,
            },
            None => Error::UnexpectedStatus {
                status,
                problem: (!problem.detail.is_empty()).then_some(problem),
            },
        }
    }

    fn decode<D: DeserializeOwned>(&self, response: &Response) -> Result<D, Error> {
        if let Some(content_type) = response.header("content-type") {
            let value = content_type.to_ascii_lowercase();
            if !value.starts_with(wire::JSONAPI_MEDIA_TYPE)
                && !value.starts_with("application/json")
            {
                return Err(Error::Decode(format!(
                    "unexpected response media type {value:?}"
                )));
            }
        }
        serde_json::from_slice(&response.body).map_err(|error| Error::Decode(error.to_string()))
    }
}
