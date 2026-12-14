mod common;
use common::*;
use play_console_mcp::error::Error;
use play_console_mcp::play::client::Query;
use play_console_mcp::play::edits::{read_with_edit, with_edit, EditOptions};
use serde_json::json;

const BASE: &str = "/androidpublisher/v3/applications/com.acme.app/edits";

#[tokio::test]
async fn read_with_edit_always_deletes_the_edit_even_when_the_read_fails() {
    let s = wiremock::MockServer::start().await;
    let ctx = ctx_for(&s, Some("com.acme.app"), true, true);
    let e = Env {
        server: s,
        registry: play_console_mcp::registry::Registry::new(ctx.clone()),
    };
    e.script(vec![ok(json!({"id": "e/1"})), status(500, "boom"), empty()])
        .await;
    let client = &ctx.client;
    let res = read_with_edit(client, "com.acme.app", |base| async move {
        client.get(&format!("{base}/tracks"), Query::new()).await
    })
    .await;
    assert_eq!(
        res.unwrap_err().to_string(),
        "Error: 500 Internal Server Error: boom"
    );
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}"),
            format!("GET {BASE}/e%2F1/tracks"),
            format!("DELETE {BASE}/e%2F1"),
        ]
    );
}

#[tokio::test]
async fn with_edit_commits_with_review_options_in_order() {
    let s = wiremock::MockServer::start().await;
    let ctx = ctx_for(&s, Some("com.acme.app"), true, true);
    let e = Env {
        server: s,
        registry: play_console_mcp::registry::Registry::new(ctx.clone()),
    };
    e.script(vec![ok(json!({"id": "e2"})), empty()]).await;
    let opts = EditOptions {
        validate_only: false,
        changes_not_sent_for_review: true,
        changes_in_review_behavior: Some("ERROR_IF_IN_REVIEW".into()),
    };
    let (v, committed) = with_edit(&ctx.client, "com.acme.app", |_| async { Ok(7) }, &opts)
        .await
        .unwrap();
    assert_eq!((v, committed), (7, true));
    assert_eq!(
        e.calls().await,
        [format!("POST {BASE}"), format!("POST {BASE}/e2:commit")]
    );
    let requests = e.requests().await;
    assert_eq!(
        requests[1].url.query(),
        Some("changesNotSentForReview=true&changesInReviewBehavior=ERROR_IF_IN_REVIEW")
    );
    assert_eq!(requests[1].headers.get("content-length").unwrap(), "0");
    assert_eq!(e.body(0).await, json!({}));
}

#[tokio::test]
async fn with_edit_deletes_the_edit_when_the_mutation_fails() {
    let s = wiremock::MockServer::start().await;
    let ctx = ctx_for(&s, Some("com.acme.app"), true, true);
    let e = Env {
        server: s,
        registry: play_console_mcp::registry::Registry::new(ctx.clone()),
    };
    e.script(vec![ok(json!({"id": "e3"})), empty()]).await;
    let res = with_edit(
        &ctx.client,
        "com.acme.app",
        |_| async { Err::<(), _>(Error::new("nope")) },
        &EditOptions::default(),
    )
    .await;
    assert_eq!(res.unwrap_err().to_string(), "Error: nope");
    assert_eq!(
        e.calls().await,
        [format!("POST {BASE}"), format!("DELETE {BASE}/e3")]
    );
}
