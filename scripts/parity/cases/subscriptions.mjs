import { APP, c, del, get, patch, post } from "../lib.mjs";

const SUBS = `${APP}/subscriptions`;
const PLAN = `${SUBS}/premium/basePlans/monthly`;
const OFFER = `${PLAN}/offers/trial`;
const ids = { product_id: "premium", base_plan_id: "monthly", offer_id: "trial" };
const planIds = { product_id: "premium", base_plan_id: "monthly" };
const migrations = [
  { regionCode: "US", oldestAllowedPriceVersionTime: "2026-01-01T00:00:00Z" },
  {
    regionCode: "DE",
    oldestAllowedPriceVersionTime: "2026-02-01T00:00:00Z",
    priceIncreaseType: "PRICE_INCREASE_TYPE_OPT_OUT",
  },
];

export default [
  c("list_subscriptions", {}, [get(SUBS, { subscriptions: [{ productId: "premium" }] })]),
  c(
    "list_subscriptions",
    { page_size: 10, page_token: "p2", package_name: "com.other.app" },
    [
      get("/androidpublisher/v3/applications/com.other.app/subscriptions", {
        subscriptions: [],
        nextPageToken: "p3",
      }),
    ],
    "paging and package override",
  ),
  c("list_subscriptions", {}, [get(SUBS, { status: 403, body: "no access" })], "upstream error"),
  c("get_subscription", { product_id: "premium" }, [
    get(`${SUBS}/premium`, { productId: "premium", basePlans: [] }),
  ]),
  c("get_subscription", { product_id: "a/b c" }, [get(`${SUBS}/a%2Fb%20c`, {})], "encoded id"),
  c(
    "get_subscription",
    { product_id: "premium" },
    [get(`${SUBS}/premium`, { status: 404, body: "not found" })],
    "not found",
  ),
  c(
    "list_subscription_offers",
    {},
    [get(`${SUBS}/-/basePlans/-/offers`, { subscriptionOffers: [] })],
    "no ids",
  ),
  c(
    "list_subscription_offers",
    { product_id: "premium", page_size: 5, page_token: "t" },
    [get(`${SUBS}/premium/basePlans/-/offers`, { subscriptionOffers: [] })],
    "product only with paging",
  ),
  c(
    "list_subscription_offers",
    planIds,
    [get(`${PLAN}/offers`, { subscriptionOffers: [{ offerId: "trial" }] })],
    "product and base plan",
  ),
  c("list_subscription_offers", { base_plan_id: "monthly" }, [], "base plan without product"),
  c("get_subscription_offer", ids, [get(OFFER, { offerId: "trial", state: "ACTIVE" })]),
  c(
    "create_subscription",
    {
      product_id: "premium",
      subscription: { listings: [{ languageCode: "en-US", title: "Premium" }] },
      regions_version: "2022/02",
    },
    [post(SUBS, { productId: "premium" })],
  ),
  c(
    "create_subscription",
    {
      product_id: "premium",
      subscription: { packageName: "spoofed", productId: "other", basePlans: [] },
      regions_version: "2022/02",
      package_name: "com.acme.app",
    },
    [post(SUBS, { productId: "premium" })],
    "resource ids are overridden",
  ),
  c(
    "create_subscription",
    { product_id: "premium", subscription: {}, regions_version: "2022/02" },
    [post(SUBS, { status: 400, body: "bad listings" })],
    "upstream error",
  ),
  c(
    "update_subscription",
    {
      product_id: "premium",
      subscription: { basePlans: [{ basePlanId: "monthly" }] },
      update_mask: "basePlans",
      regions_version: "2022/02",
      allow_missing: true,
    },
    [patch(`${SUBS}/premium`, { productId: "premium" })],
  ),
  c(
    "update_subscription",
    {
      product_id: "premium",
      subscription: { listings: [] },
      update_mask: "listings",
      regions_version: "2022/02",
      allow_missing: false,
    },
    [patch(`${SUBS}/premium`, { productId: "premium" })],
    "allow missing false",
  ),
  c(
    "update_subscription",
    {
      product_id: "premium",
      subscription: {},
      update_mask: "listings",
      regions_version: "2022/02",
    },
    [patch(`${SUBS}/premium`, { status: 409, body: "conflict" })],
    "upstream error",
  ),
  c("set_base_plan_state", { ...planIds, state: "activate" }, [
    post(`${PLAN}:activate`, { productId: "premium" }),
  ]),
  c(
    "set_base_plan_state",
    { ...planIds, state: "deactivate" },
    [post(`${PLAN}:deactivate`, { productId: "premium" })],
    "deactivate",
  ),
  c("set_base_plan_state", { ...planIds, state: "pause" }, [], "bad state"),
  c(
    "create_subscription_offer",
    {
      ...ids,
      offer: { phases: [{ duration: "P7D", recurrenceCount: 1 }], offerId: "spoofed" },
      regions_version: "2022/02",
    },
    [post(`${PLAN}/offers`, { offerId: "trial" })],
  ),
  c(
    "update_subscription_offer",
    {
      ...ids,
      offer: { offerTags: [{ tag: "promo" }] },
      update_mask: "offerTags",
      regions_version: "2022/02",
    },
    [patch(OFFER, { offerId: "trial" })],
  ),
  c(
    "update_subscription_offer",
    { ...ids, offer: {}, update_mask: "phases", regions_version: "2022/02", allow_missing: true },
    [patch(OFFER, { offerId: "trial" })],
    "allow missing",
  ),
  c("set_subscription_offer_state", { ...ids, state: "activate" }, [
    post(`${OFFER}:activate`, { offerId: "trial" }),
  ]),
  c(
    "set_subscription_offer_state",
    { ...ids, state: "deactivate" },
    [post(`${OFFER}:deactivate`, { status: 400, body: "not allowed" })],
    "upstream error",
  ),
  c(
    "migrate_base_plan_prices",
    {
      ...planIds,
      regional_price_migrations: migrations,
      regions_version: "2022/02",
    },
    [post(`${PLAN}:migratePrices`, {})],
  ),
  c(
    "migrate_base_plan_prices",
    { ...planIds, regional_price_migrations: [], regions_version: "2022/02" },
    [post(`${PLAN}:migratePrices`, {})],
    "empty migrations",
  ),
  c("delete_subscription", { product_id: "premium" }, [del(`${SUBS}/premium`, "")]),
  c(
    "delete_subscription",
    { product_id: "premium" },
    [del(`${SUBS}/premium`, { status: 400, body: "has active base plan" })],
    "upstream error",
  ),
  c("delete_base_plan", planIds, [del(PLAN, "")]),
  c("delete_subscription_offer", ids, [del(OFFER, "")]),
  c(
    "delete_subscription_offer",
    ids,
    [del(OFFER, { status: 404, body: "gone" })],
    "upstream error",
  ),
];
