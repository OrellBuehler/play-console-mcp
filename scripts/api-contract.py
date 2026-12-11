#!/usr/bin/env python3
import argparse
import fnmatch
import json
import os
import sys
from urllib.parse import parse_qsl

sys.path.insert(0, os.path.dirname(__file__))
from discovery import load_docs, load_version, match, operations

GAPS = "spec gaps"
DOCS = {
    "androidpublisher": "api/androidpublisher-v3.json",
    "playdeveloperreporting": "api/playdeveloperreporting-v1beta1.json",
    "playcustomapp": "api/playcustomapp-v1.json",
}


def read_scope(path):
    rules = []
    section = None
    for line in open(path):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("["):
            section = line.strip("[]")
            continue
        rules.append((section, line))
    return rules


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--log", default="target/api/requests.log")
    parser.add_argument("--scope", default="api-scope.txt")
    parser.add_argument("--version", default="api/discovery.version")
    parser.add_argument("--out", default="target/api/endpoints.json")
    parser.add_argument("--summary")
    args = parser.parse_args()

    pins = load_version(args.version)
    docs = load_docs(DOCS.values())
    problems = []
    for (name, path), doc in zip(DOCS.items(), docs):
        pinned = pins.get(name)
        if pinned != (doc["version"], doc["revision"]):
            problems.append(f"{path} is {doc['version']} revision {doc['revision']}, {args.version} says {pinned}")
    ops = operations(docs)
    rules = read_scope(args.scope)
    tools = {}
    used = {}

    for line in open(args.log):
        tool, method, path, query = line.rstrip("\n").split("\t")
        tools.setdefault(tool, 0)
        if not method:
            continue
        tools[tool] += 1
        op_id = match(ops, method, path)
        if op_id is None:
            problems.append(f"{tool}: {method} {path} is not in the discovery documents")
            continue
        used.setdefault(op_id, set()).add(tool)
        op = ops[op_id]
        if op["deprecated"]:
            problems.append(f"{tool}: {op_id} is deprecated")
        for name, _ in parse_qsl(query, keep_blank_values=True):
            if name not in op["query"]:
                problems.append(f"{tool}: {op_id} has no query parameter {name}")

    for tool, calls in tools.items():
        if calls == 0:
            problems.append(f"{tool}: no test calls it, so its endpoints are unknown")

    excluded = {}
    uncovered = []
    hits = {rule: 0 for rule in rules if rule[0] != GAPS}
    for op_id in ops:
        if op_id in used:
            continue
        rule = next((r for r in hits if fnmatch.fnmatchcase(op_id, r[1])), None)
        if rule:
            hits[rule] += 1
            excluded[op_id] = rule[0]
        else:
            uncovered.append(op_id)
    for rule, count in hits.items():
        if count == 0:
            problems.append(f"{args.scope}: {rule[1]} matches no operation without a tool")
    for op_id in sorted(uncovered):
        problems.append(f"{op_id} has no tool and is not listed in {args.scope}")

    known = {line for section, line in rules if section == GAPS}
    problems = sorted(set(problems))
    stale = known - set(problems)
    problems = [p for p in problems if p not in known] + [f"{args.scope}: known problem no longer occurs: {p}" for p in sorted(stale)]

    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)
    json.dump(
        [{"id": i, "tools": sorted(t)} for i, t in sorted(used.items())],
        open(args.out, "w"),
        indent=1,
    )

    counts = {}
    for section in excluded.values():
        counts[section] = counts.get(section, 0) + 1
    revisions = ", ".join(f"{d['name']} {d['version']} rev {d['revision']}" for d in docs)
    lines = [
        f"## Google Play API coverage ({revisions})",
        "",
        ", ".join(
            [f"{len(ops)} operations: {len(used)} used by {len(tools)} tools"]
            + [f"{n} {s}" for s, n in sorted(counts.items())]
            + [f"{len(uncovered)} unaccounted for."]
        ),
        "",
    ]
    if problems:
        lines += [f"**{len(problems)} problems**", ""] + [f"- {p}" for p in problems] + [""]
    text = "\n".join(lines)
    print(text)
    if args.summary:
        open(args.summary, "a").write(text + "\n")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
