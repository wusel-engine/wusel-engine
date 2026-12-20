#!/usr/bin/env bash
# Write the release version into Cargo.toml's [workspace.package].
set -euo pipefail
v=$1
awk -v v="$v" '
  /^\[/ { section = $0 }
  section == "[workspace.package]" && /^version = / { print "version = \"" v "\""; next }
  { print }
' Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml
grep -m1 -A2 '^\[workspace.package\]' Cargo.toml
