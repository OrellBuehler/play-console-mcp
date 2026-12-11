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
async fn create_custom_app_uploads_the_metadata_and_the_file_as_multipart() {
    let dir = std::env::temp_dir().join(format!("play-mcp-apps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("app.apk");
    std::fs::write(&file, [0u8, 1, 2, 255]).unwrap();
    let e = default_env(register).await;
    e.script(vec![ok(json!({"packageName": "com.acme.private"}))])
        .await;
    let res = e
        .call(
            "create_custom_app",
            json!({
                "title": "Acme Internal",
                "language_code": "en-US",
                "file_path": file.to_str().unwrap(),
                "developer_id": "123",
                "organizations": [{"organization_id": "org1", "organization_name": "Acme"}],
            }),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(
        requests[0].url.path(),
        "/upload/playcustomapp/v1/accounts/123/customApps"
    );
    assert_eq!(e.query(0, "uploadType").await.as_deref(), Some("multipart"));
    let content_type = requests[0]
        .headers
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap();
    let boundary = content_type
        .strip_prefix("multipart/related; boundary=")
        .unwrap();
    let mut expected =
        format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n")
            .into_bytes();
    expected.extend_from_slice(
        json!({
            "title": "Acme Internal",
            "languageCode": "en-US",
            "organizations": [{"organizationId": "org1", "organizationName": "Acme"}],
        })
        .to_string()
        .as_bytes(),
    );
    expected.extend_from_slice(
        format!("\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
    );
    expected.extend_from_slice(&[0, 1, 2, 255]);
    expected.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    assert_eq!(requests[0].body, expected);
    assert_eq!(parsed(&res)["packageName"], "com.acme.private");
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn create_custom_app_needs_a_developer_id_and_a_readable_file() {
    let e = default_env(register).await;
    let res = e
        .call(
            "create_custom_app",
            json!({"title": "A", "language_code": "en-US", "file_path": "/nonexistent/app.apk"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("No developer account ID given"));
    let res = e
        .call(
            "create_custom_app",
            json!({"title": "A", "language_code": "en-US", "file_path": "/nonexistent/app.apk", "developer_id": "1"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("ENOENT"));
    assert!(e.requests().await.is_empty());
}

#[test]
fn registers_create_custom_app_only_with_writes_and_destructive() {
    let read = ["list_apps", "get_release_filter_options"];
    assert_eq!(names(register, false, false), read);
    assert_eq!(names(register, true, false), read);
    assert_eq!(names(register, false, true), read);
    assert_eq!(
        names(register, true, true),
        [
            "list_apps",
            "get_release_filter_options",
            "create_custom_app"
        ]
    );
}
