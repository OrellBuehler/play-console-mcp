#!/usr/bin/env python3
import argparse
import hashlib
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from discovery import load_docs, operations

FIELDS = ("http", "paths", "deprecated", "params", "scopes")


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()[:12]


def flatten(node, path="$"):
    out = set()
    if not isinstance(node, dict):
        return out
    if "$cycle" in node:
        return {f"{path}: see {node['$cycle']}"}
    kind = node.get("type")
    if "properties" in node:
        for name, child in node["properties"].items():
            out |= flatten(child, f"{path}.{name}")
    if "items" in node:
        out |= flatten(node["items"], f"{path}[]")
    if isinstance(node.get("additionalProperties"), dict):
        out |= flatten(node["additionalProperties"], f"{path}{{}}")
    if kind is not None and "properties" not in node and "items" not in node:
        extra = f" enum {sorted(node['enum'])}" if "enum" in node else ""
        out.add(f"{path}: {kind}{extra}{' ' + node['format'] if 'format' in node else ''}")
    elif "properties" in node or "items" in node:
        out.add(f"{path}: {kind}")
    return out


def field_changes(label, old, new):
    a, b = flatten(old), flatten(new)
    lines = [f"{label} +{x}" for x in sorted(b - a)[:25]] + [f"{label} -{x}" for x in sorted(a - b)[:25]]
    if len(b - a) > 25 or len(a - b) > 25:
        lines.append(f"{label} (more fields changed)")
    return lines


def changes(old, new, detail):
    what = []
    for field in ("http", "deprecated", "scopes"):
        if old[field] != new[field]:
            what.append(f"{field} {old[field]} → {new[field]}")
    if old["paths"] != new["paths"]:
        what.append(f"path {old['paths']} → {new['paths']}")
    if old["params"] != new["params"]:
        added = sorted(set(new["params"]) - set(old["params"]))
        removed = sorted(set(old["params"]) - set(new["params"]))
        what.append("params" + (f" +{added}" if added else "") + (f" -{removed}" if removed else ""))
    for field in ("request", "response"):
        if digest(old[field]) != digest(new[field]):
            what += field_changes(field, old[field], new[field]) if detail else [f"{field} schema"]
    return what


def report(pinned, other, used):
    old, new = operations([pinned]), operations([other])
    added = sorted(new.keys() - old.keys())
    removed = sorted(old.keys() - new.keys())
    changed = {k: changes(old[k], new[k], k in used) for k in sorted(old.keys() & new.keys())}
    changed = {k: v for k, v in changed.items() if v}
    used_removed = [k for k in removed if k in used]
    used_changed = {k: v for k, v in changed.items() if k in used}
    name = pinned["name"]
    lines = [
        f"### {name} {pinned['version']}: revision {pinned['revision']} → {other['revision']}",
        "",
        f"{len(added)} added, {len(removed)} removed, {len(changed)} changed methods.",
        "",
    ]
    if used_removed or used_changed:
        lines += ["**Methods the tools use that changed:**", ""]
        lines += [f"- `{k}` removed (tools: {', '.join(used[k])})" for k in used_removed]
        for k, v in used_changed.items():
            lines += [f"- `{k}` (tools: {', '.join(used[k])})"] + [f"  - {item}" for item in v]
        lines.append("")
    else:
        lines += ["No method the tools use changed.", ""]
    for title, keys in (("Added", added), ("Removed", [k for k in removed if k not in used])):
        if keys:
            lines += [f"<details><summary>{title} ({len(keys)})</summary>", ""]
            lines += [f"- `{k}`" + (f": {new[k]['http']} {new[k]['paths'][0]}" if title == "Added" else "") for k in keys]
            lines += ["", "</details>", ""]
    other_changed = [k for k in changed if k not in used]
    if other_changed:
        lines += [f"<details><summary>Changed, not used by the tools ({len(other_changed)})</summary>", ""]
        lines += [f"- `{k}`: {'; '.join(changed[k])}" for k in other_changed] + ["", "</details>", ""]
    surface = bool(used_removed or used_changed or added or removed)
    return "\n".join(lines), surface


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--pinned", action="append", required=True)
    parser.add_argument("--compare", action="append", required=True)
    parser.add_argument("--used", default="target/api/endpoints.json")
    parser.add_argument("--out")
    parser.add_argument("--github-output")
    args = parser.parse_args()
    used = {e["id"]: e["tools"] for e in json.load(open(args.used))}
    sections = [f"## Google Play API drift ({len(used)} methods used by the tools)", ""]
    surface_changed = False
    revision_changed = False
    for pinned, other in zip(load_docs(args.pinned), load_docs(args.compare)):
        text, surface = report(pinned, other, used)
        sections.append(text)
        surface_changed |= surface
        revision_changed |= pinned["revision"] != other["revision"]
    text = "\n".join(sections)
    print(text)
    if args.out:
        open(args.out, "w").write(text + "\n")
    if args.github_output:
        with open(args.github_output, "a") as out:
            out.write(f"surface_changed={'true' if surface_changed else 'false'}\n")
            out.write(f"revision_changed={'true' if revision_changed else 'false'}\n")


if __name__ == "__main__":
    main()
