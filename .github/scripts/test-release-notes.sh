#!/usr/bin/env bash
# Tests release-notes.sh and history.sh in a small repository of their own: which lines the notes have, in
# which order (.github/release-notes/first.txt), and what the program is given to show.
set -euo pipefail
from=$(cd "$(dirname "$0")/.." && pwd)
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
mkdir -p "$w/.github/scripts" "$w/.github/release-notes"
cp "$from"/scripts/{release-notes,version,history}.sh "$w/.github/scripts/"
cd "$w"
# (nothing of the settings of whoever runs this)
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=Anna GIT_AUTHOR_EMAIL=anna@example.org GIT_COMMITTER_NAME=Anna GIT_COMMITTER_EMAIL=anna@example.org
unset GITHUB_ACTIONS
git init -q
printf '[workspace.package]\nversion = "0.7.0"\n' > Cargo.toml
git add Cargo.toml
commit() { printf 'What\n\n%s\n' "$1" | git commit -q --allow-empty -F -; }
order=.github/release-notes/first.txt
notes() { .github/scripts/release-notes.sh "$@"; }
bad=0
is() {
  if [ "$2" = "$3" ]; then echo "ok: $1"; else printf 'FAILED: %s\n--- expected\n%s\n--- is\n%s\n' "$1" "$2" "$3"; bad=1; fi
}

commit 'Changelog: Settlers IV: old'
git tag v0.7.1
commit 'Changelog: The menu is faster'
commit 'Changelog: Settlers IV: towers burn'
commit 'Changelog: Widelands: a line that is
  wrapped'
commit 'Changelog: Settlers I: mines (100% "\n" [a]*)'
commit 'Changelog: A mistake'
commit 'Changelog-drop: A mis'
commit 'Changelog: Settlers IV: ships unload'
asalways='- The menu is faster
- Settlers IV: ships unload
- Settlers IV: towers burn
- Settlers I: mines (100% "\n" [a]*)
- Widelands: a line that is wrapped'
is 'without an order' "$asalways" "$(notes)"
is 'nothing to look at' 'the order of the notes: 0 beginnings, no unknown one' "$(notes --first)"

printf '# the most important\r\n\n- Widelands: a line\r\nSettlers I: mines (100%% "\\n" [a]*)\n  Settlers IV: to  ' > "$order"
is 'in the order of the file' '- Widelands: a line that is wrapped
- Settlers I: mines (100% "\n" [a]*)
- Settlers IV: towers burn
- The menu is faster
- Settlers IV: ships unload' "$(notes)"
is 'all beginnings are known' 'the order of the notes: 3 beginnings, no unknown one' "$(notes --first)"
is 'a test version has the same order' '## Test version

- Widelands: a line that is wrapped' "$(notes --test | sed -n 1,3p)"

# one beginning for two lines, one line for two beginnings: each line once
printf 'Settlers IV:\nSettlers IV: towers\nThe menu\n' > "$order"
is 'each line once' '- Settlers IV: ships unload
- Settlers IV: towers burn
- The menu is faster
- Settlers I: mines (100% "\n" [a]*)
- Widelands: a line that is wrapped' "$(notes)"

# what no line has: no harm to the release, an error of the check
printf 'Settlers IV: old\nA mistake\nthe menu\n' > "$order"
is 'unknown beginnings change nothing' "$asalways" "$(notes)"
is 'the check names them' 'in an older release: Settlers IV: old
no line of the notes begins with: A mistake
no line of the notes begins with: the menu
exit 1' "$(notes --first || echo "exit $?")"

# after the release the file may stay
printf 'Settlers IV: towers\n' > "$order"
git tag v0.7.8
is 'after the release' 'in an older release: Settlers IV: towers
the order of the notes: 1 beginnings, no unknown one' "$(notes --first)"
is 'a release without lines' 'Small fixes and improvements inside the engine, nothing new to see this time.' "$(notes)"

# the collection: until it is the time of its version, it goes by the number that counts now
mkdir -p crates/wusel-engine .github/release-notes/words
rm "$order"
collect() {
  jq -n --arg until "$(git rev-parse HEAD)" '[{version: "0.8", date: "", until: $until, lines: [
    {part: "wusel", kind: "new", text: "All games", words: {de: "Alle Spiele"}},
    {part: "s4", kind: "fixed", text: "Towers stand", words: {de: "Türme stehen"}}]}]' > crates/wusel-engine/changes.json
}
echo '{"Settlers I: corn grows": "Die Siedler I: Korn wächst", "Ships swim": "Schiffe schwimmen",
  "Small fixes and improvements inside the engine, nothing new to see this time.": "Nur Kleinigkeiten"}' > .github/release-notes/words/de.json
history() { notes > "$w/notes.md"; .github/scripts/history.sh "$1" "$w/notes.md" > "$w/history.json"; jq -r "$2" "$w/history.json"; }
which='[.[] | .version] | join(" ")'
collect
commit 'Changelog: Settlers I: Fixed: corn grows'
is 'before its time' '0.7.9 0.7' "$(history 0.7.9 "$which")"
is 'a line, its kind and its translation' '{"text":"Settlers I: corn grows","words":{"de":"Die Siedler I: Korn wächst"},"kind":"fixed"}' "$(jq -c '.[0].lines[]' "$w/history.json")"
is 'for older programs' '- Alle Spiele
- Die Siedler IV: Türme stehen' "$(jq -r '.[1].words.de' "$w/history.json")"
git tag v0.7.9
commit 'Changelog: Ships swim'
is 'the releases since then' '0.7.10 0.7.9 0.7' "$(history 0.7.10 "$which")"
is 'nothing is missing' 'de: complete' "$(notes --missing)"

# the first release of its version: the collection and everything since
printf '[workspace.package]\nversion = "0.8.0"\n' > Cargo.toml
both='- All games
- Settlers IV: Towers stand
- Ships swim
- Settlers I: Fixed: corn grows'
is 'the first release of a version' "$both" "$(notes)"
is 'its entry' '0.8.11' "$(history 0.8.11 "$which")"
is 'its text is that of the notes' "$both" "$(jq -r '.[0].text' "$w/history.json")"
is 'its lines' 'All games, Towers stand, Ships swim, Settlers I: corn grows' "$(jq -r '[.[0].lines[].text] | join(", ")' "$w/history.json")"
git add Cargo.toml
commit 'Nothing'
git tag v0.8.11

# later it goes by its own number, with everything it had
commit 'Changelog: Doors open'
is 'after it' '0.8.12 0.8' "$(history 0.8.12 "$which")"
is 'the notes of an older release' "$both" "$(notes --of v0.8.11)"
is 'they stay' "$both" "$(jq -r '.[1].text' "$w/history.json")"
is 'a day for each' 'true' "$(jq 'all(.date | test("^[0-9-]{10}$"))' "$w/history.json")"
git tag v0.8.12
is 'a release without lines tells so' '0.8.13:null 0.8.12:1 0.8:4' "$(history 0.8.13 '[.[] | "\(.version):\(.lines | if . then length else "null" end)"] | join(" ")')"
is 'and that in each language' '"Nur Kleinigkeiten\n"' "$(jq -c '.[0].words.de' "$w/history.json")"
# (what is said about a release on Warpzone is put behind it)
is 'translations end as the notes do' 'true' "$(jq 'all(.[]; (.text | endswith("\n")) and all(.words[]; endswith("\n")))' "$w/history.json")"
git tag v0.8.12-1
commit 'Changelog: Bees fly'
git tag v0.8.12-2
commit 'Changelog: Cows sleep'
is 'a test version has those before it' '0.8.12-3 0.8.12-2 0.8.12-1 0.8.12 0.8' "$(history 0.8.12-3 "$which")"
is 'a finished one does not' '0.8.15 0.8.12 0.8' "$(history 0.8.15 "$which")"

# the next version: the releases keep their entries, and the collection stays what it is
sed -i 's/0.8.0/0.9.0/' Cargo.toml
git add Cargo.toml
commit 'Changelog: Dogs bark'
git tag v0.9.16
commit 'Changelog: Eagles land'
is 'the version after it' '0.9.17 0.9.16 0.8.12 0.8.11 0.8' "$(history 0.9.17 '[.[] | .version | select(. != "0.7.9")] | join(" ")')"
is 'without the collection in its notes' '- Eagles land' "$(notes)"
exit "$bad"
