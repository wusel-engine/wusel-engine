#!/usr/bin/env bash
# What has changed since the finished release before this one, for each system whose updater puts the
# files in place itself (`patches_to` in crates/wusel-engine/src/updater.rs):
#   wusel-engine-<version>-from-<older version>-<system>.patch
# beside the packages they are for. Whoever has exactly the older one loads only that.
#   patches.sh <version> <folder with the packages>
# A release goes out with the patches that there are: whatever goes wrong here, it ends well. Needs
# GH_TOKEN and GITHUB_REPOSITORY.
set -uo pipefail
version=$1
cd "$2" || exit 0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

without() {
  echo "::warning title=No patches::$1"
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || printf '**No patches**: %s\n\n' "$1" >> "$GITHUB_STEP_SUMMARY"
}
# (a server that does not answer must not hold up the release)
get() { timeout 600 gh release download "$1" --repo "$GITHUB_REPOSITORY" --pattern "$2" --dir "$work" --clobber; }

# (the project has other releases, too: those of files that are kept)
older=$(timeout 60 gh release list --repo "$GITHUB_REPOSITORY" --exclude-drafts --exclude-pre-releases --limit 30 --json tagName --jq '.[].tagName' \
  | grep -E '^v[0-9.]+$' | { cat; echo "v$version"; } | sort -uV | grep -B1 -x -F "v$version" | head -n1)
older=${older#v}
if [ -z "$older" ] || [ "$older" = "$version" ]; then without "there is no release before $version"; exit 0; fi

# the program that makes them is one of the release itself
tool=wusel-tool-$version-linux
[ ! -f "$tool.tar.gz" ] || cp "$tool.tar.gz" "$work/"
if ! { [ -f "$work/$tool.tar.gz" ] || get "v$version" "$tool.tar.gz"; } || ! tar -xzf "$work/$tool.tar.gz" -C "$work"; then
  without "no $tool.tar.gz"; exit 0
fi

patch() { # <system> <end of the package's name>
  local new=wusel-engine-$version-$1$2 old=wusel-engine-$older-$1$2 to=wusel-engine-$version-from-$older-$1.patch whole size
  [ -f "$new" ] && [ ! -f "$to" ] || return 0
  get "v$older" "$old" || { without "$older has no $old"; return; }
  # (a working name, so that half of one is never taken for it)
  timeout 900 "$work/$tool/wusel-tool" patch "$work/$old" "$new" "$work/$to" || { without "$to could not be made"; return; }
  whole=$(stat -c %s "$new") size=$(stat -c %s "$work/$to")
  # (the updater would not take it: crates/wusel-engine/src/updater.rs)
  [ $((size * 2)) -le "$whole" ] || { without "$to has $size of $whole bytes: not worth it"; return; }
  mv "$work/$to" "$to"
  echo "$to: $size bytes instead of $whole"
}
patch windows-x86_64 .zip &
patch linux-x86_64 .tar.gz &
patch macos-universal .zip &
patch portmaster .zip &
wait
exit 0
