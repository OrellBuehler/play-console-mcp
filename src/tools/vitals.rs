use crate::prelude::*;
use futures_util::future::join_all;

const DIMENSIONS: [&str; 24] = [
    "apiLevel",
    "versionCode",
    "countryCode",
    "reportType",
    "issueId",
    "isUserPerceived",
    "deviceModel",
    "deviceBrand",
    "deviceType",
    "deviceRamBucket",
    "deviceSocMake",
    "deviceSocModel",
    "deviceCpuMake",
    "deviceCpuModel",
    "deviceGpuMake",
    "deviceGpuModel",
    "deviceGpuVersion",
    "deviceVulkanVersion",
    "deviceGlEsVersion",
    "deviceScreenSize",
    "deviceScreenDpi",
    "startType",
    "processName",
    "appState",
];

const METRIC_SETS: [&str; 10] = [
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

const DEFAULT_FRESHNESS_SETS: [&str; 3] = [
    "crashRateMetricSet",
    "anrRateMetricSet",
    "errorCountMetricSet",
];

const SEARCH_TIME_ZONE: &str = "UTC";

#[derive(Debug)]
pub struct DateParts {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

pub fn parse_date(value: &str) -> Result<DateParts> {
    let b = value.as_bytes();
    let shaped = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shaped {
        return Err(Error::new(format!(
            "Invalid date '{value}', expected YYYY-MM-DD"
        )));
    }
    let num = |s: &str| s.parse::<i64>().unwrap_or(0);
    Ok(DateParts {
        year: num(&value[0..4]),
        month: num(&value[5..7]),
        day: num(&value[8..10]),
    })
}

fn time_zone_for(aggregation_period: &str) -> &'static str {
    if aggregation_period == "HOURLY" {
        "UTC"
    } else {
        "America/Los_Angeles"
    }
}

fn metric_shape() -> Fields {
    vec![
        ("package_name", package_arg()),
        (
            "start_date",
            string().describe("Start date (inclusive) as YYYY-MM-DD, e.g. '2026-08-01'"),
        ),
        (
            "end_date",
            string().describe("End date (inclusive) as YYYY-MM-DD, e.g. '2026-08-13'"),
        ),
        (
            "dimensions",
            array(string_enum(&DIMENSIONS)).optional().describe(
                "Break the metrics down by these dimensions, e.g. ['versionCode','deviceModel']",
            ),
        ),
        (
            "filter",
            string()
                .optional()
                .describe(r#"AIP-160 filter over dimensions, e.g. "versionCode = 415""#),
        ),
        (
            "limit",
            int()
                .min(1)
                .max(1000)
                .optional()
                .describe("Max rows to return (default: 50)"),
        ),
    ]
}

fn aggregation_arg(daily_only: bool) -> S {
    if daily_only {
        string_enum(&["DAILY"])
            .optional()
            .describe("Aggregation granularity \u{2014} this metric set only supports DAILY")
    } else {
        string_enum(&["DAILY", "HOURLY"])
            .optional()
            .describe("Aggregation granularity (default: DAILY)")
    }
}

fn search_shape() -> Fields {
    vec![
        ("package_name", package_arg()),
        (
            "start_date",
            string().describe("Start date (inclusive) as YYYY-MM-DD"),
        ),
        (
            "end_date",
            string().describe("End date (inclusive) as YYYY-MM-DD"),
        ),
        (
            "filter",
            string()
                .optional()
                .describe(r#"AIP-160 filter, e.g. "errorReportType = CRASH""#),
        ),
        (
            "limit",
            int()
                .min(1)
                .max(1000)
                .optional()
                .describe("Max results (default: 25)"),
        ),
    ]
}

fn interval_params(a: &Args) -> Result<Query> {
    let start = parse_date(a.req("start_date"))?;
    let end = parse_date(a.req("end_date"))?;
    Ok(Query::new()
        .add("interval.startTime.year", start.year)
        .add("interval.startTime.month", start.month)
        .add("interval.startTime.day", start.day)
        .add("interval.startTime.timeZone.id", SEARCH_TIME_ZONE)
        .add("interval.endTime.year", end.year)
        .add("interval.endTime.month", end.month)
        .add("interval.endTime.day", end.day)
        .add("interval.endTime.timeZone.id", SEARCH_TIME_ZONE))
}

fn non_empty<'a>(a: &'a Args, key: &str) -> Option<&'a str> {
    a.str(key).filter(|s| !s.is_empty())
}

fn count_of(res: &Value, key: &str) -> usize {
    res.get(key).and_then(Value::as_array).map_or(0, Vec::len)
}

fn metric_tool(
    r: &mut Registry,
    name: &'static str,
    description: &'static str,
    metric_set: &'static str,
    default_metrics: &'static [&'static str],
    extra_dimensions: &'static [&'static str],
    daily_only: bool,
) {
    r.tool(
        name,
        description,
        object(merge(
            metric_shape(),
            vec![
                ("aggregation_period", aggregation_arg(daily_only)),
                (
                    "metrics",
                    array(string()).optional().describe(format!(
                        "Metrics to fetch (default: {})",
                        default_metrics.join(", ")
                    )),
                ),
            ],
        )),
        Ann::ReadOnly,
        move |c, a| async move {
            let pkg = c.package(&a)?;
            let period = a.str("aggregation_period").unwrap_or("DAILY");
            let zone = time_zone_for(period);
            let start = parse_date(a.req("start_date"))?;
            let end = parse_date(a.req("end_date"))?;
            let mut dimensions: Vec<String> = Vec::new();
            for d in a
                .strings("dimensions")
                .unwrap_or_default()
                .into_iter()
                .chain(extra_dimensions.iter().map(|s| s.to_string()))
            {
                if !dimensions.contains(&d) {
                    dimensions.push(d);
                }
            }
            let metrics = a
                .get("metrics")
                .cloned()
                .unwrap_or_else(|| json!(default_metrics));
            let mut body = json!({
                "timelineSpec": {
                    "aggregationPeriod": period,
                    "startTime": {"year": start.year, "month": start.month, "day": start.day, "timeZone": {"id": zone}},
                    "endTime": {"year": end.year, "month": end.month, "day": end.day, "timeZone": {"id": zone}},
                },
                "dimensions": dimensions,
                "metrics": metrics,
                "pageSize": a.get("limit").cloned().unwrap_or(json!(50)),
            });
            if let Some(filter) = non_empty(&a, "filter") {
                body["filter"] = json!(filter);
            }
            let res = c
                .reporting
                .post(
                    &format!("/apps/{}/{metric_set}:query", enc(&pkg)),
                    Some(&body),
                    Query::new(),
                )
                .await?;
            Ok(spread(
                vec![
                    ("packageName", json!(pkg)),
                    ("count", json!(count_of(&res, "rows"))),
                ],
                &res,
            ))
        },
    );
}

pub fn register(r: &mut Registry) {
    metric_tool(
        r,
        "query_crash_rate",
        "Query the crash rate of an app over time from Android vitals: crashRate (share of distinct users who experienced a crash) and userPerceivedCrashRate (crashes while the user was interacting). Optionally break down by version code, device model, country and more. Data is aggregated daily in America/Los_Angeles, lags about one day, and slices with too few users are omitted by Google.",
        "crashRateMetricSet",
        &["crashRate", "userPerceivedCrashRate", "distinctUsers"],
        &[],
        false,
    );

    metric_tool(
        r,
        "query_anr_rate",
        "Query the ANR (Application Not Responding) rate of an app over time from Android vitals: anrRate and userPerceivedAnrRate. Optionally break down by version code, device model, country and more. Data is aggregated daily in America/Los_Angeles and lags about one day.",
        "anrRateMetricSet",
        &["anrRate", "userPerceivedAnrRate", "distinctUsers"],
        &[],
        false,
    );

    metric_tool(
        r,
        "query_error_counts",
        "Query absolute counts of error reports (crashes and ANRs) over time: errorReportCount and distinctUsers. Rows are always broken down by reportType (CRASH/ANR/NON_FATAL), which the API requires; add issueId to see which issues drive the volume, then use search_error_issues for details.",
        "errorCountMetricSet",
        &["errorReportCount", "distinctUsers"],
        &["reportType"],
        false,
    );

    metric_tool(
        r,
        "query_slow_start_rate",
        "Query how often the app started slowly: slowStartRate (share of distinct users that had a slow Activity start) plus distinctUsers. Rows are always broken down by startType (COLD/WARM/HOT), which the API requires, since the thresholds differ per start type. Ask for slowStartRate7dUserWeighted or slowStartRate28dUserWeighted in metrics for the user-weighted rolling averages the Play Console shows. Daily aggregation only.",
        "slowStartRateMetricSet",
        &["slowStartRate", "distinctUsers"],
        &["startType"],
        true,
    );

    metric_tool(
        r,
        "query_slow_rendering_rate",
        "Query the slow rendering rate of a game: slowRenderingRate20Fps and slowRenderingRate30Fps (share of distinct users whose sessions missed the target frame rate on more than 25% of frames) plus distinctUsers. Google only collects this for games \u{2014} other apps get an error or empty rows. Ask for the *7dUserWeighted / *28dUserWeighted variants in metrics for rolling averages. Daily aggregation only.",
        "slowRenderingRateMetricSet",
        &["slowRenderingRate20Fps", "slowRenderingRate30Fps", "distinctUsers"],
        &[],
        true,
    );

    metric_tool(
        r,
        "query_excessive_wakeup_rate",
        "Query the excessive wakeup rate: excessiveWakeupRate (share of distinct users that had more than 10 AlarmManager wakeups per hour) plus distinctUsers. This is a battery-drain metric and counts users doing background work, not just foreground usage. Ask for excessiveWakeupRate7dUserWeighted or excessiveWakeupRate28dUserWeighted in metrics for rolling averages. Daily aggregation only.",
        "excessiveWakeupRateMetricSet",
        &["excessiveWakeupRate", "distinctUsers"],
        &[],
        true,
    );

    metric_tool(
        r,
        "query_stuck_wakelock_rate",
        "Query the stuck background wakelock rate: stuckBgWakelockRate (share of distinct users that held a PowerManager wakelock in the background for more than one hour) plus distinctUsers. Another battery-drain metric, counted over users doing any work on the device. Ask for stuckBgWakelockRate7dUserWeighted or stuckBgWakelockRate28dUserWeighted in metrics for rolling averages. Daily aggregation only.",
        "stuckBackgroundWakelockRateMetricSet",
        &["stuckBgWakelockRate", "distinctUsers"],
        &[],
        true,
    );

    metric_tool(
        r,
        "query_lmk_rate",
        "Query the low-memory-kill rate: userPerceivedLmkRate (share of distinct users whose app was killed by the system for memory pressure while they were actively using it) plus distinctUsers. Read it next to query_crash_rate and query_anr_rate \u{2014} an LMK is a stability failure users see as the app disappearing, but it is not reported as a crash. Ask for userPerceivedLmkRate7dUserWeighted or userPerceivedLmkRate28dUserWeighted in metrics for rolling averages. Daily aggregation only.",
        "lmkRateMetricSet",
        &["userPerceivedLmkRate", "distinctUsers"],
        &[],
        true,
    );

    metric_tool(
        r,
        "query_bitmap_memory_usage",
        "Query bitmap memory usage percentiles: bitmapMemoryUsageP50/P90/P99 (bytes) plus distinctUsers. Also supports P75 and P95 via metrics, and the processName and appState dimensions (e.g. FOREGROUND) on top of the usual device dimensions. Pair with query_lmk_rate when investigating memory pressure. Daily aggregation only.",
        "bitmapMemoryUsageMetricSet",
        &["bitmapMemoryUsageP50", "bitmapMemoryUsageP90", "bitmapMemoryUsageP99", "distinctUsers"],
        &[],
        true,
    );

    metric_tool(
        r,
        "query_memory_usage",
        "Query overall app memory usage percentiles (anonymous RSS plus swap, the figure Android vitals reports as memory usage): anonRssAndSwapMemoryUsageP50/P90/P99 in bytes plus distinctUsers. Also supports P75 and P95 via metrics, and the processName and appState dimensions. Use query_bitmap_memory_usage to see how much of it is bitmaps. Daily aggregation only.",
        "anonRssAndSwapMemoryUsageMetricSet",
        &[
            "anonRssAndSwapMemoryUsageP50",
            "anonRssAndSwapMemoryUsageP90",
            "anonRssAndSwapMemoryUsageP99",
            "distinctUsers",
        ],
        &[],
        true,
    );

    r.tool(
        "list_anomalies",
        "List anomalies Google detected in this app's vitals metrics \u{2014} datapoints that fall outside the expected range derived from historical data, flagged only when a metric got worse. Each anomaly has name, metricSet (which metric set it was found in), dimensions (the slice it applies to, e.g. a single versionCode or deviceModel), metric (the anomalous value) and timelineSpec (the period it covers). Feed those into the matching query_* tool to pull the full timeline for context. Returns 10 by default, 100 at most; pass page_token from nextPageToken for more. Start here to check whether anything is currently wrong instead of guessing date ranges.",
        object(vec![
            ("package_name", package_arg()),
            ("filter", string().optional().describe(r#"AIP-160 filter. The one supported function is activeBetween(startTime, endTime) with RFC-3339 timestamps or the literal UNBOUNDED, e.g. activeBetween("2026-08-01T00:00:00Z", UNBOUNDED)"#)),
            ("limit", int().min(1).max(100).optional().describe("Max anomalies (default: 10)")),
            ("page_token", string().optional().describe("nextPageToken from a previous call")),
        ]),
        Ann::ReadOnly,
        list_anomalies,
    );

    r.tool(
        "get_vitals_freshness",
        "Check how fresh Android vitals data is before querying it. Returns each requested metric set with freshnessInfo.freshnesses[], giving the latest end time available per aggregation period (DAILY, HOURLY) \u{2014} use it to pick an end_date the query_* tools will actually return rows for, since vitals data typically lags about a day. Defaults to the crash, ANR and error count metric sets. A metric set with no data for this app (slowRenderingRateMetricSet is games-only, for example) comes back with an error field instead of freshnessInfo rather than failing the whole call.",
        object(vec![
            ("package_name", package_arg()),
            (
                "metric_sets",
                array(string_enum(&METRIC_SETS)).optional().describe(format!(
                    "Metric sets to check (default: {})",
                    DEFAULT_FRESHNESS_SETS.join(", ")
                )),
            ),
        ]),
        Ann::ReadOnly,
        get_vitals_freshness,
    );

    r.tool(
        "search_error_issues",
        format!("Search grouped crash/ANR issues for an app (deduplicated stack traces). Each issue has a name containing its issue ID, type (CRASH/ANR), cause, location, errorReportCount, distinctUsers, affected versions, and an issueUri linking to the Play Console. Use the issue name with search_error_reports to read individual stack traces. {UNTRUSTED_NOTE}"),
        object(merge(
            search_shape(),
            vec![("order_by", string().optional().describe("Sort order, e.g. 'errorReportCount desc' or 'distinctUsers desc'"))],
        )),
        Ann::ReadOnly,
        search_error_issues,
    );

    r.tool(
        "search_error_reports",
        format!(r#"Search individual crash/ANR error reports for an app, including reportText with the raw stack trace, device info and app version. Filter to one issue with a filter like "issue = 'apps/com.acme.app/errorIssues/<id>'" using an issue name from search_error_issues. {UNTRUSTED_NOTE}"#),
        object(search_shape()),
        Ann::ReadOnly,
        search_error_reports,
    );
}

async fn list_anomalies(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let res = c
        .reporting
        .get(
            &format!("/apps/{}/anomalies", enc(&pkg)),
            Query::new()
                .add("pageSize", a.get("limit"))
                .add("pageToken", a.get("page_token"))
                .add("filter", non_empty(&a, "filter")),
        )
        .await?;
    Ok(spread(
        vec![
            ("packageName", json!(pkg)),
            ("count", json!(count_of(&res, "anomalies"))),
        ],
        &res,
    ))
}

async fn get_vitals_freshness(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let sets = a.strings("metric_sets").unwrap_or_else(|| {
        DEFAULT_FRESHNESS_SETS
            .iter()
            .map(|s| s.to_string())
            .collect()
    });
    let metric_sets = join_all(sets.iter().map(|set| {
        let (c, pkg) = (&c, &pkg);
        async move {
            match c
                .reporting
                .get(&format!("/apps/{}/{set}", enc(pkg)), Query::new())
                .await
            {
                Ok(v) => v,
                Err(e) => json!({"name": format!("apps/{pkg}/{set}"), "error": e.to_string()}),
            }
        }
    }))
    .await;
    Ok(json!({"packageName": pkg, "metricSets": metric_sets}))
}

async fn search_error_issues(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let params = interval_params(&a)?
        .add("pageSize", a.get("limit").cloned().unwrap_or(json!(25)))
        .add("filter", non_empty(&a, "filter"))
        .add("orderBy", non_empty(&a, "order_by"));
    let res = c
        .reporting
        .get(&format!("/apps/{}/errorIssues:search", enc(&pkg)), params)
        .await?;
    Ok(spread(
        vec![
            ("packageName", json!(pkg)),
            ("count", json!(count_of(&res, "errorIssues"))),
        ],
        &res,
    ))
}

async fn search_error_reports(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let params = interval_params(&a)?
        .add("pageSize", a.get("limit").cloned().unwrap_or(json!(25)))
        .add("filter", non_empty(&a, "filter"));
    let res = c
        .reporting
        .get(&format!("/apps/{}/errorReports:search", enc(&pkg)), params)
        .await?;
    Ok(spread(
        vec![
            ("packageName", json!(pkg)),
            ("count", json!(count_of(&res, "errorReports"))),
        ],
        &res,
    ))
}
