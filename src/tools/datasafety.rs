use crate::play::fs::read_text;
use crate::prelude::*;

pub fn register(r: &mut Registry) {
    if !r.ctx.allow_writes || !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "update_data_safety",
        "Replace the app's Data safety declaration (the 'Data safety' section of the store listing, required before an app can be published) with the contents of a Data safety CSV. The CSV must be in Google's format: export the current one from Play Console > App content > Data safety > Export to CSV, edit the answers, then pass it here as file_path or inline as csv (exactly one of the two). This overwrites the whole declaration, takes effect immediately without the edits workflow \u{2014} there is no validate_only dry run \u{2014} and the API cannot read the current declaration back, so keep the exported CSV as a backup. Returns an empty object on success; Google rejects a malformed CSV with an error naming the problem.",
        object(vec![
            ("file_path", string().optional().describe("Absolute path to a local Data safety .csv file exported from the Play Console")),
            ("csv", string().optional().describe("The Data safety CSV contents inline, as an alternative to file_path")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        update_data_safety,
    );
}

async fn update_data_safety(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    if a.has("file_path") == a.has("csv") {
        return Err(Error::new("Pass exactly one of file_path or csv."));
    }
    let safety_labels = match a.str("csv") {
        Some(csv) => csv.to_string(),
        None => read_text(a.req("file_path")).await?,
    };
    if safety_labels.trim().is_empty() {
        return Err(Error::new("The Data safety CSV is empty."));
    }
    let res = c
        .client
        .post(
            &format!("/applications/{}/dataSafety", enc(&pkg)),
            Some(&json!({"safetyLabels": safety_labels})),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "updated": true, "response": res}))
}
