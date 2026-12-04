#!/usr/bin/env node
import { generateKeyPairSync } from "node:crypto";
import { existsSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { startMock } from "./parity/mock.mjs";
import { Rpc } from "./parity/rpc.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};

if (flag("--help")) {
  console.log(`usage: node scripts/parity.mjs [--rust <binary>] [--only <substring>] [--verbose] [--strict]
  --rust     Rust binary (default: target/release/play-console-mcp, else target/debug/play-console-mcp)
  --only     only tools whose name or case file contains the substring
  --verbose  print every difference in full
  --strict   exit 1 when a tool is missing in Rust (default: only real mismatches fail)`);
  process.exit(0);
}

const rustBinary =
  option("--rust") ??
  ["target/release/play-console-mcp", "target/debug/play-console-mcp"]
    .map((p) => join(root, p))
    .find(existsSync);
const nodeEntry = join(root, "dist/index.js");
const only = option("--only");
const verbose = flag("--verbose");

if (!rustBinary || !existsSync(rustBinary)) {
  console.error("Rust binary not found: run `cargo build --release` or pass --rust");
  process.exit(2);
}
if (!existsSync(nodeEntry)) {
  console.error("dist/index.js not found: run `npm run build` first");
  process.exit(2);
}

const { privateKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
const serviceAccountKey = JSON.stringify({
  type: "service_account",
  client_email: "parity-bot@example.iam.gserviceaccount.com",
  private_key: privateKey.export({ type: "pkcs8", format: "pem" }).toString(),
  private_key_id: "parity-key",
});

const MODES = {
  read: {},
  writes: { GOOGLE_PLAY_ALLOW_WRITES: "1" },
  all: { GOOGLE_PLAY_ALLOW_WRITES: "1", GOOGLE_PLAY_ALLOW_DESTRUCTIVE: "1" },
  "destructive-only": { GOOGLE_PLAY_ALLOW_DESTRUCTIVE: "1" },
};

const canon = (value, key) => {
  if (Array.isArray(value)) {
    const items = value.map((v) => canon(v));
    return key === "required" ? items.sort() : items;
  }
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((k) => [k, canon(value[k], k)]),
    );
  }
  return value;
};
const same = (a, b) => JSON.stringify(canon(a)) === JSON.stringify(canon(b));

const firstDiff = (a, b, path = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return null;
  if (
    a &&
    b &&
    typeof a === "object" &&
    typeof b === "object" &&
    Array.isArray(a) === Array.isArray(b)
  ) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = firstDiff(a[k], b[k], `${path}/${k}`);
      if (d) return d;
    }
  }
  return `${path || "/"}: node=${JSON.stringify(a)} rust=${JSON.stringify(b)}`;
};

const parseMaybe = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
};

const baseEnv = (mock) => ({
  PATH: process.env.PATH,
  HOME: process.env.HOME,
  GOOGLE_SERVICE_ACCOUNT_KEY: serviceAccountKey,
  GOOGLE_PLAY_PACKAGE_NAME: "com.acme.app",
  GOOGLE_PLAY_DEVELOPER_ID: "1234567890",
  PARITY_MOCK_ORIGIN: mock.origin,
  PLAY_CONSOLE_MCP_MOCK_ORIGIN: mock.origin,
});

async function startSide(kind, mode) {
  const mock = await startMock();
  const env = { ...baseEnv(mock), ...MODES[mode] };
  const rpc =
    kind === "node"
      ? new Rpc(
          process.execPath,
          ["--import", join(root, "scripts/parity/preload.mjs"), nodeEntry],
          env,
        )
      : new Rpc(rustBinary, [], env);
  const init = await rpc.initialize();
  const listed = await rpc.request("tools/list");
  return { kind, mode, mock, rpc, init, tools: listed.result?.tools ?? [] };
}

async function stopSide(side) {
  await side.rpc.close();
  await side.mock.close();
}

async function call(side, tool, toolArgs, routes = []) {
  side.mock.setCase(routes);
  const message = await side.rpc.request("tools/call", { name: tool, arguments: toolArgs });
  const log = side.mock.take().map((entry) => ({ ...entry, body: parseMaybe(entry.body) }));
  return { message, log };
}

const textOf = (message) => message.result?.content?.[0]?.text;

const CONCURRENT = new Set(["get_vitals_freshness"]);
const sorted = (log) => log.map((entry) => JSON.stringify(canon(entry))).sort();

function compareCalls(a, b, tool) {
  const strip = ({ id, jsonrpc, ...rest }) => rest;
  const nodeText = textOf(a.message);
  const rustText = textOf(b.message);
  const messageSame = same(strip(a.message), strip(b.message));
  const textSame = nodeText === rustText;
  const jsonSame = same(parseMaybe(nodeText), parseMaybe(rustText));
  const logSame = CONCURRENT.has(tool) ? same(sorted(a.log), sorted(b.log)) : same(a.log, b.log);
  const problems = [];
  if (!(
    messageSame ||
    (jsonSame &&
      same({ ...strip(a.message), result: undefined }, { ...strip(b.message), result: undefined }))
  ))
    problems.push(
      `response: node=${JSON.stringify(strip(a.message))} rust=${JSON.stringify(strip(b.message))}`,
    );
  else if (!jsonSame) problems.push(`response text differs: node=${nodeText} rust=${rustText}`);
  if (!logSame) problems.push(`upstream requests: ${firstDiff(canon(a.log), canon(b.log))}`);
  return { ok: problems.length === 0, keyOrderOnly: problems.length === 0 && !textSame, problems };
}

function badArguments(schema) {
  const out = [{ label: "empty", value: {} }];
  for (const [name, prop] of Object.entries(schema.properties ?? {})) {
    const bad = [];
    const t = prop.type;
    if (prop.enum) bad.push(["enum", "__bad__"], ["enum-type", 5]);
    if (t === "string") {
      bad.push(["type", 123]);
      if (prop.minLength >= 1) bad.push(["minLength", ""]);
      if (prop.maxLength != null && prop.maxLength < 5000)
        bad.push(["maxLength", "x".repeat(prop.maxLength + 1)]);
    } else if (t === "integer" || t === "number") {
      bad.push(["type", "x"]);
      if (t === "integer") bad.push(["int", 1.5]);
      if (prop.minimum != null && prop.minimum > -1e15) bad.push(["minimum", prop.minimum - 1]);
      if (prop.maximum != null && prop.maximum < 1e15) bad.push(["maximum", prop.maximum + 1]);
      if (prop.exclusiveMinimum != null) bad.push(["exclusiveMinimum", prop.exclusiveMinimum]);
      if (prop.exclusiveMaximum != null) bad.push(["exclusiveMaximum", prop.exclusiveMaximum]);
    } else if (t === "boolean") bad.push(["type", "x"]);
    else if (t === "array") {
      bad.push(["type", "x"], ["null", null]);
      if (prop.minItems >= 1) bad.push(["minItems", []]);
      if (prop.items?.type === "string") bad.push(["item", [1]]);
      if (prop.items?.type === "object") bad.push(["item", [{}]]);
    } else if (t === "object") bad.push(["type", 5], ["array", []]);
    for (const [label, value] of bad)
      out.push({ label: `${name}:${label}`, value: { [name]: value } });
  }
  return out;
}

const pad = (s, n) => String(s).padEnd(n);
const failures = [];
const fail = (where, detail) => failures.push({ where, detail });

async function main() {
  const caseDir = join(root, "scripts/parity/cases");
  const cases = [];
  for (const file of readdirSync(caseDir)
    .filter((f) => f.endsWith(".mjs"))
    .sort()) {
    const loaded = (await import(pathToFileURL(join(caseDir, file)))).default;
    for (const item of loaded) cases.push({ ...item, file });
  }

  const sides = {};
  const modeSummary = [];
  for (const mode of Object.keys(MODES)) {
    sides[mode] = { node: await startSide("node", mode), rust: await startSide("rust", mode) };
  }

  const initNode = sides.all.node.init.result;
  const initRust = sides.all.rust.init.result;
  const stripVersion = (r) => ({ ...r, serverInfo: { ...r.serverInfo, version: "<ignored>" } });
  const initSame = same(stripVersion(initNode), stripVersion(initRust));
  if (!initSame)
    fail("initialize", firstDiff(canon(stripVersion(initNode)), canon(stripVersion(initRust))));

  const strip = (tool) => {
    const { execution, ...rest } = tool;
    return rest;
  };
  const rows = new Map();
  const row = (name) => {
    if (!rows.has(name)) rows.set(name, { name });
    return rows.get(name);
  };

  for (const mode of Object.keys(MODES)) {
    const nodeTools = sides[mode].node.tools;
    const rustTools = sides[mode].rust.tools;
    const nodeNames = nodeTools.map((t) => t.name);
    const rustNames = rustTools.map((t) => t.name);
    const rustSet = new Set(rustNames);
    const nodeSet = new Set(nodeNames);
    const missing = nodeNames.filter((n) => !rustSet.has(n));
    const extra = rustNames.filter((n) => !nodeSet.has(n));
    const matching = nodeTools.filter((t) => {
      const r = rustTools.find((x) => x.name === t.name);
      return r && same(strip(t), strip(r));
    });
    modeSummary.push({
      mode,
      node: nodeNames.length,
      rust: rustNames.length,
      matching: matching.length,
      missing: missing.length,
      extra,
    });
    for (const name of extra) fail(`tools/list[${mode}]`, `extra in Rust: ${name}`);
    const common = nodeNames.filter((n) => rustSet.has(n));
    if (JSON.stringify(common) !== JSON.stringify(rustNames.filter((n) => nodeSet.has(n))))
      fail(`tools/list[${mode}]`, "tool order differs among shared tools");

    for (const tool of nodeTools) {
      const r = row(tool.name);
      r.gate ??= mode;
      r.nodeModes = [...(r.nodeModes ?? []), mode];
      const other = rustTools.find((x) => x.name === tool.name);
      r.rustModes = [...(r.rustModes ?? []), ...(other ? [mode] : [])];
      if (mode === "all") {
        r.node = true;
        r.rust = Boolean(other);
        if (other) {
          const a = strip(tool);
          const b = strip(other);
          r.desc = a.description === b.description;
          r.annotations = same(a.annotations, b.annotations);
          r.schema = same(a.inputSchema, b.inputSchema);
          if (!r.desc) fail(`${tool.name} description`, firstDiff(a.description, b.description));
          if (!r.annotations)
            fail(`${tool.name} annotations`, firstDiff(canon(a.annotations), canon(b.annotations)));
          if (!r.schema)
            fail(`${tool.name} schema`, firstDiff(canon(a.inputSchema), canon(b.inputSchema)));
          const extraKeys = Object.keys(b).filter((k) => !(k in a));
          if (extraKeys.length) fail(`${tool.name} fields`, `extra Rust fields: ${extraKeys}`);
        }
      }
    }
  }

  const nodeAll = sides.all.node;
  const rustAll = sides.all.rust;
  const rustAllNames = new Set(rustAll.tools.map((t) => t.name));

  for (const t of nodeAll.tools) {
    const r = row(t.name);
    r.gating = r.rust ? JSON.stringify(r.nodeModes) === JSON.stringify(r.rustModes) : undefined;
    if (r.rust && !r.gating)
      fail(`${t.name} gating`, `node listed in ${r.nodeModes}, rust in ${r.rustModes}`);
  }

  const selected = (name, file = "") => !only || name.includes(only) || file.includes(only);

  for (const t of nodeAll.tools) {
    if (!selected(t.name) || !rustAllNames.has(t.name)) continue;
    const r = row(t.name);
    let ok = 0;
    let total = 0;
    for (const bad of badArguments(t.inputSchema)) {
      total++;
      const a = await call(nodeAll, t.name, bad.value);
      const b = await call(rustAll, t.name, bad.value);
      const result = compareCalls(a, b, t.name);
      if (result.ok) ok++;
      else fail(`${t.name} validation [${bad.label}]`, result.problems.join("; "));
    }
    r.validation = `${ok}/${total}`;
  }

  for (const item of cases) {
    if (!selected(item.tool, item.file)) continue;
    const r = row(item.tool);
    r.calls ??= { ok: 0, total: 0, skipped: 0 };
    const label = `${item.tool}${item.label ? ` (${item.label})` : ""}`;
    if (!rustAllNames.has(item.tool)) {
      r.calls.skipped++;
      continue;
    }
    if (!nodeAll.tools.some((t) => t.name === item.tool)) {
      fail(`${label} call`, "tool is not listed by the original");
      continue;
    }
    r.calls.total++;
    const a = await call(nodeAll, item.tool, item.args, item.routes);
    const b = await call(rustAll, item.tool, item.args, item.routes);
    const result = compareCalls(a, b, item.tool);
    if (result.ok) r.calls.ok++;
    else fail(`${label} call`, result.problems.join("; "));

    const readNode = sides.read.node;
    if (!readNode.tools.some((t) => t.name === item.tool)) {
      const x = await call(readNode, item.tool, item.args, item.routes);
      const y = await call(sides.read.rust, item.tool, item.args, item.routes);
      const gated = compareCalls(x, y, item.tool);
      if (!gated.ok) fail(`${label} call in read-only mode`, gated.problems.join("; "));
    }
  }

  const tokenOf = (side) => side.mock.tokenRequests[0];
  const decode = (part) => JSON.parse(Buffer.from(part, "base64url").toString("utf8"));
  const shape = (req) => {
    const [h, p] = req.form.assertion.split(".");
    const claims = decode(p);
    return {
      contentType: req.contentType,
      grant: req.form.grant_type,
      header: decode(h),
      claims: { ...claims, iat: typeof claims.iat, exp: claims.exp - claims.iat },
    };
  };
  const tokenSame =
    tokenOf(nodeAll) && tokenOf(rustAll)
      ? same(shape(tokenOf(nodeAll)), shape(tokenOf(rustAll)))
      : false;
  if (!tokenSame)
    fail(
      "token exchange",
      `node=${JSON.stringify(tokenOf(nodeAll) && shape(tokenOf(nodeAll)))} rust=${JSON.stringify(tokenOf(rustAll) && shape(tokenOf(rustAll)))}`,
    );
  const tokenCounts = [nodeAll, rustAll].map((s) => s.mock.tokenRequests.length);

  const startup = { node: nodeAll.rpc.startupMs, rust: rustAll.rpc.startupMs };
  for (const mode of Object.keys(MODES))
    for (const kind of ["node", "rust"]) await stopSide(sides[mode][kind]);

  const startupChecks = await runStartupChecks();

  report({ rows, modeSummary, initSame, tokenSame, tokenCounts, startup, startupChecks, nodeAll });
}

async function runStartupChecks() {
  const results = [];
  const run = async (label, envExtra, withKey) => {
    const outcome = {};
    for (const kind of ["node", "rust"]) {
      const mock = await startMock();
      const env = { PATH: process.env.PATH, HOME: process.env.HOME, ...envExtra };
      if (withKey) {
        env.GOOGLE_SERVICE_ACCOUNT_KEY = serviceAccountKey;
        env.PARITY_MOCK_ORIGIN = mock.origin;
        env.PLAY_CONSOLE_MCP_MOCK_ORIGIN = mock.origin;
      }
      const rpc =
        kind === "node"
          ? new Rpc(
              process.execPath,
              ["--import", join(root, "scripts/parity/preload.mjs"), nodeEntry],
              env,
            )
          : new Rpc(rustBinary, [], env);
      if (withKey) {
        await rpc.initialize();
        await rpc.close();
        outcome[kind] = { stderr: rpc.stderr, code: (await rpc.exit).code };
      } else {
        outcome[kind] = { code: (await rpc.exit).code, stderr: rpc.stderr };
        rpc.proc.stdin.end();
      }
      await mock.close();
    }
    const ok =
      outcome.node.stderr === outcome.rust.stderr && outcome.node.code === outcome.rust.code;
    results.push({ label, ok, node: outcome.node, rust: outcome.rust });
    if (!ok)
      fail(
        `startup: ${label}`,
        `node=${JSON.stringify(outcome.node)} rust=${JSON.stringify(outcome.rust)}`,
      );
  };
  await run("no service account key (stderr + exit code)", {}, false);
  await run(
    "destructive without writes (stderr warning)",
    { GOOGLE_PLAY_ALLOW_DESTRUCTIVE: "1" },
    true,
  );
  return results;
}

function report({
  rows,
  modeSummary,
  initSame,
  tokenSame,
  tokenCounts,
  startup,
  startupChecks,
  nodeAll,
}) {
  const mark = (v) => (v === undefined ? "-" : v ? "ok" : "DIFF");
  const list = [...rows.values()].filter((r) => r.node);
  console.log("\ntools (original listed with writes+destructive on):");
  console.log(
    [
      pad("tool", 36),
      pad("gate", 17),
      pad("rust", 8),
      pad("gating", 7),
      pad("schema", 7),
      pad("descr", 6),
      pad("annot", 6),
      pad("valid", 7),
      "calls",
    ].join(" "),
  );
  for (const r of list) {
    const calls = r.calls
      ? r.calls.total || r.calls.skipped
        ? `${r.calls.ok}/${r.calls.total}${r.calls.skipped ? ` (${r.calls.skipped} skipped)` : ""}`
        : "no cases"
      : "no cases";
    console.log(
      [
        pad(r.name, 36),
        pad(r.gate, 17),
        pad(r.rust ? "listed" : "MISSING", 8),
        pad(mark(r.gating), 7),
        pad(mark(r.schema), 7),
        pad(mark(r.desc), 6),
        pad(mark(r.annotations), 6),
        pad(r.validation ?? "-", 7),
        r.rust ? calls : "missing in Rust",
      ].join(" "),
    );
  }

  console.log("\ntools/list per gating mode:");
  for (const m of modeSummary) {
    console.log(
      `  ${pad(m.mode, 17)} original ${pad(m.node, 3)} rust ${pad(m.rust, 3)} identical ${pad(m.matching, 3)} missing in Rust ${pad(m.missing, 3)} extra in Rust ${m.extra.length}`,
    );
  }

  console.log("\nother checks:");
  console.log(`  initialize (serverInfo.version ignored): ${mark(initSame)}`);
  console.log(
    `  token exchange request (header, claims, form): ${mark(tokenSame)}; token requests node=${tokenCounts[0]} rust=${tokenCounts[1]}`,
  );
  for (const s of startupChecks) console.log(`  startup, ${s.label}: ${mark(s.ok)}`);
  console.log(
    `  time to initialize response: node ${startup.node.toFixed(0)} ms, rust ${startup.rust.toFixed(0)} ms`,
  );
  console.log(
    "  note: tool field `execution` (taskSupport forbidden, emitted by the TS SDK) is not compared: rmcp has no such field",
  );

  const missing = list.filter((r) => !r.rust).length;
  const matched = list.filter(
    (r) => r.rust && r.schema && r.desc && r.annotations && r.gating,
  ).length;
  console.log(
    `\nsummary: ${list.length} tools in original (all gates), ${list.length - missing} listed in Rust, ${matched} identical (schema+description+annotations+gating), ${missing} missing in Rust`,
  );

  if (failures.length) {
    console.log(`\n${failures.length} difference(s):`);
    const limit = verbose ? failures.length : 40;
    for (const f of failures.slice(0, limit))
      console.log(`  - ${f.where}: ${verbose ? f.detail : String(f.detail).slice(0, 400)}`);
    if (failures.length > limit)
      console.log(`  ... ${failures.length - limit} more (use --verbose)`);
  } else console.log("\nno differences");

  const strict = flag("--strict") && missing > 0;
  process.exit(failures.length || strict ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
