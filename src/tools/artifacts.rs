use crate::play::fs::read_file;
use crate::prelude::*;

const BUNDLE_UPLOAD_TIMEOUT_MS: u64 = 10 * 60 * 1000;

fn extname(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    let base = trimmed.rsplit('/').next().unwrap_or("");
    match base.rfind('.') {
        None | Some(0) => String::new(),
        Some(1) if base == ".." => String::new(),
        Some(i) => base[i..].to_string(),
    }
}

fn package_only() -> S {
    object(vec![("package_name", package_arg())])
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_bundles",
        "List the app bundles (AABs) uploaded for an app, each with versionCode, sha1 and sha256. Use the versionCode values with create_release to ship a bundle to a track. Upload a new bundle with upload_bundle (needs the write and destructive opt-ins), from CI or in the Play Console.",
        package_only(),
        Ann::ReadOnly,
        list_bundles,
    );

    r.tool(
        "list_apks",
        "List the APKs uploaded for an app, each with versionCode and binary hashes. Most apps ship bundles instead \u{2014} use list_bundles for those. Use the versionCode values with create_release.",
        package_only(),
        Ann::ReadOnly,
        list_apks,
    );

    r.tool(
        "list_generated_apks",
        "List the APKs Google Play generated from an uploaded bundle for a given version code, grouped by signing key, including split, standalone and universal APKs with their download ids. Use list_bundles to find version codes.",
        object(vec![
            ("version_code", string().describe("Version code of the uploaded bundle, e.g. '415'. Get it from list_bundles.")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_generated_apks,
    );

    r.tool(
        "get_expansion_file",
        "Get the OBB expansion file attached to an APK version code, returning fileSize and referencesVersion. Legacy APK-only feature: apps shipping app bundles use asset packs instead and will get an error here.",
        object(vec![
            ("apk_version_code", string().describe("Version code of the APK, e.g. '415'")),
            ("expansion_file_type", string_enum(&["main", "patch"]).describe("Which expansion file to read: 'main' or 'patch'")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_expansion_file,
    );

    r.tool(
        "list_device_tier_configs",
        "List the device tier configs of an app, newest first. A device tier config groups devices into tiers by RAM, system-on-chip and other selectors so one app bundle can serve different assets per tier. Each entry has a deviceTierConfigId plus its deviceGroups, deviceTierSet and userCountrySets; pass an id to get_device_tier_config for the full definition. Returns 10 by default, 100 at most; pass page_token from nextPageToken to continue. Device tier configs are read-only here \u{2014} create them in the Play Console or with bundletool.",
        object(vec![
            ("limit", int().min(1).max(100).optional().describe("Max device tier configs (default: 10)")),
            ("page_token", string().optional().describe("nextPageToken from a previous call")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_device_tier_configs,
    );

    r.tool(
        "get_device_tier_config",
        "Get one device tier config by id, with its deviceGroups (each a named set of device selectors \u{2014} a device belongs to the group if it matches any selector), deviceTierSet and userCountrySets. Get ids from list_device_tier_configs. Bundles using Play Asset Delivery target these groups and tiers.",
        object(vec![
            ("device_tier_config_id", string().describe("Id of the device tier config. Get it from list_device_tier_configs.")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_device_tier_config,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "create_device_tier_config",
        "Create a new device tier config for an app, defining the device groups, tiers and country sets that Play Asset Delivery can target. The API cannot change or delete a config: to change one, create a new config and reference it from the next bundle upload (device_tier_config_id of upload_bundle, or 'LATEST'). Start from an existing config read with get_device_tier_config. Not part of the edits workflow, so there is no validate_only dry run. Returns the created config with its deviceTierConfigId.",
        object(vec![
            ("config", resource_arg("The DeviceTierConfig in Google's format, as get_device_tier_config returns it without deviceTierConfigId: deviceGroups [{name:'high_ram',deviceSelectors:[{deviceRam:{minBytes:'8000000000'}}]}], deviceTierSet {deviceTiers:[{level:1,deviceGroupNames:['high_ram']}]} and optionally userCountrySets [{name:'latam',countryCodes:['BR','MX']}]")),
            ("allow_unknown_devices", boolean().optional().describe("Accept device IDs in the selectors that Play's device catalog does not know")),
            ("package_name", package_arg()),
        ]),
        Ann::Additive,
        create_device_tier_config,
    );

    if !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "upload_bundle",
        "Upload an Android App Bundle (.aab) from a local file and return its versionCode, sha1 and sha256. Without track the bundle is only added to the app's artifacts: pass the returned versionCode to create_release to ship it. With track the same edit also creates a release of the new bundle on that track, replacing whatever releases that track currently has \u{2014} as a 'draft' unless status says otherwise; use create_release instead for staged rollouts or country targeting. The versionCode must be higher than every bundle already uploaded, and the bundle must be signed with the app's upload key. Large bundles take minutes: the upload times out after 10 minutes. validate_only still uploads the whole file, then validates and discards the edit, so the bundle is not kept.",
        object(merge(
            vec![
                ("file_path", string().describe("Absolute path to a local .aab file to upload")),
                ("track", string().optional().describe("Also release the uploaded bundle on this track: 'internal', 'alpha', 'beta', 'production' or a custom track. Omit to upload without releasing.")),
                ("status", string_enum(&["draft", "completed"]).optional().describe("Status of the release created on track: 'draft' (default) stages it without publishing, 'completed' releases it to all users of the track. Only with track.")),
                ("release_name", string().optional().describe("Release name shown in the Play Console, e.g. '1.4.0 (415)'. Only with track.")),
                ("release_notes", release_notes_schema().describe("Release notes per locale, e.g. [{language:'en-US',text:'Bug fixes'}]. Only with track.")),
                ("ack_bundle_installation_warning", boolean().optional().describe("Acknowledge the warning that the bundle's install size may be too large for some devices; Google rejects such a bundle unless this is true")),
                ("device_tier_config_id", string().optional().describe("Device tier config to generate deliverables with: an id from list_device_tier_configs, or 'LATEST' for the newest one. Omit for bundles without device tier targeting.")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        upload_bundle,
    );

    r.tool(
        "upload_deobfuscation_file",
        "Upload a deobfuscation file for an uploaded bundle or APK from a local file, so crashes and ANRs in Play Console and the vitals error tools show readable stack traces: a ProGuard/R8 mapping.txt ('proguard') or a zip of native debug symbols ('nativeCode'). The file attaches to one version code (use list_bundles or list_apks) and replaces the one of the same type already attached to it. The upload times out after 10 minutes. validate_only still uploads the whole file, then validates and discards the edit, so the file is not kept. Returns the deobfuscationFile with its symbolType.",
        object(merge(
            vec![
                ("file_path", string().describe("Absolute path to the local file: the mapping.txt for 'proguard', a .zip of native debug symbols for 'nativeCode'")),
                ("apk_version_code", string().describe("Version code of the uploaded bundle or APK the file belongs to, e.g. '415'. Get it from list_bundles or list_apks.")),
                ("file_type", string_enum(&["proguard", "nativeCode"]).describe("'proguard' for a ProGuard/R8 mapping file, 'nativeCode' for native debug symbols")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        upload_deobfuscation_file,
    );
}

async fn list_bundles(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    read_with_edit(client, &pkg, |base| async move {
        client.get(&format!("{base}/bundles"), Query::new()).await
    })
    .await
}

async fn list_apks(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    read_with_edit(client, &pkg, |base| async move {
        client.get(&format!("{base}/apks"), Query::new()).await
    })
    .await
}

async fn list_generated_apks(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!(
                "/applications/{}/generatedApks/{}",
                enc(&pkg),
                enc(a.req("version_code"))
            ),
            Query::new(),
        )
        .await
}

async fn get_expansion_file(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let apk = a.req("apk_version_code");
    let kind = a.req("expansion_file_type");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(
                &format!("{base}/apks/{}/expansionFiles/{kind}", enc(apk)),
                Query::new(),
            )
            .await
    })
    .await
}

async fn list_device_tier_configs(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let res = c
        .client
        .get(
            &format!("/applications/{}/deviceTierConfigs", enc(&pkg)),
            Query::new()
                .add("pageSize", a.get("limit"))
                .add("pageToken", a.get("page_token")),
        )
        .await?;
    let count = res
        .get("deviceTierConfigs")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    Ok(spread(
        vec![("packageName", json!(pkg)), ("count", json!(count))],
        &res,
    ))
}

async fn get_device_tier_config(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!(
                "/applications/{}/deviceTierConfigs/{}",
                enc(&pkg),
                enc(a.req("device_tier_config_id"))
            ),
            Query::new(),
        )
        .await
}

async fn create_device_tier_config(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!("/applications/{}/deviceTierConfigs", enc(&pkg)),
            a.get("config"),
            Query::new().add("allowUnknownDevices", a.bool("allow_unknown_devices")),
        )
        .await
}

async fn upload_bundle(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let file_path = a.req("file_path");
    let ext = extname(file_path).to_lowercase();
    if ext != ".aab" {
        return Err(Error::new(format!(
            "Unsupported file type '{ext}'. Only .aab app bundles can be uploaded."
        )));
    }
    let track = a.str("track");
    if track.is_none() && (a.has("status") || a.has("release_name") || a.has("release_notes")) {
        return Err(Error::new(
            "status, release_name and release_notes need track to be set.",
        ));
    }
    let bytes = read_file(file_path).await?;
    let client = &c.client;
    let a = &a;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let bundle = client
                .upload(
                    &format!("{base}/bundles"),
                    bytes,
                    "application/octet-stream",
                    Query::new()
                        .add(
                            "ackBundleInstallationWarning",
                            a.bool("ack_bundle_installation_warning"),
                        )
                        .add("deviceTierConfigId", a.str("device_tier_config_id")),
                    Some(BUNDLE_UPLOAD_TIMEOUT_MS),
                )
                .await?;
            let Some(track) = track else {
                return Ok(json!({"bundle": bundle}));
            };
            let version_code = match bundle.get("versionCode") {
                None => "undefined".to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
            };
            let mut release = Map::new();
            release.insert("versionCodes".into(), json!([version_code]));
            release.insert("status".into(), json!(a.str("status").unwrap_or("draft")));
            if let Some(name) = a.get("release_name") {
                release.insert("name".into(), name.clone());
            }
            if let Some(notes) = a.get("release_notes") {
                release.insert("releaseNotes".into(), notes.clone());
            }
            let updated = client
                .put(
                    &format!("{base}/tracks/{}", enc(track)),
                    &json!({"track": track, "releases": [Value::Object(release)]}),
                    Query::new(),
                )
                .await?;
            Ok(json!({"bundle": bundle, "track": updated}))
        },
        &edit_options(a),
    )
    .await?;
    Ok(spread(
        vec![
            ("committed", json!(committed)),
            ("validatedOnly", json!(!committed)),
        ],
        &result,
    ))
}

async fn upload_deobfuscation_file(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let bytes = read_file(a.req("file_path")).await?;
    let client = &c.client;
    let a = &a;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .upload(
                    &format!(
                        "{base}/apks/{}/deobfuscationFiles/{}",
                        enc(a.req("apk_version_code")),
                        enc(a.req("file_type"))
                    ),
                    bytes,
                    "application/octet-stream",
                    Query::new(),
                    Some(BUNDLE_UPLOAD_TIMEOUT_MS),
                )
                .await
        },
        &edit_options(a),
    )
    .await?;
    Ok(spread(
        vec![
            ("committed", json!(committed)),
            ("validatedOnly", json!(!committed)),
        ],
        &result,
    ))
}
