#!/usr/bin/env bash
# Publish a version on warpzone.gg as a hosted release, with the `wz` CLI of
# the Warpzone release that warpzone/Cargo.toml pins.
#   publish-warpzone.sh <version> <notes.md> <dir with wusel-engine-wz-* assets>
# Needs WARPZONE_PUBLISH_TOKEN (this game's publish token) and WARPZONE_SERVER.
set -euo pipefail
version=$1 notes=$2 dir=$3
tag=$(sed -n 's/^warpzone-core = .*tag = "\(v[^"]*\)".*/\1/p' warpzone/Cargo.toml)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL -o "$work/wz.tar.gz" "https://github.com/warpzone-gg/warpzone/releases/download/$tag/wz-${tag#v}-x86_64-linux-musl.tar.gz"
tar -xzf "$work/wz.tar.gz" -C "$work"
wz=$(find "$work" -type f -name wz | head -n1)
chmod +x "$wz"
"$wz" publish wusel-engine "$version" --notes "$notes" \
  --descriptor packaging/warpzone/wusel-engine.toml "$dir"/wusel-engine-wz-*
curl -fsS "$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version" > /dev/null
echo "wusel-engine $version is live on $WARPZONE_SERVER"
