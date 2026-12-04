const origin = process.env.PARITY_MOCK_ORIGIN;
const hosts = new Set([
  "androidpublisher.googleapis.com",
  "playdeveloperreporting.googleapis.com",
  "oauth2.googleapis.com",
]);
const realFetch = globalThis.fetch;

globalThis.fetch = (input, init) => {
  const url = new URL(
    typeof input === "string" || input instanceof URL ? String(input) : input.url,
  );
  if (origin && hosts.has(url.host)) {
    const target = new URL(origin);
    url.protocol = target.protocol;
    url.host = target.host;
    return realFetch(url.toString(), init);
  }
  return realFetch(input, init);
};
