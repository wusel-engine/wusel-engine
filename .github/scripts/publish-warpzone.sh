#!/usr/bin/env bash
# Publish a version on warpzone.gg, with the `wz` CLI of the Warpzone release that wz-tag.sh names.
# The packages must be in the GitHub release v<version> by then: the server gets their names, sizes
# and hashes and links to them.
#   publish-warpzone.sh <version> <notes.md> <stamps.txt> <dir with wusel-engine-wz-* assets> <whats-new.json>
# whats-new.json (history.sh): its translations go along, so that everybody reads the notes in their
# language there.
# stamps.txt: what the release can play (`rules.sh stamps`), so that Warpzone keeps the newest
# release for all rules and the launcher starts the right one for a match.
# Needs WARPZONE_PUBLISH_TOKEN (this game's publish token) and WARPZONE_SERVER.
set -euo pipefail
version=$1 notes=$2 stamps=$3 dir=$4 told=$5
# warpzone.gg may still be behind its access gate (every API path redirects to
# /unlock): then there is nothing to publish to yet, and the release goes on
if curl -sS -o /dev/null -w '%{redirect_url}' "$WARPZONE_SERVER/api/v1/info" | grep -q '/unlock'; then
  echo "::warning::$WARPZONE_SERVER is not open yet (access gate): not published there"
  exit 0
fi
# (at least 0.3.94: the files lie in the GitHub release, the server only links to them)
tag=$(.github/scripts/wz-tag.sh)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
wz="$work/wz"
curl -fsSL -o "$wz" "https://github.com/warpzone-gg/warpzone/releases/download/$tag/wz-${tag#v}-x86_64-unknown-linux-musl"
chmod +x "$wz"
release="$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version"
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
# (the server may be restarting with a new version of its own: what was sent already is sent again)
for i in 1 2 3 4 5; do
  "$wz" publish wusel-engine "$version" --notes "$work/notes.json" "${rules[@]}" \
    --files-at "https://github.com/$GITHUB_REPOSITORY/releases/download/v$version" \
    --descriptor packaging/warpzone/wusel-engine.toml "$dir"/wusel-engine-wz-* && break
  [ "$i" -lt 5 ] || { echo "::error::$WARPZONE_SERVER did not take $version"; exit 1; }
  echo "try $i failed, again in $i minutes"
  sleep $((i * 60))
done
# the launcher's tile: our own picture (else it takes one of somebody else's from SteamGridDB)
if curl -fsSL -o "$work/tile.png" https://raw.githubusercontent.com/wusel-engine/wusel-engine/media/brand/capsule.png; then
  "$wz" tile wusel-engine "$work/tile.png" || echo "::warning::the launcher's tile stays as it was"
fi
known=$(curl -fsS "$release" | jq -r '.rules // [] | if type == "string" then . else .[] end')
if [ ${#rules[@]} -gt 0 ] && [ "$(sort <<< "$known")" != "$(sort "$stamps")" ]; then
  echo "::error::$WARPZONE_SERVER does not know the rules of $version as they were sent"
  exit 1
fi
echo "wusel-engine $version is live on $WARPZONE_SERVER"
