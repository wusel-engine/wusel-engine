#!/usr/bin/env bash
# What is new, as a file for the program, which shows it under "What's new":
#   history.sh <version> <notes.md> > history.json
# Everything comes from this repository, nothing from GitHub. Newest first: this version with its
# notes, the finished ones before it with theirs, and at the end the collection
# crates/wusel-engine/changes.json, which says by hand what all versions up to its commit "until" brought.
# It has a number of its own (0.5), and every release after that commit has an entry of its own. Were it
# the number of a version still to come, the first release of that one would have it as its own notes,
# together with what came since, and until then it would go by the number that counts now.
# Test versions (0.5.2814-3) are left out: the next finished one says all of it. Only a test version
# has those before it, too, back to the last finished one.
# Each entry has `lines`: {text, words, part, kind}. `part` (wusel, s1 … s4, wl, 3d) and `kind` (new, fixed,
# other) are in the collection; the program finds the part of a release's line by the game at its
# beginning, and its kind by its words, unless one stands there: "Settlers IV: Fixed: …".
# `words` is the same line by language, from .github/release-notes/words/<language>.json. That is one object:
#   "a line of the notes, without its dash and the word for its kind": "its translation"
# Whatever has no translation there stays English. `text` and `words` of an entry are all its lines
# once more, for older programs and for Warpzone.
#   history.sh --all <history.json> > whats-new.json
# is for the release's own file: the same with all older releases, which GitHub knows
# (for older programs and the players' site), without the collection where it is no release.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for f in "$here"/../release-notes/words/*.json; do
  l=$(basename "$f" .json)
  if jq -e 'type == "object"' "$f" > /dev/null; then
    jq -c --arg l "$l" '{($l): .}' "$f"
  else
    echo "::warning file=.github/release-notes/words/$l.json::no translations into $l: the file cannot be read" >&2
  fi
done > "$tmp/words"

if [ "$1" = --all ]; then
  if ! gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" \
    --jq '.[] | select((.draft | not) and (.tag_name | test("^v[0-9.]+$"))) | {version: (.tag_name | ltrimstr("v")), date: .published_at[:10], text: .body}' > "$tmp/old"; then
    echo "the older releases cannot be read: only those the program knows are in the file" >&2
    : > "$tmp/old"
  fi
  jq --slurpfile old "$tmp/old" --slurpfile words "$tmp/words" '
    def said($w): if $w[.version] then $w[.version] | map("- " + .) | join("\n")
      else .text | split("\n") | map(rtrimstr("\r") | capture("^(?<mark>[ \t]*([-*#]+[ \t]+)?)(?<line>.*)$") | .mark + ($w[.line] // .line)) | join("\n") end;
    ($words | add // {}) as $words
    | map(select(.version | test("^[0-9]+\\.[0-9]+$") | not)) as $here
    | [$here[].version] as $known
    | $here + ($old | map(select(.version as $v | $known | index([$v]) | not)
        | . as $r | .words = ($words | map_values(. as $w | $r | said($w)) | with_entries(select(.value != ($r.text | gsub("\r"; "")))))))
    | sort_by(.version | split("[.-]"; null) | map(tonumber)) | reverse' "$2"
  exit 0
fi

version=$1 notes=$2
collected=$here/../../crates/wusel-engine/changes.json
own=$(jq -r '.[0].version' "$collected")
until=$(jq -r '.[0].until' "$collected")
base() { local v=${1#v}; v=${v%%-*}; echo "${v%.*}"; }
# whether $1 is $2 or comes after it
reached() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]; }
entry() { jq -n --arg v "$1" --arg d "$2" --arg own "$3" --rawfile text "$4" --rawfile more "$5" '{version: $v, date: $d, collection: ($own != ""), text: $text, more: $more}'; }

now=$(base "$version")
tags=$(git tag --merged HEAD --list 'v[0-9]*' --sort=-v:refname)
finished=$(grep -v -- - <<< "$tags" || true)
newest=$(head -n 1 <<< "$finished")
entries=$tmp/entries
# the releases that have an entry of their own, the newest first
before=()
if [[ "$version" == *-* ]]; then
  for t in $(grep -- "^${newest:-v}-" <<< "$tags" || true); do [ "$t" = "v$version" ] || before+=("$t"); done
fi
first=
for t in $finished; do
  [ "$t" != "v$version" ] || continue
  if [ "$now" = "$own" ]; then
    ! reached "$(base "$t")" "$own" || { before+=("$t"); first=$t; }
  else
    # (the one that was made of that very commit is in the collection)
    [ "$(git rev-parse "$t^{commit}")" = "$until" ] || ! git merge-base --is-ancestor "$until" "$t" 2>/dev/null || before+=("$t")
  fi
done
"$here/release-notes.sh" --collection > "$tmp/collection"
{
  if [ -z "$first" ] && [[ "$version" != *-* ]] && [ "$now" = "$own" ]; then
    "$here/release-notes.sh" --more > "$tmp/more"
    entry "$version" "$(date -u +%F)" 1 "$notes" "$tmp/more"
  else
    entry "$version" "$(date -u +%F)" "" "$notes" "$notes"
  fi
  for t in "${before[@]}"; do
    if [ "$t" = "$first" ]; then
      "$here/release-notes.sh" --of "$t" > "$tmp/text"
      "$here/release-notes.sh" --more "$t" > "$tmp/more"
      entry "$own" "$(git log -1 --format=%cs "$t")" 1 "$tmp/text" "$tmp/more"
    else
      "$here/release-notes.sh" --of "$t" > "$tmp/more"
      entry "${t#v}" "$(git log -1 --format=%cs "$t")" "" "$tmp/more" "$tmp/more"
    fi
  done
  if [ -z "$first" ] && { [[ "$version" == *-* ]] || [ "$now" != "$own" ]; }; then
    if reached "$now" "$own"; then name=$own; else name=$now; fi
    entry "$name" "" 1 "$tmp/collection" /dev/null
  fi
} > "$entries"

jq -n --slurpfile entries "$entries" --slurpfile collected "$collected" --slurpfile words "$tmp/words" '
  ($words | add // {}) as $words
  # how a game is called in front of a line, by language
  | {s1: ["I", "1"], s2: ["II", "2"], s3: ["III", "3"], s4: ["IV", "4"]} as $numbers
  | def front($l; $part):
      if $part == "wusel" then ""
      elif $part == "wl" then if $l == "zh-Hans" then "Widelands：" else "Widelands: " end
      elif $part == "3d" then if $l == "zh-Hans" then "3D：" else "3D: " end
      elif $l == "de" then "Die Siedler \($numbers[$part][0]): "
      elif $l == "zh-Hans" then "《工人物语\($numbers[$part][1])》："
      else "The Settlers \($numbers[$part][0]): " end;
  # the lines of some notes
  def lines: split("\n") | map(capture("^[ \t]*([-*][ \t]+)(?<line>.*?)[ \t\r]*$").line // empty)
    | map(. as $line
      | (capture("^(?<front>([^:]*(Settlers|Widelands|3D)[^:]*: )?)(?<kind>New|Fixed|Other): (?<rest>.*)$") // {front: "", rest: $line, kind: null}) as $c
      | ($c.front + $c.rest) as $text
      | {text: $text, words: ($words | map_values(.[$text]) | with_entries(select(.value != null)))}
        + if $c.kind then {kind: ($c.kind | ascii_downcase)} else {} end);
  $collected[0][0].lines as $all
  | $entries | map(
      . as $e
      | (.more | lines) as $more
      | ($words | keys | map(. as $l | {key: $l, value: (
          (if $e.collection then $all | map("- " + front($l; .part) + (.words[$l] // .text)) else [] end)
          + ($more | map("- " + (.words[$l] // .text))) | map(. + "\n") | add // "")})
        | map(select(.value != "")) | from_entries) as $said
      | {version, date, text, words: $said, lines: ((if $e.collection then $all else [] end) + $more)}
      # (a release without a line of its own says so in one sentence)
      | if .lines == [] then del(.lines)
          | .words = ($words | map_values(. as $w | $e.text | split("\n") | map($w[.] // .) | join("\n")) | with_entries(select(.value != $e.text)))
        else . end)'
