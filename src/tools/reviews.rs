use crate::prelude::*;

const MAX_PAGES: usize = 5;
const PAGE_SIZE: i64 = 100;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_reviews",
        format!("List recent user reviews for an app, newest first. Each review has reviewId, authorName and comments[] containing the userComment (text, starRating 1-5, device, androidOsVersion, appVersionCode/Name, thumbsUp/DownCount, lastModified) and any developerComment already posted. Note the Google Play API only returns reviews created or modified in the last 7 days, only reviews that include written text, and only for production releases. Use the returned reviewId with get_review or reply_to_review. {UNTRUSTED_NOTE}"),
        object(vec![
            ("package_name", package_arg()),
            ("translation_language", string().optional().describe("BCP-47 language code, e.g. 'en'. When set, Google returns translated review text alongside the original.")),
            ("limit", int().min(1).max(500).optional().describe("Max reviews to return (default: 50)")),
        ]),
        Ann::ReadOnly,
        list_reviews,
    );

    r.tool(
        "get_review",
        format!("Get a single user review by its reviewId, including the full comment thread (user comment and any developer reply). Get review IDs from list_reviews. {UNTRUSTED_NOTE}"),
        object(vec![
            ("review_id", string().describe("Review ID as returned by list_reviews")),
            ("package_name", package_arg()),
            ("translation_language", string().optional().describe("BCP-47 language code, e.g. 'en', to also return translated review text")),
        ]),
        Ann::ReadOnly,
        get_review,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "reply_to_review",
        "Post a public developer reply to a user review. Replies are limited to 350 characters and are shown publicly on the Play Store under the review. Replying to a review that already has a reply edits the existing reply; the user is only notified about the first reply. Get review IDs from list_reviews.",
        object(vec![
            ("review_id", string().describe("Review ID as returned by list_reviews")),
            ("reply_text", string().min(1).max(350).describe("Public reply text, max 350 characters (Google Play limit)")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        reply_to_review,
    );
}

async fn list_reviews(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let max = a.i64("limit").unwrap_or(50);
    let path = format!("/applications/{}/reviews", enc(&pkg));
    let mut reviews: Vec<Value> = Vec::new();
    let mut token: Option<String> = None;

    let mut page = 0;
    while page < MAX_PAGES && (reviews.len() as i64) < max {
        let res = c
            .client
            .get(
                &path,
                Query::new()
                    .add("maxResults", (max - reviews.len() as i64).min(PAGE_SIZE))
                    .add("token", token.clone())
                    .add("translationLanguage", a.get("translation_language")),
            )
            .await?;
        if let Some(items) = res.get("reviews").and_then(Value::as_array) {
            reviews.extend(items.iter().cloned());
        }
        token = res
            .pointer("/tokenPagination/nextPageToken")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if token.is_none() {
            break;
        }
        page += 1;
    }

    let count = reviews.len();
    reviews.truncate(max as usize);
    Ok(json!({"packageName": pkg, "count": count, "reviews": reviews}))
}

async fn get_review(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!(
                "/applications/{}/reviews/{}",
                enc(&pkg),
                enc(a.req("review_id"))
            ),
            Query::new().add("translationLanguage", a.get("translation_language")),
        )
        .await
}

async fn reply_to_review(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let id = a.req("review_id");
    let res = c
        .client
        .post(
            &format!("/applications/{}/reviews/{}:reply", enc(&pkg), enc(id)),
            Some(&json!({"replyText": a.req("reply_text")})),
            Query::new(),
        )
        .await?;
    Ok(spread(vec![("reviewId", json!(id))], &res))
}
