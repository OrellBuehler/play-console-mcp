mod common;
use common::*;
use play_console_mcp::tools::datasafety::register;
use serde_json::json;

#[tokio::test]
async fn posts_inline_csv_outside_the_edits_workflow() {
    let e = default_env(register).await;
    e.script(vec![empty()]).await;
    let res = e
        .call(
            "update_data_safety",
            json!({"csv": "Question ID,Response\nA,true"}),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(
        requests[0].url.path(),
        "/androidpublisher/v3/applications/com.acme.app/dataSafety"
    );
    assert_eq!(
        e.body(0).await,
        json!({"safetyLabels": "Question ID,Response\nA,true"})
    );
    assert_eq!(parsed(&res)["updated"], true);
    assert_eq!(parsed(&res)["response"], json!({}));
}

#[tokio::test]
async fn reads_the_csv_from_a_file() {
    let dir = std::env::temp_dir().join(format!("play-mcp-ds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("safety.csv");
    std::fs::write(&file, "Question ID,Response\nB,false").unwrap();

    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_data_safety",
        json!({"file_path": file.to_str().unwrap()}),
    )
    .await;
    assert_eq!(
        e.body(0).await,
        json!({"safetyLabels": "Question ID,Response\nB,false"})
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn reports_a_missing_file_like_node() {
    let e = default_env(register).await;
    let res = e
        .call(
            "update_data_safety",
            json!({"file_path": "/nonexistent/safety.csv"}),
        )
        .await;
    assert!(res.is_error);
    assert_eq!(
        res.text,
        "Error: ENOENT: no such file or directory, open '/nonexistent/safety.csv'"
    );
}

#[tokio::test]
async fn needs_exactly_one_source() {
    let e = default_env(register).await;
    for args in [
        json!({}),
        json!({"csv": "a", "file_path": "/tmp/safety.csv"}),
    ] {
        let res = e.call("update_data_safety", args).await;
        assert!(res.is_error);
        assert!(res.text.contains("exactly one of file_path or csv"));
    }
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn rejects_an_empty_csv() {
    let e = default_env(register).await;
    let res = e.call("update_data_safety", json!({"csv": "  \n"})).await;
    assert!(res.is_error);
    assert_eq!(res.text, "Error: The Data safety CSV is empty.");
    assert!(e.requests().await.is_empty());
}

#[test]
fn registers_nothing_unless_both_writes_and_destructive_tools_are_allowed() {
    assert!(names(register, false, false).is_empty());
    assert!(names(register, true, false).is_empty());
    assert!(names(register, false, true).is_empty());
    assert_eq!(names(register, true, true), ["update_data_safety"]);
}
