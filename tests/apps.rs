mod common;
use common::*;
use play_console_mcp::tools::apps::register;
use serde_json::json;

#[tokio::test]
async fn list_apps_searches_accessible_apps_without_a_package_name() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"apps": [{"packageName": "com.acme.app", "displayName": "Acme"}]}),
    )])
    .await;

    let res = e
        .call("list_apps", json!({"limit": 100, "page_token": "tok-2"}))
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].url.path(), "/v1beta1/apps:search");
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("100"));
    assert_eq!(e.query(0, "pageToken").await.as_deref(), Some("tok-2"));
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["apps"][0]["packageName"], "com.acme.app");
    assert_eq!(res.text.find("\"count\"").unwrap(), 1);
}

#[tokio::test]
async fn list_apps_works_without_a_default_package_name() {
    let e = env(register, None, false, false).await;
    e.script(vec![ok(json!({"apps": []}))]).await;
    let res = e.call("list_apps", json!({})).await;
    assert!(!res.is_error);
    assert_eq!(e.query(0, "pageSize").await, None);
}

#[tokio::test]
async fn get_release_filter_options_fetches_the_filter_options_of_an_app() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"tracks": [{"displayName": "Production", "servingReleases": []}]}),
    )])
    .await;
    let res = e.call("get_release_filter_options", json!({})).await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/v1beta1/apps/com.acme.app:fetchReleaseFilterOptions"
    );
    assert_eq!(parsed(&res)["tracks"][0]["displayName"], "Production");
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, false, false).await;
    let res = e.call("get_release_filter_options", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn registers_both_tools_regardless_of_gates() {
    for (w, d) in [(false, false), (true, true)] {
        assert_eq!(
            names(register, w, d),
            ["list_apps", "get_release_filter_options"]
        );
    }
}
