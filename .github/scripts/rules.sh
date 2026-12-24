#!/usr/bin/env bash
# The numbers of the rules (crates/wusel-rules, AGENTS.md "Who can play with whom").
#   rules.sh check [ref]   says loudly for which games the rules are not those of `ref` any more
#                          (default: the last release), with the files that did it; never fails:
#                          rules may change, but nobody shall do it without knowing
#   rules.sh stamps        what a service is told that this release can play, one per line
#   rules.sh data          one line for programs, at the end of a release's notes. (Not shown to
#                          players: it is a comment, and the game leaves comments out.)
set -euo pipefail
cd "$(dirname "$0")/../.."
number() { sed -n "s/^pub const $1: u32 = \([0-9]*\);.*/\1/p" "${2:-crates/wusel-net/src/msg.rs}"; }
rules() { cargo run --quiet --release --locked -p wusel-rules -- "$@"; }
case ${1:-check} in
check)
  ref=${2:-$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)}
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
stamps)
  rules --stamps "$(number OLDEST)"
  ;;
data)
  echo "<!-- wusel-rules {\"protocol\":$(number PROTOCOL),\"oldest\":$(number OLDEST),\"rules\":$(rules --json)} -->"
  ;;
esac
