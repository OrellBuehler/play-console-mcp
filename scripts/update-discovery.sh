#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
OUT="${1:-api}"
mkdir -p "$OUT"

fetch() {
	curl -fsSL --retry 3 "https://$1.googleapis.com/\$discovery/rest?version=$2" -o "$OUT/$3.json"
	echo "$1 $2 $(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['revision'])" "$OUT/$3.json")"
}

{
	fetch androidpublisher v3 androidpublisher-v3
	fetch playdeveloperreporting v1beta1 playdeveloperreporting-v1beta1
	fetch playcustomapp v1 playcustomapp-v1
} > "$OUT/discovery.version"

cat "$OUT/discovery.version"
