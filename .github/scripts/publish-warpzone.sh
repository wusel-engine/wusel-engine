#!/usr/bin/env bash
# Publish a version on warpzone.gg as a hosted release, with the `wz` CLI of
# the Warpzone release that warpzone/Cargo.toml pins.
#   publish-warpzone.sh <version> <notes.md> <stamps.txt> <dir with wusel-engine-wz-* assets>
# stamps.txt: what the release can play (`rules.sh stamps`), so that Warpzone keeps the newest
# release for all rules and the launcher starts the right one for a match.
# Needs WARPZONE_PUBLISH_TOKEN (this game's publish token) and WARPZONE_SERVER.
set -euo pipefail
version=$1 notes=$2 stamps=$3 dir=$4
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
[ -s "$stamps" ] || { echo "::error::$stamps does not say what the release can play"; exit 1; }
rules=()
if curl -fsS "$WARPZONE_SERVER/api/v1/info" | jq -e '.features | index("rules_lists")' > /dev/null; then
  while read -r stamp; do rules+=(--rules "$stamp"); done < "$stamps"
else
  echo "::warning::$WARPZONE_SERVER does not take lists of rules numbers: published without them"
fi
"$wz" publish wusel-engine "$version" --notes "$notes" "${rules[@]}" \
  --descriptor packaging/warpzone/wusel-engine.toml "$dir"/wusel-engine-wz-*
told=$(curl -fsS "$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version" | jq -r '.rules // [] | if type == "string" then . else .[] end')
if [ ${#rules[@]} -gt 0 ] && [ "$(sort <<< "$told")" != "$(sort "$stamps")" ]; then
  echo "::error::$WARPZONE_SERVER does not know the rules of $version as they were sent"
  exit 1
fi
echo "wusel-engine $version is live on $WARPZONE_SERVER"
