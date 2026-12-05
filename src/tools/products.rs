use crate::prelude::*;

fn product_id_arg() -> S {
    string().describe("One-time product ID, e.g. 'coins_100'. Get IDs from list_one_time_products.")
}

fn purchase_option_id_arg() -> S {
    string().describe(
        "Purchase option ID within the product, e.g. 'buy'. Get IDs from get_one_time_product.",
    )
}

fn offer_id_arg() -> S {
    string()
        .describe("Offer ID within the purchase option. Get IDs from list_one_time_product_offers.")
}

fn products_base(pkg: &str) -> String {
    format!("/applications/{}/oneTimeProducts", enc(pkg))
}

fn offers_base(pkg: &str, product_id: &str, purchase_option_id: &str) -> String {
    format!(
        "{}/{}/purchaseOptions/{}/offers",
        products_base(pkg),
        enc(product_id),
        enc(purchase_option_id)
    )
}

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn to_money(amount: &str, currency_code: &str) -> Result<Value> {
    let invalid = || {
        Error::new(format!(
            "Invalid amount '{amount}'. Use a plain decimal such as '4.99'."
        ))
    };
    let trimmed = amount.trim_matches(is_js_space);
    let (units, fraction) = match trimmed.split_once('.') {
        Some((units, fraction)) => (units, fraction),
        None => (trimmed, ""),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let fraction_ok = trimmed
        .contains('.')
        .then(|| (1..=9).contains(&fraction.len()));
    if units.is_empty() || !digits(units) || !digits(fraction) || fraction_ok == Some(false) {
        return Err(invalid());
    }
    let nanos: i64 = format!("{fraction:0<9}").parse().unwrap_or(0);
    Ok(json!({
        "currencyCode": currency_code.to_uppercase(),
        "units": units,
        "nanos": nanos,
    }))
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

fn first_of(res: Value, key: &str) -> Result<Value> {
    if res.is_null() {
        return Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{key}')"),
        ));
    }
    match res
        .get(key)
        .and_then(Value::as_array)
        .and_then(|a| a.first())
    {
        Some(first) if !first.is_null() => Ok(first.clone()),
        _ => Ok(res),
    }
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_one_time_products",
        "List the one-time products (in-app purchases bought once, as opposed to subscriptions) of an app. Each has productId, listings (localized title and description), taxAndComplianceSettings, offerTags and purchaseOptions \u{2014} each purchase option with purchaseOptionId, state (DRAFT, ACTIVE, INACTIVE, INACTIVE_PUBLISHED), buyOption or rentOption, and regionalPricingAndAvailabilityConfigs with the price per region. Products created as legacy 'managed products' appear here too. Returns nextPageToken when there are more. For subscriptions use list_subscriptions.",
        object(merge(page_shape(), vec![("package_name", package_arg())])),
        Ann::ReadOnly,
        list_one_time_products,
    );

    r.tool(
        "get_one_time_product",
        "Get one one-time product by its productId, with listings, taxAndComplianceSettings, offerTags, regionsVersion and every purchase option (purchaseOptionId, state, buyOption or rentOption, regional prices, newRegionsConfig). Read this before update_one_time_product: the update overwrites whole top-level fields, so start from the current value.",
        object(vec![
            ("product_id", product_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        get_one_time_product,
    );

    r.tool(
        "list_one_time_product_offers",
        "List the offers on one-time products: discounted offers, pre-orders and game rewards. Each has offerId, purchaseOptionId, productId, state (DRAFT, ACTIVE, INACTIVE, CANCELLED), its type (discountedOffer, preOrderOffer or gameRewardOffer), regionalPricingAndAvailabilityConfigs and offerTags. Omit product_id to list the offers of every product in the app, or omit only purchase_option_id for every purchase option of one product. Returns nextPageToken when there are more.",
        object(merge(
            vec![
                ("product_id", product_id_arg().optional()),
                ("purchase_option_id", purchase_option_id_arg().optional()),
            ],
            merge(page_shape(), vec![("package_name", package_arg())]),
        )),
        Ann::ReadOnly,
        list_one_time_product_offers,
    );

    r.tool(
        "convert_region_prices",
        "Convert one tax-exclusive price into local prices for every region Google Play sells in, using today's exchange rates and each country's pricing patterns (e.g. .99 endings). Calculates only, nothing is saved. Returns convertedRegionPrices (a map of region code to {price, taxAmount}), convertedOtherRegionsPrice (USD and EUR prices for regions without local currency support) and regionVersion.version, which is the regions_version that create_subscription, update_subscription, update_one_time_product and the offer tools require. Use the prices as the regional configs of those tools.",
        object(vec![
            ("amount", string().describe("Price before tax as a plain decimal, e.g. '4.99' (up to 9 decimal places)")),
            ("currency_code", string().length(3).describe("ISO 4217 currency of amount, e.g. 'USD'")),
            ("product_tax_category_code", string().optional().describe("Product tax category code, when the product has one, so the right tax rates go into the calculation")),
            ("package_name", package_arg()),
        ]),
        Ann::ReadOnly,
        convert_region_prices,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "update_one_time_product",
        "Create or update a one-time product: its listings, tax settings, tags or purchase options (including regional prices). Only the top-level fields named in update_mask are changed, and each named field is replaced as a whole \u{2014} to change a price, read the product with get_one_time_product, edit purchaseOptions and send the full purchaseOptions list back. Pass allow_missing to create a new product; its purchase options start in DRAFT and are not purchasable until set_purchase_option_state activates them. Price changes on an active purchase option reach buyers right away: catalog changes skip the edits workflow, so there is no validate_only dry run. Returns the saved product.",
        object(vec![
            ("product_id", string().describe("One-time product ID, e.g. 'coins_100'. For a new product: lowercase letters, digits, underscores and dots, starting with a letter or digit. Get existing IDs from list_one_time_products.")),
            ("product", resource_arg("The OneTimeProduct fields to write, in the format get_one_time_product returns them. A new product needs listings: [{languageCode:'en-US',title:'100 coins',description:'...'}] and purchaseOptions: [{purchaseOptionId:'buy',buyOption:{legacyCompatible:true},regionalPricingAndAvailabilityConfigs:[{regionCode:'US',availability:'AVAILABLE',price:{currencyCode:'USD',units:'0',nanos:990000000}}],newRegionsConfig}]. Get regional prices from convert_region_prices. packageName and productId are filled in for you.")),
            ("update_mask", update_mask_arg()),
            ("regions_version", regions_version_arg()),
            ("allow_missing", boolean().optional().describe("Create the product if no product with this ID exists yet")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        update_one_time_product,
    );

    r.tool(
        "set_purchase_option_state",
        "Activate or deactivate a purchase option of a one-time product. Activating makes the product purchasable in the app right away at the prices set on the purchase option \u{2014} check them with get_one_time_product first. Deactivating takes it off sale; users keep what they already bought. Returns the updated product.",
        object(vec![
            ("product_id", product_id_arg()),
            ("purchase_option_id", purchase_option_id_arg()),
            ("state", string_enum(&["activate", "deactivate"]).describe("'activate' puts the purchase option on sale, 'deactivate' takes it off sale")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        set_purchase_option_state,
    );

    r.tool(
        "update_one_time_product_offer",
        "Create or update an offer on a purchase option of a one-time product: a discounted offer, a pre-order or a game reward. Only the top-level fields named in update_mask are changed, each replaced as a whole. Pass allow_missing to create a new offer; it starts in DRAFT until set_one_time_product_offer_state activates it. Takes effect immediately, there is no validate_only dry run. Returns the saved offer.",
        object(vec![
            ("product_id", product_id_arg()),
            ("purchase_option_id", purchase_option_id_arg()),
            ("offer_id", string().describe("Offer ID, unique within the purchase option. For a new offer: lowercase letters, digits and hyphens, starting with a letter or digit. Get existing IDs from list_one_time_product_offers.")),
            ("offer", resource_arg("The OneTimeProductOffer fields to write, in the format list_one_time_product_offers returns them. Exactly one offer type: discountedOffer:{startTime,endTime,redemptionLimit}, preOrderOffer or gameRewardOffer. regionalPricingAndAvailabilityConfigs has one entry per region: {regionCode:'US',availability:'AVAILABLE'} plus relativeDiscount (0.2 = 20% off), absoluteDiscount:{currencyCode,units,nanos} or noOverride:{}. The IDs and packageName are filled in for you.")),
            ("update_mask", update_mask_arg()),
            ("regions_version", regions_version_arg()),
            ("allow_missing", boolean().optional().describe("Create the offer if no offer with this ID exists yet")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        update_one_time_product_offer,
    );

    r.tool(
        "set_one_time_product_offer_state",
        "Activate, deactivate or cancel an offer on a one-time product. 'activate' makes it available to eligible users. 'deactivate' ends a discounted or game reward offer. 'cancel' ends a pre-order offer and cancels every pending pre-order placed through it, which cannot be undone. Returns the updated offer.",
        object(vec![
            ("product_id", product_id_arg()),
            ("purchase_option_id", purchase_option_id_arg()),
            ("offer_id", offer_id_arg()),
            ("state", string_enum(&["activate", "deactivate", "cancel"]).describe("'activate', 'deactivate' (discounted and game reward offers) or 'cancel' (pre-order offers, also cancels pending orders)")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        set_one_time_product_offer_state,
    );

    if !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "delete_one_time_product",
        "Delete a one-time product with all its purchase options and offers. It can no longer be bought, and the app must stop offering it. Irreversible \u{2014} prefer set_purchase_option_state to take a product off sale.",
        object(vec![
            ("product_id", product_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_one_time_product,
    );

    r.tool(
        "delete_purchase_option",
        "Delete a purchase option from a one-time product. Fails when the purchase option still has offers unless force is set, which deletes those offers too. Irreversible.",
        object(vec![
            ("product_id", product_id_arg()),
            ("purchase_option_id", purchase_option_id_arg()),
            ("force", boolean().optional().describe("Also delete every offer under the purchase option instead of failing")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_purchase_option,
    );

    r.tool(
        "delete_one_time_product_offer",
        "Delete an offer from a purchase option of a one-time product. Irreversible \u{2014} use set_one_time_product_offer_state to end an offer while keeping its record.",
        object(vec![
            ("product_id", product_id_arg()),
            ("purchase_option_id", purchase_option_id_arg()),
            ("offer_id", offer_id_arg()),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        delete_one_time_product_offer,
    );
}

async fn list_one_time_products(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &products_base(&pkg),
            Query::new()
                .add("pageSize", a.get("page_size"))
                .add("pageToken", a.get("page_token")),
        )
        .await
}

async fn get_one_time_product(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &format!("{}/{}", products_base(&pkg), enc(a.req("product_id"))),
            Query::new(),
        )
        .await
}

async fn list_one_time_product_offers(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    if !a.has("product_id") && a.has("purchase_option_id") {
        return Err(Error::new("purchase_option_id needs product_id to be set."));
    }
    c.client
        .get(
            &offers_base(
                &pkg,
                a.str("product_id").unwrap_or("-"),
                a.str("purchase_option_id").unwrap_or("-"),
            ),
            Query::new()
                .add("pageSize", a.get("page_size"))
                .add("pageToken", a.get("page_token")),
        )
        .await
}

async fn convert_region_prices(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut body = Map::new();
    body.insert(
        "price".into(),
        to_money(a.req("amount"), a.req("currency_code"))?,
    );
    if let Some(code) = a.get("product_tax_category_code") {
        body.insert("productTaxCategoryCode".into(), code.clone());
    }
    c.client
        .post(
            &format!("/applications/{}/pricing:convertRegionPrices", enc(&pkg)),
            Some(&Value::Object(body)),
            Query::new(),
        )
        .await
}

async fn update_one_time_product(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    c.client
        .patch(
            &format!(
                "/applications/{}/onetimeproducts/{}",
                enc(&pkg),
                enc(product_id)
            ),
            &with_ids(
                a.get("product"),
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

async fn set_purchase_option_state(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let request = json!({
        "packageName": pkg,
        "productId": product_id,
        "purchaseOptionId": a.req("purchase_option_id"),
    });
    let key = if a.req("state") == "activate" {
        "activatePurchaseOptionRequest"
    } else {
        "deactivatePurchaseOptionRequest"
    };
    let res = c
        .client
        .post(
            &format!(
                "{}/{}/purchaseOptions:batchUpdateStates",
                products_base(&pkg),
                enc(product_id)
            ),
            Some(&json!({"requests": [{key: request}]})),
            Query::new(),
        )
        .await?;
    first_of(res, "oneTimeProducts")
}

async fn update_one_time_product_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let purchase_option_id = a.req("purchase_option_id");
    let mut request = Map::new();
    request.insert(
        "oneTimeProductOffer".into(),
        with_ids(
            a.get("offer"),
            vec![
                ("packageName", json!(pkg)),
                ("productId", json!(product_id)),
                ("purchaseOptionId", json!(purchase_option_id)),
                ("offerId", json!(a.req("offer_id"))),
            ],
        ),
    );
    request.insert("updateMask".into(), json!(a.req("update_mask")));
    request.insert(
        "regionsVersion".into(),
        json!({"version": a.req("regions_version")}),
    );
    if let Some(allow_missing) = a.get("allow_missing") {
        request.insert("allowMissing".into(), allow_missing.clone());
    }
    let res = c
        .client
        .post(
            &format!(
                "{}:batchUpdate",
                offers_base(&pkg, product_id, purchase_option_id)
            ),
            Some(&json!({"requests": [Value::Object(request)]})),
            Query::new(),
        )
        .await?;
    first_of(res, "oneTimeProductOffers")
}

async fn set_one_time_product_offer_state(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let purchase_option_id = a.req("purchase_option_id");
    let offer_id = a.req("offer_id");
    c.client
        .post(
            &format!(
                "{}/{}:{}",
                offers_base(&pkg, product_id, purchase_option_id),
                enc(offer_id),
                a.req("state")
            ),
            Some(&json!({
                "packageName": pkg,
                "productId": product_id,
                "purchaseOptionId": purchase_option_id,
                "offerId": offer_id,
            })),
            Query::new(),
        )
        .await
}

async fn delete_one_time_product(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    c.client
        .del(
            &format!("{}/{}", products_base(&pkg), enc(product_id)),
            Query::new(),
        )
        .await?;
    Ok(json!({"packageName": pkg, "deletedProduct": product_id}))
}

async fn delete_purchase_option(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let purchase_option_id = a.req("purchase_option_id");
    let mut request = Map::new();
    request.insert("packageName".into(), json!(pkg));
    request.insert("productId".into(), json!(product_id));
    request.insert("purchaseOptionId".into(), json!(purchase_option_id));
    if let Some(force) = a.get("force") {
        request.insert("force".into(), force.clone());
    }
    c.client
        .post(
            &format!(
                "{}/{}/purchaseOptions:batchDelete",
                products_base(&pkg),
                enc(product_id)
            ),
            Some(&json!({"requests": [Value::Object(request)]})),
            Query::new(),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "productId": product_id,
        "deletedPurchaseOption": purchase_option_id,
    }))
}

async fn delete_one_time_product_offer(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let product_id = a.req("product_id");
    let purchase_option_id = a.req("purchase_option_id");
    let offer_id = a.req("offer_id");
    c.client
        .post(
            &format!(
                "{}:batchDelete",
                offers_base(&pkg, product_id, purchase_option_id)
            ),
            Some(&json!({"requests": [{
                "packageName": pkg,
                "productId": product_id,
                "purchaseOptionId": purchase_option_id,
                "offerId": offer_id,
            }]})),
            Query::new(),
        )
        .await?;
    Ok(json!({
        "packageName": pkg,
        "productId": product_id,
        "purchaseOptionId": purchase_option_id,
        "deletedOffer": offer_id,
    }))
}
