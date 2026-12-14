mod common;
use common::*;
use play_console_mcp::tools::listings::register;
use serde_json::json;
use std::path::PathBuf;

const BASE: &str = "/androidpublisher/v3/applications/com.acme.app";
const UPLOAD: &str = "/upload/androidpublisher/v3/applications/com.acme.app";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("play-mcp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn list_listings_reads_listings_inside_an_edit_and_cleans_up() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l1"})),
        ok(json!({"listings": [{"language": "en-US", "title": "Acme"}]})),
        empty(),
    ])
    .await;
    let res = e.call("list_listings", json!({})).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("GET {BASE}/edits/l1/listings"),
            format!("DELETE {BASE}/edits/l1"),
        ]
    );
    assert_eq!(parsed(&res)["listings"][0]["title"], "Acme");
}

#[tokio::test]
async fn get_listing_reads_a_single_locale() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l2"})),
        ok(json!({"language": "de-DE"})),
        empty(),
    ])
    .await;
    e.call("get_listing", json!({"language": "de-DE"})).await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/l2/listings/de-DE")
    );
}

#[tokio::test]
async fn update_listing_patches_only_the_fields_that_were_passed() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l3"})),
        ok(json!({"language": "en-US", "title": "Acme"})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "update_listing",
            json!({"language": "en-US", "title": "Acme"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("PATCH {BASE}/edits/l3/listings/en-US"),
            format!("POST {BASE}/edits/l3:commit"),
        ]
    );
    assert_eq!(
        e.body(1).await,
        json!({"language": "en-US", "title": "Acme"})
    );
    assert_eq!(parsed(&res)["committed"], true);
}

#[tokio::test]
async fn update_listing_creates_a_missing_locale_when_title_and_both_descriptions_are_passed() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l9"})),
        status(404, "Listing for language 'en-US' not found."),
        ok(json!({"language": "en-US", "title": "Acme"})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "update_listing",
            json!({
                "language": "en-US",
                "title": "Acme",
                "short_description": "Short",
                "full_description": "Long",
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("PATCH {BASE}/edits/l9/listings/en-US"),
            format!("PUT {BASE}/edits/l9/listings/en-US"),
            format!("POST {BASE}/edits/l9:commit"),
        ]
    );
    assert_eq!(
        e.body(2).await,
        json!({
            "language": "en-US",
            "title": "Acme",
            "shortDescription": "Short",
            "fullDescription": "Long",
        })
    );
    assert_eq!(parsed(&res)["listing"]["language"], "en-US");
}

#[tokio::test]
async fn update_listing_names_the_missing_fields_when_a_partial_update_targets_a_missing_locale() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l10"})),
        status(404, "Listing for language 'en-US' not found."),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "update_listing",
            json!({"language": "en-US", "title": "Acme"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("short_description, full_description"));
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("PATCH {BASE}/edits/l10/listings/en-US"),
            format!("DELETE {BASE}/edits/l10"),
        ]
    );
}

#[tokio::test]
async fn update_listing_validate_only_validates_and_discards_instead_of_committing() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l4"})),
        ok(json!({})),
        ok(json!({})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "update_listing",
            json!({"language": "en-US", "full_description": "Long text", "validate_only": true}),
        )
        .await;
    let calls = e.calls().await;
    assert_eq!(calls[2], format!("POST {BASE}/edits/l4:validate"));
    assert_eq!(
        e.requests().await[2].headers.get("content-length").unwrap(),
        "0"
    );
    assert_eq!(calls[3], format!("DELETE {BASE}/edits/l4"));
    assert!(!calls.contains(&format!("POST {BASE}/edits/l4:commit")));
    let payload = parsed(&res);
    assert_eq!(payload["committed"], false);
    assert_eq!(payload["validatedOnly"], true);
}

#[tokio::test]
async fn update_app_details_patches_the_details_resource() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l5"})),
        ok(json!({"contactEmail": "hi@acme.com"})),
        ok(json!({})),
    ])
    .await;
    e.call(
        "update_app_details",
        json!({"contact_email": "hi@acme.com"}),
    )
    .await;
    assert_eq!(e.calls().await[1], format!("PATCH {BASE}/edits/l5/details"));
    assert_eq!(e.body(1).await, json!({"contactEmail": "hi@acme.com"}));
}

#[tokio::test]
async fn get_app_details_reads_the_details_resource() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l6"})),
        ok(json!({"defaultLanguage": "en-US"})),
        empty(),
    ])
    .await;
    let res = e.call("get_app_details", json!({})).await;
    assert_eq!(e.calls().await[1], format!("GET {BASE}/edits/l6/details"));
    assert_eq!(parsed(&res)["defaultLanguage"], "en-US");
}

#[tokio::test]
async fn list_listing_images_reads_the_image_type_path() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l7"})),
        ok(json!({"images": [{"id": "img-1"}]})),
        empty(),
    ])
    .await;
    e.call(
        "list_listing_images",
        json!({"language": "en-US", "image_type": "phoneScreenshots"}),
    )
    .await;
    assert_eq!(
        e.calls().await[1],
        format!("GET {BASE}/edits/l7/listings/en-US/phoneScreenshots")
    );
}

#[tokio::test]
async fn upload_listing_image_posts_the_bytes_to_the_upload_host_and_commits() {
    let dir = Scratch::new("single");
    let icon = dir.file("icon.png", &[1, 2, 3]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "l8"})),
        ok(json!({"image": {"id": "img-1"}})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "upload_listing_image",
            json!({"language": "en-US", "image_type": "icon", "file_path": icon}),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(
        requests[1].url.path(),
        format!("{UPLOAD}/edits/l8/listings/en-US/icon")
    );
    assert_eq!(e.query(1, "uploadType").await.as_deref(), Some("media"));
    assert_eq!(requests[1].headers["content-type"], "image/png");
    assert_eq!(requests[1].body, vec![1, 2, 3]);
    assert_eq!(e.calls().await[2], format!("POST {BASE}/edits/l8:commit"));
    assert_eq!(parsed(&res)["image"], json!({"image": {"id": "img-1"}}));
}

#[tokio::test]
async fn upload_listing_image_uploads_several_files_in_order_with_one_commit() {
    let dir = Scratch::new("several");
    let first = dir.file("1.png", &[1]);
    let second = dir.file("2.jpg", &[2]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "m1"})),
        ok(json!({"image": {"id": "a"}})),
        ok(json!({"image": {"id": "b"}})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "upload_listing_image",
            json!({
                "language": "en-US",
                "image_type": "phoneScreenshots",
                "file_paths": [first, second],
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("POST {UPLOAD}/edits/m1/listings/en-US/phoneScreenshots"),
            format!("POST {UPLOAD}/edits/m1/listings/en-US/phoneScreenshots"),
            format!("POST {BASE}/edits/m1:commit"),
        ]
    );
    let requests = e.requests().await;
    assert_eq!(requests[1].headers["content-type"], "image/png");
    assert_eq!(requests[2].headers["content-type"], "image/jpeg");
    let payload = parsed(&res);
    assert_eq!(payload["committed"], true);
    assert_eq!(
        payload["images"],
        json!([{"image": {"id": "a"}}, {"image": {"id": "b"}}])
    );
}

#[tokio::test]
async fn upload_listing_image_replace_existing_deletes_all_images_first_in_the_same_edit() {
    let dir = Scratch::new("replace");
    let first = dir.file("1.png", &[1]);
    let second = dir.file("2.png", &[2]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "m2"})),
        empty(),
        ok(json!({"image": {"id": "a"}})),
        ok(json!({"image": {"id": "b"}})),
        ok(json!({})),
    ])
    .await;
    e.call(
        "upload_listing_image",
        json!({
            "language": "en-US",
            "image_type": "phoneScreenshots",
            "file_paths": [first, second],
            "replace_existing": true,
        }),
    )
    .await;
    let trimmed: Vec<String> = e
        .calls()
        .await
        .iter()
        .map(|c| c.replace("/androidpublisher/v3/applications/com.acme.app", ""))
        .collect();
    assert_eq!(
        trimmed,
        [
            "POST /edits",
            "DELETE /edits/m2/listings/en-US/phoneScreenshots",
            "POST /upload/edits/m2/listings/en-US/phoneScreenshots",
            "POST /upload/edits/m2/listings/en-US/phoneScreenshots",
            "POST /edits/m2:commit",
        ]
    );
}

#[tokio::test]
async fn upload_listing_image_deletes_the_edit_and_names_the_file_when_an_upload_fails() {
    let dir = Scratch::new("failing");
    let paths: Vec<String> = ["1.png", "2.png", "3.png"]
        .iter()
        .map(|n| dir.file(n, &[1]))
        .collect();
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "m3"})),
        ok(json!({"image": {"id": "a"}})),
        status(400, "bad image"),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "upload_listing_image",
            json!({
                "language": "en-US",
                "image_type": "phoneScreenshots",
                "file_paths": paths,
            }),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains(&paths[1]));
    let calls = e.calls().await;
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[3], format!("DELETE {BASE}/edits/m3"));
    assert!(!calls.iter().any(|c| c.contains(":commit")));
}

#[tokio::test]
async fn upload_listing_image_requires_exactly_one_of_file_path_and_file_paths() {
    let e = default_env(register).await;
    let both = e
        .call(
            "upload_listing_image",
            json!({
                "language": "en-US",
                "image_type": "phoneScreenshots",
                "file_path": "/tmp/1.png",
                "file_paths": ["/tmp/2.png"],
            }),
        )
        .await;
    let neither = e
        .call(
            "upload_listing_image",
            json!({"language": "en-US", "image_type": "phoneScreenshots"}),
        )
        .await;
    for res in [both, neither] {
        assert!(res.is_error);
        assert!(res.text.contains("exactly one of file_path or file_paths"));
    }
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_listing_image_rejects_too_many_files_and_several_files_for_a_singular_type() {
    let e = default_env(register).await;
    let many: Vec<String> = (0..9).map(|i| format!("/tmp/{i}.png")).collect();
    let too_many = e
        .call(
            "upload_listing_image",
            json!({"language": "en-US", "image_type": "phoneScreenshots", "file_paths": many}),
        )
        .await;
    let singular = e
        .call(
            "upload_listing_image",
            json!({
                "language": "en-US",
                "image_type": "icon",
                "file_paths": ["/tmp/1.png", "/tmp/2.png"],
            }),
        )
        .await;
    assert!(too_many.is_error);
    assert!(singular.is_error);
    assert!(singular.text.contains("exactly one image"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_listing_image_with_file_paths_and_validate_only_validates_and_discards_the_edit() {
    let dir = Scratch::new("validate");
    let first = dir.file("1.png", &[1]);
    let second = dir.file("2.png", &[2]);
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"id": "m4"})),
        ok(json!({"image": {"id": "a"}})),
        ok(json!({"image": {"id": "b"}})),
        ok(json!({})),
        empty(),
    ])
    .await;
    let res = e
        .call(
            "upload_listing_image",
            json!({
                "language": "en-US",
                "image_type": "phoneScreenshots",
                "file_paths": [first, second],
                "validate_only": true,
            }),
        )
        .await;
    let calls = e.calls().await;
    assert_eq!(calls[3], format!("POST {BASE}/edits/m4:validate"));
    assert_eq!(calls[4], format!("DELETE {BASE}/edits/m4"));
    assert!(!calls.iter().any(|c| c.contains(":commit")));
    let payload = parsed(&res);
    assert_eq!(payload["committed"], false);
    assert_eq!(payload["validatedOnly"], true);
}

#[tokio::test]
async fn upload_listing_image_rejects_unsupported_file_extensions_without_opening_an_edit() {
    let e = default_env(register).await;
    let res = e
        .call(
            "upload_listing_image",
            json!({"language": "en-US", "image_type": "icon", "file_path": "/tmp/icon.gif"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("Unsupported image type '.gif'"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn upload_listing_image_rejects_files_over_the_15_mb_limit() {
    let dir = Scratch::new("big");
    let big = dir.file("icon.png", &vec![0u8; 15 * 1024 * 1024 + 1]);
    let e = default_env(register).await;
    let res = e
        .call(
            "upload_listing_image",
            json!({"language": "en-US", "image_type": "icon", "file_path": big}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("over the 15 MB limit"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn delete_listing_deletes_one_locale_inside_an_edit() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"id": "l9"})), empty(), ok(json!({}))])
        .await;
    let res = e.call("delete_listing", json!({"language": "fr-FR"})).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {BASE}/edits"),
            format!("DELETE {BASE}/edits/l9/listings/fr-FR"),
            format!("POST {BASE}/edits/l9:commit"),
        ]
    );
    assert_eq!(parsed(&res)["deletedListing"], "fr-FR");
}

#[tokio::test]
async fn delete_all_listing_images_deletes_every_image_of_one_type() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"id": "l10"})), empty(), ok(json!({}))])
        .await;
    e.call(
        "delete_all_listing_images",
        json!({"language": "en-US", "image_type": "phoneScreenshots"}),
    )
    .await;
    assert_eq!(
        e.calls().await[1],
        format!("DELETE {BASE}/edits/l10/listings/en-US/phoneScreenshots")
    );
}

#[tokio::test]
async fn delete_listing_image_deletes_a_single_image_by_id() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"id": "l11"})), empty(), ok(json!({}))])
        .await;
    e.call(
        "delete_listing_image",
        json!({"language": "en-US", "image_type": "icon", "image_id": "img-1"}),
    )
    .await;
    assert_eq!(
        e.calls().await[1],
        format!("DELETE {BASE}/edits/l11/listings/en-US/icon/img-1")
    );
}

#[tokio::test]
async fn delete_all_listings_deletes_the_listings_collection() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"id": "l12"})), empty(), ok(json!({}))])
        .await;
    let res = e.call("delete_all_listings", json!({})).await;
    assert_eq!(
        e.calls().await[1],
        format!("DELETE {BASE}/edits/l12/listings")
    );
    assert_eq!(parsed(&res)["deletedAllListings"], true);
}

#[test]
fn registers_only_read_tools_when_writes_are_not_allowed() {
    let reads = [
        "list_listings",
        "get_listing",
        "get_app_details",
        "list_listing_images",
    ];
    assert_eq!(names(register, false, false), reads);
    assert_eq!(names(register, false, true), reads);
}

#[test]
fn does_not_register_deletes_or_uploads_when_destructive_tools_are_not_allowed() {
    assert_eq!(
        names(register, true, false),
        [
            "list_listings",
            "get_listing",
            "get_app_details",
            "list_listing_images",
            "update_listing",
            "update_app_details",
        ]
    );
}

#[test]
fn registers_every_tool_when_writes_and_destructive_tools_are_allowed() {
    assert_eq!(
        names(register, true, true),
        [
            "list_listings",
            "get_listing",
            "get_app_details",
            "list_listing_images",
            "update_listing",
            "update_app_details",
            "upload_listing_image",
            "delete_listing",
            "delete_all_listings",
            "delete_listing_image",
            "delete_all_listing_images",
        ]
    );
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("list_listings", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
    assert!(e.requests().await.is_empty());
}
