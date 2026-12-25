#!/usr/bin/env bash
# Publish a version on warpzone.gg as a hosted release, with the `wz` CLI of
# the Warpzone release that warpzone/Cargo.toml pins.
#   publish-warpzone.sh <version> <notes.md> <stamps.txt> <dir with wusel-engine-wz-* assets> <whats-new.json>
#   publish-warpzone.sh --add <version> <asset>
# --add: a package for a system that this version has none for yet; one that is there stays.
# whats-new.json (history.sh): its translations go along, so that everybody reads the notes in their
# language there.
# stamps.txt: what the release can play (`rules.sh stamps`), so that Warpzone keeps the newest
# release for all rules and the launcher starts the right one for a match.
# Needs WARPZONE_PUBLISH_TOKEN (this game's publish token) and WARPZONE_SERVER.
set -euo pipefail
add=
if [ "$1" = --add ]; then
  add=$3 version=$2
else
  version=$1 notes=$2 stamps=$3 dir=$4 told=$5
fi
# warpzone.gg may still be behind its access gate (every API path redirects to
# /unlock): then there is nothing to publish to yet, and the release goes on
if curl -sS -o /dev/null -w '%{redirect_url}' "$WARPZONE_SERVER/api/v1/info" | grep -q '/unlock'; then
  echo "::warning::$WARPZONE_SERVER is not open yet (access gate): not published there"
  exit 0
fi
tag=$(sed -n 's/^warpzone-core = .*tag = "\(v[^"]*\)".*/\1/p' warpzone/Cargo.toml)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
wz="$work/wz"
curl -fsSL -o "$wz" "https://github.com/warpzone-gg/warpzone/releases/download/$tag/wz-${tag#v}-x86_64-unknown-linux-musl"
chmod +x "$wz"
release="$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version"
if [ -n "$add" ]; then
  has() { curl -fsS "$release" | jq -e --arg n "$(basename "$add")" 'any(.assets[]; .name == $n)' > /dev/null; }
  if has; then
    echo "wusel-engine $version has $(basename "$add") on $WARPZONE_SERVER"
    exit 0
  fi
  "$wz" publish wusel-engine "$version" --add "$add"
  has || { echo "::error::$WARPZONE_SERVER does not have $(basename "$add")"; exit 1; }
  echo "wusel-engine $version has $(basename "$add") on $WARPZONE_SERVER now, later than the rest"
  exit 0
fi
[ -s "$stamps" ] || { echo "::error::$stamps does not say what the release can play"; exit 1; }
rules=()
if curl -fsS "$WARPZONE_SERVER/api/v1/info" | jq -e '.features | index("rules_lists")' > /dev/null; then
  while read -r stamp; do rules+=(--rules "$stamp"); done < "$stamps"
else
  echo "::warning::$WARPZONE_SERVER does not take lists of rules numbers: published without them"
fi
# (what the notes say more than the history, such as a remark about one system, stays English)
jq --arg v "$version" --rawfile notes "$notes" '
  first(.[] | select(.version == $v)) as $r
  | {($v): ({en: $notes} + ($r.words // {} | map_values(. + ($notes | ltrimstr($r.text)))))}' "$told" > "$work/notes.json"
jq -e --arg v "$version" '.[$v].en | length > 0' "$work/notes.json" > /dev/null || { echo "::error::$told does not have $version"; exit 1; }
"$wz" publish wusel-engine "$version" --notes "$work/notes.json" "${rules[@]}" \
  --descriptor packaging/warpzone/wusel-engine.toml "$dir"/wusel-engine-wz-*
known=$(curl -fsS "$release" | jq -r '.rules // [] | if type == "string" then . else .[] end')
if [ ${#rules[@]} -gt 0 ] && [ "$(sort <<< "$known")" != "$(sort "$stamps")" ]; then
  echo "::error::$WARPZONE_SERVER does not know the rules of $version as they were sent"
  exit 1
fi
echo "wusel-engine $version is live on $WARPZONE_SERVER"
