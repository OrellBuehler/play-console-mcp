mod common;
use common::*;
use play_console_mcp::tools::releases::register;
use serde_json::{json, Value};

const BASE: &str = "/androidpublisher/v3/applications/com.acme.app";

fn beta(release: Value) -> (u16, String) {
    ok(json!({"track": "beta", "releases": [release]}))
}

fn done() -> (u16, String) {
    ok(json!({}))
}

#[tokio::test]
async fn list_tracks_opens_an_edit_reads_tracks_and_cleans_the_edit_up() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "edit-1"})),
        ok(json!({"tracks": [{"track": "production", "releases": []}]})),
        empty(),
    ])
    .await;
    let res = e.call("list_tracks", json!({})).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("GET {BASE}/edits/edit-1/tracks"),
            format!("DELETE {BASE}/edits/edit-1"),
        ]
    );
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["tracks"][0]["track"], "production");
}

#[tokio::test]
async fn get_track_reads_a_single_track_inside_an_edit() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e2"})),
        ok(json!({"track": "beta", "releases": []})),
        empty(),
    ])
    .await;
    e.call("get_track", json!({"track": "beta"})).await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/e2/tracks/beta")
    );
}

#[tokio::test]
async fn list_releases_reads_the_track_without_opening_an_edit() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"releases": [{"releaseName": "1.2.3", "releaseLifecycleState": "RELEASE_LIFECYCLE_STATE_DRAFT"}]}))])
        .await;
    let res = e
        .call("list_releases", json!({"track": "production"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {BASE}/tracks/production/releases")]
    );
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["track"], "production");
    assert_eq!(
        payload["releases"][0]["releaseLifecycleState"],
        "RELEASE_LIFECYCLE_STATE_DRAFT"
    );
}

#[tokio::test]
async fn promote_release_copies_version_codes_and_commits_a_full_rollout() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e3"})),
        beta(
            json!({"name": "1.4.0", "versionCodes": ["415"], "status": "completed",
            "releaseNotes": [{"language": "en-US", "text": "Fixes"}]}),
        ),
        ok(json!({"track": "production"})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "promote_release",
            json!({"from_track": "beta", "to_track": "production"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("GET {BASE}/edits/e3/tracks/beta"),
            format!("PUT {BASE}/edits/e3/tracks/production"),
            format!("POST {BASE}/edits/e3:commit"),
        ]
    );
    assert_eq!(
        e.body(2).await,
        json!({"track": "production", "releases": [{
            "name": "1.4.0", "versionCodes": ["415"],
            "releaseNotes": [{"language": "en-US", "text": "Fixes"}],
            "status": "completed"
        }]})
    );
    assert_eq!(parsed(&res)["committed"], true);
    assert_eq!(parsed(&res)["track"], json!({"track": "production"}));
}

#[tokio::test]
async fn promote_release_with_user_fraction_creates_a_staged_rollout() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e4"})),
        beta(json!({"name": "1.5", "versionCodes": ["9"], "status": "completed"})),
        done(),
        empty(),
    ])
    .await;
    e.call(
        "promote_release",
        json!({"from_track": "beta", "to_track": "production", "user_fraction": 0.1}),
    )
    .await;
    let release = &e.body(2).await["releases"][0];
    assert_eq!(release["status"], "inProgress");
    assert_eq!(release["userFraction"], 0.1);
}

#[tokio::test]
async fn promote_release_validate_only_validates_and_discards_instead_of_committing() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e5"})),
        beta(json!({"name": "1", "versionCodes": ["1"], "status": "completed"})),
        done(),
        done(),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "promote_release",
            json!({"from_track": "beta", "to_track": "production", "validate_only": true}),
        )
        .await;
    let calls = e.calls().await;
    assert_eq!(calls[3], format!("POST {BASE}/edits/e5:validate"));
    assert_eq!(calls[4], format!("DELETE {BASE}/edits/e5"));
    assert!(!calls.contains(&format!("POST {BASE}/edits/e5:commit")));
    let payload = parsed(&res);
    assert_eq!(payload["committed"], false);
    assert_eq!(payload["validatedOnly"], true);
}

#[tokio::test]
async fn promote_release_passes_changes_not_sent_for_review_to_the_commit() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e6"})),
        beta(json!({"name": "1", "versionCodes": ["1"], "status": "completed"})),
        done(),
        done(),
    ])
    .await;
    e.call(
        "promote_release",
        json!({"from_track": "beta", "to_track": "production", "changes_not_sent_for_review": true}),
    )
    .await;
    assert_eq!(
        e.query(3, "changesNotSentForReview").await.as_deref(),
        Some("true")
    );
}

#[tokio::test]
async fn promote_release_passes_changes_in_review_behavior_to_the_commit() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e6"})),
        beta(json!({"name": "1", "versionCodes": ["1"], "status": "completed"})),
        done(),
        done(),
    ])
    .await;
    e.call(
        "promote_release",
        json!({"from_track": "beta", "to_track": "production", "changes_in_review_behavior": "ERROR_IF_IN_REVIEW"}),
    )
    .await;
    assert!(e.calls().await[3].ends_with(":commit"));
    assert_eq!(
        e.query(3, "changesInReviewBehavior").await.as_deref(),
        Some("ERROR_IF_IN_REVIEW")
    );
    assert_eq!(e.query(3, "changesNotSentForReview").await, None);
}

#[tokio::test]
async fn promote_release_errors_and_deletes_the_edit_when_the_source_has_no_active_release() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e7"})),
        beta(json!({"name": "d", "status": "draft"})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "promote_release",
            json!({"from_track": "beta", "to_track": "production"}),
        )
        .await;
    assert!(res.is_error);
    assert_eq!(
        res.text,
        "Error: No active release on track 'beta'. Releases: [{\"name\":\"d\",\"status\":\"draft\"}]"
    );
    assert_eq!(e.calls().await[2], format!("DELETE {BASE}/edits/e7"));
}

fn production(release: Value) -> (u16, String) {
    ok(json!({"track": "production", "releases": [release]}))
}

#[tokio::test]
async fn update_rollout_changes_the_fraction_of_the_in_progress_release() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e8"})),
        production(json!({"name": "1.4", "versionCodes": ["415"], "status": "inProgress", "userFraction": 0.1})),
        done(),
        done(),
    ])
    .await;
    e.call(
        "update_rollout",
        json!({"track": "production", "user_fraction": 0.5}),
    )
    .await;
    let body = e.body(2).await;
    assert_eq!(body["releases"][0]["status"], "inProgress");
    assert_eq!(body["releases"][0]["userFraction"], 0.5);
}

#[tokio::test]
async fn update_rollout_with_fraction_1_completes_the_rollout_and_drops_user_fraction() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e9"})),
        production(json!({"name": "1.4", "versionCodes": ["415"], "status": "inProgress", "userFraction": 0.5})),
        done(),
        done(),
    ])
    .await;
    e.call(
        "update_rollout",
        json!({"track": "production", "user_fraction": 1}),
    )
    .await;
    let release = &e.body(2).await["releases"][0];
    assert_eq!(release["status"], "completed");
    assert!(release.get("userFraction").is_none());
}

#[tokio::test]
async fn update_rollout_resumes_a_halted_release() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e10"})),
        production(json!({"name": "1.4", "versionCodes": ["415"], "status": "halted", "userFraction": 0.2})),
        done(),
        done(),
    ])
    .await;
    e.call(
        "update_rollout",
        json!({"track": "production", "user_fraction": 0.3}),
    )
    .await;
    assert_eq!(e.body(2).await["releases"][0]["status"], "inProgress");
}

#[tokio::test]
async fn halt_rollout_halts_the_in_progress_release_keeping_its_fraction() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e11"})),
        production(json!({"name": "1.4", "versionCodes": ["415"], "status": "inProgress", "userFraction": 0.2})),
        done(),
        done(),
    ])
    .await;
    e.call("halt_rollout", json!({"track": "production"})).await;
    let release = &e.body(2).await["releases"][0];
    assert_eq!(release["status"], "halted");
    assert_eq!(release["userFraction"], 0.2);
}

#[tokio::test]
async fn halt_rollout_errors_when_nothing_is_rolling_out() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e12"})),
        production(json!({"name": "1.4", "status": "completed"})),
        empty(),
    ])
    .await;
    let res = e.call("halt_rollout", json!({"track": "production"})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No in-progress rollout"));
}

#[tokio::test]
async fn promote_release_carries_country_targeting_and_in_app_update_priority_through() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e13"})),
        beta(
            json!({"name": "1.6", "versionCodes": ["500"], "status": "completed",
            "countryTargeting": {"countries": ["CH"], "includeRestOfWorld": false},
            "inAppUpdatePriority": 3}),
        ),
        done(),
        done(),
    ])
    .await;
    e.call(
        "promote_release",
        json!({"from_track": "beta", "to_track": "production"}),
    )
    .await;
    let release = &e.body(2).await["releases"][0];
    assert_eq!(
        release["countryTargeting"],
        json!({"countries": ["CH"], "includeRestOfWorld": false})
    );
    assert_eq!(release["inAppUpdatePriority"], 3);
}

#[tokio::test]
async fn promote_release_lets_explicit_country_targeting_override_the_source() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e14"})),
        beta(
            json!({"name": "1.6", "versionCodes": ["500"], "status": "completed",
            "countryTargeting": {"countries": ["CH"]}}),
        ),
        done(),
        done(),
    ])
    .await;
    e.call(
        "promote_release",
        json!({"from_track": "beta", "to_track": "production",
            "country_targeting": {"countries": ["DE", "AT"], "include_rest_of_world": true}}),
    )
    .await;
    assert_eq!(
        e.body(2).await["releases"][0]["countryTargeting"],
        json!({"countries": ["DE", "AT"], "includeRestOfWorld": true})
    );
}

#[tokio::test]
async fn create_release_puts_a_release_built_from_explicit_version_codes() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e15"})),
        ok(json!({"track": "internal"})),
        done(),
    ])
    .await;
    let res = e
        .call(
            "create_release",
            json!({"track": "internal", "version_codes": ["500"], "release_name": "1.6.0",
                "release_notes": [{"language": "en-US", "text": "New"}], "in_app_update_priority": 4}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("PUT {BASE}/edits/e15/tracks/internal"),
            format!("POST {BASE}/edits/e15:commit"),
        ]
    );
    assert_eq!(
        e.body(1).await,
        json!({"track": "internal", "releases": [{
            "versionCodes": ["500"], "status": "completed", "name": "1.6.0",
            "releaseNotes": [{"language": "en-US", "text": "New"}], "inAppUpdatePriority": 4
        }]})
    );
    assert_eq!(parsed(&res)["committed"], true);
}

#[tokio::test]
async fn create_release_defaults_to_in_progress_when_a_user_fraction_is_given() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"id": "e16"})), done(), done()])
        .await;
    e.call(
        "create_release",
        json!({"track": "production", "version_codes": ["500"], "user_fraction": 0.2}),
    )
    .await;
    let release = &e.body(1).await["releases"][0];
    assert_eq!(release["status"], "inProgress");
    assert_eq!(release["userFraction"], 0.2);
}

#[tokio::test]
async fn create_release_validates_its_arguments() {
    let e = default_env(register).await;
    for args in [
        json!({"track": "t", "version_codes": []}),
        json!({"track": "t", "version_codes": ["1"], "user_fraction": 1}),
        json!({"track": "t", "version_codes": ["1"], "status": "bogus"}),
        json!({"track": "t", "version_codes": ["1"], "in_app_update_priority": 6}),
    ] {
        assert!(e.call("create_release", args).await.is_error);
    }
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn update_release_notes_replaces_only_the_notes_of_the_active_release() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e17"})),
        production(
            json!({"name": "1.4", "versionCodes": ["415"], "status": "inProgress",
            "userFraction": 0.5, "releaseNotes": [{"language": "en-US", "text": "Old"}]}),
        ),
        done(),
        done(),
    ])
    .await;
    e.call(
        "update_release_notes",
        json!({"track": "production", "release_notes": [{"language": "de-DE", "text": "Neu"}]}),
    )
    .await;
    assert_eq!(
        e.body(2).await["releases"][0],
        json!({"name": "1.4", "versionCodes": ["415"], "status": "inProgress",
            "userFraction": 0.5, "releaseNotes": [{"language": "de-DE", "text": "Neu"}]})
    );
}

#[tokio::test]
async fn update_release_notes_errors_when_the_track_has_no_release() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e18"})),
        ok(json!({"track": "production", "releases": []})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "update_release_notes",
            json!({"track": "production", "release_notes": [{"language": "en-US", "text": "x"}]}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("No release on track 'production'"));
}

#[tokio::test]
async fn create_track_posts_a_closed_testing_track_config() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e19"})),
        ok(json!({"track": "qa-team"})),
        done(),
    ])
    .await;
    e.call("create_track", json!({"track": "qa-team"})).await;
    assert_eq!(e.calls().await[1], format!("POST {BASE}/edits/e19/tracks"));
    assert_eq!(
        e.body(1).await,
        json!({"track": "qa-team", "type": "CLOSED_TESTING", "formFactor": "DEFAULT"})
    );
}

#[tokio::test]
async fn get_country_availability_reads_the_camel_case_path_inside_an_edit() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e20"})),
        ok(json!({"syncWithProduction": true})),
        empty(),
    ])
    .await;
    e.call("get_country_availability", json!({"track": "production"}))
        .await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/e20/countryAvailability/production")
    );
}

#[tokio::test]
async fn get_testers_reads_the_google_groups_of_a_closed_track() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e21"})),
        ok(json!({"googleGroups": ["qa@acme.com"]})),
        empty(),
    ])
    .await;
    let res = e.call("get_testers", json!({"track": "alpha"})).await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/e21/testers/alpha")
    );
    assert_eq!(parsed(&res)["googleGroups"], json!(["qa@acme.com"]));
}

#[tokio::test]
async fn update_testers_replaces_the_google_group_list() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e22"})),
        ok(json!({"googleGroups": ["qa@acme.com"]})),
        done(),
    ])
    .await;
    let res = e
        .call(
            "update_testers",
            json!({"track": "alpha", "google_groups": ["qa@acme.com"]}),
        )
        .await;
    assert_eq!(
        e.calls().await[1],
        format!("PUT {BASE}/edits/e22/testers/alpha")
    );
    assert_eq!(e.body(1).await, json!({"googleGroups": ["qa@acme.com"]}));
    assert_eq!(
        parsed(&res)["testers"],
        json!({"googleGroups": ["qa@acme.com"]})
    );
}

#[tokio::test]
async fn a_failed_commit_deletes_the_edit_and_reports_the_error() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "e23"})),
        done(),
        status(400, "bad release"),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "create_release",
            json!({"track": "internal", "version_codes": ["1"]}),
        )
        .await;
    assert_eq!(res.text, "Error: 400 Bad Request: bad release");
    assert_eq!(e.calls().await[3], format!("DELETE {BASE}/edits/e23"));
}

#[test]
fn registers_only_read_tools_when_writes_are_not_allowed() {
    let reads = [
        "list_tracks",
        "get_track",
        "list_releases",
        "get_country_availability",
        "get_testers",
    ];
    assert_eq!(names(register, false, false), reads);
    assert_eq!(names(register, false, true), reads);
}

#[test]
fn registers_the_release_writes_when_writes_are_allowed() {
    let all = [
        "list_tracks",
        "get_track",
        "list_releases",
        "get_country_availability",
        "get_testers",
        "promote_release",
        "update_rollout",
        "halt_rollout",
        "create_release",
        "update_release_notes",
        "create_track",
        "update_testers",
    ];
    assert_eq!(names(register, true, false), all);
    assert_eq!(names(register, true, true), all);
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("list_tracks", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
    assert!(e.requests().await.is_empty());
}
