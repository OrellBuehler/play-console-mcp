use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_apps",
        "List the apps this service account can access, each with packageName, displayName and a resource name. Use it to discover package names when GOOGLE_PLAY_PACKAGE_NAME is not set or when working across several apps \u{2014} pass a packageName as the package_name argument of any other tool. Note displayName is the latest title set in the Play Console, which may not match the Play Store yet. Returns 50 apps by default, 1000 at most; pass page_token from nextPageToken to continue.",
        object(vec![
            ("limit", int().min(1).max(1000).optional().describe("Max apps (default: 50)")),
            ("page_token", string().optional().describe("nextPageToken from a previous call")),
        ]),
        Ann::ReadOnly,
        list_apps,
    );

    r.tool(
        "get_release_filter_options",
        "List the tracks and releases that vitals metrics can be filtered by. Returns tracks[] with displayName, type and servingReleases[] (each with displayName and the versionCodes it contains). Use those version codes to build the filter argument of query_crash_rate, query_anr_rate and the other query_* tools, e.g. \"versionCode = 415\". Only releases currently serving users are listed, so use list_tracks or list_releases for the full release picture.",
        object(vec![("package_name", package_arg())]),
        Ann::ReadOnly,
        get_release_filter_options,
    );
}

async fn list_apps(c: Ctx, a: Args) -> Result<Value> {
    let res = c
        .reporting
        .get(
            "/apps:search",
            Query::new()
                .add("pageSize", a.get("limit"))
                .add("pageToken", a.get("page_token")),
        )
        .await?;
    let count = res
        .get("apps")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    Ok(spread(vec![("count", json!(count))], &res))
}

async fn get_release_filter_options(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.reporting
        .get(
            &format!("/apps/{}:fetchReleaseFilterOptions", enc(&pkg)),
            Query::new(),
        )
        .await
}
