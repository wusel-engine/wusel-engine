#!/usr/bin/env bash
# The notes of all releases as one file for the program, which shows them under
# "What's new", also without a network:
#   history.sh <version> <notes.md> > history.json
# Newest first: this version with its notes, then what GitHub has.
set -euo pipefail
old=$(mktemp)
trap 'rm -f "$old"' EXIT
if ! gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" \
  --jq '.[] | select(.draft | not) | {version: (.tag_name | ltrimstr("v")), date: .published_at[:10], text: .body}' > "$old"; then
  echo "the older releases cannot be read: only this version's notes are built in" >&2
  : > "$old"
fi
jq -n --arg v "$1" --arg d "$(date -u +%F)" --rawfile t "$2" --slurpfile old "$old" \
  '[{version: $v, date: $d, text: $t}] + ($old | map(select(.version != $v)))'
