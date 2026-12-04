import { APP, EDIT, c, del, get, post, put } from "../lib.mjs";

const track = (name, releases) => ({ track: name, releases });
const live = {
  name: "1.4.0",
  versionCodes: ["415"],
  status: "completed",
  releaseNotes: [{ language: "en-US", text: "Fixes" }],
};
const rolling = { name: "1.4", versionCodes: ["415"], status: "inProgress", userFraction: 0.1 };
const tracks = (name) => `${EDIT}/tracks/${name}`;

export default [
  c("list_tracks", {}, [get(`${EDIT}/tracks`, { tracks: [track("production", [live])] })]),
  c(
    "list_tracks",
    {},
    [get(`${EDIT}/tracks`, { status: 500, body: "boom" })],
    "failing read deletes the edit",
  ),
  c("get_track", { track: "beta" }, [get(tracks("beta"), track("beta", [live]))]),
  c("list_releases", { track: "production" }, [
    get(`${APP}/tracks/production/releases`, {
      releases: [{ releaseName: "1.2.3", releaseLifecycleState: "RELEASE_LIFECYCLE_STATE_DRAFT" }],
    }),
  ]),
  c("get_country_availability", { track: "production" }, [
    get(`${EDIT}/countryAvailability/production`, { syncWithProduction: true }),
  ]),
  c("get_testers", { track: "alpha" }, [
    get(`${EDIT}/testers/alpha`, { googleGroups: ["qa@acme.com"] }),
  ]),
  c("promote_release", { from_track: "beta", to_track: "production" }, [
    get(tracks("beta"), track("beta", [live])),
    put(tracks("production"), track("production", [])),
  ]),
  c(
    "promote_release",
    {
      from_track: "beta",
      to_track: "production",
      user_fraction: 0.1,
      release_name: "x",
      in_app_update_priority: 2,
    },
    [
      get(tracks("beta"), track("beta", [live])),
      put(tracks("production"), track("production", [])),
    ],
    "staged",
  ),
  c(
    "promote_release",
    { from_track: "beta", to_track: "production", validate_only: true },
    [get(tracks("beta"), track("beta", [live])), put(tracks("production"), {})],
    "validate only",
  ),
  c(
    "promote_release",
    {
      from_track: "beta",
      to_track: "production",
      changes_not_sent_for_review: true,
      changes_in_review_behavior: "ERROR_IF_IN_REVIEW",
    },
    [get(tracks("beta"), track("beta", [live])), put(tracks("production"), {})],
    "commit options",
  ),
  c(
    "promote_release",
    {
      from_track: "beta",
      to_track: "production",
      country_targeting: { countries: ["DE"], include_rest_of_world: true },
    },
    [
      get(
        tracks("beta"),
        track("beta", [
          { ...live, countryTargeting: { countries: ["CH"] }, inAppUpdatePriority: 3 },
        ]),
      ),
      put(tracks("production"), {}),
    ],
    "country targeting override",
  ),
  c(
    "promote_release",
    { from_track: "beta", to_track: "production" },
    [
      get(
        tracks("beta"),
        track("beta", [
          {
            ...live,
            countryTargeting: { countries: ["CH"], includeRestOfWorld: false },
            inAppUpdatePriority: 3,
          },
        ]),
      ),
      put(tracks("production"), {}),
    ],
    "targeting carried over",
  ),
  c(
    "promote_release",
    { from_track: "beta", to_track: "production" },
    [get(tracks("beta"), track("beta", [{ name: "d", status: "draft" }]))],
    "no active release",
  ),
  c("update_rollout", { track: "production", user_fraction: 0.5 }, [
    get(tracks("production"), track("production", [rolling])),
    put(tracks("production"), {}),
  ]),
  c(
    "update_rollout",
    { track: "production", user_fraction: 1 },
    [get(tracks("production"), track("production", [rolling])), put(tracks("production"), {})],
    "complete",
  ),
  c(
    "update_rollout",
    { track: "production", user_fraction: 0.3 },
    [
      get(tracks("production"), track("production", [{ ...rolling, status: "halted" }])),
      put(tracks("production"), {}),
    ],
    "resume",
  ),
  c(
    "update_rollout",
    { track: "production", user_fraction: 0.3 },
    [get(tracks("production"), track("production", [live]))],
    "nothing rolling",
  ),
  c("halt_rollout", { track: "production" }, [
    get(tracks("production"), track("production", [rolling])),
    put(tracks("production"), {}),
  ]),
  c(
    "halt_rollout",
    { track: "production" },
    [get(tracks("production"), track("production", [live]))],
    "nothing rolling",
  ),
  c(
    "create_release",
    {
      track: "internal",
      version_codes: ["500"],
      release_name: "1.6.0",
      release_notes: [{ language: "en-US", text: "New", extra: 1 }],
      in_app_update_priority: 4,
    },
    [put(tracks("internal"), track("internal", []))],
  ),
  c(
    "create_release",
    { track: "production", version_codes: ["500"], user_fraction: 0.2, status: "draft" },
    [put(tracks("production"), {})],
    "draft staged",
  ),
  c(
    "create_release",
    { track: "production", version_codes: ["500"], country_targeting: { countries: ["CH"] } },
    [put(tracks("production"), {})],
    "targeting",
  ),
  c(
    "create_release",
    { track: "production", version_codes: ["500"] },
    [put(tracks("production"), { status: 400, body: "bad release" })],
    "commit never reached",
  ),
  c(
    "update_release_notes",
    { track: "production", release_notes: [{ language: "de-DE", text: "Neu" }] },
    [
      get(
        tracks("production"),
        track("production", [{ ...rolling, releaseNotes: [{ language: "en-US", text: "Old" }] }]),
      ),
      put(tracks("production"), {}),
    ],
  ),
  c(
    "update_release_notes",
    { track: "production", release_notes: [{ language: "de-DE", text: "Neu" }] },
    [get(tracks("production"), track("production", []))],
    "no release",
  ),
  c("create_track", { track: "qa-team" }, [post(`${EDIT}/tracks`, track("qa-team", []))]),
  c(
    "create_track",
    { track: "wear", form_factor: "WEAR", validate_only: true },
    [post(`${EDIT}/tracks`, {})],
    "validate only",
  ),
  c("update_testers", { track: "alpha", google_groups: ["qa@acme.com"] }, [
    put(`${EDIT}/testers/alpha`, { googleGroups: ["qa@acme.com"] }),
  ]),
  c(
    "update_testers",
    { track: "alpha", google_groups: [] },
    [put(`${EDIT}/testers/alpha`, { googleGroups: [] }), del(EDIT, "")],
    "clear",
  ),
];
