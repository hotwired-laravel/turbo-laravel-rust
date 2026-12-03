#!/usr/bin/env sh
# Prints the `app-skills` directory of the installed turbo-laravel crate, which holds the references
# the Turbo skills point to. Managed by turbo-laravel: run `laravel turbo:skills` to update it.
set -eu

host=$(rustc -vV | awk '/^host:/ { print $2 }')

meta=$(cargo metadata --format-version 1 --offline --filter-platform "$host" 2>/dev/null || cargo metadata --format-version 1 --filter-platform "$host")

printf '%s' "$meta" | python3 -c '
import json, os, sys
meta = json.load(sys.stdin)
for pkg in meta["packages"]:
    if pkg["name"] == "turbo-laravel":
        print(os.path.join(os.path.dirname(pkg["manifest_path"]), "app-skills"))
        sys.exit(0)
sys.exit("turbo-laravel package not found in cargo metadata")
'
