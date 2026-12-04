import { c, get, REPORTING } from "../lib.mjs";

export default [
  c("list_apps", { limit: 100, page_token: "tok-2" }, [
    get(`${REPORTING}/apps:search`, {
      apps: [{ packageName: "com.acme.app", displayName: "Acme" }],
      nextPageToken: "t3",
    }),
  ]),
  c("list_apps", {}, [get(`${REPORTING}/apps:search`, { apps: [] })], "defaults"),
  c(
    "list_apps",
    {},
    [get(`${REPORTING}/apps:search`, { status: 403, body: "denied" })],
    "upstream error",
  ),
  c("get_release_filter_options", {}, [
    get(`${REPORTING}/apps/com.acme.app:fetchReleaseFilterOptions`, {
      tracks: [
        {
          displayName: "Production",
          servingReleases: [{ displayName: "1.0", versionCodes: ["415"] }],
        },
      ],
    }),
  ]),
  c(
    "get_release_filter_options",
    { package_name: "  " },
    [],
    "blank package falls back to the default",
  ),
];
