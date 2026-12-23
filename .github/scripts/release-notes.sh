#!/usr/bin/env bash
# The player-facing notes of a release: the `Changelog:` lines of every
# commit since the last release, wherever they stand in its message (git
# itself takes only those of the last paragraph). A line that was wrapped goes
# on until an empty line or the next `Name:`. A release without any says
# so briefly. The first release of a new major.minor (0.4, …) has notes
# written by hand, if there are any: .github/release-notes/<major.minor>.md
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
base=$("$here/version.sh"); base=${base%.*}
if [ -f "$here/../release-notes/$base.md" ] && [[ "$last" != "v$base."* ]]; then
  cat "$here/../release-notes/$base.md"
  exit 0
fi
range=${last:+$last..}HEAD
lines=$(git log "$range" --no-merges --format='%B%n' | awk '
  function out() { if (note != "" && !seen[note]++) print note; note = ""; on = 0 }
  /^Changelog:/ { out(); note = $0; sub(/^Changelog:[ \t]*/, "", note); on = 1; next }
  on && (/^[ \t\r]*$/ || /^[A-Z][A-Za-z-]*: /) { out() }
  on { line = $0; sub(/^[ \t]+/, "", line); note = note " " line }
  END { out() }')
if [ -z "$lines" ]; then
  echo "Small fixes and improvements."
else
  echo "$lines" | sed 's/^/- /'
fi
