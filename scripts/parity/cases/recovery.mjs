import { APP, c, get, post } from "../lib.mjs";

const base = `${APP}/appRecoveries`;
const action = { appRecoveryId: "r1", status: "DRAFT" };

export default [
  c("list_recovery_actions", { version_code: "415" }, [get(base, { recoveryActions: [action] })]),
  c(
    "list_recovery_actions",
    { version_code: "415", package_name: "com.other.app" },
    [get("/androidpublisher/v3/applications/com.other.app/appRecoveries", {})],
    "package override",
  ),
  c(
    "list_recovery_actions",
    { version_code: "415" },
    [get(base, { status: 403, body: "denied" })],
    "upstream error",
  ),
  c("create_recovery_action", { all_users: true }, [post(base, action)], "all users"),
  c(
    "create_recovery_action",
    { version_codes: ["415"], region_codes: ["CH"] },
    [post(base, action)],
    "versions and regions",
  ),
  c(
    "create_recovery_action",
    {
      all_users: true,
      region_codes: ["DE", "CH"],
      sdk_levels: ["33", "34"],
      version_codes: ["415"],
    },
    [post(base, action)],
    "every targeting field",
  ),
  c(
    "create_recovery_action",
    { sdk_levels: ["33"], package_name: "com.other.app" },
    [post("/androidpublisher/v3/applications/com.other.app/appRecoveries", action)],
    "sdk levels, package override",
  ),
  c("create_recovery_action", {}, [], "no targeting"),
  c(
    "create_recovery_action",
    { all_users: false, region_codes: [], sdk_levels: [], version_codes: [] },
    [],
    "empty targeting",
  ),
  c(
    "create_recovery_action",
    { all_users: true },
    [post(base, { status: 400, body: "bad targeting" })],
    "upstream error",
  ),
  c("deploy_recovery_action", { recovery_id: "r1" }, [post(`${base}/r1:deploy`, action)]),
  c(
    "deploy_recovery_action",
    { recovery_id: "r 1/2" },
    [post(`${base}/r%201%2F2:deploy`, { status: 404, body: "no action" })],
    "encoded id, upstream error",
  ),
  c(
    "add_recovery_targeting",
    { recovery_id: "r1", sdk_levels: ["33", "34"] },
    [post(`${base}/r1:addTargeting`, {})],
    "sdk levels",
  ),
  c(
    "add_recovery_targeting",
    { recovery_id: "r1", all_users: true, region_codes: ["CH"], version_codes: ["415"] },
    [post(`${base}/r1:addTargeting`, {})],
    "several fields",
  ),
  c("add_recovery_targeting", { recovery_id: "r1" }, [], "no targeting"),
  c(
    "add_recovery_targeting",
    { recovery_id: "r1", region_codes: ["CH"] },
    [post(`${base}/r1:addTargeting`, { status: 400, body: "bad" })],
    "upstream error",
  ),
  c("cancel_recovery_action", { recovery_id: "r1" }, [post(`${base}/r1:cancel`, action)]),
  c(
    "cancel_recovery_action",
    { recovery_id: "r1", package_name: "com.other.app" },
    [post("/androidpublisher/v3/applications/com.other.app/appRecoveries/r1:cancel", "")],
    "package override, empty response",
  ),
];
