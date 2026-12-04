use crate::prelude::*;

fn developer_arg() -> S {
    string().optional().describe("Developer account ID: the number in the Play Console URL, play.google.com/console/developers/<id> (defaults to GOOGLE_PLAY_DEVELOPER_ID)")
}

fn email_arg() -> S {
    string().describe("Email address of the user. Get users from list_users.")
}

fn account_permissions_arg() -> S {
    array(string()).describe("Permissions that apply to every app in the developer account, e.g. ['CAN_VIEW_NON_FINANCIAL_DATA_GLOBAL','CAN_REPLY_TO_REVIEWS_GLOBAL']. Others: CAN_VIEW_FINANCIAL_DATA_GLOBAL, CAN_VIEW_APP_QUALITY_GLOBAL, CAN_MANAGE_TRACK_APKS_GLOBAL (release to testing), CAN_MANAGE_TRACK_USERS_GLOBAL, CAN_MANAGE_PUBLIC_APKS_GLOBAL (release to production), CAN_MANAGE_PUBLIC_LISTING_GLOBAL, CAN_MANAGE_APP_CONTENT_GLOBAL, CAN_MANAGE_ORDERS_GLOBAL, CAN_MANAGE_DRAFT_APPS_GLOBAL, CAN_MANAGE_DEEPLINKS_GLOBAL, CAN_MANAGE_PERMISSIONS_GLOBAL (admin, all permissions). Pass [] for a user who only gets per-app grants.")
}

fn app_permissions_arg() -> S {
    array(string()).min(1).describe("Permissions for this one app, e.g. ['CAN_VIEW_NON_FINANCIAL_DATA','CAN_REPLY_TO_REVIEWS']. Others: CAN_VIEW_FINANCIAL_DATA, CAN_VIEW_APP_QUALITY, CAN_MANAGE_TRACK_APKS (release to testing), CAN_MANAGE_TRACK_USERS, CAN_MANAGE_PUBLIC_APKS (release to production), CAN_MANAGE_PUBLIC_LISTING, CAN_MANAGE_APP_CONTENT, CAN_MANAGE_ORDERS, CAN_MANAGE_DRAFT_APPS, CAN_MANAGE_DEEPLINKS, CAN_MANAGE_PERMISSIONS (admin, all permissions).")
}

fn expiration_arg() -> S {
    string().optional().describe("RFC 3339 timestamp in the future at which the user's access ends, e.g. '2027-01-01T00:00:00Z'")
}

fn users_base(developer: &str) -> String {
    format!("/developers/{}/users", enc(developer))
}

fn user_name(developer: &str, email: &str) -> String {
    format!("developers/{developer}/users/{email}")
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_users",
        "List every user with access to the Play Console developer account. Each has email, name (developers/<id>/users/<email>), accessState (INVITED, INVITATION_EXPIRED, ACCESS_GRANTED, ACCESS_EXPIRED), developerAccountPermissions (account-wide), grants (per-app permissions, each with packageName and appLevelPermissions), expirationTime and partial (true when the service account cannot see all of the user's permissions). The service account needs the admin permission on the account for this.",
        object(vec![("developer_id", developer_arg())]),
        Ann::ReadOnly,
        list_users,
    );

    if !r.ctx.allow_writes || !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "create_user",
        "Invite a user to the Play Console developer account. Google emails them an invitation, and once accepted they hold the given account-wide permissions on every app. For access to single apps, pass an empty developer_account_permissions and add grants with create_grant. Returns the created user.",
        object(vec![
            ("email", string().describe("Email address (Google account) of the user to invite")),
            ("developer_account_permissions", account_permissions_arg()),
            ("expiration_time", expiration_arg()),
            ("developer_id", developer_arg()),
        ]),
        Ann::Additive,
        create_user,
    );

    r.tool(
        "update_user",
        "Change a user's account-wide permissions or the time their access expires. developer_account_permissions replaces the user's whole list of account-wide permissions, so include every one they should keep \u{2014} see list_users. Only the fields you pass are changed; per-app grants are untouched (use update_grant). Returns the updated user.",
        object(vec![
            ("email", email_arg()),
            ("developer_account_permissions", account_permissions_arg().optional()),
            ("expiration_time", expiration_arg()),
            ("developer_id", developer_arg()),
        ]),
        Ann::Destructive,
        update_user,
    );

    r.tool(
        "delete_user",
        "Remove a user from the Play Console developer account, taking away all their access including every per-app grant. To restore it they must be invited again with create_user.",
        object(vec![("email", email_arg()), ("developer_id", developer_arg())]),
        Ann::Destructive,
        delete_user,
    );

    r.tool(
        "create_grant",
        "Give an existing user permissions on one app. The user must already be in the developer account (create_user) and must not have a grant for this app yet \u{2014} use update_grant to change one. Returns the created grant.",
        object(vec![
            ("email", email_arg()),
            ("app_level_permissions", app_permissions_arg()),
            ("package_name", package_arg()),
            ("developer_id", developer_arg()),
        ]),
        Ann::Additive,
        create_grant,
    );

    r.tool(
        "update_grant",
        "Replace the permissions a user has on one app. app_level_permissions replaces the whole list, so include every permission they should keep \u{2014} see the grants in list_users. Returns the updated grant.",
        object(vec![
            ("email", email_arg()),
            ("app_level_permissions", app_permissions_arg()),
            ("package_name", package_arg()),
            ("developer_id", developer_arg()),
        ]),
        Ann::Destructive,
        update_grant,
    );

    r.tool(
        "delete_grant",
        "Remove all of a user's permissions on one app. The user stays in the developer account and keeps any account-wide permissions and grants on other apps.",
        object(vec![
            ("email", email_arg()),
            ("package_name", package_arg()),
            ("developer_id", developer_arg()),
        ]),
        Ann::Destructive,
        delete_grant,
    );
}

async fn list_users(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    c.client
        .get(&users_base(&developer), Query::new().add("pageSize", -1i64))
        .await
}

async fn create_user(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let email = a.req("email");
    let mut body = json!({
        "name": user_name(&developer, email),
        "email": email,
        "developerAccountPermissions": a.get("developer_account_permissions"),
    });
    if let Some(v) = a.get("expiration_time") {
        body["expirationTime"] = v.clone();
    }
    c.client
        .post(&users_base(&developer), Some(&body), Query::new())
        .await
}

async fn update_user(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let email = a.req("email");
    let mut mask = Vec::new();
    let mut body = json!({"name": user_name(&developer, email), "email": email});
    if let Some(v) = a.get("developer_account_permissions") {
        mask.push("developerAccountPermissions");
        body["developerAccountPermissions"] = v.clone();
    }
    if let Some(v) = a.get("expiration_time") {
        mask.push("expirationTime");
        body["expirationTime"] = v.clone();
    }
    if mask.is_empty() {
        return Err(Error::new(
            "Nothing to update. Pass developer_account_permissions and/or expiration_time.",
        ));
    }
    c.client
        .patch(
            &format!("{}/{}", users_base(&developer), enc(email)),
            &body,
            Query::new().add("updateMask", mask.join(",")),
        )
        .await
}

async fn delete_user(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let email = a.req("email");
    c.client
        .del(
            &format!("{}/{}", users_base(&developer), enc(email)),
            Query::new(),
        )
        .await?;
    Ok(json!({"developerId": developer, "deletedUser": email}))
}

async fn create_grant(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let pkg = c.package(&a)?;
    let email = a.req("email");
    c.client
        .post(
            &format!("{}/{}/grants", users_base(&developer), enc(email)),
            Some(&json!({
                "name": format!("{}/grants/{pkg}", user_name(&developer, email)),
                "packageName": pkg,
                "appLevelPermissions": a.get("app_level_permissions"),
            })),
            Query::new(),
        )
        .await
}

async fn update_grant(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let pkg = c.package(&a)?;
    let email = a.req("email");
    c.client
        .patch(
            &format!(
                "{}/{}/grants/{}",
                users_base(&developer),
                enc(email),
                enc(&pkg)
            ),
            &json!({
                "name": format!("{}/grants/{pkg}", user_name(&developer, email)),
                "packageName": pkg,
                "appLevelPermissions": a.get("app_level_permissions"),
            }),
            Query::new().add("updateMask", "appLevelPermissions"),
        )
        .await
}

async fn delete_grant(c: Ctx, a: Args) -> Result<Value> {
    let developer = c.developer(&a)?;
    let pkg = c.package(&a)?;
    let email = a.req("email");
    c.client
        .del(
            &format!(
                "{}/{}/grants/{}",
                users_base(&developer),
                enc(email),
                enc(&pkg)
            ),
            Query::new(),
        )
        .await?;
    Ok(json!({"developerId": developer, "email": email, "deletedGrant": pkg}))
}
