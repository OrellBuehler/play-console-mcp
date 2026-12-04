import { APP, c, get, post } from "../lib.mjs";

const purchases = `${APP}/purchases`;
const sub = (token) => `${purchases}/subscriptionsv2/tokens/${token}`;
const order = { orderId: "GPA.1234-5678-9012-34567", state: "PROCESSED", purchaseToken: "tok1" };

export default [
  c("get_orders", { order_ids: ["GPA.1", "GPA.2"] }, [
    get(`${APP}/orders:batchGet`, { orders: [order] }),
  ]),
  c(
    "get_orders",
    { order_ids: ["GPA 1+2&x=y", "GPA.é/3"], package_name: "com.other.app" },
    [get("/androidpublisher/v3/applications/com.other.app/orders:batchGet", {})],
    "ids are form-encoded, package override",
  ),
  c(
    "get_orders",
    { order_ids: ["GPA.1"] },
    [get(`${APP}/orders:batchGet`, { status: 404, body: "not found" })],
    "upstream error",
  ),
  c("get_product_purchase", { token: "tok/1 x" }, [
    get(`${purchases}/productsv2/tokens/tok%2F1%20x`, {
      orderId: "GPA.1",
      purchaseStateContext: { purchaseState: "PURCHASED" },
    }),
  ]),
  c("get_subscription_purchase", { token: "t1" }, [
    get(sub("t1"), { subscriptionState: "SUBSCRIPTION_STATE_ACTIVE", etag: "e1" }),
  ]),
  c(
    "get_subscription_purchase",
    { token: "t1" },
    [get(sub("t1"), { status: 410, body: "gone" })],
    "upstream error",
  ),
  c("list_voided_purchases", {}, [
    get(`${purchases}/voidedpurchases`, { voidedPurchases: [{ orderId: "GPA.1" }] }),
  ]),
  c(
    "list_voided_purchases",
    {
      start_time: "1764115200000",
      end_time: "1764201600000",
      include_subscriptions: true,
      include_quantity_based_partial_refund: true,
      max_results: 50,
      token: "next page",
    },
    [get(`${purchases}/voidedpurchases`, { tokenPagination: { nextPageToken: "n2" } })],
    "all filters",
  ),
  c(
    "list_voided_purchases",
    { include_subscriptions: false, include_quantity_based_partial_refund: false },
    [get(`${purchases}/voidedpurchases`, {})],
    "false flags",
  ),
  c("refund_order", { order_id: "GPA.1" }, [post(`${APP}/orders/GPA.1:refund`, "")]),
  c(
    "refund_order",
    { order_id: "GPA 1/2", revoke: true },
    [post(`${APP}/orders/GPA%201%2F2:refund`, "")],
    "revoke and encoded id",
  ),
  c(
    "refund_order",
    { order_id: "GPA.1", revoke: false },
    [post(`${APP}/orders/GPA.1:refund`, "")],
    "revoke false",
  ),
  c(
    "refund_order",
    { order_id: "GPA.1" },
    [post(`${APP}/orders/GPA.1:refund`, { status: 400, body: "too old" })],
    "upstream error",
  ),
  c("acknowledge_product_purchase", { product_id: "coins", token: "t1" }, [
    post(`${purchases}/products/coins/tokens/t1:acknowledge`, ""),
  ]),
  c(
    "acknowledge_product_purchase",
    { product_id: "coins 1", token: "t/1", developer_payload: "p" },
    [post(`${purchases}/products/coins%201/tokens/t%2F1:acknowledge`, "")],
    "payload and encoding",
  ),
  c("consume_product_purchase", { product_id: "coins", token: "t1" }, [
    post(`${purchases}/products/coins/tokens/t1:consume`, ""),
  ]),
  c(
    "consume_product_purchase",
    { product_id: "coins", token: "t1" },
    [post(`${purchases}/products/coins/tokens/t1:consume`, { status: 400, body: "no" })],
    "upstream error",
  ),
  c("acknowledge_subscription_purchase", { subscription_id: "premium", token: "t1" }, [
    post(`${purchases}/subscriptions/premium/tokens/t1:acknowledge`, ""),
  ]),
  c(
    "acknowledge_subscription_purchase",
    { subscription_id: "premium", token: "t1", developer_payload: "p" },
    [post(`${purchases}/subscriptions/premium/tokens/t1:acknowledge`, "")],
    "payload",
  ),
  c(
    "cancel_subscription_purchase",
    { token: "t1", cancellation_type: "USER_REQUESTED_STOP_RENEWALS" },
    [post(`${sub("t1")}:cancel`, {})],
  ),
  c(
    "cancel_subscription_purchase",
    { token: "t1", cancellation_type: "DEVELOPER_REQUESTED_STOP_PAYMENTS" },
    [post(`${sub("t1")}:cancel`, "")],
    "developer stop, empty response",
  ),
  c("revoke_subscription_purchase", { token: "t1", refund: "full" }, [
    post(`${sub("t1")}:revoke`, {}),
  ]),
  c(
    "revoke_subscription_purchase",
    { token: "t1", refund: "prorated" },
    [post(`${sub("t1")}:revoke`, {})],
    "prorated",
  ),
  c(
    "revoke_subscription_purchase",
    { token: "t1", refund: "full" },
    [post(`${sub("t1")}:revoke`, { status: 403, body: "denied" })],
    "upstream error",
  ),
  c("defer_subscription_purchase", { token: "t1", defer_duration: "604800s", etag: "e1" }, [
    post(`${sub("t1")}:defer`, { itemExpiryTimeDetails: [{ expiryTime: "2027-01-01T00:00:00Z" }] }),
  ]),
  c(
    "defer_subscription_purchase",
    { token: "t1", defer_duration: "604800s", etag: "e1", validate_only: true },
    [post(`${sub("t1")}:defer`, { itemExpiryTimeDetails: [] })],
    "validate only",
  ),
  c(
    "defer_subscription_purchase",
    { token: "t1", defer_duration: "604800s", etag: "e1", validate_only: false },
    [post(`${sub("t1")}:defer`, {})],
    "validate only false",
  ),
];
