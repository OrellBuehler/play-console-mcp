use crate::prelude::*;

fn country_targeting_schema() -> S {
    object(vec![
        (
            "countries",
            array(string()).describe("Two-letter uppercase country codes, e.g. ['DE','CH','AT']"),
        ),
        (
            "include_rest_of_world",
            boolean()
                .optional()
                .describe("Also release to every country not listed above"),
        ),
    ])
    .optional()
    .describe("Restrict the release to specific countries. Omit to keep the source targeting.")
}

fn in_app_update_priority_schema() -> S {
    int().min(0).max(5).optional().describe("In-app update priority from 0 (default) to 5 (most urgent), read by the Play In-App Updates API. Omit to keep the source value.")
}

fn user_fraction_schema() -> S {
    number()
        .gt(0.0)
        .lt(1.0)
        .optional()
        .describe("Staged rollout fraction between 0 and 1 exclusive, e.g. 0.1 for 10%. Omit to release to all users.")
}

fn track_arg(description: &str) -> S {
    string().describe(description)
}

fn to_country_targeting(a: &Args) -> Option<Value> {
    let value = a.get("country_targeting")?;
    let mut out = Map::new();
    out.insert(
        "countries".into(),
        value.get("countries").cloned().unwrap_or(Value::Null),
    );
    if let Some(rest) = value.get("include_rest_of_world") {
        out.insert("includeRestOfWorld".into(), rest.clone());
    }
    Some(Value::Object(out))
}

fn releases(track: &Value) -> &[Value] {
    track
        .get("releases")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn active_release(track: &Value, statuses: &[&str]) -> Option<Value> {
    releases(track)
        .iter()
        .find(|r| {
            r.get("status")
                .and_then(Value::as_str)
                .is_some_and(|s| statuses.contains(&s))
        })
        .cloned()
}

fn describe_releases(track: &Value) -> String {
    let items: Vec<Value> = releases(track)
        .iter()
        .map(|r| {
            let mut m = Map::new();
            for key in ["name", "status", "versionCodes", "userFraction"] {
                if let Some(v) = r.get(key) {
                    m.insert(key.into(), v.clone());
                }
            }
            Value::Object(m)
        })
        .collect();
    crate::play::format::stringify(&Value::Array(items)).to_string()
}

fn put_some(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value {
        map.insert(key.into(), v);
    }
}

fn edit_result(track_key: &str, result: Value, committed: bool) -> Value {
    json!({"committed": committed, "validatedOnly": !committed, track_key: result})
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_tracks",
        "List all release tracks for an app (internal, alpha, beta, production and any custom closed tracks) with their releases: name, versionCodes, status (draft/inProgress/halted/completed), userFraction for staged rollouts, and releaseNotes. Start here to see what is live before using promote_release, update_rollout or halt_rollout.",
        object(vec![("package_name", package_arg())]),
        Ann::ReadOnly,
        list_tracks,
    );

    r.tool(
        "get_track",
        "Get a single release track with its releases (name, versionCodes, status, userFraction, releaseNotes). Use list_tracks first if you do not know the track name.",
        object(vec![
            ("track", track_arg("Track name: 'internal', 'alpha', 'beta', 'production' or a custom track name")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_track,
    );

    r.tool(
        "list_releases",
        "List the releases on a track, including ones that are not live yet. Each entry has releaseName, track, activeArtifacts (version codes) and releaseLifecycleState: DRAFT, NOT_SENT_FOR_REVIEW, QUEUED (waiting to be sent for review until the release already in review gets a decision), IN_REVIEW, APPROVED_NOT_PUBLISHED, NOT_APPROVED or PUBLISHED. This is the only tool that shows review state, so use it to check whether a submitted release is still being reviewed; get_track shows rollout details (userFraction, release notes) instead. Reads the track directly without opening an edit. Obsolete releases are excluded and Google returns at most 20.",
        object(vec![
            ("track", track_arg("Track name: 'internal', 'alpha', 'beta', 'production' or a custom track name")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_releases,
    );

    r.tool(
        "get_country_availability",
        "Get the countries a track is available in, including whether the app is restricted to a country list and which countries are included. Read-only; change targeting with the country_targeting argument of create_release or promote_release.",
        object(vec![
            ("track", track_arg("Track to check, e.g. 'production'")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_country_availability,
    );

    r.tool(
        "get_testers",
        "Get the Google Groups that have access to a closed testing track, returned as googleGroups. Only applies to closed tracks (alpha and custom tracks), not to internal or production.",
        object(vec![
            ("track", track_arg("Closed track to read testers for, e.g. 'alpha' or 'qa-team'")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_testers,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "promote_release",
        "Promote the active release of one track to another (e.g. beta -> production), keeping its version codes. Omit user_fraction for a full rollout (status 'completed'); pass user_fraction for a staged rollout (status 'inProgress'). This replaces the destination track's release list, matching how promoting works in the Play Console. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("from_track", string().describe("Source track to promote from, e.g. 'beta'")),
                ("to_track", string().describe("Destination track to promote to, e.g. 'production'")),
                ("user_fraction", user_fraction_schema()),
                ("release_name", string().optional().describe("Release name shown in the Play Console (defaults to the source release's name)")),
                ("release_notes", release_notes_schema()),
                ("country_targeting", country_targeting_schema()),
                ("in_app_update_priority", in_app_update_priority_schema()),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        promote_release,
    );

    r.tool(
        "update_rollout",
        "Change the staged rollout percentage of the in-progress release on a track. Pass user_fraction 1 to complete the rollout to all users (status becomes 'completed'). Updating a halted release resumes it. Use get_track to see the current userFraction first.",
        object(merge(
            vec![
                ("track", track_arg("Track whose rollout to update, e.g. 'production'")),
                ("user_fraction", number().gt(0.0).max(1.0).describe("New rollout fraction between 0 (exclusive) and 1, e.g. 0.25 for 25%. Pass 1 to complete the rollout.")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        update_rollout,
    );

    r.tool(
        "halt_rollout",
        "Halt the in-progress staged rollout on a track, stopping delivery to new users while keeping the current userFraction. Use update_rollout afterwards to resume or complete it.",
        object(merge(
            vec![
                ("track", track_arg("Track whose rollout to halt, e.g. 'production'")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        halt_rollout,
    );

    r.tool(
        "create_release",
        "Create a release on a track from explicit version codes, replacing whatever releases that track currently has. Use this to ship an already-uploaded bundle: get the version codes from list_bundles or list_apks first. Use promote_release instead when moving an existing release between tracks. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("track", track_arg("Track to release on: 'internal', 'alpha', 'beta', 'production' or a custom track")),
                ("version_codes", array(string()).min(1).describe("Version codes of the bundles/APKs to release, as strings, e.g. ['415']. Get them from list_bundles or list_apks.")),
                ("status", string_enum(&["draft", "inProgress", "completed", "halted"]).optional().describe("Release status. Defaults to 'inProgress' when user_fraction is given, otherwise 'completed'. Use 'draft' to stage a release without publishing it.")),
                ("user_fraction", user_fraction_schema()),
                ("release_name", string().optional().describe("Release name shown in the Play Console, e.g. '1.4.0 (415)'")),
                ("release_notes", release_notes_schema()),
                ("country_targeting", country_targeting_schema()),
                ("in_app_update_priority", in_app_update_priority_schema()),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        create_release,
    );

    r.tool(
        "update_release_notes",
        "Replace the localized release notes ('what's new' text) of the active release on a track, leaving its version codes, status and rollout fraction untouched. Use get_track first to see the current notes and which locales exist. Notes are capped at 500 characters per locale by Google.",
        object(merge(
            vec![
                ("track", track_arg("Track whose release notes to update, e.g. 'production'")),
                ("release_notes", array(object(vec![("language", string()), ("text", string())])).min(1).describe("Release notes per locale, e.g. [{language:'en-US',text:'Bug fixes'}]. This replaces the full set of notes, so include every locale you want to keep.")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        update_release_notes,
    );

    r.tool(
        "create_track",
        "Create a new custom closed testing track. The built-in tracks (internal, alpha, beta, production) already exist and do not need creating. After creating a track, use update_testers to give Google Groups access and create_release to ship to it.",
        object(merge(
            vec![
                ("track", string().describe("Name for the new track, e.g. 'qa-team'. Must be unique for the app.")),
                ("form_factor", string_enum(&["DEFAULT", "WEAR", "AUTOMOTIVE"]).optional().describe("Form factor the track targets. Defaults to 'DEFAULT' (phones and tablets).")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Additive,
        create_track,
    );

    r.tool(
        "update_testers",
        "Set the Google Groups that have access to a closed testing track. This replaces the full list, so include every group you want to keep \u{2014} use get_testers first. Only applies to closed tracks (alpha and custom tracks).",
        object(merge(
            vec![
                ("track", track_arg("Closed track to update, e.g. 'alpha' or 'qa-team'")),
                ("google_groups", array(string()).describe("Google Group email addresses allowed to test, e.g. ['qa@acme.com']. Pass an empty array to remove all groups.")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        update_testers,
    );
}

async fn list_tracks(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let res = read_with_edit(client, &pkg, |base| async move {
        client.get(&format!("{base}/tracks"), Query::new()).await
    })
    .await?;
    let tracks = res.get("tracks").cloned().unwrap_or(json!([]));
    let count = tracks.as_array().map_or(0, Vec::len);
    Ok(json!({"packageName": pkg, "count": count, "tracks": tracks}))
}

async fn get_track(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(&format!("{base}/tracks/{}", enc(track)), Query::new())
            .await
    })
    .await
}

async fn list_releases(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let track = a.req("track");
    let res = c
        .client
        .get(
            &format!("/applications/{}/tracks/{}/releases", enc(&pkg), enc(track)),
            Query::new(),
        )
        .await?;
    let count = releases(&res).len();
    Ok(spread(
        vec![
            ("packageName", json!(pkg)),
            ("track", json!(track)),
            ("count", json!(count)),
        ],
        &res,
    ))
}

async fn get_country_availability(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(
                &format!("{base}/countryAvailability/{}", enc(track)),
                Query::new(),
            )
            .await
    })
    .await
}

async fn get_testers(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(&format!("{base}/testers/{}", enc(track)), Query::new())
            .await
    })
    .await
}

async fn promote_release(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let a = &a;
    let from = a.req("from_track");
    let to = a.req("to_track");
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let source = client
                .get(&format!("{base}/tracks/{}", enc(from)), Query::new())
                .await?;
            let Some(release) = active_release(&source, &["completed", "inProgress"]) else {
                return Err(Error::new(format!(
                    "No active release on track '{from}'. Releases: {}",
                    describe_releases(&source)
                )));
            };
            let country_targeting =
                to_country_targeting(a).or_else(|| release.get("countryTargeting").cloned());
            let in_app_update_priority = a
                .get("in_app_update_priority")
                .cloned()
                .or_else(|| release.get("inAppUpdatePriority").cloned());
            let mut promoted = Map::new();
            put_some(
                &mut promoted,
                "name",
                a.get("release_name")
                    .cloned()
                    .or_else(|| release.get("name").cloned()),
            );
            put_some(
                &mut promoted,
                "versionCodes",
                release.get("versionCodes").cloned(),
            );
            put_some(
                &mut promoted,
                "releaseNotes",
                a.get("release_notes")
                    .cloned()
                    .or_else(|| release.get("releaseNotes").cloned()),
            );
            let fraction = a.get("user_fraction").cloned();
            promoted.insert(
                "status".into(),
                json!(if fraction.is_none() {
                    "completed"
                } else {
                    "inProgress"
                }),
            );
            put_some(&mut promoted, "userFraction", fraction);
            put_some(&mut promoted, "countryTargeting", country_targeting);
            put_some(&mut promoted, "inAppUpdatePriority", in_app_update_priority);
            client
                .put(
                    &format!("{base}/tracks/{}", enc(to)),
                    &json!({"track": to, "releases": [Value::Object(promoted)]}),
                    Query::new(),
                )
                .await
        },
        &edit_options(a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn update_rollout(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let a = &a;
    let track = a.req("track");
    let fraction = a.f64("user_fraction").unwrap_or(0.0);
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let current = client
                .get(&format!("{base}/tracks/{}", enc(track)), Query::new())
                .await?;
            let Some(release) = active_release(&current, &["inProgress", "halted"]) else {
                return Err(Error::new(format!(
                    "No in-progress or halted release on track '{track}'. Releases: {}",
                    describe_releases(&current)
                )));
            };
            let mut updated = release.as_object().cloned().unwrap_or_default();
            if fraction == 1.0 {
                updated.insert("status".into(), json!("completed"));
                updated.shift_remove("userFraction");
            } else {
                updated.insert("status".into(), json!("inProgress"));
                updated.insert(
                    "userFraction".into(),
                    a.get("user_fraction").cloned().unwrap_or(Value::Null),
                );
            }
            client
                .put(
                    &format!("{base}/tracks/{}", enc(track)),
                    &json!({"track": track, "releases": [Value::Object(updated)]}),
                    Query::new(),
                )
                .await
        },
        &edit_options(a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn halt_rollout(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let current = client
                .get(&format!("{base}/tracks/{}", enc(track)), Query::new())
                .await?;
            let Some(release) = active_release(&current, &["inProgress"]) else {
                return Err(Error::new(format!(
                    "No in-progress rollout on track '{track}'. Releases: {}",
                    describe_releases(&current)
                )));
            };
            let mut halted = release.as_object().cloned().unwrap_or_default();
            halted.insert("status".into(), json!("halted"));
            client
                .put(
                    &format!("{base}/tracks/{}", enc(track)),
                    &json!({"track": track, "releases": [Value::Object(halted)]}),
                    Query::new(),
                )
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn create_release(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    let fraction = a.get("user_fraction").cloned();
    let status = a.get("status").cloned().unwrap_or_else(|| {
        json!(if fraction.is_none() {
            "completed"
        } else {
            "inProgress"
        })
    });
    let mut release = Map::new();
    release.insert(
        "versionCodes".into(),
        a.get("version_codes").cloned().unwrap_or(Value::Null),
    );
    release.insert("status".into(), status);
    put_some(&mut release, "name", a.get("release_name").cloned());
    put_some(
        &mut release,
        "releaseNotes",
        a.get("release_notes").cloned(),
    );
    put_some(&mut release, "userFraction", fraction);
    put_some(&mut release, "countryTargeting", to_country_targeting(&a));
    put_some(
        &mut release,
        "inAppUpdatePriority",
        a.get("in_app_update_priority").cloned(),
    );
    let body = json!({"track": track, "releases": [Value::Object(release)]});
    let body = &body;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .put(&format!("{base}/tracks/{}", enc(track)), body, Query::new())
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn update_release_notes(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let a = &a;
    let track = a.req("track");
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let current = client
                .get(&format!("{base}/tracks/{}", enc(track)), Query::new())
                .await?;
            let Some(release) =
                active_release(&current, &["completed", "inProgress", "halted", "draft"])
            else {
                return Err(Error::new(format!(
                    "No release on track '{track}'. Releases: {}",
                    describe_releases(&current)
                )));
            };
            let mut updated = release.as_object().cloned().unwrap_or_default();
            updated.insert(
                "releaseNotes".into(),
                a.get("release_notes").cloned().unwrap_or(Value::Null),
            );
            client
                .put(
                    &format!("{base}/tracks/{}", enc(track)),
                    &json!({"track": track, "releases": [Value::Object(updated)]}),
                    Query::new(),
                )
                .await
        },
        &edit_options(a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn create_track(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let body = json!({
        "track": a.req("track"),
        "type": "CLOSED_TESTING",
        "formFactor": a.str("form_factor").unwrap_or("DEFAULT"),
    });
    let body = &body;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .post(&format!("{base}/tracks"), Some(body), Query::new())
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result("track", result, committed))
}

async fn update_testers(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let track = a.req("track");
    let body = json!({"googleGroups": a.get("google_groups").cloned().unwrap_or(json!([]))});
    let body = &body;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .put(
                    &format!("{base}/testers/{}", enc(track)),
                    body,
                    Query::new(),
                )
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result("testers", result, committed))
}
