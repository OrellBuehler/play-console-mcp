use crate::prelude::*;

fn targeting_shape() -> Fields {
    vec![
        (
            "all_users",
            boolean().optional().describe(
                "Target every user of the app. Mutually exclusive with the other targeting fields.",
            ),
        ),
        (
            "region_codes",
            array(string())
                .optional()
                .describe("Two-letter uppercase region codes to target, e.g. ['DE','CH']"),
        ),
        (
            "sdk_levels",
            array(string())
                .optional()
                .describe("Android SDK levels to target, as strings, e.g. ['33','34']"),
        ),
        (
            "version_codes",
            array(string()).optional().describe(
                "Specific app version codes to target, e.g. ['415']. Get them from list_bundles.",
            ),
        ),
    ]
}

fn non_empty(a: &Args, key: &str) -> Option<Value> {
    a.get(key)
        .filter(|v| v.as_array().is_some_and(|items| !items.is_empty()))
        .cloned()
}

fn build_targeting(a: &Args) -> Result<Value> {
    let mut targeting = Map::new();
    if a.bool("all_users").unwrap_or(false) {
        targeting.insert("allUsers".into(), json!({"isAllUsersRequested": true}));
    }
    if let Some(v) = non_empty(a, "region_codes") {
        targeting.insert("regions".into(), json!({"regionCode": v}));
    }
    if let Some(v) = non_empty(a, "sdk_levels") {
        targeting.insert("androidSdks".into(), json!({"sdkLevels": v}));
    }
    if let Some(v) = non_empty(a, "version_codes") {
        targeting.insert("versionList".into(), json!({"versionCodes": v}));
    }
    if targeting.is_empty() {
        return Err(Error::new(
            "No targeting given. Pass all_users, or one of region_codes / sdk_levels / version_codes.",
        ));
    }
    Ok(Value::Object(targeting))
}

fn recovery_base(pkg: &str) -> String {
    format!("/applications/{}/appRecoveries", enc(pkg))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_recovery_actions",
        "List the app recovery actions targeting a version code, each with appRecoveryId, status (DRAFT, ACTIVE, CANCELED, GENERATION_IN_PROGRESS, GENERATION_FAILED), targeting and timestamps. Recovery actions push a remote in-app update to users stuck on a broken release \u{2014} use query_crash_rate and search_error_issues first to confirm which version is broken.",
        object(vec![
            ("version_code", string().describe("Version code the recovery actions target, e.g. '415'. Required by the API.")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_recovery_actions,
    );

    if !r.ctx.allow_writes || !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "create_recovery_action",
        "Create a draft app recovery action that pushes a remote in-app update to affected users. The action is created as a draft and does nothing until deploy_recovery_action is called. Recovery actions do not go through the edits workflow, so there is no validate_only dry run.",
        object(merge(targeting_shape(), vec![("package_name", package_arg())])),
        Ann::Additive,
        create_recovery_action,
    );

    r.tool(
        "deploy_recovery_action",
        "Deploy a draft app recovery action, starting the remote in-app update for the targeted users. This is user-visible and takes effect immediately \u{2014} confirm the targeting with list_recovery_actions first. Use cancel_recovery_action to stop it afterwards.",
        object(vec![
            ("recovery_id", string().describe("appRecoveryId of the draft action, from list_recovery_actions")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        deploy_recovery_action,
    );

    r.tool(
        "add_recovery_targeting",
        "Widen the targeting of an existing app recovery action, e.g. add more regions or SDK levels. Targeting can only be added, never removed. Get the appRecoveryId from list_recovery_actions.",
        object(merge(
            vec![("recovery_id", string().describe("appRecoveryId of the action, from list_recovery_actions"))],
            merge(targeting_shape(), vec![("package_name", package_arg())]),
        )),
        Ann::Destructive,
        add_recovery_targeting,
    );

    r.tool(
        "cancel_recovery_action",
        "Cancel an app recovery action, stopping the remote in-app update for users who have not received it yet. Users already updated keep the update. Get the appRecoveryId from list_recovery_actions.",
        object(vec![
            ("recovery_id", string().describe("appRecoveryId of the action, from list_recovery_actions")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        cancel_recovery_action,
    );
}

async fn list_recovery_actions(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &recovery_base(&pkg),
            Query::new().add("versionCode", a.get("version_code")),
        )
        .await
}

async fn create_recovery_action(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let targeting = build_targeting(&a)?;
    c.client
        .post(
            &recovery_base(&pkg),
            Some(&json!({
                "targeting": targeting,
                "remoteInAppUpdate": {"isRemoteInAppUpdateRequested": true},
            })),
            Query::new(),
        )
        .await
}

async fn deploy_recovery_action(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "{}/{}:deploy",
                recovery_base(&pkg),
                enc(a.req("recovery_id"))
            ),
            Some(&json!({})),
            Query::new(),
        )
        .await
}

async fn add_recovery_targeting(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let targeting_update = build_targeting(&a)?;
    c.client
        .post(
            &format!(
                "{}/{}:addTargeting",
                recovery_base(&pkg),
                enc(a.req("recovery_id"))
            ),
            Some(&json!({"targetingUpdate": targeting_update})),
            Query::new(),
        )
        .await
}

async fn cancel_recovery_action(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "{}/{}:cancel",
                recovery_base(&pkg),
                enc(a.req("recovery_id"))
            ),
            Some(&json!({})),
            Query::new(),
        )
        .await
}
