#!/usr/bin/env bash
# The numbers of the rules (crates/wusel-rules, AGENTS.md "Who can play with whom").
#   rules.sh check [ref]   says loudly for which games the rules are not those of `ref` any more
#                          (default: the last release), with the files that did it; never fails:
#                          rules may change, but nobody shall do it without knowing
#   rules.sh kept [ref]    fails if a form is not there any more that players of `ref` (default: the
#                          newest release) have their savegames in, or their messages: those files
#                          are never changed, a new form gets a new number (AGENTS.md).
#                          Test versions count, too. FINAL=1: this becomes a version itself
#   rules.sh stamps        what a service is told that this release can play, one per line
#   rules.sh data          one line for programs, at the end of a release's notes. (Not shown to
#                          players: it is a comment, and the game leaves comments out.)
set -euo pipefail
cd "$(dirname "$0")/../.."
number() { sed -n "s/^pub const $1: u32 = \([0-9]*\);.*/\1/p" "${2:-crates/wusel-net/src/msg.rs}"; }
rules() { cargo run --quiet --release --locked -p wusel-rules -- "$@"; }
case ${1:-check} in
check)
  ref=${2:-$(git describe --tags --abbrev=0 --match 'v*' --exclude 'v*-*' 2>/dev/null || true)}
  [ -n "$ref" ] || { echo "no release to compare with"; exit 0; }
  old=$(mktemp -d)
  trap 'rm -rf "$old"' EXIT
  git archive "$ref" crates Cargo.lock | tar -x -C "$old"
  if ! out=$(rules "$old" .); then
    echo "::warning::The rules could not be compared with $ref"
    exit 0
  fi
  printf '## Rules, compared with %s\n\n%s\n' "$ref" "$out" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
  # (the lines that name a game)
  grep '^\*\*The rules of' <<< "$out" | tr -d '*`' | sed "s/^/::warning title=New rules since $ref::/" || true
  ;;
kept)
  # (the newest of all, not only of those this branch comes from: it is what people have)
  ref=${2:-$(git tag --list 'v*' --sort=-v:refname | head -1)}
  [ -n "$ref" ] || { echo "no release to compare with"; exit 0; }
  bad=0 and=" and the messages"
  wrong() { echo "::error file=$1::$2"; bad=1; }
  # Is this newer than `ref`? Then nothing of it may be missing. A working branch may be older.
  newer() { [ -n "${FINAL:-}" ] || git merge-base --is-ancestor "$ref" HEAD; }
  seen=0
  while read -r file; do
    seen=$((seen + 1))
    if [ ! -f "$file" ]; then
      if newer; then
        wrong "$file" "$file is in $ref and must stay: savegames are written in it"
      else
        echo "::warning::$file of $ref is not here yet: merge the release"
      fi
    elif ! git show "$ref:$file" | cmp -s - "$file"; then
      wrong "$file" "$file is not what it is in $ref: savegames of that release could not be loaded any more. Put it back, raise the save format and write the new layout beside it"
    fi
  done < <(git ls-tree -r --name-only "$ref" crates | grep '/layouts/')
  # (every line is a message as a release sends it; new ones are added)
  forms=crates/wusel-net/tests/messages.txt
  if git cat-file -e "$ref:$forms" 2>/dev/null; then
    gone=$(git show "$ref:$forms" | grep -Fxv -f "$forms" | cut -d' ' -f1 | sort -u | paste -sd' ' || true)
    spoken=$(git show "$ref:crates/wusel-net/src/msg.rs" | number PROTOCOL /dev/stdin)
    if [ -z "$gone" ]; then
      :
    elif ! newer; then
      echo "::warning::messages of $ref are not in $forms yet: merge the release ($gone)"
    elif [ "$(number OLDEST)" -gt "$spoken" ]; then
      echo "::warning::$ref cannot play with this any more: OLDEST is above its protocol $spoken ($gone)"
      and=""
    else
      wrong "$forms" "$ref sends messages like this, and they must stay readable: $gone. New forms are added to the file, no line is changed"
    fi
  fi
  [ $bad = 0 ] && echo "All $seen layouts$and of $ref are as they were."
  exit $bad
  ;;
stamps)
  rules --stamps "$(number OLDEST)"
  ;;
data)
  echo "<!-- wusel-rules {\"protocol\":$(number PROTOCOL),\"oldest\":$(number OLDEST),\"rules\":$(rules --json)} -->"
  ;;
esac
