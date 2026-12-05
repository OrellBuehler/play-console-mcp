mod common;
use common::*;
use play_console_mcp::tools::recovery::register;
use serde_json::json;

const APP: &str = "/androidpublisher/v3/applications/com.acme.app";

#[tokio::test]
async fn list_recovery_actions_sends_the_required_version_code_query_param() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"recoveryActions": [{"appRecoveryId": "r1"}]}),
    )])
    .await;
    let res = e
        .call("list_recovery_actions", json!({"version_code": "415"}))
        .await;
    assert_eq!(e.calls().await, [format!("GET {APP}/appRecoveries")]);
    assert_eq!(e.query(0, "versionCode").await.as_deref(), Some("415"));
    assert_eq!(parsed(&res)["recoveryActions"][0]["appRecoveryId"], "r1");
}

#[tokio::test]
async fn create_recovery_action_posts_targeting_and_requests_a_remote_in_app_update() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"appRecoveryId": "r2"}))]).await;
    e.call(
        "create_recovery_action",
        json!({"version_codes": ["415"], "region_codes": ["CH"]}),
    )
    .await;
    assert_eq!(e.calls().await, [format!("POST {APP}/appRecoveries")]);
    assert_eq!(
        e.body(0).await,
        json!({
            "targeting": {
                "regions": {"regionCode": ["CH"]},
                "versionList": {"versionCodes": ["415"]},
            },
            "remoteInAppUpdate": {"isRemoteInAppUpdateRequested": true},
        })
    );
}

#[tokio::test]
async fn create_recovery_action_supports_all_users_targeting() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("create_recovery_action", json!({"all_users": true}))
        .await;
    assert_eq!(
        e.body(0).await["targeting"],
        json!({"allUsers": {"isAllUsersRequested": true}})
    );
}

#[tokio::test]
async fn create_recovery_action_errors_when_no_targeting_is_given() {
    let e = default_env(register).await;
    let res = e.call("create_recovery_action", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No targeting given"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn deploy_recovery_action_posts_to_the_deploy_verb() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("deploy_recovery_action", json!({"recovery_id": "r3"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("POST {APP}/appRecoveries/r3:deploy")]
    );
}

#[tokio::test]
async fn cancel_recovery_action_posts_to_the_cancel_verb() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("cancel_recovery_action", json!({"recovery_id": "r4"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("POST {APP}/appRecoveries/r4:cancel")]
    );
}

#[tokio::test]
async fn add_recovery_targeting_posts_a_targeting_update_to_the_add_targeting_verb() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "add_recovery_targeting",
        json!({"recovery_id": "r5", "sdk_levels": ["33", "34"]}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!("POST {APP}/appRecoveries/r5:addTargeting")]
    );
    assert_eq!(
        e.body(0).await,
        json!({"targetingUpdate": {"androidSdks": {"sdkLevels": ["33", "34"]}}})
    );
}

#[test]
fn registers_only_the_read_tool_unless_writes_and_destructive_tools_are_both_allowed() {
    assert_eq!(names(register, false, false), ["list_recovery_actions"]);
    assert_eq!(names(register, true, false), ["list_recovery_actions"]);
    assert_eq!(names(register, false, true), ["list_recovery_actions"]);
}

#[test]
fn registers_the_recovery_writes_when_writes_and_destructive_tools_are_allowed() {
    assert_eq!(
        names(register, true, true),
        [
            "list_recovery_actions",
            "create_recovery_action",
            "deploy_recovery_action",
            "add_recovery_targeting",
            "cancel_recovery_action",
        ]
    );
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e
        .call("list_recovery_actions", json!({"version_code": "415"}))
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
    assert!(e.requests().await.is_empty());
}
