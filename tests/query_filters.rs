//! Contract tests for the planner-server 0.3.0 filter/sort grammar.

use std::sync::{Arc, Mutex};

use planner_client::model::{DateTime, Utc};
use planner_client::{
    Client, Error, Filter, FilterField, ListOptions, Request, Response, Sort, SortField, SortKey,
    SortSpec, TaskStatus, TextSearch, Transport, TransportError,
};

#[derive(Clone, Debug)]
struct Capture {
    requests: Arc<Mutex<Vec<Request>>>,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Transport for Capture {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        self.requests.lock().expect("lock").push(request);
        Ok(Response {
            status: 200,
            headers: vec![(
                "content-type".to_string(),
                "application/vnd.api+json".to_string(),
            )],
            body: br#"{"data":[],"meta":{"total":0,"page":1,"page_size":10}}"#.to_vec(),
        })
    }
}

fn query(capture: &Capture) -> String {
    let requests = capture.requests.lock().expect("lock");
    assert_eq!(requests.len(), 1);
    requests[0]
        .url
        .strip_prefix("https://planner.example/api/v1/tasks?")
        .expect("query")
        .to_string()
}

fn instant(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .expect("timestamp")
        .with_timezone(&Utc)
}

#[tokio::test]
async fn legacy_query_string_is_unchanged() {
    let transport = Capture::default();
    let options = ListOptions::default()
        .status(TaskStatus::Pending)
        .assignee("ada")
        .sort(Sort::NewestFirst)
        .page(1, 10);
    client_with(&transport)
        .list_tasks(&options)
        .await
        .expect("list");
    assert_eq!(
        query(&transport),
        "status=PENDING&assignee=ada&sort=-created_at&page[number]=1&page[size]=10"
    );
}

fn client_with(transport: &Capture) -> Client<Capture> {
    Client::new(transport.clone(), "https://planner.example", "planner_key").expect("client")
}

#[tokio::test]
async fn generic_filters_and_multi_sort_use_the_server_grammar() {
    let transport = Capture::default();
    let options = ListOptions::default()
        .filter(Filter::status_in([
            TaskStatus::Pending,
            TaskStatus::InProcess,
        ]))
        .filter(Filter::priority_range(3..9))
        .filter(Filter::due_window(
            instant("2026-12-08T22:00:00Z"),
            instant("2026-12-15T22:00:00Z"),
        ))
        .filter(Filter::is_null(FilterField::CompletedAt))
        .sort_by(
            SortSpec::new([
                SortKey::asc(SortField::Due),
                SortKey::desc(SortField::CreatedAt),
            ])
            .expect("sort spec"),
        )
        .page(1, 10);
    client_with(&transport)
        .list_tasks(&options)
        .await
        .expect("list");
    assert_eq!(
        query(&transport),
        concat!(
            "filter[status][in]=PENDING,IN-PROCESS",
            "&filter[priority][gte]=3&filter[priority][lt]=9",
            "&filter[due][gte]=2026-12-08T22:00:00Z",
            "&filter[due][lt]=2026-12-15T22:00:00Z",
            "&filter[completed_at][none]=true",
            "&sort=due,-created_at",
            "&page[number]=1&page[size]=10"
        )
    );
}

#[tokio::test]
async fn exact_and_null_filters_encode_literal_brackets() {
    let transport = Capture::default();
    let options = ListOptions::default()
        .filter(Filter::eq(FilterField::Assignee, "ada"))
        .filter(Filter::is_null(FilterField::Due));
    client_with(&transport)
        .list_tasks(&options)
        .await
        .expect("list");
    assert_eq!(
        query(&transport),
        "filter[assignee]=ada&filter[due][none]=true"
    );
}

#[tokio::test]
async fn invalid_queries_fail_locally_without_a_request() {
    let cases: Vec<ListOptions> = vec![
        ListOptions::default()
            .status(TaskStatus::Pending)
            .filter(Filter::eq(FilterField::Status, "PENDING")),
        ListOptions::default().filter({
            let (from, to) = (9u8, 3u8);
            Filter::priority_range(from..to)
        }),
        ListOptions::default()
            .filter(Filter::is_null(FilterField::Due))
            .filter(Filter::due_after(instant("2026-12-08T22:00:00Z"))),
        ListOptions::default().filter(Filter::eq(FilterField::Status, "NOPE")),
        ListOptions::default().filter(Filter::eq(FilterField::Due, "2026-12-08T22:00:00+00:00")),
        ListOptions::default().filter(Filter::gte(FilterField::Status, "PENDING")),
        ListOptions::default().filter(Filter::is_null(FilterField::Status)),
        (0..21).fold(ListOptions::default(), |options, i| {
            options.filter(Filter::eq(FilterField::Title, format!("t{i}")))
        }),
    ];
    for options in cases {
        let transport = Capture::default();
        let error = client_with(&transport)
            .list_tasks(&options)
            .await
            .expect_err("invalid query");
        assert!(matches!(error, Error::Validation(_)), "{error}");
        assert!(transport.requests.lock().expect("lock").is_empty());
    }
}

#[tokio::test]
async fn contains_and_token_search_use_the_server_grammar() {
    let transport = Capture::default();
    let options = ListOptions::default()
        .filter(Filter::contains(FilterField::Title, "TLS cert"))
        .search(TextSearch::new("  Rotate   CERTificates ").expect("search"))
        .sort_by(SortSpec::new([SortKey::desc(SortField::Score)]).expect("sort"));
    client_with(&transport)
        .list_tasks(&options)
        .await
        .expect("list");
    assert_eq!(
        query(&transport),
        "q=Rotate%20%20%20CERTificates&filter[title][contains]=TLS%20cert&sort=-score"
    );
}

#[tokio::test]
async fn search_explicit_sort_keeps_the_callers_order() {
    let transport = Capture::default();
    let options = ListOptions::default()
        .search(TextSearch::new("two words").expect("search"))
        .sort_by(SortSpec::new([SortKey::asc(SortField::Due)]).expect("sort"))
        .filter(Filter::contains(FilterField::Assignee, "ada"));
    client_with(&transport)
        .list_tasks(&options)
        .await
        .expect("list");
    assert_eq!(
        query(&transport),
        "q=two%20words&filter[assignee][contains]=ada&sort=due"
    );
}

#[tokio::test]
async fn invalid_search_queries_fail_locally() {
    let cases: Vec<ListOptions> = vec![
        ListOptions::default().filter(Filter::contains(FilterField::Status, "PENDING")),
        ListOptions::default().filter(Filter::contains(FilterField::Title, "  ")),
        ListOptions::default()
            .sort_by(SortSpec::new([SortKey::desc(SortField::Score)]).expect("sort")),
    ];
    for options in cases {
        let transport = Capture::default();
        let error = client_with(&transport)
            .list_tasks(&options)
            .await
            .expect_err("invalid search query");
        assert!(matches!(error, Error::Validation(_)), "{error}");
        assert!(transport.requests.lock().expect("lock").is_empty());
    }

    assert!(TextSearch::new("x".repeat(257)).is_err());
    assert!(TextSearch::new(["x"; 11].join(" ")).is_err());
    assert!(TextSearch::new("x".repeat(65)).is_err());
    assert!(TextSearch::new("   ").is_err());
}

#[test]
fn sort_spec_caps_keys_and_rejects_unknown_fields() {
    assert!(
        SortSpec::new([
            SortKey::asc(SortField::Title),
            SortKey::asc(SortField::Priority),
            SortKey::asc(SortField::Due),
        ])
        .is_ok()
    );
    assert!(
        SortSpec::new([
            SortKey::asc(SortField::Title),
            SortKey::asc(SortField::Priority),
            SortKey::asc(SortField::Due),
            SortKey::asc(SortField::Version),
        ])
        .is_err()
    );
    assert!(SortSpec::new(Vec::<SortKey>::new()).is_err());
}
