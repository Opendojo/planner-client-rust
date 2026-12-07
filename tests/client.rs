//! Wire-level integration tests using a fake transport (no live server).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use planner_client::model::Substate;
use planner_client::{
    Client, ClientBuilder, ETag, Error, ErrorKind, ListOptions, Request, Response, Sort, TaskDraft,
    TaskId, TaskPatch, TaskStatus, Transport, TransportError, TransportErrorKind,
};

const ID: &str = "019963f0-1e4a-7d6b-8c12-2f5b6b7a9c01";
const KEY: &str = "planner_test_key";

#[derive(Clone, Debug)]
struct FakeTransport {
    requests: Arc<Mutex<Vec<Request>>>,
    response: Arc<Mutex<Response>>,
}

impl Default for FakeTransport {
    fn default() -> Self {
        Self {
            requests: Arc::new(Mutex::new(Vec::new())),
            response: Arc::new(Mutex::new(Response {
                status: 204,
                headers: Vec::new(),
                body: Vec::new(),
            })),
        }
    }
}

impl FakeTransport {
    fn answering(status: u16, body: impl Into<Vec<u8>>) -> Self {
        let transport = Self::default();
        let mut response = transport.response.lock().expect("lock");
        response.status = status;
        response.body = body.into();
        response.headers.push((
            "content-type".to_string(),
            "application/vnd.api+json".to_string(),
        ));
        drop(response);
        transport
    }

    fn with_header(self, name: &str, value: &str) -> Self {
        let mut response = self.response.lock().expect("lock");
        response
            .headers
            .retain(|(key, _)| !key.eq_ignore_ascii_case(name));
        response.headers.push((name.to_string(), value.to_string()));
        drop(response);
        self
    }

    fn requests(&self) -> Vec<Request> {
        self.requests.lock().expect("lock").clone()
    }
}

impl Transport for FakeTransport {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        self.requests.lock().expect("lock").push(request);
        Ok(self.response.lock().expect("lock").clone())
    }
}

fn resource_json(version: u64, status: &str) -> String {
    format!(
        r#"{{"type":"tasks","id":"{ID}","attributes":{{
            "title":"Write the report","description":null,"assignee":null,
            "status":"{status}","substate":"OK","reason":null,"priority":5,
            "due":null,"estimated_duration":null,"version":{version},
            "created_at":"2026-12-01T09:00:00Z","updated_at":"2026-12-01T09:00:00Z",
            "completed_at":null}}}}"#
    )
}

fn task_json(version: u64, status: &str) -> String {
    format!(r#"{{"data":{}}}"#, resource_json(version, status))
}

fn collection_json(version: u64, status: &str, total: u64, page: u32, size: u32) -> String {
    format!(
        r#"{{"data":[{}],"meta":{{"total":{total},"page":{page},"page_size":{size}}}}}"#,
        resource_json(version, status)
    )
}

fn error_json(status: u16, kind: &str) -> String {
    format!(
        r#"{{"errors":[{{"type":"https://planner.example/errors/{kind}",
            "title":"Error","status":{status},"detail":"safe detail",
            "instance":"/api/v1/tasks"}}]}}"#
    )
}

fn client<T: Transport>(transport: T) -> Client<T> {
    Client::new(transport, "https://planner.example/", KEY).expect("client")
}

#[tokio::test]
async fn create_task_sends_jsonapi_envelope_and_bearer_header() {
    let transport = FakeTransport::answering(201, task_json(1, "PENDING"));
    let task = client(transport.clone())
        .create_task(&TaskDraft::new("Write the report").priority(1))
        .await
        .expect("create");

    assert_eq!(task.title, "Write the report");
    assert_eq!(task.version(), 1);
    assert_eq!(task.etag().as_str(), "\"v1\"");
    assert_eq!(task.id().to_string(), ID);

    let requests = transport.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url, "https://planner.example/api/v1/tasks");
    assert_eq!(request.method, planner_client::Method::Post);
    assert!(
        request
            .headers
            .contains(&("Authorization".to_string(), format!("Bearer {KEY}")))
    );
    assert!(
        request
            .headers
            .contains(&("Accept".to_string(), "application/vnd.api+json".to_string()))
    );
    assert!(request.headers.contains(&(
        "Content-Type".to_string(),
        "application/vnd.api+json".to_string()
    )));
    assert_eq!(
        String::from_utf8_lossy(request.body.as_ref().expect("body")),
        r#"{"data":{"type":"tasks","attributes":{"title":"Write the report","priority":1}}}"#
    );
}

#[tokio::test]
async fn get_task_decodes_attributes_and_etag_version() {
    let transport = FakeTransport::answering(200, task_json(3, "IN-PROCESS"));
    let task = client(transport.clone())
        .get_task(&TaskId::parse(ID).expect("id"))
        .await
        .expect("get");

    assert_eq!(task.status, TaskStatus::InProcess);
    assert_eq!(task.substate, Substate::Ok);
    assert_eq!(
        task.created_at,
        planner_client::model::DateTime::parse_from_rfc3339("2026-12-01T09:00:00Z")
            .expect("timestamp")
            .with_timezone(&planner_client::model::Utc)
    );
    assert_eq!(task.etag().version(), 3);
    assert_eq!(
        transport.requests()[0].url,
        format!("https://planner.example/api/v1/tasks/{ID}")
    );
    assert!(
        !transport.requests()[0]
            .headers
            .iter()
            .any(|(name, _)| name == "If-Match")
    );
}

#[tokio::test]
async fn update_task_sends_if_match_and_patch_id() {
    let transport = FakeTransport::answering(200, task_json(2, "NEEDS-ACTION"));
    let id = TaskId::parse(ID).expect("id");
    let client = client(transport.clone());
    let task = client
        .update_task(
            &id,
            &TaskPatch::new().status(TaskStatus::NeedsAction),
            &ETag::from_version(1),
        )
        .await
        .expect("update");

    assert_eq!(task.version(), 2);
    let request = &transport.requests()[0];
    assert_eq!(request.method, planner_client::Method::Patch);
    assert!(
        request
            .headers
            .contains(&("If-Match".to_string(), "\"v1\"".to_string()))
    );
    assert_eq!(
        String::from_utf8_lossy(request.body.as_ref().expect("body")),
        format!(
            r#"{{"data":{{"type":"tasks","id":"{ID}","attributes":{{"status":"NEEDS-ACTION"}}}}}}"#
        )
    );
}

#[tokio::test]
async fn delete_task_sends_if_match_and_accepts_no_content() {
    let transport = FakeTransport::answering(204, Vec::new());
    client(transport.clone())
        .delete_task(
            &TaskId::parse(ID).expect("id"),
            &ETag::parse("\"v4\"").expect("etag"),
        )
        .await
        .expect("delete");

    let request = &transport.requests()[0];
    assert_eq!(request.method, planner_client::Method::Delete);
    assert_eq!(request.body, None);
    assert!(
        request
            .headers
            .contains(&("If-Match".to_string(), "\"v4\"".to_string()))
    );
}

#[tokio::test]
async fn list_tasks_encodes_bracket_query_and_page_meta() {
    let transport = FakeTransport::answering(200, collection_json(1, "PENDING", 7, 2, 25));
    let page = client(transport.clone())
        .list_tasks(
            &ListOptions::default()
                .status(TaskStatus::Pending)
                .assignee("a b&c")
                .sort(Sort::NewestFirst)
                .page(2, 25),
        )
        .await
        .expect("list");

    assert_eq!(page.tasks.len(), 1);
    assert_eq!(page.meta.total, 7);
    assert_eq!(page.meta.page, 2);
    assert_eq!(page.meta.page_size, 25);
    assert_eq!(
        transport.requests()[0].url,
        "https://planner.example/api/v1/tasks?status=PENDING&assignee=a%20b%26c&sort=-created_at&page[number]=2&page[size]=25"
    );
}

#[tokio::test]
async fn api_errors_map_to_typed_kinds() {
    for (status, kind) in [
        (400, ErrorKind::BadRequest),
        (401, ErrorKind::Unauthorized),
        (403, ErrorKind::Forbidden),
        (404, ErrorKind::NotFound),
        (409, ErrorKind::Conflict),
        (412, ErrorKind::PreconditionFailed),
        (415, ErrorKind::UnsupportedMediaType),
        (500, ErrorKind::Internal),
    ] {
        let transport = FakeTransport::answering(status, error_json(status, "some-error"));
        let error = client(transport)
            .get_task(&TaskId::parse(ID).expect("id"))
            .await
            .expect_err("error response");
        match error {
            Error::Api {
                status: got_status,
                kind: got_kind,
                problem,
            } => {
                assert_eq!(got_status, status);
                assert_eq!(got_kind, kind);
                assert_eq!(problem.detail, "safe detail");
                assert_eq!(problem.instance, "/api/v1/tasks");
            }
            other => panic!("expected typed API error, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn rate_limit_error_carries_retry_after() {
    let transport = FakeTransport::answering(429, error_json(429, "too-many-requests"))
        .with_header("Retry-After", "5");
    let error = client(transport)
        .list_tasks(&ListOptions::default())
        .await
        .expect_err("rate limited");

    assert_eq!(error.kind(), Some(ErrorKind::TooManyRequests));
    assert_eq!(error.retry_after_secs(), Some(5));
    assert!(!error.to_string().contains(KEY));
}

#[tokio::test]
async fn malformed_or_unexpected_bodies_are_decode_errors() {
    let transport = FakeTransport::answering(200, b"not json".to_vec());
    let error = client(transport)
        .get_task(&TaskId::parse(ID).expect("id"))
        .await
        .expect_err("malformed body");
    assert!(matches!(error, Error::Decode(_)));

    let transport = FakeTransport::answering(200, task_json(1, "PENDING"))
        .with_header("content-type", "text/plain");
    let error = client(transport)
        .get_task(&TaskId::parse(ID).expect("id"))
        .await
        .expect_err("wrong media type");
    assert!(matches!(error, Error::Decode(_)));
}

#[tokio::test]
async fn local_validation_prevents_a_request() {
    let transport = FakeTransport::answering(201, task_json(1, "PENDING"));
    let error = client(transport.clone())
        .create_task(&TaskDraft::new("   "))
        .await
        .expect_err("invalid draft");
    assert!(matches!(error, Error::Validation(_)));
    assert!(transport.requests().is_empty());
}

#[tokio::test]
async fn debug_output_never_contains_the_api_key() {
    let builder = ClientBuilder::new("https://planner.example", KEY).expect("builder");
    let transport = FakeTransport::default();
    let client = Client::new(transport, "https://planner.example", KEY).expect("client");
    assert!(!format!("{builder:?}").contains(KEY));
    assert!(!format!("{client:?}").contains(KEY));
}

#[tokio::test]
async fn probes_are_unauthenticated_and_openapi_uses_read_scope() {
    let transport = FakeTransport::answering(200, br#"{"status":"ready"}"#.to_vec());
    let api = client(transport.clone());
    api.health().await.expect("health");
    api.ready().await.expect("ready");

    let requests = transport.requests();
    assert_eq!(requests[0].url, "https://planner.example/healthz");
    assert_eq!(requests[1].url, "https://planner.example/readyz");
    assert!(!requests.iter().any(|request| {
        request
            .headers
            .iter()
            .any(|(name, _)| name == "Authorization")
    }));

    let transport = FakeTransport::answering(200, br#"{"openapi":"3.1.0"}"#.to_vec())
        .with_header("content-type", "application/json");
    let document = client(transport.clone())
        .openapi_document()
        .await
        .expect("openapi");
    assert_eq!(document["openapi"], "3.1.0");
    assert!(
        transport.requests()[0]
            .headers
            .iter()
            .any(|(name, _)| name == "Authorization")
    );
}

// Keep the re-exported timestamp type referenced so a breaking re-export
// change is caught by compilation.
#[test]
fn timestamp_reexport_is_available() {
    let parsed = planner_client::model::DateTime::parse_from_rfc3339("2026-12-01T09:00:00Z")
        .expect("timestamp");
    assert_eq!(
        parsed.timestamp(),
        planner_client::model::DateTime::parse_from_rfc3339("2026-12-01T09:00:00Z")
            .expect("timestamp")
            .timestamp()
    );
}

#[derive(Clone, Debug)]
struct FailingTransport {
    failure: TransportError,
}

impl Transport for FailingTransport {
    async fn send(&self, _request: Request) -> Result<Response, TransportError> {
        Err(self.failure.clone())
    }
}

#[tokio::test]
async fn unmapped_5xx_statuses_fold_into_upstream_unavailable() {
    for status in [502, 503, 504] {
        let transport = FakeTransport::answering(status, error_json(status, "upstream"));
        let error = client(transport)
            .get_task(&TaskId::parse(ID).expect("id"))
            .await
            .expect_err("server error");
        assert!(error.is_server_error(), "{status}");
        assert!(error.is_upstream_unavailable(), "{status}");
        assert!(error.is_retryable(), "{status}");
        assert!(!error.is_tls_error(), "{status}");
        assert_eq!(error.retry_after(), None);
    }
}

#[tokio::test]
async fn transport_failures_are_classified_for_tool_error_mapping() {
    let timeout = client(FailingTransport {
        failure: TransportError::with_kind(TransportErrorKind::Timeout, "timed out"),
    })
    .health()
    .await
    .expect_err("timeout");
    assert!(matches!(timeout, Error::Transport(_)));
    assert!(timeout.is_upstream_unavailable());
    assert!(timeout.is_retryable());
    assert!(!timeout.is_tls_error());

    let tls = client(FailingTransport {
        failure: TransportError::with_kind(TransportErrorKind::Tls, "bad certificate"),
    })
    .health()
    .await
    .expect_err("tls failure");
    assert!(tls.is_tls_error());
    assert!(!tls.is_upstream_unavailable());
    assert!(!tls.is_retryable());
}

#[tokio::test]
async fn retry_after_is_exposed_as_a_duration() {
    let transport = FakeTransport::answering(429, error_json(429, "too-many-requests"))
        .with_header("Retry-After", "7");
    let error = client(transport)
        .list_tasks(&ListOptions::default())
        .await
        .expect_err("rate limited");
    assert_eq!(error.retry_after(), Some(Duration::from_secs(7)));
}
