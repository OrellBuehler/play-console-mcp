mod common;
use common::*;
use play_console_mcp::tools::reviews::register;
use serde_json::json;

#[tokio::test]
async fn list_reviews_hits_the_reviews_endpoint_with_a_page_size() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"reviews": [{
        "reviewId": "r1", "authorName": "Ada",
        "comments": [{"userComment": {"text": "Great app", "starRating": 5}}]
    }]}))])
    .await;
    let res = e.call("list_reviews", json!({})).await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/androidpublisher/v3/applications/com.acme.app/reviews"
    );
    assert_eq!(e.query(0, "maxResults").await.as_deref(), Some("50"));
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(
        payload["reviews"][0]["comments"][0]["userComment"]["starRating"],
        5
    );
}

#[tokio::test]
async fn list_reviews_follows_next_page_token_until_the_limit_is_reached() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"reviews": [{"reviewId": "r1"}, {"reviewId": "r2"}], "tokenPagination": {"nextPageToken": "page2"}})),
        ok(json!({"reviews": [{"reviewId": "r3"}]})),
    ])
    .await;
    let res = e.call("list_reviews", json!({"limit": 3})).await;
    assert_eq!(e.requests().await.len(), 2);
    assert_eq!(e.query(1, "token").await.as_deref(), Some("page2"));
    assert_eq!(e.query(1, "maxResults").await.as_deref(), Some("1"));
    assert_eq!(parsed(&res)["count"], 3);
}

#[tokio::test]
async fn list_reviews_passes_the_translation_language_and_package_override() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"reviews": []}))]).await;
    e.call(
        "list_reviews",
        json!({"package_name": "com.other.app", "translation_language": "en"}),
    )
    .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/androidpublisher/v3/applications/com.other.app/reviews"
    );
    assert_eq!(
        e.query(0, "translationLanguage").await.as_deref(),
        Some("en")
    );
}

#[tokio::test]
async fn get_review_fetches_one_review_by_id() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"reviewId": "r1"}))]).await;
    e.call("get_review", json!({"review_id": "r1"})).await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/androidpublisher/v3/applications/com.acme.app/reviews/r1"
    );
}

#[tokio::test]
async fn reply_to_review_posts_the_reply_text_to_the_reply_endpoint() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"result": {"replyText": "Thanks!"}}))])
        .await;
    let res = e
        .call(
            "reply_to_review",
            json!({"review_id": "r1", "reply_text": "Thanks!"}),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(
        requests[0].url.path(),
        "/androidpublisher/v3/applications/com.acme.app/reviews/r1:reply"
    );
    assert_eq!(e.body(0).await, json!({"replyText": "Thanks!"}));
    assert_eq!(parsed(&res)["result"]["replyText"], "Thanks!");
    assert_eq!(parsed(&res)["reviewId"], "r1");
}

#[tokio::test]
async fn reply_to_review_caps_the_reply_at_350_characters() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    let long = e
        .call(
            "reply_to_review",
            json!({"review_id": "r1", "reply_text": "x".repeat(351)}),
        )
        .await;
    assert!(long.is_error);
    assert!(long
        .text
        .contains("Too big: expected string to have <=350 characters at reply_text"));
    let none = e
        .call(
            "reply_to_review",
            json!({"review_id": "r1", "reply_text": ""}),
        )
        .await;
    assert!(none.is_error);
    assert!(e.requests().await.is_empty());
    let fine = e
        .call(
            "reply_to_review",
            json!({"review_id": "r1", "reply_text": "x".repeat(350)}),
        )
        .await;
    assert!(!fine.is_error);
}

#[test]
fn registers_reply_to_review_only_when_writes_are_allowed() {
    assert_eq!(
        names(register, false, false),
        ["list_reviews", "get_review"]
    );
    assert_eq!(names(register, false, true), ["list_reviews", "get_review"]);
    assert_eq!(
        names(register, true, false),
        ["list_reviews", "get_review", "reply_to_review"]
    );
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("list_reviews", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
}

#[tokio::test]
async fn upstream_errors_carry_status_and_body() {
    let e = default_env(register).await;
    e.script(vec![status(403, "The caller does not have permission")])
        .await;
    let res = e.call("get_review", json!({"review_id": "r1"})).await;
    assert!(res.is_error);
    assert_eq!(
        res.text,
        "Error: 403 Forbidden: The caller does not have permission"
    );
}
