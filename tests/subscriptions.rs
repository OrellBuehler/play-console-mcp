mod common;
use common::*;
use play_console_mcp::tools::subscriptions::register;
use serde_json::json;

const APP: &str = "/androidpublisher/v3/applications/com.acme.app";

const READ: [&str; 4] = [
    "list_subscriptions",
    "get_subscription",
    "list_subscription_offers",
    "get_subscription_offer",
];
const WRITE: [&str; 6] = [
    "create_subscription",
    "update_subscription",
    "set_base_plan_state",
    "create_subscription_offer",
    "update_subscription_offer",
    "set_subscription_offer_state",
];
const DESTRUCTIVE: [&str; 4] = [
    "migrate_base_plan_prices",
    "delete_subscription",
    "delete_base_plan",
    "delete_subscription_offer",
];

#[tokio::test]
async fn list_subscriptions_passes_paging_through() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"subscriptions": [{"productId": "premium"}]}),
    )])
    .await;
    let res = e
        .call(
            "list_subscriptions",
            json!({"page_size": 10, "page_token": "p2"}),
        )
        .await;
    assert_eq!(e.calls().await, [format!("GET {APP}/subscriptions")]);
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("10"));
    assert_eq!(e.query(0, "pageToken").await.as_deref(), Some("p2"));
    assert_eq!(e.requests().await[0].url.query_pairs().count(), 2);
    assert_eq!(parsed(&res)["subscriptions"][0]["productId"], "premium");
}

#[tokio::test]
async fn get_subscription_reads_one_product() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"productId": "premium"}))]).await;
    e.call("get_subscription", json!({"product_id": "premium"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {APP}/subscriptions/premium")]
    );
}

#[tokio::test]
async fn list_subscription_offers_uses_wildcards_for_omitted_ids() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"subscriptionOffers": []})),
        ok(json!({"subscriptionOffers": []})),
        ok(json!({"subscriptionOffers": []})),
    ])
    .await;
    e.call("list_subscription_offers", json!({})).await;
    e.call("list_subscription_offers", json!({"product_id": "premium"}))
        .await;
    e.call(
        "list_subscription_offers",
        json!({"product_id": "premium", "base_plan_id": "monthly"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("GET {APP}/subscriptions/-/basePlans/-/offers"),
            format!("GET {APP}/subscriptions/premium/basePlans/-/offers"),
            format!("GET {APP}/subscriptions/premium/basePlans/monthly/offers"),
        ]
    );
}

#[tokio::test]
async fn list_subscription_offers_rejects_a_base_plan_without_a_product() {
    let e = default_env(register).await;
    let res = e
        .call(
            "list_subscription_offers",
            json!({"base_plan_id": "monthly"}),
        )
        .await;
    assert!(res.is_error);
    assert_eq!(res.text, "Error: base_plan_id needs product_id to be set.");
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn get_subscription_offer_reads_one_offer() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "trial"}))]).await;
    e.call(
        "get_subscription_offer",
        json!({"product_id": "premium", "base_plan_id": "monthly", "offer_id": "trial"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "GET {APP}/subscriptions/premium/basePlans/monthly/offers/trial"
        )]
    );
}

#[tokio::test]
async fn create_subscription_posts_the_resource_with_ids_and_the_regions_version() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"productId": "premium"}))]).await;
    e.call(
        "create_subscription",
        json!({
            "product_id": "premium",
            "subscription": {"listings": [{"languageCode": "en-US", "title": "Premium"}]},
            "regions_version": "2022/02",
        }),
    )
    .await;
    assert_eq!(e.calls().await, [format!("POST {APP}/subscriptions")]);
    assert_eq!(e.query(0, "productId").await.as_deref(), Some("premium"));
    assert_eq!(
        e.query(0, "regionsVersion.version").await.as_deref(),
        Some("2022/02")
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "listings": [{"languageCode": "en-US", "title": "Premium"}],
            "packageName": "com.acme.app",
            "productId": "premium",
        })
    );
}

#[tokio::test]
async fn update_subscription_patches_with_the_update_mask() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"productId": "premium"}))]).await;
    e.call(
        "update_subscription",
        json!({
            "product_id": "premium",
            "subscription": {"basePlans": [{"basePlanId": "monthly"}]},
            "update_mask": "basePlans",
            "regions_version": "2022/02",
            "allow_missing": true,
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!("PATCH {APP}/subscriptions/premium")]
    );
    assert_eq!(e.query(0, "updateMask").await.as_deref(), Some("basePlans"));
    assert_eq!(
        e.query(0, "regionsVersion.version").await.as_deref(),
        Some("2022/02")
    );
    assert_eq!(e.query(0, "allowMissing").await.as_deref(), Some("true"));
    assert_eq!(
        e.body(0).await,
        json!({
            "basePlans": [{"basePlanId": "monthly"}],
            "packageName": "com.acme.app",
            "productId": "premium",
        })
    );
}

#[tokio::test]
async fn set_base_plan_state_posts_to_the_activate_and_deactivate_verbs() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"productId": "premium"})),
        ok(json!({"productId": "premium"})),
    ])
    .await;
    let args = json!({"product_id": "premium", "base_plan_id": "monthly"});
    for state in ["activate", "deactivate"] {
        let mut a = args.clone();
        a["state"] = json!(state);
        e.call("set_base_plan_state", a).await;
    }
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/subscriptions/premium/basePlans/monthly:activate"),
            format!("POST {APP}/subscriptions/premium/basePlans/monthly:deactivate"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({"packageName": "com.acme.app", "productId": "premium", "basePlanId": "monthly"})
    );
}

#[tokio::test]
async fn create_subscription_offer_posts_the_offer_with_its_ids() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "trial"}))]).await;
    e.call(
        "create_subscription_offer",
        json!({
            "product_id": "premium",
            "base_plan_id": "monthly",
            "offer_id": "trial",
            "offer": {"phases": [{"duration": "P7D", "recurrenceCount": 1}]},
            "regions_version": "2022/02",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/subscriptions/premium/basePlans/monthly/offers"
        )]
    );
    assert_eq!(e.query(0, "offerId").await.as_deref(), Some("trial"));
    assert_eq!(
        e.query(0, "regionsVersion.version").await.as_deref(),
        Some("2022/02")
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "phases": [{"duration": "P7D", "recurrenceCount": 1}],
            "packageName": "com.acme.app",
            "productId": "premium",
            "basePlanId": "monthly",
            "offerId": "trial",
        })
    );
}

#[tokio::test]
async fn update_subscription_offer_patches_with_the_update_mask() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "trial"}))]).await;
    e.call(
        "update_subscription_offer",
        json!({
            "product_id": "premium",
            "base_plan_id": "monthly",
            "offer_id": "trial",
            "offer": {"offerTags": [{"tag": "promo"}]},
            "update_mask": "offerTags",
            "regions_version": "2022/02",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "PATCH {APP}/subscriptions/premium/basePlans/monthly/offers/trial"
        )]
    );
    assert_eq!(e.query(0, "updateMask").await.as_deref(), Some("offerTags"));
    assert_eq!(
        e.query(0, "regionsVersion.version").await.as_deref(),
        Some("2022/02")
    );
    assert_eq!(e.query(0, "allowMissing").await, None);
    let body = e.body(0).await;
    assert_eq!(body["offerTags"], json!([{"tag": "promo"}]));
    assert_eq!(body["offerId"], "trial");
}

#[tokio::test]
async fn set_subscription_offer_state_activates_an_offer() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "trial"}))]).await;
    e.call(
        "set_subscription_offer_state",
        json!({
            "product_id": "premium",
            "base_plan_id": "monthly",
            "offer_id": "trial",
            "state": "activate",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/subscriptions/premium/basePlans/monthly/offers/trial:activate"
        )]
    );
}

#[tokio::test]
async fn set_subscription_offer_state_posts_to_the_state_verb() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "trial"}))]).await;
    e.call(
        "set_subscription_offer_state",
        json!({
            "product_id": "premium",
            "base_plan_id": "monthly",
            "offer_id": "trial",
            "state": "deactivate",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/subscriptions/premium/basePlans/monthly/offers/trial:deactivate"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "packageName": "com.acme.app",
            "productId": "premium",
            "basePlanId": "monthly",
            "offerId": "trial",
        })
    );
}

#[tokio::test]
async fn migrate_base_plan_prices_posts_the_regional_migrations() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    let migrations =
        json!([{"regionCode": "US", "oldestAllowedPriceVersionTime": "2026-01-01T00:00:00Z"}]);
    e.call(
        "migrate_base_plan_prices",
        json!({
            "product_id": "premium",
            "base_plan_id": "monthly",
            "regional_price_migrations": migrations,
            "regions_version": "2022/02",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/subscriptions/premium/basePlans/monthly:migratePrices"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "packageName": "com.acme.app",
            "productId": "premium",
            "basePlanId": "monthly",
            "regionalPriceMigrations": migrations,
            "regionsVersion": {"version": "2022/02"},
        })
    );
}

#[tokio::test]
async fn the_delete_tools_send_delete_to_the_resource() {
    let e = default_env(register).await;
    e.script(vec![empty(), empty(), empty()]).await;
    let ids = json!({"product_id": "premium", "base_plan_id": "monthly", "offer_id": "trial"});
    e.call("delete_subscription", ids.clone()).await;
    e.call("delete_base_plan", ids.clone()).await;
    let res = e.call("delete_subscription_offer", ids).await;
    assert_eq!(
        e.calls().await,
        [
            format!("DELETE {APP}/subscriptions/premium"),
            format!("DELETE {APP}/subscriptions/premium/basePlans/monthly"),
            format!("DELETE {APP}/subscriptions/premium/basePlans/monthly/offers/trial"),
        ]
    );
    assert_eq!(parsed(&res)["deletedOffer"], "trial");
}

#[test]
fn registers_tools_per_gate_level() {
    assert_eq!(names(register, false, false), READ);
    assert_eq!(names(register, false, true), READ);
    assert_eq!(
        names(register, true, false),
        [READ.as_slice(), WRITE.as_slice()].concat()
    );
    assert_eq!(
        names(register, true, true),
        [READ.as_slice(), WRITE.as_slice(), DESTRUCTIVE.as_slice()].concat()
    );
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("list_subscriptions", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
}
