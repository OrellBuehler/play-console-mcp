use crate::prelude::*;

fn product_id_arg() -> S {
    string().describe("Subscription product ID, e.g. 'premium'. Get IDs from list_subscriptions.")
}

fn base_plan_id_arg() -> S {
    string().describe(
        "Base plan ID within the subscription, e.g. 'monthly'. Get IDs from get_subscription.",
    )
}

fn offer_id_arg() -> S {
    string().describe("Offer ID within the base plan. Get IDs from list_subscription_offers.")
}

fn state_arg(what: &str) -> S {
    string_enum(&["activate", "deactivate"]).describe(format!(
        "'activate' makes the {what} available to new subscribers, 'deactivate' hides it from new subscribers while existing subscribers keep their subscription"
    ))
}

fn subscriptions_base(pkg: &str) -> String {
    format!("/applications/{}/subscriptions", enc(pkg))
}

fn base_plan_path(pkg: &str, product_id: &str, base_plan_id: &str) -> String {
    format!(
        "{}/{}/basePlans/{}",
        subscriptions_base(pkg),
        enc(product_id),
        enc(base_plan_id)
    )
}

fn offer_path(pkg: &str, product_id: &str, base_plan_id: &str, offer_id: &str) -> String {
    format!(
        "{}/offers/{}",
        base_plan_path(pkg, product_id, base_plan_id),
        enc(offer_id)
    )
}

fn with_ids(resource: Option<&Value>, ids: Vec<(&str, Value)>) -> Value {
    let mut map = match resource {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    for (k, v) in ids {
        map.insert(k.to_string(), v);
    }
    Value::Object(map)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_subscriptions",
        "List the subscription products of an app. Each has productId, listings (localized title, description, benefits), taxAndComplianceSettings and basePlans \u{2014} each base plan with basePlanId, state (DRAFT, ACTIVE, INACTIVE), its billing period (autoRenewingBasePlanType, prepaidBasePlanType or installmentsBasePlanType) and regionalConfigs with the price per region. Returns nextPageToken when there are more. Offers (free trials, intro prices) are separate: use list_subscription_offers. For one-time purchases use list_one_time_products.",
        object(merge(page_shape(), vec![("package_name", package_arg())])),
        Ann::ReadOnly,
        list_subscriptions,
    );

    r.tool(
        "get_subscription",
        "Get one subscription product by its productId, with listings, taxAndComplianceSettings and every base plan (basePlanId, state, billing period, regionalConfigs with prices, otherRegionsConfig, offerTags). Read this before update_subscription: the update overwrites whole top-level fields, so start from the current value.",
        object(vec![
            ("product_id", product_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_subscription,
    );

    r.tool(
        "list_subscription_offers",
        "List subscription offers (free trials, introductory prices, upgrade and win-back offers). Each has offerId, basePlanId, productId, state (DRAFT, ACTIVE, INACTIVE), phases (duration, recurrenceCount and regional prices per phase), targeting, regionalConfigs and offerTags. Omit product_id to list the offers of every subscription in the app, or omit only base_plan_id for every base plan of one subscription. Returns nextPageToken when there are more.",
        object(merge(
            vec![
                ("product_id", product_id_arg().optional()),
                ("base_plan_id", base_plan_id_arg().optional()),
            ],
            merge(page_shape(), vec![("package_name", package_arg())]),
        )),
        Ann::ReadOnly,
        list_subscription_offers,
    );

    r.tool(
        "get_subscription_offer",
        "Get one subscription offer with its phases, targeting, regionalConfigs, offerTags and state. Read this before update_subscription_offer. Get the IDs from list_subscription_offers.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("offer_id", offer_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_subscription_offer,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "create_subscription",
        "Create a new subscription product. Its base plans start in DRAFT and are not purchasable until set_base_plan_state activates them. The product ID is permanent: a subscription that ever had an active base plan cannot be deleted and its ID cannot be reused. Catalog changes take effect immediately, without the edits workflow, so there is no validate_only dry run. Returns the created subscription.",
        object(vec![
            ("product_id", string().describe("ID for the new subscription: lowercase letters, digits, underscores and dots, starting with a letter or digit, e.g. 'premium'")),
            ("subscription", resource_arg("The Subscription resource in Google's format. listings is required and needs an entry for the app's default language: [{languageCode:'en-US',title:'Premium',benefits:['No ads'],description:'...'}]. basePlans is a list of {basePlanId, autoRenewingBasePlanType:{billingPeriodDuration:'P1M'} (or prepaidBasePlanType / installmentsBasePlanType), regionalConfigs:[{regionCode:'US',newSubscriberAvailability:true,price:{currencyCode:'USD',units:'4',nanos:990000000}}], otherRegionsConfig}. Get regional prices from convert_region_prices. packageName and productId are filled in for you.")),
            ("regions_version", regions_version_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Additive,
        create_subscription,
    );

    r.tool(
        "update_subscription",
        "Update a subscription product: its listings, tax settings or base plans (including regional prices and adding a new base plan). Only the top-level fields named in update_mask are changed, and each named field is replaced as a whole \u{2014} to change one base plan's price, read the subscription with get_subscription, edit basePlans and send the full basePlans list back. Changing a base plan's price applies to new subscribers; existing subscribers stay on their old price until migrate_base_plan_prices moves them. Takes effect immediately, there is no validate_only dry run. Returns the updated subscription.",
        object(vec![
            ("product_id", product_id_arg()),
            ("subscription", resource_arg("The Subscription fields to write, in the same format get_subscription returns them, e.g. {listings:[...]} or {basePlans:[...]}. packageName and productId are filled in for you.")),
            ("update_mask", update_mask_arg()),
            ("regions_version", regions_version_arg()),
            ("allow_missing", boolean().optional().describe("Create the subscription if no product with this ID exists yet")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        update_subscription,
    );

    r.tool(
        "set_base_plan_state",
        "Activate or deactivate a base plan of a subscription. Activating makes it purchasable in the app right away; a base plan that was ever active can no longer be deleted, only deactivated. Check the prices with get_subscription before activating. Returns the updated subscription.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("state", state_arg("base plan")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        set_base_plan_state,
    );

    r.tool(
        "create_subscription_offer",
        "Create an offer on an auto-renewing base plan: a free trial, an introductory price or an upgrade / win-back offer. The offer starts in DRAFT and is not shown to users until set_subscription_offer_state activates it. Takes effect immediately, there is no validate_only dry run. Returns the created offer.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("offer_id", string().describe("ID for the new offer, unique within the base plan: lowercase letters, digits and hyphens, e.g. 'free-trial-7d'")),
            ("offer", resource_arg("The SubscriptionOffer resource in Google's format. phases is required, one or two entries in order: [{duration:'P7D',recurrenceCount:1,regionalConfigs:[{regionCode:'US',free:{}}]}] for a free trial, or price:{currencyCode,units,nanos} / relativeDiscount / absoluteDiscount instead of free for an intro price. regionalConfigs is required: [{regionCode:'US',newSubscriberAvailability:true}]. targeting sets eligibility, e.g. {acquisitionRule:{scope:{anySubscriptionInApp:{}}}}. Each phase needs one regionalConfigs entry per region the offer is available in. The IDs and packageName are filled in for you.")),
            ("regions_version", regions_version_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Additive,
        create_subscription_offer,
    );

    r.tool(
        "update_subscription_offer",
        "Update a subscription offer's phases, targeting, regional availability or tags. Only the top-level fields named in update_mask are changed, and each is replaced as a whole \u{2014} read the offer with get_subscription_offer first and send the full edited field back. Changes apply to new subscribers; users already in the offer keep its old terms. Takes effect immediately, there is no validate_only dry run. Returns the updated offer.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("offer_id", offer_id_arg()),
            ("offer", resource_arg("The SubscriptionOffer fields to write, in the same format get_subscription_offer returns them, e.g. {phases:[...]}. The IDs and packageName are filled in for you.")),
            ("update_mask", update_mask_arg()),
            ("regions_version", regions_version_arg()),
            ("allow_missing", boolean().optional().describe("Create the offer if no offer with this ID exists yet")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        update_subscription_offer,
    );

    r.tool(
        "set_subscription_offer_state",
        "Activate or deactivate a subscription offer. An active offer is only shown while its base plan is active too. An offer that was ever active can no longer be deleted, only deactivated. Returns the updated offer.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("offer_id", offer_id_arg()),
            ("state", state_arg("offer")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        set_subscription_offer_state,
    );

    if !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "migrate_base_plan_prices",
        "Move existing subscribers of a base plan from their old (legacy) price to the base plan's current price, per region. Google Play emails every affected subscriber and, for an opt-in increase, cancels those who do not accept \u{2014} this cannot be undone. Set the new price with update_subscription first; only subscribers who joined before oldestAllowedPriceVersionTime are moved. Returns an empty object on success.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            (
                "regional_price_migrations",
                array(object(vec![
                    ("regionCode", string().describe("ISO 3166-1 alpha-2 region code, e.g. 'US'")),
                    ("oldestAllowedPriceVersionTime", string().describe("RFC 3339 timestamp, e.g. '2026-01-01T00:00:00Z'. Subscribers on price cohorts older than this are migrated to the current price; newer cohorts are left alone.")),
                    ("priceIncreaseType", string_enum(&["PRICE_INCREASE_TYPE_OPT_IN", "PRICE_INCREASE_TYPE_OPT_OUT"]).optional().describe("For a price increase: OPT_IN (default) cancels subscribers who do not accept, OPT_OUT applies it unless they cancel (only allowed in some regions and within Google's limits)")),
                ]))
                .min(1)
                .describe("One entry per region whose legacy subscribers should be migrated"),
            ),
            ("regions_version", regions_version_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        migrate_base_plan_prices,
    );

    r.tool(
        "delete_subscription",
        "Delete a subscription product. Google only allows this while the subscription has never had an active base plan; after that it can only be taken off sale with set_base_plan_state. Irreversible.",
        object(vec![
            ("product_id", product_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_subscription,
    );

    r.tool(
        "delete_base_plan",
        "Delete a base plan from a subscription. Only DRAFT base plans can be deleted; one that was ever active can only be deactivated with set_base_plan_state. Irreversible.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_base_plan,
    );

    r.tool(
        "delete_subscription_offer",
        "Delete a subscription offer. Only DRAFT offers can be deleted; one that was ever active can only be deactivated with set_subscription_offer_state. Irreversible.",
        object(vec![
            ("product_id", product_id_arg()),
            ("base_plan_id", base_plan_id_arg()),
            ("offer_id", offer_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_subscription_offer,
    );
}

async fn list_subscriptions(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &subscriptions_base(&pkg),
            Query::new()
                .add("pageSize", a.get("page_size"))
                .add("pageToken", a.get("page_token")),
        )
        .await
}

async fn get_subscription(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!("{}/{}", subscriptions_base(&pkg), enc(a.req("product_id"))),
            Query::new(),
        )
        .await
}

async fn list_subscription_offers(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    if !a.has("product_id") && a.has("base_plan_id") {
        return Err(Error::new("base_plan_id needs product_id to be set."));
    }
    c.client
        .get(
            &format!(
                "{}/offers",
                base_plan_path(
                    &pkg,
                    a.str("product_id").unwrap_or("-"),
                    a.str("base_plan_id").unwrap_or("-")
                )
            ),
            Query::new()
                .add("pageSize", a.get("page_size"))
                .add("pageToken", a.get("page_token")),
        )
        .await
}

async fn get_subscription_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &offer_path(
                &pkg,
                a.req("product_id"),
                a.req("base_plan_id"),
                a.req("offer_id"),
            ),
            Query::new(),
        )
        .await
}

async fn create_subscription(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    c.client
        .post(
            &subscriptions_base(&pkg),
            Some(&with_ids(
                a.get("subscription"),
                vec![
                    ("packageName", json!(pkg)),
                    ("productId", json!(product_id)),
                ],
            )),
            Query::new()
                .add("productId", product_id)
                .add("regionsVersion.version", a.get("regions_version")),
        )
        .await
}

async fn update_subscription(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    c.client
        .patch(
            &format!("{}/{}", subscriptions_base(&pkg), enc(product_id)),
            &with_ids(
                a.get("subscription"),
                vec![
                    ("packageName", json!(pkg)),
                    ("productId", json!(product_id)),
                ],
            ),
            Query::new()
                .add("updateMask", a.get("update_mask"))
                .add("regionsVersion.version", a.get("regions_version"))
                .add("allowMissing", a.get("allow_missing")),
        )
        .await
}

async fn set_base_plan_state(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    c.client
        .post(
            &format!(
                "{}:{}",
                base_plan_path(&pkg, product_id, base_plan_id),
                a.req("state")
            ),
            Some(&json!({
                "packageName": pkg,
                "productId": product_id,
                "basePlanId": base_plan_id,
            })),
            Query::new(),
        )
        .await
}

async fn create_subscription_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    let offer_id = a.req("offer_id");
    c.client
        .post(
            &format!("{}/offers", base_plan_path(&pkg, product_id, base_plan_id)),
            Some(&with_ids(
                a.get("offer"),
                vec![
                    ("packageName", json!(pkg)),
                    ("productId", json!(product_id)),
                    ("basePlanId", json!(base_plan_id)),
                    ("offerId", json!(offer_id)),
                ],
            )),
            Query::new()
                .add("offerId", offer_id)
                .add("regionsVersion.version", a.get("regions_version")),
        )
        .await
}

async fn update_subscription_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    let offer_id = a.req("offer_id");
    c.client
        .patch(
            &offer_path(&pkg, product_id, base_plan_id, offer_id),
            &with_ids(
                a.get("offer"),
                vec![
                    ("packageName", json!(pkg)),
                    ("productId", json!(product_id)),
                    ("basePlanId", json!(base_plan_id)),
                    ("offerId", json!(offer_id)),
                ],
            ),
            Query::new()
                .add("updateMask", a.get("update_mask"))
                .add("regionsVersion.version", a.get("regions_version"))
                .add("allowMissing", a.get("allow_missing")),
        )
        .await
}

async fn set_subscription_offer_state(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    let offer_id = a.req("offer_id");
    c.client
        .post(
            &format!(
                "{}:{}",
                offer_path(&pkg, product_id, base_plan_id, offer_id),
                a.req("state")
            ),
            Some(&json!({
                "packageName": pkg,
                "productId": product_id,
                "basePlanId": base_plan_id,
                "offerId": offer_id,
            })),
            Query::new(),
        )
        .await
}

async fn migrate_base_plan_prices(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    c.client
        .post(
            &format!(
                "{}:migratePrices",
                base_plan_path(&pkg, product_id, base_plan_id)
            ),
            Some(&json!({
                "packageName": pkg,
                "productId": product_id,
                "basePlanId": base_plan_id,
                "regionalPriceMigrations": a.get("regional_price_migrations"),
                "regionsVersion": {"version": a.get("regions_version")},
            })),
            Query::new(),
        )
        .await
}

async fn delete_subscription(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    c.client
        .del(
            &format!("{}/{}", subscriptions_base(&pkg), enc(product_id)),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "deletedSubscription": product_id}))
}

async fn delete_base_plan(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    c.client
        .del(
            &base_plan_path(&pkg, product_id, base_plan_id),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "productId": product_id, "deletedBasePlan": base_plan_id}))
}

async fn delete_subscription_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let base_plan_id = a.req("base_plan_id");
    let offer_id = a.req("offer_id");
    c.client
        .del(
            &offer_path(&pkg, product_id, base_plan_id, offer_id),
            Query::new(),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "productId": product_id,
        "basePlanId": base_plan_id,
        "deletedOffer": offer_id,
    }))
}
