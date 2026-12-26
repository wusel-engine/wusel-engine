#!/usr/bin/env bash
# The Warpzone release whose `wz` publishes: the one that warpzone/Cargo.toml pins, but at least the
# first that can link to files in a GitHub release.
set -euo pipefail
pinned=$(sed -n 's/^warpzone-core = .*tag = "\(v[^"]*\)".*/\1/p' warpzone/Cargo.toml)
printf '%s\n' v0.3.94 "$pinned" | sort -V | tail -1
