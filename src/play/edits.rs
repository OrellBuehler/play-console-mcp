use crate::error::Result;
use crate::play::client::{GooglePlayClient, Query};
use crate::play::format::encode_uri_component;
use serde_json::{json, Value};
use std::future::Future;

#[derive(Clone, Debug, Default)]
pub struct EditOptions {
    pub validate_only: bool,
    pub changes_not_sent_for_review: bool,
    pub changes_in_review_behavior: Option<String>,
}

fn edits_base(pkg: &str) -> String {
    format!("/applications/{}/edits", encode_uri_component(pkg))
}

async fn insert(client: &GooglePlayClient, base: &str) -> Result<String> {
    let edit = client.post(base, Some(&json!({})), Query::new()).await?;
    Ok(edit
        .get("id")
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .unwrap_or_else(|| "undefined".to_string()))
}

pub async fn read_with_edit<T, F, Fut>(client: &GooglePlayClient, pkg: &str, f: F) -> Result<T>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let base = edits_base(pkg);
    let id = insert(client, &base).await?;
    let edit_path = format!("{base}/{}", encode_uri_component(&id));
    let result = f(edit_path.clone()).await;
    let _ = client.del(&edit_path, Query::new()).await;
    result
}

pub async fn with_edit<T, F, Fut>(
    client: &GooglePlayClient,
    pkg: &str,
    f: F,
    options: &EditOptions,
) -> Result<(T, bool)>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let base = edits_base(pkg);
    let id = insert(client, &base).await?;
    let edit_path = format!("{base}/{}", encode_uri_component(&id));
    let outcome = async {
        let result = f(edit_path.clone()).await?;
        if options.validate_only {
            client
                .post(&format!("{edit_path}:validate"), None, Query::new())
                .await?;
            let _ = client.del(&edit_path, Query::new()).await;
            return Ok((result, false));
        }
        let params = Query::new()
            .add(
                "changesNotSentForReview",
                options.changes_not_sent_for_review.then_some(true),
            )
            .add(
                "changesInReviewBehavior",
                options.changes_in_review_behavior.clone(),
            );
        client
            .post(&format!("{edit_path}:commit"), None, params)
            .await?;
        Ok((result, true))
    }
    .await;
    if outcome.is_err() {
        let _ = client.del(&edit_path, Query::new()).await;
    }
    outcome
}
