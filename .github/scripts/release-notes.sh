#!/usr/bin/env bash
# The player-facing notes of a release: the `Changelog:` trailers of every
# commit since the last release, one line each. A release without any says
# so briefly.
set -euo pipefail
last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
range=${last:+$last..}HEAD
lines=$(git log "$range" --no-merges --format='%(trailers:key=Changelog,valueonly,separator=%x0A)' | sed '/^\s*$/d' | awk '!seen[$0]++')
if [ -z "$lines" ]; then
  echo "Small fixes and improvements."
else
  echo "$lines" | sed 's/^/- /'
fi
