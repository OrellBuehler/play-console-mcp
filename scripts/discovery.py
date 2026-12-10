import json
import re

METHODS = ("GET", "POST", "PUT", "PATCH", "DELETE")
DROP = ("description", "enumDescriptions", "annotations", "id")


def load_version(path):
    pins = {}
    for line in open(path):
        line = line.strip()
        if line:
            name, version, revision = line.split()
            pins[name] = (version, revision)
    return pins


def walk(resource):
    for method in resource.get("methods", {}).values():
        yield method
    for child in resource.get("resources", {}).values():
        yield from walk(child)


def resolve(doc, node, stack=()):
    if isinstance(node, dict):
        if "$ref" in node:
            name = node["$ref"]
            if name in stack:
                return {"$cycle": name}
            return resolve(doc, doc.get("schemas", {}).get(name, {}), stack + (name,))
        return {k: resolve(doc, v, stack) for k, v in node.items() if k not in DROP}
    if isinstance(node, list):
        return [resolve(doc, v, stack) for v in node]
    return node


def variable_regex(name, params):
    pattern = params.get(name, {}).get("pattern")
    if pattern:
        return pattern.removeprefix("^").removesuffix("$")
    return None


def template_regex(template, params):
    out = ""
    for part in re.split(r"(\{[^}]+\})", template.lstrip("/")):
        if part.startswith("{"):
            name = part.strip("{}+")
            out += variable_regex(name, params) or (".+" if part.startswith("{+") else "[^/:]+")
        else:
            out += re.escape(part)
    return re.compile(out)


def specificity(template, params):
    score = len(re.sub(r"\{[^}]+\}", "", template))
    for name in re.findall(r"\{\+?([^}]+)\}", template):
        pattern = variable_regex(name, params)
        if pattern:
            score += len(re.sub(r"[^A-Za-z0-9]", "", pattern))
    return score


def operations(docs):
    ops = {}
    for doc in docs:
        globals_ = set(doc.get("parameters", {}))
        for method in walk(doc):
            paths = [method["path"]]
            for protocol in method.get("mediaUpload", {}).get("protocols", {}).values():
                if protocol["path"].startswith("/upload/"):
                    paths.append(protocol["path"])
            params = {
                name: p
                for name, p in method.get("parameters", {}).items()
            }
            ops[method["id"]] = {
                "id": method["id"],
                "http": method["httpMethod"],
                "paths": paths,
                "path_params": params,
                "query": {n for n, p in params.items() if p.get("location") == "query"} | globals_,
                "deprecated": bool(method.get("deprecated")),
                "params": sorted(
                    f"{p.get('location')}:{n}{'!' if p.get('required') else ''}:{p.get('type')}{p.get('enum', '')}"
                    for n, p in params.items()
                ),
                "request": resolve(doc, method.get("request", {})),
                "response": resolve(doc, method.get("response", {})),
                "uploads": len(paths) > 1,
                "scopes": method.get("scopes", []),
            }
    return ops


def match(ops, http, path):
    path = path.lstrip("/")
    best = None
    for op in ops.values():
        if op["http"] != http:
            continue
        for template in op["paths"]:
            if template_regex(template, op["path_params"]).fullmatch(path):
                score = specificity(template, op["path_params"])
                if best is None or score > best[0]:
                    best = (score, op["id"])
    return best[1] if best else None


def load_docs(paths):
    return [json.load(open(p)) for p in paths]
