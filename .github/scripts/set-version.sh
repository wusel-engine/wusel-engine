#!/usr/bin/env bash
# Write the release version into Cargo.toml's [workspace.package].
set -euo pipefail
v=$1
sed -i.bak "/^\[workspace.package\]/,/^\[/{s/^version = \".*\"/version = \"$v\"/}" Cargo.toml
rm -f Cargo.toml.bak
grep -m1 -A2 '^\[workspace.package\]' Cargo.toml
