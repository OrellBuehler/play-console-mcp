import { REPORTING, c, get, post } from "../lib.mjs";

const app = `${REPORTING}/apps/com.acme.app`;
const range = { start_date: "2026-08-01", end_date: "2026-08-13" };
const rows = {
  rows: [
    { startTime: { year: 2026 }, metrics: { crashRate: { decimalValue: { value: "0.01" } } } },
  ],
};

const queries = [
  ["query_crash_rate", "crashRateMetricSet"],
  ["query_anr_rate", "anrRateMetricSet"],
  ["query_error_counts", "errorCountMetricSet"],
  ["query_slow_start_rate", "slowStartRateMetricSet"],
  ["query_slow_rendering_rate", "slowRenderingRateMetricSet"],
  ["query_excessive_wakeup_rate", "excessiveWakeupRateMetricSet"],
  ["query_stuck_wakelock_rate", "stuckBackgroundWakelockRateMetricSet"],
  ["query_lmk_rate", "lmkRateMetricSet"],
  ["query_bitmap_memory_usage", "bitmapMemoryUsageMetricSet"],
  ["query_memory_usage", "anonRssAndSwapMemoryUsageMetricSet"],
];

const search = {
  start_date: "2026-08-01",
  end_date: "2026-08-13",
};

export default [
  ...queries.map(([tool, set]) => c(tool, { ...range }, [post(`${app}/${set}:query`, rows)])),
  ...queries.map(([tool, set]) =>
    c(
      tool,
      {
        ...range,
        dimensions: ["versionCode", "reportType", "versionCode"],
        filter: "versionCode = 415",
        limit: 200,
        metrics: ["distinctUsers"],
      },
      [post(`${app}/${set}:query`, { rows: [], nextPageToken: "n" })],
      "dimensions, filter, limit, metrics",
    ),
  ),
  c(
    "query_crash_rate",
    { ...range, aggregation_period: "HOURLY" },
    [post(`${app}/crashRateMetricSet:query`, rows)],
    "hourly uses UTC",
  ),
  c(
    "query_crash_rate",
    { ...range, aggregation_period: "DAILY", filter: "" },
    [post(`${app}/crashRateMetricSet:query`, { rows: [] })],
    "empty filter is dropped",
  ),
  c(
    "query_slow_start_rate",
    { ...range, aggregation_period: "HOURLY" },
    [post(`${app}/slowStartRateMetricSet:query`, rows)],
    "daily-only rejects hourly",
  ),
  c(
    "query_crash_rate",
    { start_date: "yesterday", end_date: "2026-08-13" },
    [post(`${app}/crashRateMetricSet:query`, rows)],
    "invalid start date",
  ),
  c(
    "query_crash_rate",
    { start_date: "2026-08-01", end_date: "2026-8-13" },
    [post(`${app}/crashRateMetricSet:query`, rows)],
    "invalid end date",
  ),
  c(
    "query_crash_rate",
    { start_date: "2026-08-01\n", end_date: "2026-08-13" },
    [post(`${app}/crashRateMetricSet:query`, rows)],
    "trailing newline date",
  ),
  c(
    "query_crash_rate",
    { start_date: "0000-00-00", end_date: "2026-13-45" },
    [post(`${app}/crashRateMetricSet:query`, rows)],
    "out-of-range but well-formed dates",
  ),
  c(
    "query_crash_rate",
    { ...range },
    [post(`${app}/crashRateMetricSet:query`, { status: 403, body: "no access" })],
    "upstream error",
  ),
  c(
    "query_crash_rate",
    { ...range },
    [post(`${app}/crashRateMetricSet:query`, { count: 99, rows: [1, 2], extra: true })],
    "response count key is overridden",
  ),
  c(
    "query_anr_rate",
    { ...range, package_name: "com.other.app" },
    [post(`${REPORTING}/apps/com.other.app/anrRateMetricSet:query`, rows)],
    "package override",
  ),
  c("list_anomalies", {}, [
    get(`${app}/anomalies`, { anomalies: [{ name: "a1" }], nextPageToken: "next" }),
  ]),
  c(
    "list_anomalies",
    { filter: 'activeBetween("2026-08-01T00:00:00Z", UNBOUNDED)', limit: 50, page_token: "tok-2" },
    [get(`${app}/anomalies`, { anomalies: [] })],
    "filter and pagination",
  ),
  c("list_anomalies", { filter: "" }, [get(`${app}/anomalies`, {})], "empty filter"),
  c(
    "list_anomalies",
    {},
    [get(`${app}/anomalies`, { status: 500, body: "boom" })],
    "upstream error",
  ),
  c("get_vitals_freshness", { metric_sets: ["crashRateMetricSet"] }, [
    get(`${app}/crashRateMetricSet`, {
      name: "apps/com.acme.app/crashRateMetricSet",
      freshnessInfo: { freshnesses: [] },
    }),
  ]),
  c(
    "get_vitals_freshness",
    { metric_sets: ["slowRenderingRateMetricSet"] },
    [get(`${app}/slowRenderingRateMetricSet`, { status: 403, body: "no games data" })],
    "failing metric set is reported inline",
  ),
  c(
    "get_vitals_freshness",
    { metric_sets: ["lmkRateMetricSet"] },
    [get(`${app}/lmkRateMetricSet`, "")],
    "empty body is reported inline",
  ),
  c("get_vitals_freshness", { metric_sets: [] }, [], "empty metric set list"),
  c(
    "get_vitals_freshness",
    { package_name: "com.other.app", metric_sets: ["anonRssAndSwapMemoryUsageMetricSet"] },
    [get(`${REPORTING}/apps/com.other.app/anonRssAndSwapMemoryUsageMetricSet`, { name: "y" })],
    "package override",
  ),
  c("search_error_issues", { ...search }, [
    get(`${app}/errorIssues:search`, { errorIssues: [{ name: "i1" }] }),
  ]),
  c(
    "search_error_issues",
    { ...search, filter: "errorReportType = CRASH", order_by: "errorReportCount desc", limit: 10 },
    [get(`${app}/errorIssues:search`, { errorIssues: [], nextPageToken: "n" })],
    "filter, order and limit",
  ),
  c(
    "search_error_issues",
    { ...search, filter: "", order_by: "" },
    [get(`${app}/errorIssues:search`, {})],
    "empty filter and order",
  ),
  c(
    "search_error_issues",
    { start_date: "nope", end_date: "2026-08-13" },
    [get(`${app}/errorIssues:search`, {})],
    "invalid date",
  ),
  c(
    "search_error_issues",
    { ...search },
    [get(`${app}/errorIssues:search`, { status: 400, body: "Unsupported timezone" })],
    "upstream error",
  ),
  c("search_error_reports", { ...search }, [
    get(`${app}/errorReports:search`, { errorReports: [{ name: "r1", reportText: "stack" }] }),
  ]),
  c(
    "search_error_reports",
    { ...search, filter: "issue = 'apps/com.acme.app/errorIssues/abc'", limit: 5 },
    [get(`${app}/errorReports:search`, { errorReports: [] })],
    "filter and limit",
  ),
  c(
    "search_error_reports",
    { start_date: "2026-08-01", end_date: "13.08.2026" },
    [get(`${app}/errorReports:search`, {})],
    "invalid end date",
  ),
  c(
    "search_error_reports",
    { ...search },
    [get(`${app}/errorReports:search`, { status: 403, body: "no" })],
    "upstream error",
  ),
];
