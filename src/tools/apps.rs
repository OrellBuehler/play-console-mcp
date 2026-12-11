use crate::play::fs::read_file;
use crate::prelude::*;

const CUSTOM_APP_UPLOAD_TIMEOUT_MS: u64 = 10 * 60 * 1000;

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

    if !r.ctx.allow_writes || !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "create_custom_app",
        "Create a private custom app in a developer account from a local APK or app bundle (Play Custom App Publishing API), and make it available to the account's own organization and optionally to other organizations. Apps cannot be deleted afterwards and the package name of the uploaded file is claimed for good. The file is uploaded in the same request, so large files take minutes: the upload times out after 10 minutes. Returns the created app's packageName; the app then shows up in list_apps. Needs a service account with permission to create apps in the account.",
        object(vec![
            ("title", string().describe("Title of the app, shown in Play Console and to the organizations that get it")),
            ("language_code", string().describe("Default listing language in BCP 47 format, e.g. 'en-US'")),
            ("file_path", string().describe("Absolute path to the local .apk or .aab file to create the app from")),
            ("organizations", array(object(vec![
                ("organization_id", string().describe("ID of the organization")),
                ("organization_name", string().optional().describe("Human-readable name of the organization, to help recognise it")),
            ])).optional().describe("Organizations the app is restricted to. The organization linked to the developer account is only included when listed here explicitly. Omit to make the app available to the account's own organization only.")),
            ("developer_id", string().optional().describe("Developer account ID: the number in the Play Console URL, play.google.com/console/developers/<id> (defaults to GOOGLE_PLAY_DEVELOPER_ID)")),
        ]),
        Ann::Destructive,
        create_custom_app,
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

async fn create_custom_app(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let bytes = read_file(a.req("file_path")).await?;
    let mut app = json!({
        "title": a.req("title"),
        "languageCode": a.req("language_code"),
    });
    if let Some(Value::Array(orgs)) = a.get("organizations") {
        app["organizations"] = Value::Array(
            orgs.iter()
                .map(|o| {
                    let mut org = json!({"organizationId": o["organization_id"]});
                    if let Some(name) = o.get("organization_name") {
                        org["organizationName"] = name.clone();
                    }
                    org
                })
                .collect(),
        );
    }
    c.custom_app
        .upload_with_metadata(
            &format!("/accounts/{}/customApps", enc(&developer)),
            &app,
            bytes,
            "application/octet-stream",
            Query::new(),
            Some(CUSTOM_APP_UPLOAD_TIMEOUT_MS),
        )
        .await
}
