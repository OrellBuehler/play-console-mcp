mod common;
use common::*;
use play_console_mcp::tools::vitals::{parse_date, register};
use serde_json::json;
use wiremock::matchers::path_regex;
use wiremock::{Mock, ResponseTemplate};

fn range(extra: serde_json::Value) -> serde_json::Value {
    let mut v = json!({"start_date": "2026-08-01", "end_date": "2026-08-13"});
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    v
}

#[test]
fn parse_date_splits_an_iso_date_and_rejects_other_formats() {
    let d = parse_date("2026-08-01").unwrap();
    assert_eq!((d.year, d.month, d.day), (2026, 8, 1));
    assert!(parse_date("01.08.2026")
        .unwrap_err()
        .to_string()
        .contains("expected YYYY-MM-DD"));
}

#[tokio::test]
async fn query_crash_rate_posts_a_timeline_spec_with_default_metrics() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": [{"startTime": {}}]}))])
        .await;
    let res = e.call("query_crash_rate", range(json!({}))).await;

    let requests = e.requests().await;
    assert_eq!(
        requests[0].url.path(),
        "/v1beta1/apps/com.acme.app/crashRateMetricSet:query"
    );
    let body = e.body(0).await;
    assert_eq!(
        body["timelineSpec"],
        json!({
            "aggregationPeriod": "DAILY",
            "startTime": {"year": 2026, "month": 8, "day": 1, "timeZone": {"id": "America/Los_Angeles"}},
            "endTime": {"year": 2026, "month": 8, "day": 13, "timeZone": {"id": "America/Los_Angeles"}},
        })
    );
    assert_eq!(
        body["metrics"],
        json!(["crashRate", "userPerceivedCrashRate", "distinctUsers"])
    );
    assert_eq!(body["pageSize"], 50);
    assert_eq!(parsed(&res)["count"], 1);
}

#[tokio::test]
async fn uses_utc_for_hourly_aggregation_and_passes_dimensions_filter_limit_pagination_and_cohort()
{
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": [], "nextPageToken": "p2"}))])
        .await;
    let res = e
        .call(
            "query_crash_rate",
            range(json!({
                "aggregation_period": "HOURLY",
                "dimensions": ["versionCode", "osBuild"],
                "filter": "versionCode = 415",
                "limit": 2000,
                "page_token": "tok-1",
                "user_cohort": "OS_BETA",
            })),
        )
        .await;

    let body = e.body(0).await;
    assert_eq!(body["timelineSpec"]["aggregationPeriod"], "HOURLY");
    assert_eq!(
        body["timelineSpec"]["startTime"]["timeZone"],
        json!({"id": "UTC"})
    );
    assert_eq!(body["dimensions"], json!(["versionCode", "osBuild"]));
    assert_eq!(body["filter"], "versionCode = 415");
    assert_eq!(body["pageSize"], 2000);
    assert_eq!(body["pageToken"], "tok-1");
    assert_eq!(body["userCohort"], "OS_BETA");
    assert_eq!(parsed(&res)["nextPageToken"], "p2");
}

#[tokio::test]
async fn user_cohort_is_only_offered_where_the_api_supports_more_than_os_public() {
    let e = default_env(register).await;
    for (tool, offered) in [
        ("query_crash_rate", true),
        ("query_anr_rate", true),
        ("query_lmk_rate", true),
        ("query_error_counts", false),
        ("query_slow_start_rate", false),
        ("query_slow_rendering_rate", false),
        ("query_excessive_wakeup_rate", false),
        ("query_stuck_wakelock_rate", false),
        ("query_bitmap_memory_usage", false),
        ("query_memory_usage", false),
    ] {
        let schema = e.registry.entry(tool).unwrap().schema.input_schema();
        assert_eq!(
            schema["properties"].get("user_cohort").is_some(),
            offered,
            "{tool}"
        );
    }
}

#[tokio::test]
async fn query_anr_rate_targets_the_anr_metric_set() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": []}))]).await;
    e.call("query_anr_rate", range(json!({}))).await;
    assert!(e.requests().await[0]
        .url
        .path()
        .contains("/anrRateMetricSet:query"));
    assert_eq!(
        e.body(0).await["metrics"],
        json!(["anrRate", "userPerceivedAnrRate", "distinctUsers"])
    );
}

#[tokio::test]
async fn query_error_counts_targets_the_error_count_metric_set() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": []}))]).await;
    e.call(
        "query_error_counts",
        range(json!({"metrics": ["errorReportCount"]})),
    )
    .await;
    assert!(e.requests().await[0]
        .url
        .path()
        .contains("/errorCountMetricSet:query"));
    assert_eq!(e.body(0).await["metrics"], json!(["errorReportCount"]));
}

#[tokio::test]
async fn query_error_counts_always_sends_the_required_report_type_dimension() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": []})), ok(json!({"rows": []}))])
        .await;
    e.call("query_error_counts", range(json!({}))).await;
    assert_eq!(e.body(0).await["dimensions"], json!(["reportType"]));

    e.call(
        "query_error_counts",
        range(json!({"dimensions": ["versionCode"]})),
    )
    .await;
    assert_eq!(
        e.body(1).await["dimensions"],
        json!(["versionCode", "reportType"])
    );
}

#[tokio::test]
async fn query_error_counts_does_not_duplicate_report_type_when_the_caller_passes_it() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": []}))]).await;
    e.call(
        "query_error_counts",
        range(json!({"dimensions": ["reportType", "issueId"]})),
    )
    .await;
    assert_eq!(
        e.body(0).await["dimensions"],
        json!(["reportType", "issueId"])
    );
}

#[tokio::test]
async fn query_slow_start_rate_always_sends_the_required_start_type_dimension() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"rows": []}))]).await;
    e.call(
        "query_slow_start_rate",
        range(json!({"dimensions": ["versionCode"]})),
    )
    .await;
    assert!(e.requests().await[0]
        .url
        .path()
        .contains("/slowStartRateMetricSet:query"));
    let body = e.body(0).await;
    assert_eq!(body["dimensions"], json!(["versionCode", "startType"]));
    assert_eq!(body["metrics"], json!(["slowStartRate", "distinctUsers"]));
}

#[tokio::test]
async fn the_daily_only_metric_sets_query_their_own_resources() {
    let cases = [
        (
            "query_slow_rendering_rate",
            "slowRenderingRateMetricSet",
            "slowRenderingRate20Fps",
        ),
        (
            "query_excessive_wakeup_rate",
            "excessiveWakeupRateMetricSet",
            "excessiveWakeupRate",
        ),
        (
            "query_stuck_wakelock_rate",
            "stuckBackgroundWakelockRateMetricSet",
            "stuckBgWakelockRate",
        ),
        ("query_lmk_rate", "lmkRateMetricSet", "userPerceivedLmkRate"),
        (
            "query_bitmap_memory_usage",
            "bitmapMemoryUsageMetricSet",
            "bitmapMemoryUsageP50",
        ),
        (
            "query_memory_usage",
            "anonRssAndSwapMemoryUsageMetricSet",
            "anonRssAndSwapMemoryUsageP50",
        ),
    ];
    let e = default_env(register).await;
    e.script(cases.iter().map(|_| ok(json!({"rows": []}))).collect())
        .await;
    for (i, (tool, metric_set, first_metric)) in cases.iter().enumerate() {
        e.call(tool, range(json!({}))).await;
        assert_eq!(
            e.requests().await[i].url.path(),
            format!("/v1beta1/apps/com.acme.app/{metric_set}:query")
        );
        let body = e.body(i).await;
        assert_eq!(body["metrics"][0], *first_metric);
        assert_eq!(body["timelineSpec"]["aggregationPeriod"], "DAILY");
        assert_eq!(
            body["timelineSpec"]["startTime"]["timeZone"],
            json!({"id": "America/Los_Angeles"})
        );
    }
}

#[tokio::test]
async fn list_anomalies_passes_filter_and_pagination_as_query_params() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"anomalies": [{"name": "a1"}], "nextPageToken": "next"}),
    )])
    .await;
    let res = e
        .call(
            "list_anomalies",
            json!({
                "filter": "activeBetween(\"2026-08-01T00:00:00Z\", UNBOUNDED)",
                "limit": 50,
                "page_token": "tok-2",
            }),
        )
        .await;

    assert_eq!(
        e.requests().await[0].url.path(),
        "/v1beta1/apps/com.acme.app/anomalies"
    );
    assert_eq!(
        e.query(0, "filter").await.as_deref(),
        Some("activeBetween(\"2026-08-01T00:00:00Z\", UNBOUNDED)")
    );
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("50"));
    assert_eq!(e.query(0, "pageToken").await.as_deref(), Some("tok-2"));
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["nextPageToken"], "next");
}

#[tokio::test]
async fn get_vitals_freshness_reads_the_three_default_metric_sets() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"name": "apps/com.acme.app/crashRateMetricSet"})),
        ok(json!({"name": "apps/com.acme.app/anrRateMetricSet"})),
        ok(json!({"name": "apps/com.acme.app/errorCountMetricSet"})),
    ])
    .await;
    let res = e.call("get_vitals_freshness", json!({})).await;
    let mut paths: Vec<String> = e
        .requests()
        .await
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "/v1beta1/apps/com.acme.app/anrRateMetricSet",
            "/v1beta1/apps/com.acme.app/crashRateMetricSet",
            "/v1beta1/apps/com.acme.app/errorCountMetricSet",
        ]
    );
    assert_eq!(parsed(&res)["metricSets"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn get_vitals_freshness_reads_every_metric_set() {
    let e = default_env(register).await;
    Mock::given(path_regex("MetricSet$"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&e.server)
        .await;
    let sets = [
        "crashRateMetricSet",
        "anrRateMetricSet",
        "errorCountMetricSet",
        "slowStartRateMetricSet",
        "slowRenderingRateMetricSet",
        "excessiveWakeupRateMetricSet",
        "stuckBackgroundWakelockRateMetricSet",
        "lmkRateMetricSet",
        "bitmapMemoryUsageMetricSet",
        "anonRssAndSwapMemoryUsageMetricSet",
    ];
    let res = e
        .call("get_vitals_freshness", json!({"metric_sets": sets}))
        .await;
    assert!(!res.is_error);
    assert_eq!(e.requests().await.len(), sets.len());
}

#[tokio::test]
async fn get_vitals_freshness_reports_per_metric_set_failures_instead_of_failing() {
    let e = default_env(register).await;
    Mock::given(path_regex("crashRateMetricSet$"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"name": "apps/com.acme.app/crashRateMetricSet", "freshnessInfo": {"freshnesses": []}}),
        ))
        .mount(&e.server)
        .await;
    Mock::given(path_regex("slowRenderingRateMetricSet$"))
        .respond_with(ResponseTemplate::new(403).set_body_string("no games data"))
        .mount(&e.server)
        .await;
    let res = e
        .call(
            "get_vitals_freshness",
            json!({"metric_sets": ["crashRateMetricSet", "slowRenderingRateMetricSet"]}),
        )
        .await;
    assert!(!res.is_error);
    let sets = &parsed(&res)["metricSets"];
    assert_eq!(sets[0]["freshnessInfo"], json!({"freshnesses": []}));
    assert_eq!(
        sets[1],
        json!({
            "name": "apps/com.acme.app/slowRenderingRateMetricSet",
            "error": "Error: 403 Forbidden: no games data"
        })
    );
}

#[tokio::test]
async fn search_error_issues_flattens_the_interval_into_query_params() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({
        "errorIssues": [{"name": "apps/com.acme.app/errorIssues/1234", "annotations": [{"category": "Insight", "title": "t", "body": "b"}]}],
        "nextPageToken": "next-issue",
    }))])
        .await;
    let res = e
        .call(
            "search_error_issues",
            range(json!({
                "filter": "errorIssueType = CRASH",
                "order_by": "errorReportCount desc",
                "limit": 10,
                "page_token": "tok-issues",
                "sample_error_report_limit": 1,
            })),
        )
        .await;

    assert_eq!(
        e.requests().await[0].url.path(),
        "/v1beta1/apps/com.acme.app/errorIssues:search"
    );
    for (key, value) in [
        ("interval.startTime.year", "2026"),
        ("interval.startTime.month", "8"),
        ("interval.startTime.day", "1"),
        ("interval.endTime.day", "13"),
        ("filter", "errorIssueType = CRASH"),
        ("orderBy", "errorReportCount desc"),
        ("pageSize", "10"),
        ("pageToken", "tok-issues"),
        ("sampleErrorReportLimit", "1"),
    ] {
        assert_eq!(e.query(0, key).await.as_deref(), Some(value), "{key}");
    }
    let payload = parsed(&res);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["nextPageToken"], "next-issue");
}

#[tokio::test]
async fn search_endpoints_send_utc_while_metric_endpoints_send_los_angeles() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"errorIssues": []})),
        ok(json!({"errorReports": []})),
        ok(json!({"rows": []})),
    ])
    .await;
    e.call("search_error_issues", range(json!({}))).await;
    assert_eq!(
        e.query(0, "interval.startTime.timeZone.id")
            .await
            .as_deref(),
        Some("UTC")
    );
    assert_eq!(
        e.query(0, "interval.endTime.timeZone.id").await.as_deref(),
        Some("UTC")
    );

    e.call("search_error_reports", range(json!({}))).await;
    assert_eq!(
        e.query(1, "interval.startTime.timeZone.id")
            .await
            .as_deref(),
        Some("UTC")
    );

    e.call("query_crash_rate", range(json!({}))).await;
    assert_eq!(
        e.body(2).await["timelineSpec"]["startTime"]["timeZone"],
        json!({"id": "America/Los_Angeles"})
    );
}

#[tokio::test]
async fn search_error_reports_searches_individual_reports_with_pagination() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"errorReports": [], "nextPageToken": "next-rep"}),
    )])
    .await;
    let res = e
        .call(
            "search_error_reports",
            range(json!({
                "filter": "errorIssueId = 1234",
                "limit": 100,
                "page_token": "tok-rep",
            })),
        )
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/v1beta1/apps/com.acme.app/errorReports:search"
    );
    assert_eq!(
        e.query(0, "filter").await.as_deref(),
        Some("errorIssueId = 1234")
    );
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("100"));
    assert_eq!(e.query(0, "pageToken").await.as_deref(), Some("tok-rep"));
    assert_eq!(parsed(&res)["nextPageToken"], "next-rep");

    let too_large = e
        .call("search_error_reports", range(json!({"limit": 101})))
        .await;
    assert!(too_large.is_error);
    assert!(too_large.text.contains("<=100"));
}

#[tokio::test]
async fn surfaces_invalid_dates_as_tool_errors() {
    let e = default_env(register).await;
    let res = e
        .call(
            "query_crash_rate",
            json!({"start_date": "yesterday", "end_date": "2026-08-13"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("expected YYYY-MM-DD"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("query_crash_rate", range(json!({}))).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
}

#[test]
fn registers_every_tool_regardless_of_the_gates() {
    let all = [
        "query_crash_rate",
        "query_anr_rate",
        "query_error_counts",
        "query_slow_start_rate",
        "query_slow_rendering_rate",
        "query_excessive_wakeup_rate",
        "query_stuck_wakelock_rate",
        "query_lmk_rate",
        "query_bitmap_memory_usage",
        "query_memory_usage",
        "list_anomalies",
        "get_vitals_freshness",
        "search_error_issues",
        "search_error_reports",
    ];
    assert_eq!(names(register, false, false), all);
    assert_eq!(names(register, true, true), all);
}
