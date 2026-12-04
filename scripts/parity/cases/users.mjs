import { APP, c, del, get, patch, post } from "../lib.mjs";

const USERS = "/androidpublisher/v3/developers/1234567890/users";
const user = { email: "a@acme.com", name: "developers/1234567890/users/a@acme.com" };

export default [
  c("list_users", {}, [
    get(USERS, { users: [{ ...user, accessState: "ACCESS_GRANTED", grants: [] }] }),
  ]),
  c(
    "list_users",
    { developer_id: "999" },
    [get("/androidpublisher/v3/developers/999/users", {})],
    "developer override",
  ),
  c(
    "list_users",
    { developer_id: " 12 3" },
    [get("/androidpublisher/v3/developers/12%203/users", {})],
    "developer id trimmed and encoded",
  ),
  c("list_users", {}, [get(USERS, { status: 403, body: "needs admin" })], "upstream error"),
  c(
    "create_user",
    {
      email: "a@acme.com",
      developer_account_permissions: ["CAN_REPLY_TO_REVIEWS_GLOBAL"],
      expiration_time: "2027-01-01T00:00:00Z",
    },
    [post(USERS, user)],
    "with expiration",
  ),
  c(
    "create_user",
    { email: "b+x@acme.com", developer_account_permissions: [], developer_id: "999" },
    [post("/androidpublisher/v3/developers/999/users", user)],
    "empty permissions, developer override",
  ),
  c(
    "create_user",
    { email: "a@acme.com", developer_account_permissions: [] },
    [post(USERS, { status: 409, body: "exists" })],
    "upstream error",
  ),
  c(
    "update_user",
    { email: "a@acme.com", developer_account_permissions: [] },
    [patch(`${USERS}/a%40acme.com`, user)],
    "permissions only",
  ),
  c(
    "update_user",
    { email: "a@acme.com", expiration_time: "2027-01-01T00:00:00Z" },
    [patch(`${USERS}/a%40acme.com`, user)],
    "expiration only",
  ),
  c(
    "update_user",
    {
      email: "a b@acme.com",
      developer_account_permissions: ["CAN_MANAGE_ORDERS_GLOBAL"],
      expiration_time: "2027-01-01T00:00:00Z",
    },
    [patch(`${USERS}/a%20b%40acme.com`, user)],
    "both fields, encoded email",
  ),
  c("update_user", { email: "a@acme.com" }, [], "nothing to update"),
  c(
    "update_user",
    { email: "a@acme.com", expiration_time: "x" },
    [patch(`${USERS}/a%40acme.com`, { status: 400, body: "bad time" })],
    "upstream error",
  ),
  c("delete_user", { email: "a@acme.com" }, [del(`${USERS}/a%40acme.com`, "")]),
  c(
    "delete_user",
    { email: "a@acme.com" },
    [del(`${USERS}/a%40acme.com`, { status: 404, body: "no user" })],
    "upstream error",
  ),
  c("create_grant", { email: "a@acme.com", app_level_permissions: ["CAN_REPLY_TO_REVIEWS"] }, [
    post(`${USERS}/a%40acme.com/grants`, {}),
  ]),
  c(
    "create_grant",
    {
      email: "a@acme.com",
      app_level_permissions: ["CAN_MANAGE_ORDERS"],
      package_name: "com.other.app",
      developer_id: "999",
    },
    [post("/androidpublisher/v3/developers/999/users/a%40acme.com/grants", {})],
    "package and developer override",
  ),
  c(
    "create_grant",
    { email: "a@acme.com", app_level_permissions: ["CAN_REPLY_TO_REVIEWS"] },
    [post(`${USERS}/a%40acme.com/grants`, { status: 409, body: "exists" })],
    "upstream error",
  ),
  c("update_grant", { email: "a@acme.com", app_level_permissions: ["CAN_MANAGE_ORDERS"] }, [
    patch(`${USERS}/a%40acme.com/grants/com.acme.app`, {}),
  ]),
  c(
    "update_grant",
    {
      email: "a@acme.com",
      app_level_permissions: ["CAN_MANAGE_ORDERS"],
      package_name: "com.other.app",
    },
    [patch(`${USERS}/a%40acme.com/grants/com.other.app`, {})],
    "package override",
  ),
  c("delete_grant", { email: "a@acme.com" }, [
    del(`${USERS}/a%40acme.com/grants/com.acme.app`, ""),
  ]),
  c(
    "delete_grant",
    { email: "a@acme.com", package_name: "com.other.app" },
    [del(`${USERS}/a%40acme.com/grants/com.other.app`, { status: 404, body: "no grant" })],
    "package override, upstream error",
  ),
];
