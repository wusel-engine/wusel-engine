#!/usr/bin/env bash
# The release version: major.minor from Cargo.toml, the patch counts the
# commits of main (it only grows, so no version repeats).
#   version.sh          → 0.3.42
#   version.sh code     → the Android versionCode (grows with every release)
set -euo pipefail
base=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\([0-9]*\)\.\([0-9]*\).*/\1.\2/p}' Cargo.toml | head -n1)
patch=$(git rev-list --count HEAD)
if [ "${1:-}" = code ]; then
  major=${base%%.*} minor=${base#*.}
  echo $((major * 10000000 + minor * 100000 + patch))
else
  echo "$base.$patch"
fi
