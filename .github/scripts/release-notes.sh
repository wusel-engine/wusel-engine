#!/usr/bin/env bash
# The player-facing notes of a release: the `Changelog:` lines of every
# commit since the last release, wherever they stand in its message (git
# itself takes only those of the last paragraph). A line that was wrapped goes
# on until an empty line or the next `Name:`. A release without any says
# so briefly. A later commit takes a line back, for example one that says the
# same as another, with `Changelog-drop: ` and its text (or how it begins).
# The first release of a new major.minor (0.4, …) has notes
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
  function out() {
    if (note != "" && drop) dropped[++d] = note
    else if (note != "" && !seen[note]++) notes[++n] = note
    note = ""; on = 0
  }
  /^Changelog-drop:/ { out(); note = $0; sub(/^Changelog-drop:[ \t]*/, "", note); on = 1; drop = 1; next }
  /^Changelog:/ { out(); note = $0; sub(/^Changelog:[ \t]*/, "", note); on = 1; drop = 0; next }
  on && (/^[ \t\r]*$/ || /^[A-Z][A-Za-z-]*: /) { out() }
  on { line = $0; sub(/^[ \t]+/, "", line); note = note " " line }
  END {
    out()
    for (i = 1; i <= n; i++) {
      keep = 1
      for (k = 1; k <= d; k++) if (index(notes[i], dropped[k]) == 1) keep = 0
      if (keep) print notes[i]
    }
  }')
if [ -z "$lines" ]; then
  # Warpzone wants at least eight words.
  echo "Small fixes and improvements inside the engine, nothing new to see this time."
else
  echo "$lines" | sed 's/^/- /'
fi
