use crate::prelude::*;

fn token_arg() -> S {
    string().describe("Purchase token of the purchase, as issued to the user's device by Google Play Billing. Also returned as purchaseToken by get_orders and list_voided_purchases.")
}

fn purchases_base(pkg: &str) -> String {
    format!("/applications/{}/purchases", enc(pkg))
}

fn subscription_v2_path(pkg: &str, token: &str) -> String {
    format!(
        "{}/subscriptionsv2/tokens/{}",
        purchases_base(pkg),
        enc(token)
    )
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_orders",
        "Look up one or more orders by order ID (the 'GPA.1234-5678-9012-34567' number on the buyer's receipt and in Play Console > Order management). Each order has orderId, state (PENDING, PROCESSED, CANCELED, PENDING_REFUND, PARTIALLY_REFUNDED, REFUNDED), purchaseToken, lineItems (productId, productTitle, listingPrice, total, tax and subscription or one-time purchase details), total, tax, developerRevenueInBuyerCurrency, buyerAddress (country), createTime, lastEventTime and orderHistory with refund and cancellation events. The API cannot list or search orders: you need the IDs, e.g. from a customer's receipt or list_voided_purchases. Orders that are not found are left out of the result.",
        object(vec![
            ("order_ids", array(string()).min(1).max(1000).describe("Order IDs to look up, e.g. ['GPA.3345-1234-5678-90123'] (1 to 1000)")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_orders,
    );

    r.tool(
        "get_product_purchase",
        "Get the status of a one-time product purchase by its purchase token: productLineItem (productId and productOfferDetails), purchaseStateContext (PURCHASED, CANCELLED or PENDING), acknowledgementState, orderId, purchaseCompletionTime, regionCode, the app's obfuscated account/profile ids and testPurchaseContext for test purchases. Use it to check whether a customer really owns an item before refund_order, acknowledge_product_purchase or consume_product_purchase.",
        object(vec![("token", token_arg()), ("package_name", package_arg())]),
        Ann::ReadOnly,
        get_product_purchase,
    );

    r.tool(
        "get_subscription_purchase",
        format!("Get the status of a subscription purchase by its purchase token: subscriptionState (ACTIVE, CANCELED, IN_GRACE_PERIOD, ON_HOLD, PAUSED, EXPIRED, PENDING), lineItems (productId, expiryTime, autoRenewingPlan or prepaidPlan, offerDetails with basePlanId and offerId, latestSuccessfulOrderId), startTime, acknowledgementState, regionCode, linkedPurchaseToken, canceledStateContext (who cancelled and the user's cancel survey answer) and etag. The etag is required by defer_subscription_purchase. Use it before cancel_subscription_purchase or revoke_subscription_purchase to confirm what the customer has. {UNTRUSTED_NOTE}"),
        object(vec![("token", token_arg()), ("package_name", package_arg())]),
        Ann::ReadOnly,
        get_subscription_purchase,
    );

    r.tool(
        "list_voided_purchases",
        "List purchases that were cancelled, refunded or charged back in the last 30 days. Each has orderId, purchaseToken, purchaseTimeMillis, voidedTimeMillis, voidedSource (0 user, 1 developer, 2 Google) and voidedReason (0 other, 1 remorse, 2 not received, 3 defective, 4 accidental purchase, 5 fraud, 6 friendly fraud, 7 chargeback, 8 unacknowledged purchase). By default only one-time product purchases are returned: pass include_subscriptions for subscriptions too. Returns tokenPagination.nextPageToken when there are more; pass it as token. Feed the orderIds to get_orders for details.",
        object(vec![
            ("start_time", string().optional().describe("Oldest voided time to include, in milliseconds since the Unix epoch, e.g. '1764115200000'. At most 30 days back (the default).")),
            ("end_time", string().optional().describe("Newest voided time to include, in milliseconds since the Unix epoch (default: now)")),
            ("include_subscriptions", boolean().optional().describe("Also return voided subscription purchases, not only one-time products")),
            ("include_quantity_based_partial_refund", boolean().optional().describe("Also return partial refunds of multi-quantity purchases, with their voidedQuantity")),
            ("max_results", int().min(1).max(1000).optional().describe("Max results per page")),
            ("token", string().optional().describe("tokenPagination.nextPageToken from a previous call, to fetch the next page")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        list_voided_purchases,
    );

    if !r.ctx.allow_writes || !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "refund_order",
        "Refund an order to the buyer in full. Money goes back to the customer and cannot be reclaimed. Without revoke the customer keeps the item or subscription; with revoke access ends immediately and a recurring subscription stops renewing. Orders older than 3 years cannot be refunded. Look the order up with get_orders first to confirm the amount and buyer. Returns an empty object on success.",
        object(vec![
            ("order_id", string().describe("Order ID to refund, e.g. 'GPA.3345-1234-5678-90123'. Check it with get_orders.")),
            ("revoke", boolean().optional().describe("Also take the purchased item or subscription away from the customer immediately (default: false, they keep it)")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        refund_order,
    );

    r.tool(
        "acknowledge_product_purchase",
        "Acknowledge a one-time product purchase, confirming the app has granted the item. Google automatically refunds purchases left unacknowledged for 3 days, so this is normally done by the app or its backend \u{2014} use it to rescue a stuck purchase. Cannot be undone. Check acknowledgementState with get_product_purchase first.",
        object(vec![
            ("product_id", string().describe("Product ID of the purchased item, e.g. 'coins_100'")),
            ("token", token_arg()),
            ("developer_payload", string().optional().describe("Optional payload string to attach to the purchase")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        acknowledge_product_purchase,
    );

    r.tool(
        "consume_product_purchase",
        "Consume a one-time product purchase, so the user no longer owns the item and can buy it again. Meant for consumables (coins, credits) the app has already delivered, and for resetting a test purchase; consuming a permanent unlock takes it away from the user. Cannot be undone.",
        object(vec![
            ("product_id", string().describe("Product ID of the purchased item, e.g. 'coins_100'")),
            ("token", token_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        consume_product_purchase,
    );

    r.tool(
        "acknowledge_subscription_purchase",
        "Acknowledge a subscription purchase, confirming the app has granted access. Google automatically refunds and revokes subscriptions left unacknowledged for 3 days, so this is normally done by the app or its backend \u{2014} use it to rescue a stuck purchase. Cannot be undone. Check acknowledgementState with get_subscription_purchase first.",
        object(vec![
            ("subscription_id", string().describe("Subscription product ID that was purchased, e.g. 'premium'")),
            ("token", token_arg()),
            ("developer_payload", string().optional().describe("Optional payload string to attach to the purchase")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        acknowledge_subscription_purchase,
    );

    r.tool(
        "cancel_subscription_purchase",
        "Cancel a user's subscription so it stops renewing. The user keeps access until the end of the period already paid for and gets no refund \u{2014} use revoke_subscription_purchase to end access and refund instead. Check the subscription with get_subscription_purchase first.",
        object(vec![
            ("token", token_arg()),
            ("cancellation_type", string_enum(&["USER_REQUESTED_STOP_RENEWALS", "DEVELOPER_REQUESTED_STOP_PAYMENTS"]).describe("'USER_REQUESTED_STOP_RENEWALS' stops the next renewal on the user's request and can be restored by the user, 'DEVELOPER_REQUESTED_STOP_PAYMENTS' stops the next payment for good and cannot be restored")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        cancel_subscription_purchase,
    );

    r.tool(
        "revoke_subscription_purchase",
        "Revoke a user's subscription: access ends immediately, renewal stops and the user is refunded. Money goes back to the customer and cannot be reclaimed. 'full' refunds the latest charge completely, 'prorated' refunds the unused remainder of the current period. Check the subscription with get_subscription_purchase first.",
        object(vec![
            ("token", token_arg()),
            ("refund", string_enum(&["full", "prorated"]).describe("'full' refunds the whole latest charge, 'prorated' refunds the time remaining in the current period")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        revoke_subscription_purchase,
    );

    r.tool(
        "defer_subscription_purchase",
        "Push back a user's next subscription renewal, giving them free extra time: the user keeps access and is not charged during the deferral. Pass validate_only to preview the new expiry times without changing anything. Returns itemExpiryTimeDetails with the new expiry per subscription item.",
        object(vec![
            ("token", token_arg()),
            ("defer_duration", string().describe("How long to defer the renewal, as a duration in seconds with an 's' suffix, e.g. '604800s' for 7 days")),
            ("etag", string().describe("etag of the subscription's current state, from get_subscription_purchase. The call fails if the subscription changed since.")),
            ("validate_only", boolean().optional().describe("Dry run: return the resulting expiry times without deferring the subscription")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        defer_subscription_purchase,
    );

    r.tool(
        "schedule_subscription_plan_transition",
        "Schedule a plan transition for a subscription: the subscriber moves to a new plan at the first renewal on or after earliest_transition_effective_time. A 'definite' transition cannot be cancelled afterwards, a 'tentative' one can be (cancel_subscription_plan_transition). Read the current state and etag with get_subscription_purchase first. Returns planTransitionDetails of the subscription item with the target productId, basePlanId, offerId and the transitionInfo (transitionState, expectedTransitionTime).",
        object(vec![
            ("token", token_arg()),
            ("product_id", string().describe("Subscription product (e.g. 'premium_plan') whose plan transition is scheduled")),
            ("mode", string_enum(&["definite", "tentative"]).describe("'definite' makes the transition final, 'tentative' lets it be cancelled later")),
            ("earliest_transition_effective_time", string().describe("Earliest time the transition may take effect, RFC 3339, e.g. '2026-12-31T00:00:00Z'. It happens at the first renewal on or after this time.")),
            ("etag", string().optional().describe("etag from get_subscription_purchase. The call fails if the subscription changed since.")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        schedule_subscription_plan_transition,
    );

    r.tool(
        "cancel_subscription_plan_transition",
        "Cancel a scheduled plan transition of a subscription so the subscriber stays on the current plan. Only tentative transitions can be cancelled. Check transitionInfo with get_subscription_purchase first.",
        object(vec![
            ("token", token_arg()),
            ("product_id", string().describe("Subscription product (e.g. 'premium_plan') whose in-process plan transition is cancelled")),
            ("etag", string().optional().describe("etag from get_subscription_purchase. The call fails if the subscription changed since.")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        cancel_subscription_plan_transition,
    );

    r.tool(
        "set_subscription_offer_targeting",
        "Activate or deactivate the targeting of a discounted offer for one subscriber, identified by purchase token. 'activate' makes the offer available to this subscriber and 'deactivate' withdraws it again. Returns an empty response from Google, reported as done.",
        object(vec![
            ("token", token_arg()),
            ("offer_id", string().describe("ID of the discounted offer to target, from list_subscription_offers")),
            ("action", string_enum(&["activate", "deactivate"]).describe("'activate' targets the subscriber with the offer, 'deactivate' stops targeting them")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        set_subscription_offer_targeting,
    );

    r.tool(
        "review_order_refund",
        "Answer a pending refund review (chargeback) of an order: tell Google Play whether to grant the refund and how much of the purchase the customer consumed. Use the pending_refund_token from the pending refund review notification. The answer feeds Google's refund decision and cannot be changed afterwards. Look the order up with get_orders first. Returns an empty response from Google, reported as done.",
        object(vec![
            ("order_id", string().describe("Order ID under review, e.g. 'GPA.3345-1234-5678-90123'. Check it with get_orders.")),
            ("pending_refund_token", string().describe("The pending refund token from the pending refund review notification")),
            ("refund_preference", string_enum(&["DECLINE", "APPROVE", "NEUTRAL"]).describe("Your preference on whether Google Play should grant the refund")),
            ("sample_content_provided", boolean().describe("Whether you provided a free sample, trial or information about the functionality before the purchase")),
            ("consumption_percentage_milliunits", int().min(0).max(100000).optional().describe("Share of the in-app purchase the customer consumed, in milliunits: 45200 is 45.2%. Can be omitted for paid apps.")),
            ("consumption_usage_events", array(record()).max(1000).optional().describe("Events where the user consumed or used the item, each like {consumptionTime:'2026-12-01T10:00:00Z', ipAddress, obfuscatedAccountId, obfuscatedProfileId, consumptionItemDescription, location}. At most 1000.")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        review_order_refund,
    );
}

async fn get_orders(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let query = {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        for id in a.strings("order_ids").unwrap_or_default() {
            serializer.append_pair("orderIds", &id);
        }
        serializer.finish()
    };
    c.client
        .get(
            &format!("/applications/{}/orders:batchGet?{query}", enc(&pkg)),
            Query::new(),
        )
        .await
}

async fn get_product_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!(
                "{}/productsv2/tokens/{}",
                purchases_base(&pkg),
                enc(a.req("token"))
            ),
            Query::new(),
        )
        .await
}

async fn get_subscription_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(&subscription_v2_path(&pkg, a.req("token")), Query::new())
        .await
}

async fn list_voided_purchases(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!("{}/voidedpurchases", purchases_base(&pkg)),
            Query::new()
                .add("startTime", a.get("start_time"))
                .add("endTime", a.get("end_time"))
                .add(
                    "type",
                    a.bool("include_subscriptions")
                        .unwrap_or(false)
                        .then_some(1i64),
                )
                .add(
                    "includeQuantityBasedPartialRefund",
                    a.get("include_quantity_based_partial_refund"),
                )
                .add("maxResults", a.get("max_results"))
                .add("token", a.get("token")),
        )
        .await
}

async fn refund_order(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "/applications/{}/orders/{}:refund",
                enc(&pkg),
                enc(a.req("order_id"))
            ),
            None,
            Query::new().add("revoke", a.get("revoke")),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "refundedOrder": a.req("order_id"),
        "revoked": a.bool("revoke").unwrap_or(false),
    }))
}

fn acknowledge_body(a: &Args) -> Value {
    match a.get("developer_payload") {
        Some(p) => json!({"developerPayload": p}),
        None => json!({}),
    }
}

async fn acknowledge_product_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "{}/products/{}/tokens/{}:acknowledge",
                purchases_base(&pkg),
                enc(a.req("product_id")),
                enc(a.req("token"))
            ),
            Some(&acknowledge_body(&a)),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "productId": a.req("product_id"), "acknowledged": true}))
}

async fn consume_product_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "{}/products/{}/tokens/{}:consume",
                purchases_base(&pkg),
                enc(a.req("product_id")),
                enc(a.req("token"))
            ),
            None,
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "productId": a.req("product_id"), "consumed": true}))
}

async fn acknowledge_subscription_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!(
                "{}/subscriptions/{}/tokens/{}:acknowledge",
                purchases_base(&pkg),
                enc(a.req("subscription_id")),
                enc(a.req("token"))
            ),
            Some(&acknowledge_body(&a)),
            Query::new(),
        )
        .await?;
    Ok(
        json!({"packageName": pkg, "subscriptionId": a.req("subscription_id"), "acknowledged": true}),
    )
}

async fn cancel_subscription_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let res = c
        .client
        .post(
            &format!("{}:cancel", subscription_v2_path(&pkg, a.req("token"))),
            Some(&json!({"cancellationContext": {"cancellationType": a.req("cancellation_type")}})),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "cancelled": true, "response": res}))
}

async fn revoke_subscription_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let refund = a.req("refund");
    let context = if refund == "full" {
        json!({"fullRefund": {}})
    } else {
        json!({"proratedRefund": {}})
    };
    let res = c
        .client
        .post(
            &format!("{}:revoke", subscription_v2_path(&pkg, a.req("token"))),
            Some(&json!({"revocationContext": context})),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "revoked": true, "refund": refund, "response": res}))
}

async fn defer_subscription_purchase(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut context = json!({
        "deferDuration": a.req("defer_duration"),
        "etag": a.req("etag"),
    });
    if let Some(v) = a.get("validate_only") {
        context["validateOnly"] = v.clone();
    }
    c.client
        .post(
            &format!("{}:defer", subscription_v2_path(&pkg, a.req("token"))),
            Some(&json!({"deferralContext": context})),
            Query::new(),
        )
        .await
}

async fn schedule_subscription_plan_transition(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut body = json!({
        "productId": a.req("product_id"),
        "earliestTransitionEffectiveTime": a.req("earliest_transition_effective_time"),
    });
    let key = if a.req("mode") == "definite" {
        "definiteTransition"
    } else {
        "tentativeTransition"
    };
    body[key] = json!({});
    if let Some(v) = a.get("etag") {
        body["etag"] = v.clone();
    }
    c.client
        .post(
            &format!(
                "{}:schedulePlanTransition",
                subscription_v2_path(&pkg, a.req("token"))
            ),
            Some(&body),
            Query::new(),
        )
        .await
}

async fn cancel_subscription_plan_transition(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut body = json!({"productId": a.req("product_id")});
    if let Some(v) = a.get("etag") {
        body["etag"] = v.clone();
    }
    c.client
        .post(
            &format!(
                "{}:cancelPlanTransition",
                subscription_v2_path(&pkg, a.req("token"))
            ),
            Some(&body),
            Query::new(),
        )
        .await?;
    Ok(
        json!({"packageName": pkg, "productId": a.req("product_id"), "planTransitionCancelled": true}),
    )
}

async fn set_subscription_offer_targeting(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let activate = a.req("action") == "activate";
    c.client
        .post(
            &format!(
                "{}:{}",
                subscription_v2_path(&pkg, a.req("token")),
                if activate {
                    "activateOfferTargeting"
                } else {
                    "deactivateOfferTargeting"
                }
            ),
            Some(&json!({"offerId": a.req("offer_id")})),
            Query::new(),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "offerId": a.req("offer_id"),
        "targeting": if activate { "activated" } else { "deactivated" },
    }))
}

async fn review_order_refund(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut body = json!({
        "pendingRefundToken": a.req("pending_refund_token"),
        "refundPreference": a.req("refund_preference"),
        "sampleContentProvided": a.bool("sample_content_provided").unwrap_or(false),
    });
    if let Some(v) = a.get("consumption_percentage_milliunits") {
        body["consumptionPercentageMilliunits"] = v.clone();
    }
    if let Some(v) = a.get("consumption_usage_events") {
        body["consumptionUsageEvents"] = v.clone();
    }
    c.client
        .post(
            &format!(
                "/applications/{}/orders/{}:reviewrefund",
                enc(&pkg),
                enc(a.req("order_id"))
            ),
            Some(&body),
            Query::new(),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "orderId": a.req("order_id"),
        "refundPreference": a.req("refund_preference"),
        "reviewed": true,
    }))
}
