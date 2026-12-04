import { APP, c, del, get, patch, post } from "../lib.mjs";

const PRODUCTS = `${APP}/oneTimeProducts`;
const OPTION = `${PRODUCTS}/coins/purchaseOptions/buy`;
const OFFERS = `${OPTION}/offers`;
const optionIds = { product_id: "coins", purchase_option_id: "buy" };
const ids = { ...optionIds, offer_id: "sale" };
const convert = post(`${APP}/pricing:convertRegionPrices`, {
  convertedRegionPrices: {},
  regionVersion: { version: "2022/02" },
});

export default [
  c("list_one_time_products", {}, [get(PRODUCTS, { oneTimeProducts: [{ productId: "coins" }] })]),
  c(
    "list_one_time_products",
    { page_size: 5, page_token: "p2" },
    [get(PRODUCTS, { oneTimeProducts: [], nextPageToken: "p3" })],
    "paging",
  ),
  c("list_one_time_products", {}, [get(PRODUCTS, { status: 500, body: "boom" })], "upstream error"),
  c("get_one_time_product", { product_id: "coins" }, [
    get(`${PRODUCTS}/coins`, { productId: "coins" }),
  ]),
  c(
    "get_one_time_product",
    { product_id: "co ins" },
    [get(`${PRODUCTS}/co%20ins`, {})],
    "encoded id",
  ),
  c(
    "list_one_time_product_offers",
    {},
    [get(`${PRODUCTS}/-/purchaseOptions/-/offers`, { oneTimeProductOffers: [] })],
    "no ids",
  ),
  c(
    "list_one_time_product_offers",
    { product_id: "coins", page_size: 2, page_token: "t" },
    [get(`${PRODUCTS}/coins/purchaseOptions/-/offers`, { oneTimeProductOffers: [] })],
    "product only with paging",
  ),
  c(
    "list_one_time_product_offers",
    optionIds,
    [get(OFFERS, { oneTimeProductOffers: [{ offerId: "sale" }] })],
    "product and option",
  ),
  c("list_one_time_product_offers", { purchase_option_id: "buy" }, [], "option without product"),
  c("convert_region_prices", { amount: "4.99", currency_code: "usd" }, [convert]),
  c(
    "convert_region_prices",
    { amount: "12", currency_code: "CHF", product_tax_category_code: "eeaqkz" },
    [convert],
    "whole amount with tax category",
  ),
  c(
    "convert_region_prices",
    { amount: " 007.5 ", currency_code: "eur" },
    [convert],
    "padded amount",
  ),
  c(
    "convert_region_prices",
    { amount: "0.123456789", currency_code: "USD" },
    [convert],
    "nine decimals",
  ),
  c(
    "convert_region_prices",
    { amount: "$4,99", currency_code: "USD" },
    [convert],
    "malformed amount",
  ),
  c("convert_region_prices", { amount: "4.", currency_code: "USD" }, [convert], "trailing dot"),
  c(
    "convert_region_prices",
    { amount: "1.1234567890", currency_code: "USD" },
    [convert],
    "ten decimals",
  ),
  c(
    "convert_region_prices",
    { amount: "4.99", currency_code: "US" },
    [convert],
    "bad currency length",
  ),
  c(
    "convert_region_prices",
    { amount: "4.99", currency_code: "USD" },
    [post(`${APP}/pricing:convertRegionPrices`, { status: 400, body: "bad price" })],
    "upstream error",
  ),
  c(
    "update_one_time_product",
    {
      product_id: "coins",
      product: { listings: [{ languageCode: "en-US", title: "Coins" }] },
      update_mask: "listings",
      regions_version: "2022/02",
      allow_missing: true,
    },
    [patch(`${APP}/onetimeproducts/coins`, { productId: "coins" })],
  ),
  c(
    "update_one_time_product",
    {
      product_id: "coins",
      product: { productId: "other", packageName: "x" },
      update_mask: "listings",
      regions_version: "2022/02",
    },
    [patch(`${APP}/onetimeproducts/coins`, { productId: "coins" })],
    "ids overridden, no allow missing",
  ),
  c(
    "update_one_time_product",
    { product_id: "coins", product: {}, update_mask: "listings", regions_version: "2022/02" },
    [patch(`${APP}/onetimeproducts/coins`, { status: 400, body: "bad mask" })],
    "upstream error",
  ),
  c("set_purchase_option_state", { ...optionIds, state: "activate" }, [
    post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, {
      oneTimeProducts: [{ productId: "coins" }],
    }),
  ]),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "deactivate" },
    [
      post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, {
        oneTimeProducts: [{ productId: "coins" }],
      }),
    ],
    "deactivate",
  ),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "activate" },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, { oneTimeProducts: [] })],
    "empty list falls back to the response",
  ),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "activate" },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, "")],
    "empty body falls back to the response",
  ),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "activate" },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, "null")],
    "null body",
  ),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "activate" },
    [
      post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, {
        oneTimeProducts: [null, { a: 1 }],
      }),
    ],
    "null first element falls back",
  ),
  c(
    "set_purchase_option_state",
    { ...optionIds, state: "activate" },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchUpdateStates`, { status: 400, body: "no" })],
    "upstream error",
  ),
  c(
    "update_one_time_product_offer",
    {
      ...ids,
      offer: { discountedOffer: { redemptionLimit: "1" } },
      update_mask: "discountedOffer",
      regions_version: "2022/02",
      allow_missing: true,
    },
    [post(`${OFFERS}:batchUpdate`, { oneTimeProductOffers: [{ offerId: "sale" }] })],
  ),
  c(
    "update_one_time_product_offer",
    { ...ids, offer: {}, update_mask: "discountedOffer", regions_version: "2022/02" },
    [post(`${OFFERS}:batchUpdate`, { oneTimeProductOffers: [{ offerId: "sale" }] })],
    "without allow missing",
  ),
  c(
    "update_one_time_product_offer",
    {
      ...ids,
      offer: {},
      update_mask: "discountedOffer",
      regions_version: "2022/02",
      allow_missing: false,
    },
    [post(`${OFFERS}:batchUpdate`, {})],
    "allow missing false, response without offers",
  ),
  c(
    "update_one_time_product_offer",
    { ...ids, offer: {}, update_mask: "x", regions_version: "2022/02" },
    [post(`${OFFERS}:batchUpdate`, { status: 400, body: "bad" })],
    "upstream error",
  ),
  c("set_one_time_product_offer_state", { ...ids, state: "activate" }, [
    post(`${OFFERS}/sale:activate`, { offerId: "sale" }),
  ]),
  c(
    "set_one_time_product_offer_state",
    { ...ids, state: "deactivate" },
    [post(`${OFFERS}/sale:deactivate`, { offerId: "sale" })],
    "deactivate",
  ),
  c(
    "set_one_time_product_offer_state",
    { ...ids, state: "cancel" },
    [post(`${OFFERS}/sale:cancel`, { offerId: "sale" })],
    "cancel",
  ),
  c("set_one_time_product_offer_state", { ...ids, state: "pause" }, [], "bad state"),
  c("delete_one_time_product", { product_id: "coins" }, [del(`${PRODUCTS}/coins`, "")]),
  c(
    "delete_one_time_product",
    { product_id: "coins" },
    [del(`${PRODUCTS}/coins`, { status: 404, body: "gone" })],
    "upstream error",
  ),
  c(
    "delete_purchase_option",
    { ...optionIds, force: true },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchDelete`, "")],
    "force",
  ),
  c(
    "delete_purchase_option",
    optionIds,
    [post(`${PRODUCTS}/coins/purchaseOptions:batchDelete`, "")],
    "no force",
  ),
  c(
    "delete_purchase_option",
    { ...optionIds, force: false },
    [post(`${PRODUCTS}/coins/purchaseOptions:batchDelete`, "")],
    "force false",
  ),
  c(
    "delete_purchase_option",
    optionIds,
    [post(`${PRODUCTS}/coins/purchaseOptions:batchDelete`, { status: 400, body: "has offers" })],
    "upstream error",
  ),
  c("delete_one_time_product_offer", ids, [post(`${OFFERS}:batchDelete`, "")]),
  c(
    "delete_one_time_product_offer",
    ids,
    [post(`${OFFERS}:batchDelete`, { status: 404, body: "gone" })],
    "upstream error",
  ),
];
