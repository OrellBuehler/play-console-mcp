# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A STDIO MCP server that exposes the **official Google Play Developer API** (`androidpublisher` v3)
the **Play Developer Reporting API** (v1beta1) and the **Play Custom App Publishing API** (v1, only
`create_custom_app`) as tools for AI agents, centered on **user
feedback** (read and reply to Play Store reviews) and **release management** (tracks, promotion,
staged rollouts, app bundle upload), plus Android vitals (crash/ANR rates, error issues and reports),
the monetization catalog (subscriptions, one-time products, offers), orders and purchases, external
(alternative billing) transactions, and the developer account's users and per-app grants. A Rust crate (ported from TypeScript in 0.7.0) that
builds the binary `play-console-mcp`. It is distributed three ways: GitHub Release assets, `cargo
install --git`, and the npm package `@orellbuehler/play-console-mcp`, which bundles the prebuilt
binaries for five platforms behind a tiny Node launcher (`bin/play-console-mcp.js`). See `README.md`
for the tool catalog and env-var reference.

Note the Android Management API is a **different, unrelated** API for enterprise device management —
it is not used here.

## Commands

```bash
cargo build --release                        # target/release/play-console-mcp
cargo test                                   # all unit and integration tests
cargo fmt --check                            # cargo fmt to fix
cargo clippy --all-targets -- -D warnings
scripts/check-api.sh                         # tests + contract check against the pinned discovery docs
scripts/check-npm-package.sh                 # needs binaries/linux-x64/play-console-mcp (see below)
```

Run a single test file or pattern:

```bash
cargo test --test releases
cargo test --test releases promote_release
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy, test, a build of all five targets
(`build.yml`, a reusable workflow also used by `publish.yml`) and `scripts/check-npm-package.sh`.
Run fmt, clippy and test locally before committing.

## API coverage and drift

- `api/` pins the Google discovery documents the tools are written against
  (`androidpublisher-v3.json`, `playdeveloperreporting-v1beta1.json`, `playcustomapp-v1.json`); `api/discovery.version` lists
  `<api> <version> <revision>` per document. Discovery documents have no release tags and their
  `revision` moves constantly, so the pin cannot be compared byte for byte with upstream:
  `scripts/api-contract.py` only checks that the version file matches the revisions inside the
  documents.
- With `PLAY_ENDPOINT_LOG` set, the test harness (`Env::call`, plus the tool list in
  `tests/server.rs`) logs every request a tool makes. `scripts/api-contract.py` matches that log
  against the pinned documents and fails for a request that no method matches, a deprecated method,
  a query parameter the method does not list, a tool no test calls, and a method that has neither a
  tool nor a line in `api-scope.txt`. CI runs it after the tests; locally run `scripts/check-api.sh`.
  A tool is only checked for what its tests exercise, so a test per enum branch that changes the URL
  (`activate` / `deactivate`, one per vitals metric set) matters.
- `api-scope.txt` accounts for every method without a tool by method id (`*` globs):
  `[out of scope]`, `[not covered yet]` (the backlog; remove a line when a tool covers it) and
  `[spec gaps]` (exact problem lines that are the spec's fault). Stale lines fail.
- `api-drift.yml` runs weekly and on demand: it fetches the live documents and diffs the API surface
  against the pinned ones with `scripts/api-drift.py` (methods, paths, parameters, request and
  response schemas, deprecation). It opens or updates the `api-drift` issue only when a method the
  tools use changed or was removed, or methods were added; a revision-only bump does nothing.
- To move to the live documents: `scripts/update-discovery.sh`, then `scripts/check-api.sh`, give
  every new method a tool or a line in `api-scope.txt` and adapt the tools whose methods changed.

## Disk hygiene

`target/` grows to several GB. When work in this repo is finished, run `cargo clean`, and remove any
temporary worktrees (`git worktree remove`).

## Architecture

Request flow: `main.rs` reads `Config::from_env()`, builds three `GooglePlayClient`s (publisher,
reporting and custom app) sharing one `TokenProvider` into a `Ctx`, builds the registry with
`server.rs:build_registry`, wraps it in `PlayServer` and serves it over stdio with `rmcp`.

- **`src/main.rs`** — entry point. Prints config warnings to stderr and exits 1 on a config error.
- **`src/config.rs`** — `Config::from_lookup` parses env: it fails when neither
  `GOOGLE_SERVICE_ACCOUNT_KEY` nor `GOOGLE_SERVICE_ACCOUNT_KEY_PATH` is set; reads
  `GOOGLE_PLAY_ALLOW_WRITES` / `GOOGLE_PLAY_ALLOW_DESTRUCTIVE` (`1`/`true`/`yes`, off by default),
  `GOOGLE_PLAY_PACKAGE_NAME` and `GOOGLE_PLAY_DEVELOPER_ID`; and adds a warning when the destructive
  flag is set without the writes flag, since it then has no effect.
- **`src/play/auth.rs`** — `TokenProvider`: signs an RS256 service-account JWT with `ring` and
  exchanges it at the Google token endpoint for an access token, cached until expiry. The JWT
  carries **both** scopes (`SCOPES`), so one provider serves all clients (the Custom App Publishing
  API needs the `androidpublisher` scope). `TokenProvider::fixed`
  is the test double.
- **`src/play/client.rs`** — `GooglePlayClient`, a thin `reqwest` wrapper (rustls with the `ring`
  provider). `Urls` holds the base URLs (`Urls::google()`; `Urls::at_origin` points all of them at
  one origin, used by tests). `get`/`post`/`put`/`patch`/`del`; `Query` builds query params and skips
  unset values; `upload` posts raw bytes to the separate upload base URL and takes a per-call
  timeout (default is 30 s); `upload_with_metadata` sends a JSON resource plus the file as
  `multipart/related` (used by `create_custom_app`). Non-2xx responses become errors carrying the response body.
- **`src/play/edits.rs`** — the Play **edits workflow**, which every release write goes through:
  `read_with_edit` (insert edit → read → always delete) and `with_edit` (insert → mutate →
  `:validate` + delete for a dry run, or `:commit`; delete the edit on failure).
- **`src/play/format.rs`** — `stringify` (tool result text), `resolve_package` (per-tool
  `package_name` overriding `GOOGLE_PLAY_PACKAGE_NAME`, erroring if neither is set),
  `resolve_developer` (the same for `developer_id`) and `encode_uri_component`.
- **`src/play/fs.rs`** — `read_file`/`read_text` for the tools that upload local files.
- **`src/registry.rs`** — `Registry::tool(name, description, schema, Ann, handler)` collects tools;
  `Registry::call` validates arguments against the schema, runs the handler and returns an
  `Outcome { text, is_error }`. `Ctx` (shared state: the three clients, default package and developer,
  the two gate flags) and `Args` (typed accessors over the validated argument map) are handed to
  every handler. `Ann` is the annotation preset: `ReadOnly`, `Additive`, `Destructive`.
- **`src/schema.rs`** — the schema DSL: `string()`, `int()`, `number()`, `boolean()`,
  `string_enum(&[..])`, `array(..)`, `object(vec![("field", schema)])`, `record()` (free-form
  object), `unknown()`, with chained `.optional()`, `.describe()`, `.default()`, `.min()`, `.max()`,
  and so on. One `S` produces both the MCP JSON input schema and the argument validation, whose
  error messages follow the wording of the former TypeScript/Zod server.
- **`src/server.rs`** — `build_registry` calls every `tools::*::register`; `PlayServer` implements
  rmcp's `ServerHandler` on top of the registry. `serverInfo.version` is
  `env!("CARGO_PKG_VERSION")`.
- **`src/tools/*.rs`** — one module per area, each exporting `register(&mut Registry)`: `reviews`,
  `releases`, `listings`, `artifacts`, `recovery`, `datasafety`, `subscriptions`, `products`,
  `purchases`, `externaltransactions`, `users` (all on the publisher client), `vitals` and `apps` (on
  the reporting client; `apps` also holds `create_custom_app` on the custom app client).
- **`src/tools/shared.rs`** — schema pieces and helpers reused across modules: `package_arg`,
  `write_shape` (`validate_only`, `changes_not_sent_for_review`, `changes_in_review_behavior`) with
  `edit_options`, `release_notes_schema`, `page_shape`, `regions_version_arg`, `update_mask_arg`,
  `resource_arg`, `merge`, `spread` and `UNTRUSTED_NOTE`. Reuse these instead of redeclaring them.
- **`src/prelude.rs`** — what tool modules import (`use crate::prelude::*;`): the schema DSL, `Ctx`,
  `Args`, `Ann`, `Registry`, `Query`, `enc`, the edit helpers, the shared helpers and
  `json!`/`Value`.

## Adding a tool

1. Pick the module in `src/tools/` and add an `r.tool(name, description, schema, Ann::..., handler)`
   call in `register`, in the right gate position (below). The handler is
   `async fn(c: Ctx, a: Args) -> Result<Value>`: resolve the package with `c.package(&a)?`, call
   `c.client` (publisher) or `c.reporting`, return the Google response.
2. Add tests in the matching `tests/<module>.rs`: `default_env(register)` starts a wiremock server
   with the tool registered, `e.script(vec![ok(json!(..))])` queues responses in order,
   `e.call("tool", json!({..}))` runs it, and `e.requests()`, `e.calls()`, `e.body(i)`, `e.query(i,
   key)` assert the exact request path, method, query and body. Extend the module's
   gate test (it asserts the exact `names(register, writes, destructive)` at each level).
3. If the tool returns text written by strangers, append `UNTRUSTED_NOTE` to its description and add
   the name to the `UNTRUSTED` list in `tests/server.rs`.
4. Add the tool to the tool catalog table in `README.md`.

## Conventions

- **Every tool has an annotation preset**: `ReadOnly` for reads, `Additive` for writes that only add
  (`create_track`, `create_recovery_action`, `create_subscription`, `create_user`, ...),
  `Destructive` for anything that overwrites, deletes or cannot be undone.
- **Text written by strangers is untrusted.** Reviews and error reports can carry prompt injection,
  and so can a subscriber's cancel survey answer (`get_subscription_purchase`). Any tool returning
  such text appends `UNTRUSTED_NOTE` to its description, and `tests/server.rs` asserts that only the
  listed tools carry it.
- **Tool args are snake_case** and every field gets a `.describe(...)`. Descriptions are long and
  agent-facing: name the fields that come back, state defaults and limits, and cross-reference
  sibling tools ("Get review IDs from list_reviews").
- **Every tool takes an optional `package_name`** (`package_arg()`) resolved through `c.package`. The
  exception is the account-level user tools (`list_users`, `create_user`, `update_user`,
  `delete_user`), which take `developer_id` (`c.developer`) instead; the grant tools take both.
- **Complex resources are passed through as objects.** Subscriptions, one-time products, offers and
  device tier configs are taken as a `resource_arg` in Google's format with the path IDs and
  `packageName` filled in by the handler, rather than rebuilt from flat arguments.
- **Request shapes come from the discovery document**
  (`https://androidpublisher.googleapis.com/$discovery/rest?version=v3`). Check paths, query params
  and body schemas there before adding or changing a tool — e.g. one-time products are read under
  `oneTimeProducts` but patched under `onetimeproducts`.
- **Pass the API through, don't fabricate fields.** Surface whatever Google returns rather than
  hand-mapping into a fixed schema, so the server stays correct if fields are added or renamed.
- **Don't add comments or docstrings** (per global preference).
- **Scope of writes:** review replies, release/track/tester management, store listing and metadata
  edits (including listing images), app bundle (AAB) upload, device tier config creation, app
  recovery actions, the Data safety declaration, the subscription and one-time product catalog,
  order refunds and purchase changes, and users and grants. Also covered: deobfuscation file upload, subscription plan
  transitions and offer targeting, `orders.reviewrefund`, external transactions and custom app
  creation. Do **not** add APK/expansion file upload, internal app sharing, binary downloads
  (generated or system APKs), the legacy `inappproducts` API, batch variants of calls that already
  have a single-item tool, or Cloud KMS app signing. Every write tool that goes through the edits
  workflow must keep supporting `validate_only`.
- **Writes are opt-in, and the server is read-only by default.** Write tools are only registered
  when `r.ctx.allow_writes` is true (`GOOGLE_PLAY_ALLOW_WRITES`), because they sit next to untrusted
  review text. Implemented as an early `if !r.ctx.allow_writes { return; }` in `register`, with the
  read tools above it and every write tool below it, so the gating is one obvious line rather than a
  per-tool condition.
- **Destructive tools need a second opt-in.** Deletes, bundle, deobfuscation file and listing
  image uploads, custom app creation, app recovery writes, the Data safety update, every purchase and
  order write (refund, revoke, cancel, defer, acknowledge, consume, plan transitions, offer targeting,
  refund review), `refund_external_transaction`, `migrate_base_plan_prices` and every user and grant write are only
  registered when `allow_destructive` is true (`GOOGLE_PLAY_ALLOW_DESTRUCTIVE`) as well, via a
  second early `if !r.ctx.allow_destructive { return; }` below the writes gate (modules whose writes
  are all destructive combine both flags in one condition). The destructive flag does not imply the
  writes flag: on its own it registers nothing. Any new delete, binary upload, or irreversible
  non-edits-workflow write goes below that second line. Catalog creates, updates and state changes
  (activate/deactivate) and `create_external_transaction` sit under the writes gate only.
- **Secrets:** the repo is public. Never log the service account key or access tokens; only read
  them from env. Tests use the committed throwaway key `tests/fixtures/test-only-rsa-private-key.pem`
  (not a real credential).
- **Versions:** the committed version is the placeholder `0.0.0` in `Cargo.toml`, `Cargo.lock` and
  `package.json`; never bump it. A release stamps the real version at build time with
  `scripts/set-version.sh X.Y.Z` (`scripts/check-npm-package.sh` checks both files agree).

## Tests

Integration tests live in `tests/*.rs`, one per tool module, plus `auth.rs`, `client.rs`,
`edits.rs` and `server.rs`; `tests/common/mod.rs` holds the shared harness. Config parsing has unit
tests in `src/config.rs`. Tool tests run the real registry against a wiremock server with a fixed
token (`TokenProvider::fixed("tok")`) and assert the exact request path, query and body.
`releases.rs` asserts the **order and method of every call** in the edits workflow (insert → get →
put → commit, or validate + delete), which is the part most likely to regress. `auth.rs` signs with
the fixture key and asserts the JWT header/claims, both scopes and token caching. Gated modules
assert the **exact list of registered tool names** at each gate level, so a new write tool added
above a gate fails the test; `server.rs` checks the whole registry per gate level, the annotations
and which tools are flagged as returning untrusted text.

## npm package and CI

`package.json` has no dependencies and no scripts. `bin/play-console-mcp.js` resolves
`binaries/<platform>-<arch>/play-console-mcp[.exe]`, spawns it with inherited stdio, forwards
SIGINT/SIGTERM/SIGHUP and mirrors its exit code or signal. `binaries/` is gitignored build output
filled by CI (`linux-x64`, `linux-arm64` as static musl builds, `darwin-x64`, `darwin-arm64`,
`win32-x64`). To try the package locally, build a release binary, copy it to
`binaries/linux-x64/play-console-mcp` (the directory for your platform) and run
`scripts/check-npm-package.sh`; delete `binaries/` afterwards.

## Releasing

Actions > Publish > Run workflow > version (or `gh workflow run publish.yml -f version=X.Y.Z`),
from `main`. It builds all targets through `build.yml` with that version, lays the artifacts out under
`binaries/`, tests, publishes to npm with trusted publishing (retried on Sigstore flakes), then
creates the tag `vX.Y.Z` and the GitHub release with the binaries and `SHA256SUMS`. After publishing
it installs the package with `npx` on Linux, macOS and Windows and checks `initialize` and
`tools/list` (`scripts/smoke-test.mjs`). Tick `dry_run` to build, test, `npm publish --dry-run` and
smoke-test the packed tarball without publishing. Drafting a release in the GitHub UI also publishes
(version = tag without the `v`). Dependabot patch and minor PRs merge themselves once CI passes
(`dependabot-automerge.yml`). Every
action is pinned to a full commit SHA with the version as a trailing comment.
