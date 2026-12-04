import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));

export const fixture = (name) => join(here, "files", name);

export const res = (status, body) => ({ status, body });

const route = (method) => (path, response) => ({ method, path, response });

export const get = route("GET");
export const post = route("POST");
export const put = route("PUT");
export const patch = route("PATCH");
export const del = route("DELETE");

export const c = (tool, args = {}, routes = [], label = "") => ({ tool, args, routes, label });

export const APP = "/androidpublisher/v3/applications/com.acme.app";
export const REPORTING = "/v1beta1";
export const EDIT = `${APP}/edits/edit-1`;
