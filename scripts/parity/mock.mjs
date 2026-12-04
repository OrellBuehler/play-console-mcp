import { createServer } from "node:http";

const EDIT_ID = "edit-1";

const defaults = [
  { method: "POST", path: /\/edits$/, response: { id: EDIT_ID } },
  { method: "DELETE", path: /\/edits\/[^/]+$/, response: "" },
  { method: "POST", path: /\/edits\/[^/]+:(validate|commit)$/, response: {} },
];

const matches = (route, method, path) =>
  route.method === method &&
  (route.path instanceof RegExp ? route.path.test(path) : route.path === path);

export async function startMock() {
  let routes = [];
  let log = [];
  const tokenRequests = [];

  const server = createServer((req, reply) => {
    const chunks = [];
    req.on("data", (d) => chunks.push(d));
    req.on("end", () => {
      const body = Buffer.concat(chunks);
      const url = new URL(req.url, "http://mock");
      const send = (status, payload) => {
        const text =
          payload === undefined || payload === ""
            ? ""
            : typeof payload === "string"
              ? payload
              : JSON.stringify(payload);
        reply.writeHead(status, text ? { "Content-Type": "application/json" } : {});
        reply.end(text);
      };

      if (url.pathname === "/token") {
        tokenRequests.push({
          contentType: req.headers["content-type"],
          form: Object.fromEntries(new URLSearchParams(body.toString())),
        });
        return send(200, { access_token: "mock-token", expires_in: 3600 });
      }

      log.push({
        method: req.method,
        url: url.pathname + url.search,
        authorization: req.headers.authorization,
        accept: req.headers.accept,
        contentType: req.headers["content-type"],
        body: body.toString("utf8"),
      });

      const route = [...routes, ...defaults].find((r) => matches(r, req.method, url.pathname));
      if (!route) return send(404, { error: `no fixture for ${req.method} ${url.pathname}` });
      let response = route.response;
      if (Array.isArray(response)) {
        route.hits = (route.hits ?? 0) + 1;
        response = response[Math.min(route.hits, response.length) - 1];
      }
      if (response && typeof response === "object" && "status" in response && "body" in response) {
        return send(response.status, response.body);
      }
      send(200, response);
    });
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = `http://127.0.0.1:${server.address().port}`;

  return {
    origin,
    tokenRequests,
    setCase(next) {
      routes = next.map((r) => ({ ...r, hits: 0 }));
      log = [];
    },
    take() {
      const out = log;
      log = [];
      return out;
    },
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}
