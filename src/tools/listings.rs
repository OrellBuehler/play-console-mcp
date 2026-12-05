use crate::play::fs::read_file;
use crate::prelude::*;

const IMAGE_TYPES: [&str; 8] = [
    "phoneScreenshots",
    "sevenInchScreenshots",
    "tenInchScreenshots",
    "tvScreenshots",
    "wearScreenshots",
    "icon",
    "featureGraphic",
    "tvBanner",
];

const MAX_SCREENSHOTS: usize = 8;

const SINGULAR_TYPES: [&str; 3] = ["icon", "featureGraphic", "tvBanner"];

const MAX_IMAGE_BYTES: usize = 15 * 1024 * 1024;

fn language_arg() -> S {
    string().describe("BCP-47 language tag of the listing, e.g. 'en-US' or 'de-DE'")
}

fn image_type_arg() -> S {
    string_enum(&IMAGE_TYPES).describe("Which store asset: 'phoneScreenshots', 'sevenInchScreenshots', 'tenInchScreenshots', 'tvScreenshots', 'wearScreenshots', 'icon', 'featureGraphic' or 'tvBanner'")
}

fn content_type_for(file_path: &str) -> Result<&'static str> {
    let ext = file_path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        _ => Err(Error::new(format!(
            "Unsupported image type '.{ext}'. Google Play accepts PNG and JPEG images."
        ))),
    }
}

fn put_some(map: &mut Map<String, Value>, key: &str, value: Option<&Value>) {
    if let Some(v) = value {
        map.insert(key.into(), v.clone());
    }
}

fn edit_result(extra: (&str, Value), committed: bool) -> Value {
    let mut out = Map::new();
    out.insert("committed".into(), json!(committed));
    out.insert("validatedOnly".into(), json!(!committed));
    out.insert(extra.0.into(), extra.1);
    Value::Object(out)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_listings",
        "List every localized store listing for an app, each with language, title, shortDescription, fullDescription and video. Start here to see which locales the app is published in before using update_listing.",
        object(vec![("package_name", package_arg())]),
        Ann::ReadOnly,
        list_listings,
    );

    r.tool(
        "get_listing",
        "Get the store listing for one locale: title, shortDescription, fullDescription and video. Use list_listings first if you do not know which locales exist.",
        object(vec![
            ("language", language_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_listing,
    );

    r.tool(
        "get_app_details",
        "Get app-level details that are not per-locale: contactEmail, contactPhone, contactWebsite and defaultLanguage.",
        object(vec![("package_name", package_arg())]),
        Ann::ReadOnly,
        get_app_details,
    );

    r.tool(
        "list_listing_images",
        "List the store images of one type for one locale, each with id, url, sha1 and sha256. Use the returned ids with delete_listing_image, which (like upload_listing_image) is only available when GOOGLE_PLAY_ALLOW_DESTRUCTIVE is set.",
        object(vec![
            ("language", language_arg()),
            ("image_type", image_type_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_listing_images,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "update_listing",
        "Update the store listing text for one locale. Only the fields you pass are changed, so you can edit just the title without touching the description. Creates the listing if that locale does not exist yet, which requires title, short_description and full_description together. Google's limits: title 30 characters, short description 80, full description 4000. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("language", language_arg()),
                ("title", string().max(30).optional().describe("App name shown on the store, max 30 characters")),
                ("short_description", string().max(80).optional().describe("Tagline shown above the fold, max 80 characters")),
                ("full_description", string().max(4000).optional().describe("Full store description, max 4000 characters")),
                ("video", string().optional().describe("YouTube URL of the promo video. Pass an empty string to remove it.")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        update_listing,
    );

    r.tool(
        "update_app_details",
        "Update app-level contact details and default language. Only the fields you pass are changed. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("contact_email", string().optional().describe("Developer contact email shown on the store")),
                ("contact_phone", string().optional().describe("Developer contact phone number in E.164 format, e.g. '+41791234567'")),
                ("contact_website", string().optional().describe("Developer website URL shown on the store")),
                ("default_language", string().optional().describe("BCP-47 tag of the listing used when a user's locale has no listing, e.g. 'en-US'")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        update_app_details,
    );

    if !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "upload_listing_image",
        "Upload store images (screenshots, icon, feature graphic or TV banner) from local files for one locale. Pass file_path for one image or file_paths for several (1 to 8, uploaded in the given order) \u{2014} exactly one of the two. All files go into a single edit with one commit, which is required for a locale with no phone screenshots yet because Google Play rejects a commit with fewer than two. By default adds to the existing images of that type; set replace_existing to delete all existing images of that type for the locale in the same edit first, so a full set is swapped atomically. Singular types (icon, featureGraphic, tvBanner) take one file; screenshot types take up to 8. If any upload fails nothing is committed and the error names the file. PNG and JPEG only, max 15 MB each. Returns image (file_path) or images (file_paths, in order). Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("language", language_arg()),
                ("image_type", image_type_arg()),
                ("file_path", string().optional().describe("Absolute path to one local .png or .jpg file, max 15 MB. Use this or file_paths, not both")),
                ("file_paths", array(string()).min(1).max(MAX_SCREENSHOTS as f64).optional().describe("Ordered absolute paths to 1-8 local .png or .jpg files (max 8 per type per locale, 1 for icon, featureGraphic and tvBanner), uploaded in this order in one edit with one commit. Use this or file_path, not both")),
                ("replace_existing", boolean().optional().default(json!(false)).describe("Delete all existing images of this type for this locale in the same edit before uploading, so the set is replaced atomically. Default false (add to existing)")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Additive,
        upload_listing_image,
    );

    r.tool(
        "delete_listing",
        "Delete the store listing for one locale, removing that language from the store. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("language", language_arg()),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        delete_listing,
    );

    r.tool(
        "delete_all_listings",
        "Delete every localized store listing for the app. This removes all store text in all languages \u{2014} use validate_only first and prefer delete_listing for a single locale.",
        object(merge(vec![("package_name", package_arg())], write_shape())),
        Ann::Destructive,
        delete_all_listings,
    );

    r.tool(
        "delete_listing_image",
        "Delete one store image by its id. Get image ids from list_listing_images. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("language", language_arg()),
                ("image_type", image_type_arg()),
                ("image_id", string().describe("Image id from list_listing_images")),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        delete_listing_image,
    );

    r.tool(
        "delete_all_listing_images",
        "Delete every image of one type for one locale, e.g. all phone screenshots for 'en-US'. Pair with upload_listing_image to replace a full screenshot set. Use validate_only first to check the change without committing.",
        object(merge(
            vec![
                ("language", language_arg()),
                ("image_type", image_type_arg()),
                ("package_name", package_arg()),
            ],
            write_shape(),
        )),
        Ann::Destructive,
        delete_all_listing_images,
    );
}

async fn list_listings(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    read_with_edit(client, &pkg, |base| async move {
        client.get(&format!("{base}/listings"), Query::new()).await
    })
    .await
}

async fn get_listing(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(&format!("{base}/listings/{}", enc(language)), Query::new())
            .await
    })
    .await
}

async fn get_app_details(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    read_with_edit(client, &pkg, |base| async move {
        client.get(&format!("{base}/details"), Query::new()).await
    })
    .await
}

async fn list_listing_images(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    let image_type = a.req("image_type");
    read_with_edit(client, &pkg, |base| async move {
        client
            .get(
                &format!("{base}/listings/{}/{image_type}", enc(language)),
                Query::new(),
            )
            .await
    })
    .await
}

async fn update_listing(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    let mut body = Map::new();
    body.insert("language".into(), json!(language));
    put_some(&mut body, "title", a.get("title"));
    put_some(&mut body, "shortDescription", a.get("short_description"));
    put_some(&mut body, "fullDescription", a.get("full_description"));
    put_some(&mut body, "video", a.get("video"));
    let body = Value::Object(body);
    let body = &body;
    let a = &a;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let path = format!("{base}/listings/{}", enc(language));
            match client.patch(&path, body, Query::new()).await {
                Ok(v) => Ok(v),
                Err(e) => {
                    if !e.is_plain() || !e.message.starts_with("404 ") {
                        return Err(e);
                    }
                    let missing: Vec<&str> = [
                        ("title", "title"),
                        ("short_description", "short_description"),
                        ("full_description", "full_description"),
                    ]
                    .into_iter()
                    .filter(|(arg, _)| !a.has(arg))
                    .map(|(_, name)| name)
                    .collect();
                    if !missing.is_empty() {
                        return Err(Error::new(format!(
                            "No listing exists for '{language}' yet. Creating one needs title, short_description and full_description; missing: {}.",
                            missing.join(", ")
                        )));
                    }
                    client.put(&path, body, Query::new()).await
                }
            }
        },
        &edit_options(a),
    )
    .await?;
    Ok(edit_result(("listing", result), committed))
}

async fn update_app_details(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let mut body = Map::new();
    put_some(&mut body, "contactEmail", a.get("contact_email"));
    put_some(&mut body, "contactPhone", a.get("contact_phone"));
    put_some(&mut body, "contactWebsite", a.get("contact_website"));
    put_some(&mut body, "defaultLanguage", a.get("default_language"));
    let body = Value::Object(body);
    let body = &body;
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .patch(&format!("{base}/details"), body, Query::new())
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result(("details", result), committed))
}

async fn upload_listing_image(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    if a.has("file_path") == a.has("file_paths") {
        return Err(Error::new(
            "Provide exactly one of file_path or file_paths.",
        ));
    }
    let many = a.has("file_paths");
    let paths = a
        .strings("file_paths")
        .unwrap_or_else(|| vec![a.req("file_path").to_string()]);
    if paths.is_empty() || paths.len() > MAX_SCREENSHOTS {
        return Err(Error::new(format!(
            "file_paths must contain 1 to {MAX_SCREENSHOTS} files."
        )));
    }
    let language = a.req("language");
    let image_type = a.req("image_type");
    if SINGULAR_TYPES.contains(&image_type) && paths.len() > 1 {
        return Err(Error::new(format!(
            "{image_type} takes exactly one image per locale, got {} files.",
            paths.len()
        )));
    }
    let mut files = Vec::new();
    for path in paths {
        let content_type = content_type_for(&path)?;
        let bytes = read_file(&path).await?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(Error::new(format!(
                "Image {path} is {} bytes, over the 15 MB limit Google Play accepts.",
                bytes.len()
            )));
        }
        files.push((path, content_type, bytes));
    }
    let replace_existing = a.bool("replace_existing").unwrap_or(false);
    let (result, committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            let images_path = format!("{base}/listings/{}/{image_type}", enc(language));
            if replace_existing {
                client.del(&images_path, Query::new()).await?;
            }
            let mut uploaded = Vec::new();
            for (path, content_type, bytes) in files {
                match client
                    .upload(&images_path, bytes, content_type, Query::new(), None)
                    .await
                {
                    Ok(v) => uploaded.push(v),
                    Err(e) => {
                        return Err(Error::new(format!(
                            "Upload of {path} failed, nothing was committed: {}",
                            e.message
                        )))
                    }
                }
            }
            Ok(uploaded)
        },
        &edit_options(&a),
    )
    .await?;
    let extra = if many {
        ("images", Value::Array(result))
    } else {
        ("image", result.into_iter().next().unwrap_or(Value::Null))
    };
    Ok(edit_result(extra, committed))
}

async fn delete_listing(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    let ((), committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .del(&format!("{base}/listings/{}", enc(language)), Query::new())
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result(("deletedListing", json!(language)), committed))
}

async fn delete_all_listings(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let ((), committed) = with_edit(
        client,
        &pkg,
        |base| async move { client.del(&format!("{base}/listings"), Query::new()).await },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result(("deletedAllListings", json!(true)), committed))
}

async fn delete_listing_image(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    let image_type = a.req("image_type");
    let image_id = a.req("image_id");
    let ((), committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .del(
                    &format!(
                        "{base}/listings/{}/{image_type}/{}",
                        enc(language),
                        enc(image_id)
                    ),
                    Query::new(),
                )
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result(("deletedImage", json!(image_id)), committed))
}

async fn delete_all_listing_images(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let client = &c.client;
    let language = a.req("language");
    let image_type = a.req("image_type");
    let ((), committed) = with_edit(
        client,
        &pkg,
        |base| async move {
            client
                .del(
                    &format!("{base}/listings/{}/{image_type}", enc(language)),
                    Query::new(),
                )
                .await
        },
        &edit_options(&a),
    )
    .await?;
    Ok(edit_result(
        ("deletedAllImages", json!(image_type)),
        committed,
    ))
}
