#!/usr/bin/env bash
# Publish a version on warpzone.gg as a hosted release, with the `wz` CLI of
# the Warpzone release that warpzone/Cargo.toml pins.
#   publish-warpzone.sh <version> <notes.md> <dir with wusel-engine-wz-* assets>
# Needs WARPZONE_PUBLISH_TOKEN (this game's publish token) and WARPZONE_SERVER.
set -euo pipefail
version=$1 notes=$2 dir=$3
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
"$wz" publish wusel-engine "$version" --notes "$notes" \
  --descriptor packaging/warpzone/wusel-engine.toml "$dir"/wusel-engine-wz-*
curl -fsS "$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version" > /dev/null
echo "wusel-engine $version is live on $WARPZONE_SERVER"
