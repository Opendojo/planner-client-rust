//! Opt-in compatibility test against a running planner-server 0.2.x.
//!
//! This test never runs in normal CI: it is `#[ignore]`d and requires the
//! caller to supply a base URL and an API key. See README §Development.

#![cfg(feature = "reqwest")]

use std::time::{SystemTime, UNIX_EPOCH};

use planner_client::{
    Client, ClientBuilder, ErrorKind, ListOptions, TaskDraft, TaskPatch, TaskStatus,
};

fn configuration() -> Option<(String, String)> {
    let base_url = std::env::var("PLANNER_BASE_URL").ok()?;
    let api_key = std::env::var("PLANNER_API_KEY").ok()?;
    Some((base_url, api_key))
}

#[tokio::test]
#[ignore = "requires a live planner-server: set PLANNER_BASE_URL and PLANNER_API_KEY"]
async fn live_crud_roundtrip_with_etag() {
    let Some((base_url, api_key)) = configuration() else {
        eprintln!("skipped: PLANNER_BASE_URL and PLANNER_API_KEY are not set");
        return;
    };
    let builder = ClientBuilder::new(&base_url, &api_key).expect("client configuration");
    let client = builder.build().expect("client build");

    client.health().await.expect("health probe");
    client.ready().await.expect("readiness probe");

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let created = client
        .create_task(&TaskDraft::new(format!(
            "client-rust compatibility {nonce}"
        )))
        .await
        .expect("create task");
    assert_eq!(created.version(), 1);

    let fetched = client
        .get_task(&created.id())
        .await
        .expect("fetch created task");
    assert_eq!(fetched.etag(), created.etag());
    assert_eq!(fetched.title, created.title);

    let updated = client
        .update_task(
            &fetched.id(),
            &TaskPatch::new().status(TaskStatus::NeedsAction),
            &fetched.etag(),
        )
        .await
        .expect("update task");
    assert_eq!(updated.status, TaskStatus::NeedsAction);
    assert_eq!(updated.version(), fetched.version() + 1);
    assert_ne!(updated.etag(), fetched.etag());

    let page = client
        .list_tasks(&ListOptions::default().page(1, 10))
        .await
        .expect("list tasks");
    assert!(page.meta.total >= 1);

    client
        .delete_task(&updated.id(), &updated.etag())
        .await
        .expect("delete task");
    let error = client
        .get_task(&updated.id())
        .await
        .expect_err("deleted task must be gone");
    assert_eq!(error.kind(), Some(ErrorKind::NotFound));

    let _: &Client<planner_client::ReqwestTransport> = &client;
}
