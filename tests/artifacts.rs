mod common;
use common::*;
use play_console_mcp::tools::artifacts::register;
use serde_json::json;

const BASE: &str = "/androidpublisher/v3/applications/com.acme.app";
const UPLOAD: &str = "/upload/androidpublisher/v3/applications/com.acme.app";

fn aab(name: &str, bytes: &[u8]) -> (std::path::PathBuf, String) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("play-mcp-art-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, bytes).unwrap();
    let path = file.to_str().unwrap().to_string();
    (dir, path)
}

#[tokio::test]
async fn list_bundles_reads_bundles_inside_an_edit_and_cleans_up() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "a1"})),
        ok(json!({"bundles": [{"versionCode": 415, "sha256": "abc"}]})),
        empty(),
    ])
    .await;
    let res = e.call("list_bundles", json!({})).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("GET {BASE}/edits/a1/bundles"),
            format!("DELETE {BASE}/edits/a1"),
        ]
    );
    assert_eq!(parsed(&res)["bundles"][0]["versionCode"], 415);
}

#[tokio::test]
async fn list_apks_reads_apks_inside_an_edit() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "a2"})),
        ok(json!({"apks": []})),
        empty(),
    ])
    .await;
    e.call("list_apks", json!({})).await;
    assert_eq!(e.calls().await[1], format!("GET {BASE}/edits/a2/apks"));
}

#[tokio::test]
async fn list_generated_apks_reads_outside_the_edits_workflow() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"generatedApks": []}))]).await;
    e.call("list_generated_apks", json!({"version_code": "415"}))
        .await;
    assert_eq!(e.calls().await, [format!("GET {BASE}/generatedApks/415")]);
}

#[tokio::test]
async fn get_expansion_file_reads_the_expansion_file_of_an_apk_version_code() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "a3"})),
        ok(json!({"fileSize": "100"})),
        empty(),
    ])
    .await;
    e.call(
        "get_expansion_file",
        json!({"apk_version_code": "415", "expansion_file_type": "main"}),
    )
    .await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/a3/apks/415/expansionFiles/main")
    );
}

#[tokio::test]
async fn list_device_tier_configs_passes_pagination_through_as_query_params() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"deviceTierConfigs": [{"deviceTierConfigId": "7"}]}),
    )])
    .await;
    let res = e
        .call(
            "list_device_tier_configs",
            json!({"limit": 25, "page_token": "tok-2"}),
        )
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        format!("{BASE}/deviceTierConfigs")
    );
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("25"));
    assert_eq!(e.query(0, "pageToken").await.as_deref(), Some("tok-2"));
    assert_eq!(parsed(&res)["count"], 1);
}

#[tokio::test]
async fn get_device_tier_config_reads_a_single_config_by_id() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"deviceTierConfigId": "7", "deviceGroups": []}),
    )])
    .await;
    e.call(
        "get_device_tier_config",
        json!({"device_tier_config_id": "7"}),
    )
    .await;
    assert_eq!(e.calls().await, [format!("GET {BASE}/deviceTierConfigs/7")]);
}

#[tokio::test]
async fn upload_bundle_posts_the_bytes_to_the_upload_host_and_commits() {
    let (dir, path) = aab("app-release.aab", &[1, 2, 3]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "b1"})),
        ok(json!({"versionCode": 416, "sha256": "def"})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "upload_bundle",
            json!({
                "file_path": path,
                "ack_bundle_installation_warning": true,
                "device_tier_config_id": "LATEST",
                "changes_in_review_behavior": "ERROR_IF_IN_REVIEW",
            }),
        )
        .await;

    let requests = e.requests().await;
    assert_eq!(requests[1].url.path(), format!("{UPLOAD}/edits/b1/bundles"));
    assert_eq!(e.query(1, "uploadType").await.as_deref(), Some("media"));
    assert_eq!(
        e.query(1, "ackBundleInstallationWarning").await.as_deref(),
        Some("true")
    );
    assert_eq!(
        e.query(1, "deviceTierConfigId").await.as_deref(),
        Some("LATEST")
    );
    assert_eq!(requests[1].method.as_str(), "POST");
    assert_eq!(requests[1].body, vec![1, 2, 3]);
    assert_eq!(
        requests[1].headers.get("content-type").unwrap(),
        "application/octet-stream"
    );
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/b1/bundles"),
            format!("POST {BASE}/edits/b1:commit"),
        ]
    );
    assert_eq!(
        e.query(2, "changesInReviewBehavior").await.as_deref(),
        Some("ERROR_IF_IN_REVIEW")
    );
    assert_eq!(
        parsed(&res),
        json!({"committed": true, "validatedOnly": false, "bundle": {"versionCode": 416, "sha256": "def"}})
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn upload_bundle_with_a_track_releases_the_new_version_code_in_the_same_edit() {
    let (dir, path) = aab("app-release.AAB", &[1]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "b2"})),
        ok(json!({"versionCode": 416})),
        ok(json!({"track": "internal"})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "upload_bundle",
            json!({
                "file_path": path,
                "track": "internal",
                "release_name": "1.4.0 (416)",
                "release_notes": [{"language": "en-US", "text": "Bug fixes"}],
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/b2/bundles"),
            format!("PUT {BASE}/edits/b2/tracks/internal"),
            format!("POST {BASE}/edits/b2:commit"),
        ]
    );
    assert_eq!(
        e.body(2).await,
        json!({"track": "internal", "releases": [{
            "versionCodes": ["416"],
            "status": "draft",
            "name": "1.4.0 (416)",
            "releaseNotes": [{"language": "en-US", "text": "Bug fixes"}],
        }]})
    );
    assert_eq!(parsed(&res)["track"], json!({"track": "internal"}));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn upload_bundle_validates_and_discards_the_edit_on_a_dry_run() {
    let (dir, path) = aab("app-release.aab", &[1]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "b3"})),
        ok(json!({"versionCode": 416})),
        ok(json!({})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "upload_bundle",
            json!({"file_path": path, "validate_only": true}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/b3/bundles"),
            format!("POST {BASE}/edits/b3:validate"),
            format!("DELETE {BASE}/edits/b3"),
        ]
    );
    assert_eq!(parsed(&res)["committed"], false);
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn upload_bundle_deletes_the_edit_when_the_upload_fails() {
    let (dir, path) = aab("app-release.aab", &[1]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "b4"})),
        status(403, "Version code 416 has already been used."),
        empty(),
    ])
    .await;
    let res = e.call("upload_bundle", json!({"file_path": path})).await;
    assert!(res.is_error);
    assert!(res.text.contains("Version code 416 has already been used."));
    assert_eq!(e.calls().await[2], format!("DELETE {BASE}/edits/b4"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn upload_bundle_rejects_anything_but_an_aab_without_opening_an_edit() {
    let e = default_env(register).await;
    let res = e
        .call(
            "upload_bundle",
            json!({"file_path": "/tmp/app-release.apk"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("Unsupported file type '.apk'"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_bundle_rejects_release_options_without_a_track() {
    let e = default_env(register).await;
    let res = e
        .call(
            "upload_bundle",
            json!({"file_path": "/tmp/app-release.aab", "status": "completed"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("need track to be set"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_bundle_reports_a_missing_file_like_node() {
    let e = default_env(register).await;
    let res = e
        .call(
            "upload_bundle",
            json!({"file_path": "/nonexistent/app.aab"}),
        )
        .await;
    assert_eq!(
        res.text,
        "Error: ENOENT: no such file or directory, open '/nonexistent/app.aab'"
    );
    assert!(e.requests().await.is_empty());
}

#[test]
fn registers_upload_bundle_only_when_writes_and_destructive_tools_are_both_allowed() {
    let read = [
        "list_bundles",
        "list_apks",
        "list_generated_apks",
        "get_expansion_file",
        "list_device_tier_configs",
        "get_device_tier_config",
    ];
    assert_eq!(names(register, false, false), read);
    let mut writes = read.to_vec();
    writes.push("create_device_tier_config");
    assert_eq!(names(register, true, false), writes);
    assert_eq!(names(register, false, true), read);
    writes.push("upload_bundle");
    writes.push("upload_deobfuscation_file");
    assert_eq!(names(register, true, true), writes);
}

#[tokio::test]
async fn create_device_tier_config_posts_the_config_as_given() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"deviceTierConfigId": "9"}))]).await;
    let config = json!({"deviceGroups": [{"name": "high_ram", "deviceSelectors": []}]});
    let res = e
        .call(
            "create_device_tier_config",
            json!({"config": config, "allow_unknown_devices": true}),
        )
        .await;
    assert_eq!(e.calls().await, [format!("POST {BASE}/deviceTierConfigs")]);
    assert_eq!(
        e.query(0, "allowUnknownDevices").await.as_deref(),
        Some("true")
    );
    assert_eq!(e.body(0).await, config);
    assert_eq!(parsed(&res)["deviceTierConfigId"], "9");
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("list_bundles", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_deobfuscation_file_posts_the_file_to_the_version_code_and_commits() {
    let (dir, path) = aab("mapping.txt", b"a -> b:");
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "d1"})),
        ok(json!({"deobfuscationFile": {"symbolType": "proguard"}})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "upload_deobfuscation_file",
            json!({"file_path": path, "apk_version_code": "415", "file_type": "proguard"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/d1/apks/415/deobfuscationFiles/proguard"),
            format!("POST {BASE}/edits/d1:commit"),
        ]
    );
    let requests = e.requests().await;
    assert_eq!(e.query(1, "uploadType").await.as_deref(), Some("media"));
    assert_eq!(requests[1].body, b"a -> b:");
    assert_eq!(
        requests[1].headers.get("content-type").unwrap(),
        "application/octet-stream"
    );
    let payload = parsed(&res);
    assert_eq!(payload["committed"], true);
    assert_eq!(payload["deobfuscationFile"]["symbolType"], "proguard");
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn upload_deobfuscation_file_uploads_native_symbols_and_validates_on_a_dry_run() {
    let (dir, path) = aab("symbols.zip", &[9]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "d2"})),
        ok(json!({"deobfuscationFile": {"symbolType": "nativeCode"}})),
        ok(json!({})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "upload_deobfuscation_file",
            json!({
                "file_path": path,
                "apk_version_code": "415",
                "file_type": "nativeCode",
                "validate_only": true,
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/d2/apks/415/deobfuscationFiles/nativeCode"),
            format!("POST {BASE}/edits/d2:validate"),
            format!("DELETE {BASE}/edits/d2"),
        ]
    );
    assert_eq!(parsed(&res)["committed"], false);
    std::fs::remove_dir_all(dir).unwrap();
}
