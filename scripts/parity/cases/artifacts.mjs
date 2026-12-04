import { APP, EDIT, c, fixture, get, post, put } from "../lib.mjs";

const upload = `/upload${APP}/edits/edit-1/bundles`;
const device = `${APP}/deviceTierConfigs`;
const bundle = fixture("artifacts-app.aab");
const track = (name) => `${EDIT}/tracks/${name}`;

export default [
  c("list_bundles", {}, [
    get(`${EDIT}/bundles`, { bundles: [{ versionCode: 415, sha256: "abc" }] }),
  ]),
  c(
    "list_bundles",
    { package_name: "com.other.app" },
    [
      post("/androidpublisher/v3/applications/com.other.app/edits", { id: "edit-9" }),
      get("/androidpublisher/v3/applications/com.other.app/edits/edit-9/bundles", {}),
    ],
    "package override",
  ),
  c(
    "list_bundles",
    {},
    [get(`${EDIT}/bundles`, { status: 500, body: "boom" })],
    "failing read deletes the edit",
  ),
  c("list_apks", {}, [get(`${EDIT}/apks`, { apks: [{ versionCode: 1 }] })]),
  c("list_generated_apks", { version_code: "415" }, [
    get(`${APP}/generatedApks/415`, { generatedApks: [] }),
  ]),
  c(
    "list_generated_apks",
    { version_code: "a b/1" },
    [get(`${APP}/generatedApks/a%20b%2F1`, { generatedApks: [] })],
    "id is url-encoded",
  ),
  c("get_expansion_file", { apk_version_code: "415", expansion_file_type: "main" }, [
    get(`${EDIT}/apks/415/expansionFiles/main`, { fileSize: "100" }),
  ]),
  c(
    "get_expansion_file",
    { apk_version_code: "415", expansion_file_type: "patch" },
    [get(`${EDIT}/apks/415/expansionFiles/patch`, { status: 404, body: "none" })],
    "upstream error",
  ),
  c("list_device_tier_configs", {}, [
    get(device, { deviceTierConfigs: [{ deviceTierConfigId: "7" }] }),
  ]),
  c(
    "list_device_tier_configs",
    { limit: 25, page_token: "tok-2" },
    [get(device, { deviceTierConfigs: [], nextPageToken: "n" })],
    "pagination",
  ),
  c("get_device_tier_config", { device_tier_config_id: "7" }, [
    get(`${device}/7`, { deviceTierConfigId: "7", deviceGroups: [] }),
  ]),
  c(
    "get_device_tier_config",
    { device_tier_config_id: "7" },
    [get(`${device}/7`, { status: 404, body: "gone" })],
    "upstream error",
  ),
  c(
    "create_device_tier_config",
    { config: { deviceGroups: [{ name: "high_ram", deviceSelectors: [] }] } },
    [post(device, { deviceTierConfigId: "9" })],
  ),
  c(
    "create_device_tier_config",
    { config: { deviceGroups: [] }, allow_unknown_devices: false },
    [post(device, { deviceTierConfigId: "9" })],
    "allow unknown false",
  ),
  c(
    "create_device_tier_config",
    { config: {}, allow_unknown_devices: true },
    [post(device, { status: 400, body: "bad config" })],
    "upstream error",
  ),
  c("upload_bundle", { file_path: bundle }, [post(upload, { versionCode: 416, sha256: "def" })]),
  c(
    "upload_bundle",
    {
      file_path: bundle,
      ack_bundle_installation_warning: true,
      device_tier_config_id: "LATEST",
      changes_in_review_behavior: "ERROR_IF_IN_REVIEW",
      changes_not_sent_for_review: true,
    },
    [post(upload, { versionCode: 416 })],
    "options and commit params",
  ),
  c(
    "upload_bundle",
    {
      file_path: fixture("artifacts-app-upper.AAB"),
      track: "internal",
      release_name: "1.4.0 (416)",
      release_notes: [{ language: "en-US", text: "Bug fixes" }],
    },
    [post(upload, { versionCode: 416 }), put(track("internal"), { track: "internal" })],
    "track release",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, track: "production", status: "completed" },
    [post(upload, { versionCode: 417 }), put(track("production"), { track: "production" })],
    "completed status",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, track: "internal" },
    [post(upload, { sha1: "x" }), put(track("internal"), {})],
    "response without versionCode",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, validate_only: true },
    [post(upload, { versionCode: 416 })],
    "validate only",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, track: "internal", validate_only: true },
    [post(upload, { versionCode: 416 }), put(track("internal"), { track: "internal" })],
    "validate only with track",
  ),
  c(
    "upload_bundle",
    { file_path: bundle },
    [post(upload, { status: 403, body: "Version code 416 has already been used." })],
    "upload fails",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, track: "internal" },
    [
      post(upload, { versionCode: 416 }),
      put(track("internal"), { status: 400, body: "bad track" }),
    ],
    "track put fails",
  ),
  c(
    "upload_bundle",
    { file_path: bundle },
    [
      post(`${EDIT}:commit`, { status: 400, body: "commit rejected" }),
      post(upload, { versionCode: 416 }),
    ],
    "commit fails",
  ),
  c(
    "upload_bundle",
    { file_path: fixture("artifacts-app.apk") },
    [post(upload, {})],
    "wrong extension",
  ),
  c("upload_bundle", { file_path: "/tmp/noext" }, [post(upload, {})], "no extension"),
  c(
    "upload_bundle",
    { file_path: "/tmp/dir.aab/" },
    [post(upload, {})],
    "trailing slash directory",
  ),
  c("upload_bundle", { file_path: "/tmp/.aab" }, [post(upload, {})], "dotfile has no extension"),
  c(
    "upload_bundle",
    { file_path: bundle, status: "completed" },
    [post(upload, {})],
    "status without track",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, release_name: "x" },
    [post(upload, {})],
    "name without track",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, release_notes: [{ language: "en-US", text: "x" }] },
    [post(upload, {})],
    "notes without track",
  ),
  c("upload_bundle", { file_path: "/nonexistent/app.aab" }, [post(upload, {})], "missing file"),
  c("upload_bundle", { file_path: "/tmp" }, [post(upload, {})], "directory without extension"),
  c(
    "upload_bundle",
    { file_path: fixture("") + "x.aab" },
    [post(upload, {})],
    "missing file in fixtures",
  ),
  c(
    "upload_bundle",
    { file_path: bundle, package_name: "  " },
    [post(upload, { versionCode: 1 })],
    "blank package falls back to default",
  ),
];
