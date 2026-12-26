#!/usr/bin/env bash
# The kept online setup for Windows (packaging/online-setup/README.md), byte for byte.
#   online-setup.sh <folder>   puts it there, and once more as a ZIP; says so and leaves it out if it
#                              is not there or not the one that packaging/online-setup/kept.txt names
#   online-setup.sh --check    is it there and the right one? (for the CI)
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
{ read -r tag; read -r sum; } < "$root/packaging/online-setup/kept.txt"
name=Wusel-Engine-Online-Setup
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

without() {
  echo "::warning title=No online setup::$1 (packaging/online-setup/README.md)"
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "**No online setup for Windows**: $1" >> "$GITHUB_STEP_SUMMARY"
  exit 0
}
case $sum in *[!0-9a-f]*) without "kept.txt does not say its SHA-256 yet" ;; esac
git -C "$root" fetch -q --depth 1 origin "refs/tags/$tag" 2> /dev/null || without "there is no tag $tag"
git -C "$root" show "FETCH_HEAD:$name.exe" > "$work/$name.exe" || without "$tag does not have it"
is=$(sha256sum < "$work/$name.exe")
if [ "${is%% *}" != "$sum" ]; then
  [ "$1" != --check ] || { echo "::error::the file of $tag is not the one kept.txt names: ${is%% *}"; exit 1; }
  without "the file of $tag is not the one kept.txt names"
fi
echo "$tag: $sum, $(stat -c %s "$work/$name.exe") bytes"
[ "$1" = --check ] && exit 0
# (always the same ZIP, too)
touch -d 2026-01-01T00:00:00Z "$work/$name.exe"
(cd "$work" && TZ=UTC zip -qX "$name.zip" "$name.exe")
cp "$work/$name.exe" "$work/$name.zip" "$1/"
