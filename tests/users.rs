mod common;
use common::*;
use play_console_mcp::play::auth::TokenProvider;
use play_console_mcp::play::client::{GooglePlayClient, Http, Urls};
use play_console_mcp::registry::{Ctx, CtxInner, Registry};
use play_console_mcp::tools::users::register;
use serde_json::json;
use std::sync::Arc;
use wiremock::MockServer;

const USERS: &str = "/androidpublisher/v3/developers/123/users";

const DESTRUCTIVE: [&str; 6] = [
    "create_user",
    "update_user",
    "delete_user",
    "create_grant",
    "update_grant",
    "delete_grant",
];

async fn with_developer() -> Env {
    let server = MockServer::start().await;
    let urls = Urls::at_origin(&server.uri());
    let http = Arc::new(Http::default());
    let token = TokenProvider::fixed("tok");
    let ctx = Ctx::new(CtxInner {
        client: GooglePlayClient::new(token.clone(), http.clone(), urls.publisher),
        reporting: GooglePlayClient::new(token.clone(), http.clone(), urls.reporting),
        custom_app: GooglePlayClient::new(token, http, urls.custom_app)
            .with_upload_base_url(urls.custom_app_upload),
        package: Some("com.acme.app".into()),
        developer: Some("123".into()),
        allow_writes: true,
        allow_destructive: true,
    });
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    Env { server, registry }
}

#[tokio::test]
async fn list_users_disables_pagination() {
    let e = with_developer().await;
    e.script(vec![ok(json!({"users": [{"email": "a@acme.com"}]}))])
        .await;
    let res = e.call("list_users", json!({})).await;
    assert_eq!(e.calls().await, [format!("GET {USERS}")]);
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("-1"));
    assert_eq!(parsed(&res)["users"][0]["email"], "a@acme.com");
}

#[tokio::test]
async fn list_users_lets_developer_id_override_the_default() {
    let e = with_developer().await;
    e.script(vec![ok(json!({}))]).await;
    e.call("list_users", json!({"developer_id": "999"})).await;
    assert_eq!(
        e.calls().await,
        ["GET /androidpublisher/v3/developers/999/users"]
    );
}

#[tokio::test]
async fn create_user_posts_the_user_resource() {
    let e = with_developer().await;
    e.script(vec![ok(json!({"email": "a@acme.com"}))]).await;
    e.call(
        "create_user",
        json!({
            "email": "a@acme.com",
            "developer_account_permissions": ["CAN_REPLY_TO_REVIEWS_GLOBAL"],
            "expiration_time": "2027-01-01T00:00:00Z",
        }),
    )
    .await;
    assert_eq!(e.calls().await, [format!("POST {USERS}")]);
    assert_eq!(
        e.body(0).await,
        json!({
            "name": "developers/123/users/a@acme.com",
            "email": "a@acme.com",
            "developerAccountPermissions": ["CAN_REPLY_TO_REVIEWS_GLOBAL"],
            "expirationTime": "2027-01-01T00:00:00Z",
        })
    );
}

#[tokio::test]
async fn update_user_builds_the_update_mask_from_the_fields_given() {
    let e = with_developer().await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_user",
        json!({"email": "a@acme.com", "developer_account_permissions": []}),
    )
    .await;
    assert_eq!(e.calls().await, [format!("PATCH {USERS}/a%40acme.com")]);
    assert_eq!(
        e.query(0, "updateMask").await.as_deref(),
        Some("developerAccountPermissions")
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "name": "developers/123/users/a@acme.com",
            "email": "a@acme.com",
            "developerAccountPermissions": [],
        })
    );
}

#[tokio::test]
async fn update_user_rejects_a_call_with_nothing_to_update() {
    let e = with_developer().await;
    let res = e.call("update_user", json!({"email": "a@acme.com"})).await;
    assert!(res.is_error);
    assert!(res.text.contains("Nothing to update"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn delete_user_sends_delete() {
    let e = with_developer().await;
    e.script(vec![empty()]).await;
    let res = e.call("delete_user", json!({"email": "a@acme.com"})).await;
    assert_eq!(e.calls().await, [format!("DELETE {USERS}/a%40acme.com")]);
    assert_eq!(
        parsed(&res),
        json!({"developerId": "123", "deletedUser": "a@acme.com"})
    );
}

#[tokio::test]
async fn create_grant_posts_the_grant_for_the_app() {
    let e = with_developer().await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "create_grant",
        json!({"email": "a@acme.com", "app_level_permissions": ["CAN_REPLY_TO_REVIEWS"]}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!("POST {USERS}/a%40acme.com/grants")]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "name": "developers/123/users/a@acme.com/grants/com.acme.app",
            "packageName": "com.acme.app",
            "appLevelPermissions": ["CAN_REPLY_TO_REVIEWS"],
        })
    );
}

#[tokio::test]
async fn update_grant_patches_the_app_permissions() {
    let e = with_developer().await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_grant",
        json!({
            "email": "a@acme.com",
            "app_level_permissions": ["CAN_MANAGE_ORDERS"],
            "package_name": "com.other.app",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!("PATCH {USERS}/a%40acme.com/grants/com.other.app")]
    );
    assert_eq!(
        e.query(0, "updateMask").await.as_deref(),
        Some("appLevelPermissions")
    );
    assert_eq!(
        e.body(0).await["appLevelPermissions"],
        json!(["CAN_MANAGE_ORDERS"])
    );
}

#[tokio::test]
async fn delete_grant_sends_delete() {
    let e = with_developer().await;
    e.script(vec![empty()]).await;
    e.call("delete_grant", json!({"email": "a@acme.com"})).await;
    assert_eq!(
        e.calls().await,
        [format!("DELETE {USERS}/a%40acme.com/grants/com.acme.app")]
    );
}

#[test]
fn registers_the_writes_only_when_writes_and_destructive_tools_are_both_allowed() {
    assert_eq!(names(register, false, false), ["list_users"]);
    assert_eq!(names(register, true, false), ["list_users"]);
    assert_eq!(names(register, false, true), ["list_users"]);
    let all: Vec<&str> = ["list_users"]
        .iter()
        .chain(DESTRUCTIVE.iter())
        .copied()
        .collect();
    assert_eq!(names(register, true, true), all);
}

#[tokio::test]
async fn errors_when_no_developer_id_is_available() {
    let e = default_env(register).await;
    let res = e.call("list_users", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No developer account ID given"));
}
