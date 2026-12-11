mod common;
use common::*;
use play_console_mcp::tools::products::register;
use serde_json::json;

const APP: &str = "/androidpublisher/v3/applications/com.acme.app";

const READ: [&str; 4] = [
    "list_one_time_products",
    "get_one_time_product",
    "list_one_time_product_offers",
    "convert_region_prices",
];
const WRITE: [&str; 4] = [
    "update_one_time_product",
    "set_purchase_option_state",
    "update_one_time_product_offer",
    "set_one_time_product_offer_state",
];
const DESTRUCTIVE: [&str; 3] = [
    "delete_one_time_product",
    "delete_purchase_option",
    "delete_one_time_product_offer",
];

#[tokio::test]
async fn list_one_time_products_passes_paging_through() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"oneTimeProducts": [{"productId": "coins"}]}),
    )])
    .await;
    let res = e
        .call("list_one_time_products", json!({"page_size": 5}))
        .await;
    assert_eq!(e.calls().await, [format!("GET {APP}/oneTimeProducts")]);
    assert_eq!(e.query(0, "pageSize").await.as_deref(), Some("5"));
    assert_eq!(e.requests().await[0].url.query_pairs().count(), 1);
    assert_eq!(parsed(&res)["oneTimeProducts"][0]["productId"], "coins");
}

#[tokio::test]
async fn get_one_time_product_reads_one_product() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"productId": "coins"}))]).await;
    e.call("get_one_time_product", json!({"product_id": "coins"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {APP}/oneTimeProducts/coins")]
    );
}

#[tokio::test]
async fn list_one_time_product_offers_uses_wildcards_for_omitted_ids() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"oneTimeProductOffers": []})),
        ok(json!({"oneTimeProductOffers": []})),
    ])
    .await;
    e.call("list_one_time_product_offers", json!({})).await;
    e.call(
        "list_one_time_product_offers",
        json!({"product_id": "coins", "purchase_option_id": "buy"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("GET {APP}/oneTimeProducts/-/purchaseOptions/-/offers"),
            format!("GET {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers"),
        ]
    );
}

#[tokio::test]
async fn list_one_time_product_offers_rejects_a_purchase_option_without_a_product() {
    let e = default_env(register).await;
    let res = e
        .call(
            "list_one_time_product_offers",
            json!({"purchase_option_id": "buy"}),
        )
        .await;
    assert!(res.is_error);
    assert_eq!(
        res.text,
        "Error: purchase_option_id needs product_id to be set."
    );
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn convert_region_prices_turns_the_decimal_amount_into_units_and_nanos() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"regionVersion": {"version": "2022/02"}})),
        ok(json!({"regionVersion": {"version": "2022/02"}})),
    ])
    .await;
    e.call(
        "convert_region_prices",
        json!({"amount": "4.99", "currency_code": "usd"}),
    )
    .await;
    e.call(
        "convert_region_prices",
        json!({"amount": "12", "currency_code": "CHF", "product_tax_category_code": "eeaqkz"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/pricing:convertRegionPrices"),
            format!("POST {APP}/pricing:convertRegionPrices"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({"price": {"currencyCode": "USD", "units": "4", "nanos": 990000000}})
    );
    assert_eq!(
        e.body(1).await,
        json!({
            "price": {"currencyCode": "CHF", "units": "12", "nanos": 0},
            "productTaxCategoryCode": "eeaqkz",
        })
    );
}

#[tokio::test]
async fn convert_region_prices_rejects_a_malformed_amount() {
    let e = default_env(register).await;
    let res = e
        .call(
            "convert_region_prices",
            json!({"amount": "$4,99", "currency_code": "USD"}),
        )
        .await;
    assert!(res.is_error);
    assert!(res.text.contains("Invalid amount"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn convert_region_prices_accepts_only_plain_decimals() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({})), ok(json!({})), ok(json!({}))])
        .await;
    for amount in ["  7.5 ", "007", "0.123456789"] {
        let res = e
            .call(
                "convert_region_prices",
                json!({"amount": amount, "currency_code": "USD"}),
            )
            .await;
        assert!(!res.is_error, "{amount}");
    }
    assert_eq!(
        e.body(0).await["price"],
        json!({"currencyCode": "USD", "units": "7", "nanos": 500000000})
    );
    assert_eq!(e.body(1).await["price"]["units"], "007");
    assert_eq!(e.body(2).await["price"]["nanos"], 123456789);
    for amount in ["", ".5", "4.", "-1", "1.1234567890", "1.2.3", "4,99", "1e3"] {
        let res = e
            .call(
                "convert_region_prices",
                json!({"amount": amount, "currency_code": "USD"}),
            )
            .await;
        assert_eq!(
            res.text,
            format!("Error: Invalid amount '{amount}'. Use a plain decimal such as '4.99'.")
        );
    }
    assert_eq!(e.requests().await.len(), 3);
}

#[tokio::test]
async fn update_one_time_product_patches_the_lowercase_onetimeproducts_path() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"productId": "coins"}))]).await;
    e.call(
        "update_one_time_product",
        json!({
            "product_id": "coins",
            "product": {"listings": [{"languageCode": "en-US", "title": "Coins"}]},
            "update_mask": "listings",
            "regions_version": "2022/02",
            "allow_missing": true,
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!("PATCH {APP}/onetimeproducts/coins")]
    );
    assert_eq!(e.query(0, "updateMask").await.as_deref(), Some("listings"));
    assert_eq!(
        e.query(0, "regionsVersion.version").await.as_deref(),
        Some("2022/02")
    );
    assert_eq!(e.query(0, "allowMissing").await.as_deref(), Some("true"));
    assert_eq!(
        e.body(0).await,
        json!({
            "listings": [{"languageCode": "en-US", "title": "Coins"}],
            "packageName": "com.acme.app",
            "productId": "coins",
        })
    );
}

#[tokio::test]
async fn set_purchase_option_state_sends_one_batch_state_request_and_unwraps_the_product() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"oneTimeProducts": [{"productId": "coins"}]})),
        ok(json!({"oneTimeProducts": [{"productId": "coins"}]})),
    ])
    .await;
    let args = json!({"product_id": "coins", "purchase_option_id": "buy"});
    let mut activate = args.clone();
    activate["state"] = json!("activate");
    let res = e.call("set_purchase_option_state", activate).await;
    let mut deactivate = args;
    deactivate["state"] = json!("deactivate");
    e.call("set_purchase_option_state", deactivate).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions:batchUpdateStates"),
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions:batchUpdateStates"),
        ]
    );
    let request =
        json!({"packageName": "com.acme.app", "productId": "coins", "purchaseOptionId": "buy"});
    assert_eq!(
        e.body(0).await,
        json!({"requests": [{"activatePurchaseOptionRequest": request}]})
    );
    assert_eq!(
        e.body(1).await,
        json!({"requests": [{"deactivatePurchaseOptionRequest": request}]})
    );
    assert_eq!(parsed(&res), json!({"productId": "coins"}));
}

#[tokio::test]
async fn set_purchase_option_state_falls_back_to_the_whole_response() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"oneTimeProducts": []})), empty()])
        .await;
    let args = json!({"product_id": "coins", "purchase_option_id": "buy", "state": "activate"});
    let first = e.call("set_purchase_option_state", args.clone()).await;
    assert_eq!(parsed(&first), json!({"oneTimeProducts": []}));
    let second = e.call("set_purchase_option_state", args).await;
    assert_eq!(parsed(&second), json!({}));
}

#[tokio::test]
async fn update_one_time_product_offer_sends_one_batch_update_and_unwraps_the_offer() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"oneTimeProductOffers": [{"offerId": "sale"}]}),
    )])
    .await;
    let res = e
        .call(
            "update_one_time_product_offer",
            json!({
                "product_id": "coins",
                "purchase_option_id": "buy",
                "offer_id": "sale",
                "offer": {"discountedOffer": {"redemptionLimit": "1"}},
                "update_mask": "discountedOffer",
                "regions_version": "2022/02",
                "allow_missing": true,
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers:batchUpdate"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({"requests": [{
            "oneTimeProductOffer": {
                "discountedOffer": {"redemptionLimit": "1"},
                "packageName": "com.acme.app",
                "productId": "coins",
                "purchaseOptionId": "buy",
                "offerId": "sale",
            },
            "updateMask": "discountedOffer",
            "regionsVersion": {"version": "2022/02"},
            "allowMissing": true,
        }]})
    );
    assert_eq!(parsed(&res), json!({"offerId": "sale"}));
}

#[tokio::test]
async fn update_one_time_product_offer_omits_allow_missing_when_not_given() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_one_time_product_offer",
        json!({
            "product_id": "coins",
            "purchase_option_id": "buy",
            "offer_id": "sale",
            "offer": {},
            "update_mask": "discountedOffer",
            "regions_version": "2022/02",
        }),
    )
    .await;
    assert!(e.body(0).await["requests"][0].get("allowMissing").is_none());
}

#[tokio::test]
async fn set_one_time_product_offer_state_activates_and_deactivates() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({})), ok(json!({}))]).await;
    for state in ["activate", "deactivate"] {
        e.call(
            "set_one_time_product_offer_state",
            json!({
                "product_id": "coins",
                "purchase_option_id": "buy",
                "offer_id": "sale",
                "state": state,
            }),
        )
        .await;
    }
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers/sale:activate"),
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers/sale:deactivate"),
        ]
    );
}

#[tokio::test]
async fn set_one_time_product_offer_state_posts_to_the_state_verb() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"offerId": "sale"}))]).await;
    e.call(
        "set_one_time_product_offer_state",
        json!({
            "product_id": "coins",
            "purchase_option_id": "buy",
            "offer_id": "sale",
            "state": "cancel",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers/sale:cancel"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "packageName": "com.acme.app",
            "productId": "coins",
            "purchaseOptionId": "buy",
            "offerId": "sale",
        })
    );
}

#[tokio::test]
async fn delete_one_time_product_sends_delete() {
    let e = default_env(register).await;
    e.script(vec![empty()]).await;
    let res = e
        .call("delete_one_time_product", json!({"product_id": "coins"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("DELETE {APP}/oneTimeProducts/coins")]
    );
    assert_eq!(parsed(&res)["deletedProduct"], "coins");
}

#[tokio::test]
async fn delete_purchase_option_sends_one_batch_delete_with_force() {
    let e = default_env(register).await;
    e.script(vec![empty(), empty()]).await;
    e.call(
        "delete_purchase_option",
        json!({"product_id": "coins", "purchase_option_id": "buy", "force": true}),
    )
    .await;
    e.call(
        "delete_purchase_option",
        json!({"product_id": "coins", "purchase_option_id": "buy"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions:batchDelete"),
            format!("POST {APP}/oneTimeProducts/coins/purchaseOptions:batchDelete"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({"requests": [{
            "packageName": "com.acme.app",
            "productId": "coins",
            "purchaseOptionId": "buy",
            "force": true,
        }]})
    );
    assert!(e.body(1).await["requests"][0].get("force").is_none());
}

#[tokio::test]
async fn delete_one_time_product_offer_sends_one_batch_delete() {
    let e = default_env(register).await;
    e.script(vec![empty()]).await;
    e.call(
        "delete_one_time_product_offer",
        json!({"product_id": "coins", "purchase_option_id": "buy", "offer_id": "sale"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/oneTimeProducts/coins/purchaseOptions/buy/offers:batchDelete"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({"requests": [{
            "packageName": "com.acme.app",
            "productId": "coins",
            "purchaseOptionId": "buy",
            "offerId": "sale",
        }]})
    );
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
    let res = e.call("list_one_time_products", json!({})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
}
