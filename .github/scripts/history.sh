#!/usr/bin/env bash
# The notes of all releases as one file for the program, which shows them under
# "What's new", also without a network:
#   history.sh <version> <notes.md> > history.json
# Newest first: this version with its notes, then what GitHub has. Test versions (0.5.2814-3) are
# left out: the next finished one says all of it. Only a test version has those before it, too, back to
# the last finished one. Each has `words` too: the
# same text by language, from .github/release-notes/words/<language>.json. That is one object:
#   "a line of the notes, without its dash": "its translation"
#   "0.3.3": ["a line", "another"]     (instead of all lines of this version, shorter)
# Whatever has no translation there stays English.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
old=$(mktemp)
trap 'rm -f "$old"' EXIT
if ! gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" \
  --jq '.[] | select((.draft | not) and (.tag_name | test("^v[0-9]"))) | {version: (.tag_name | ltrimstr("v")), date: .published_at[:10], text: .body}' > "$old"; then
  echo "the older releases cannot be read: only this version's notes are built in" >&2
  : > "$old"
fi
words=()
for f in "$here"/../release-notes/words/*.json; do
  l=$(basename "$f" .json)
  if jq -e 'type == "object"' "$f" > /dev/null; then
    words+=("$(jq -c --arg l "$l" '{($l): .}' "$f")")
  else
    echo "::warning file=.github/release-notes/words/$l.json::no translations into $l: the file cannot be read" >&2
  fi
done
jq -n --arg v "$1" --arg d "$(date -u +%F)" --rawfile t "$2" --slurpfile old "$old" \
  --slurpfile words <(printf '%s\n' "${words[@]}") '
  # a release in the language whose translations are $w
  def said($w): if $w[.version] then $w[.version] | map("- " + .) | join("\n")
    else .text | split("\n") | map(rtrimstr("\r") | capture("^(?<mark>[ \t]*([-*#]+[ \t]+)?)(?<line>.*)$") | .mark + ($w[.line] // .line)) | join("\n") end;
  # what was made to be tried has one more number behind a dash
  def test: contains("-");
  def number: split("[.-]"; null) | map(tonumber);
  ($words | add // {}) as $words
  | ([$old[].version | select(test | not) | number] | max // []) as $finished
  | [{version: $v, date: $d, text: $t}]
    + ($old | map(select(.version != $v and ((.version | test | not) or (($v | test) and (.version | number) > $finished)))))
  | map(. as $r | .words = ($words | map_values(. as $w | $r | said($w)) | with_entries(select(.value != ($r.text | gsub("\r"; ""))))))'
