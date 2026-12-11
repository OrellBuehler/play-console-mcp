mod common;
use common::*;
use play_console_mcp::tools::purchases::register;
use serde_json::json;

const APP: &str = "/androidpublisher/v3/applications/com.acme.app";

const READ: [&str; 4] = [
    "get_orders",
    "get_product_purchase",
    "get_subscription_purchase",
    "list_voided_purchases",
];
const DESTRUCTIVE: [&str; 11] = [
    "refund_order",
    "acknowledge_product_purchase",
    "consume_product_purchase",
    "acknowledge_subscription_purchase",
    "cancel_subscription_purchase",
    "revoke_subscription_purchase",
    "defer_subscription_purchase",
    "schedule_subscription_plan_transition",
    "cancel_subscription_plan_transition",
    "set_subscription_offer_targeting",
    "review_order_refund",
];

#[tokio::test]
async fn get_orders_repeats_the_order_ids_query_param() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"orders": [{"orderId": "GPA.1"}]}))])
        .await;
    let res = e
        .call("get_orders", json!({"order_ids": ["GPA.1", "GPA.2"]}))
        .await;
    assert_eq!(e.calls().await, [format!("GET {APP}/orders:batchGet")]);
    let ids: Vec<String> = e.requests().await[0]
        .url
        .query_pairs()
        .filter(|(k, _)| k == "orderIds")
        .map(|(_, v)| v.into_owned())
        .collect();
    assert_eq!(ids, ["GPA.1", "GPA.2"]);
    assert_eq!(parsed(&res)["orders"][0]["orderId"], "GPA.1");
}

#[tokio::test]
async fn get_product_purchase_reads_the_v2_product_purchase() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"orderId": "GPA.1"}))]).await;
    e.call("get_product_purchase", json!({"token": "tok/1"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {APP}/purchases/productsv2/tokens/tok%2F1")]
    );
}

#[tokio::test]
async fn get_subscription_purchase_reads_the_v2_subscription_purchase() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"subscriptionState": "SUBSCRIPTION_STATE_ACTIVE"}),
    )])
    .await;
    e.call("get_subscription_purchase", json!({"token": "t1"}))
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {APP}/purchases/subscriptionsv2/tokens/t1")]
    );
}

#[tokio::test]
async fn list_voided_purchases_maps_the_filters_to_query_params() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"voidedPurchases": []})),
        ok(json!({"voidedPurchases": []})),
    ])
    .await;
    e.call("list_voided_purchases", json!({})).await;
    e.call(
        "list_voided_purchases",
        json!({
            "start_time": "1",
            "end_time": "2",
            "include_subscriptions": true,
            "include_quantity_based_partial_refund": true,
            "max_results": 50,
            "token": "next",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("GET {APP}/purchases/voidedpurchases"),
            format!("GET {APP}/purchases/voidedpurchases"),
        ]
    );
    assert_eq!(e.requests().await[0].url.query(), None);
    for (key, value) in [
        ("startTime", "1"),
        ("endTime", "2"),
        ("type", "1"),
        ("includeQuantityBasedPartialRefund", "true"),
        ("maxResults", "50"),
        ("token", "next"),
    ] {
        assert_eq!(e.query(1, key).await.as_deref(), Some(value), "{key}");
    }
    assert_eq!(e.requests().await[1].url.query_pairs().count(), 6);
}

#[tokio::test]
async fn refund_order_posts_to_refund_without_a_body() {
    let e = default_env(register).await;
    e.script(vec![empty(), empty()]).await;
    let res = e.call("refund_order", json!({"order_id": "GPA.1"})).await;
    e.call("refund_order", json!({"order_id": "GPA.1", "revoke": true}))
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/orders/GPA.1:refund"),
            format!("POST {APP}/orders/GPA.1:refund"),
        ]
    );
    assert!(e.requests().await[0].body.is_empty());
    assert_eq!(e.requests().await[0].url.query(), None);
    assert_eq!(e.query(1, "revoke").await.as_deref(), Some("true"));
    assert_eq!(
        parsed(&res),
        json!({"packageName": "com.acme.app", "refundedOrder": "GPA.1", "revoked": false})
    );
}

#[tokio::test]
async fn acknowledge_and_consume_product_purchase_post_to_their_verbs() {
    let e = default_env(register).await;
    e.script(vec![empty(), empty()]).await;
    let args = json!({"product_id": "coins", "token": "t1"});
    e.call(
        "acknowledge_product_purchase",
        json!({"product_id": "coins", "token": "t1", "developer_payload": "p"}),
    )
    .await;
    e.call("consume_product_purchase", args).await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/purchases/products/coins/tokens/t1:acknowledge"),
            format!("POST {APP}/purchases/products/coins/tokens/t1:consume"),
        ]
    );
    assert_eq!(e.body(0).await, json!({"developerPayload": "p"}));
    assert!(e.requests().await[1].body.is_empty());
}

#[tokio::test]
async fn acknowledge_subscription_purchase_posts_to_the_v1_acknowledge_verb() {
    let e = default_env(register).await;
    e.script(vec![empty()]).await;
    let res = e
        .call(
            "acknowledge_subscription_purchase",
            json!({"subscription_id": "premium", "token": "t1"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/purchases/subscriptions/premium/tokens/t1:acknowledge"
        )]
    );
    assert_eq!(e.body(0).await, json!({}));
    assert_eq!(
        parsed(&res),
        json!({"packageName": "com.acme.app", "subscriptionId": "premium", "acknowledged": true})
    );
}

#[tokio::test]
async fn cancel_subscription_purchase_sends_the_cancellation_type() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "cancel_subscription_purchase",
        json!({"token": "t1", "cancellation_type": "DEVELOPER_REQUESTED_STOP_PAYMENTS"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/purchases/subscriptionsv2/tokens/t1:cancel"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({"cancellationContext": {"cancellationType": "DEVELOPER_REQUESTED_STOP_PAYMENTS"}})
    );
}

#[tokio::test]
async fn revoke_subscription_purchase_sends_the_refund_type() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({})), ok(json!({}))]).await;
    e.call(
        "revoke_subscription_purchase",
        json!({"token": "t1", "refund": "full"}),
    )
    .await;
    e.call(
        "revoke_subscription_purchase",
        json!({"token": "t1", "refund": "prorated"}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:revoke"),
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:revoke"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({"revocationContext": {"fullRefund": {}}})
    );
    assert_eq!(
        e.body(1).await,
        json!({"revocationContext": {"proratedRefund": {}}})
    );
}

#[tokio::test]
async fn defer_subscription_purchase_sends_the_deferral_context() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"itemExpiryTimeDetails": []}))])
        .await;
    e.call(
        "defer_subscription_purchase",
        json!({"token": "t1", "defer_duration": "604800s", "etag": "e1", "validate_only": true}),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/purchases/subscriptionsv2/tokens/t1:defer"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({"deferralContext": {"deferDuration": "604800s", "etag": "e1", "validateOnly": true}})
    );
}

#[test]
fn registers_the_writes_only_when_writes_and_destructive_tools_are_both_allowed() {
    assert_eq!(names(register, false, false), READ);
    assert_eq!(names(register, true, false), READ);
    assert_eq!(names(register, false, true), READ);
    let all: Vec<&str> = READ.iter().chain(DESTRUCTIVE.iter()).copied().collect();
    assert_eq!(names(register, true, true), all);
}

#[tokio::test]
async fn errors_when_no_package_name_is_available() {
    let e = env(register, None, true, true).await;
    let res = e.call("get_orders", json!({"order_ids": ["GPA.1"]})).await;
    assert!(res.is_error);
    assert!(res.text.contains("No package name given"));
}

#[tokio::test]
async fn a_missing_required_enum_reports_the_allowed_options() {
    let e = default_env(register).await;
    let res = e
        .call("revoke_subscription_purchase", json!({"token": "t1"}))
        .await;
    assert!(res.is_error);
    assert!(res
        .text
        .contains("Invalid option: expected one of \"full\"|\"prorated\" at refund"));
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn schedule_subscription_plan_transition_sends_the_chosen_transition_mode() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({"planTransitionDetails": {"productId": "pro", "basePlanId": "yearly"}})),
        ok(json!({})),
    ])
    .await;
    let res = e
        .call(
            "schedule_subscription_plan_transition",
            json!({
                "token": "t1",
                "product_id": "premium",
                "mode": "definite",
                "earliest_transition_effective_time": "2026-12-31T00:00:00Z",
                "etag": "e1",
            }),
        )
        .await;
    e.call(
        "schedule_subscription_plan_transition",
        json!({
            "token": "t1",
            "product_id": "premium",
            "mode": "tentative",
            "earliest_transition_effective_time": "2026-12-31T00:00:00Z",
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:schedulePlanTransition"),
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:schedulePlanTransition"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "productId": "premium",
            "earliestTransitionEffectiveTime": "2026-12-31T00:00:00Z",
            "definiteTransition": {},
            "etag": "e1",
        })
    );
    assert_eq!(
        e.body(1).await,
        json!({
            "productId": "premium",
            "earliestTransitionEffectiveTime": "2026-12-31T00:00:00Z",
            "tentativeTransition": {},
        })
    );
    assert_eq!(
        parsed(&res)["planTransitionDetails"]["basePlanId"],
        "yearly"
    );
}

#[tokio::test]
async fn cancel_subscription_plan_transition_sends_the_product_and_etag() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({}))]).await;
    let res = e
        .call(
            "cancel_subscription_plan_transition",
            json!({"token": "t1", "product_id": "premium", "etag": "e1"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [format!(
            "POST {APP}/purchases/subscriptionsv2/tokens/t1:cancelPlanTransition"
        )]
    );
    assert_eq!(
        e.body(0).await,
        json!({"productId": "premium", "etag": "e1"})
    );
    assert_eq!(parsed(&res)["planTransitionCancelled"], true);
}

#[tokio::test]
async fn set_subscription_offer_targeting_activates_and_deactivates() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({})), ok(json!({}))]).await;
    let on = e
        .call(
            "set_subscription_offer_targeting",
            json!({"token": "t1", "offer_id": "winback", "action": "activate"}),
        )
        .await;
    let off = e
        .call(
            "set_subscription_offer_targeting",
            json!({"token": "t1", "offer_id": "winback", "action": "deactivate"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:activateOfferTargeting"),
            format!("POST {APP}/purchases/subscriptionsv2/tokens/t1:deactivateOfferTargeting"),
        ]
    );
    assert_eq!(e.body(0).await, json!({"offerId": "winback"}));
    assert_eq!(e.body(1).await, json!({"offerId": "winback"}));
    assert_eq!(parsed(&on)["targeting"], "activated");
    assert_eq!(parsed(&off)["targeting"], "deactivated");
}

#[tokio::test]
async fn review_order_refund_sends_the_preference_and_consumption() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({})), ok(json!({}))]).await;
    let events = json!([{"consumptionTime": "2026-12-01T10:00:00Z", "ipAddress": "203.0.113.5"}]);
    let res = e
        .call(
            "review_order_refund",
            json!({
                "order_id": "GPA.1",
                "pending_refund_token": "prt",
                "refund_preference": "DECLINE",
                "sample_content_provided": true,
                "consumption_percentage_milliunits": 45200,
                "consumption_usage_events": events,
            }),
        )
        .await;
    e.call(
        "review_order_refund",
        json!({
            "order_id": "GPA.2",
            "pending_refund_token": "prt2",
            "refund_preference": "NEUTRAL",
            "sample_content_provided": false,
        }),
    )
    .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/orders/GPA.1:reviewrefund"),
            format!("POST {APP}/orders/GPA.2:reviewrefund"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({
            "pendingRefundToken": "prt",
            "refundPreference": "DECLINE",
            "sampleContentProvided": true,
            "consumptionPercentageMilliunits": 45200,
            "consumptionUsageEvents": events,
        })
    );
    assert_eq!(
        e.body(1).await,
        json!({
            "pendingRefundToken": "prt2",
            "refundPreference": "NEUTRAL",
            "sampleContentProvided": false,
        })
    );
    assert_eq!(parsed(&res)["reviewed"], true);
}
