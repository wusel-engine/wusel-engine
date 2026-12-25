#!/usr/bin/env bash
# Add the package of one more platform to a version that is on warpzone.gg already.
#   add-to-warpzone.sh <version> <package>
# Can be repeated. Needs WARPZONE_PUBLISH_TOKEN and WARPZONE_SERVER. The `wz` of the Warpzone
# release that warpzone/Cargo.toml pins can do it from 0.3.89 on; before, the package stays away.
set -euo pipefail
version=$1 file=$2 name=$(basename "$2")
[ -n "${WARPZONE_PUBLISH_TOKEN:-}" ] || { echo "no WARPZONE_PUBLISH_TOKEN (a fork): nothing added on warpzone.gg"; exit 0; }
there() { curl -fsS "$WARPZONE_SERVER/api/v1/games/wusel-engine/releases/$version" | jq -e --arg n "$name" 'any(.assets[]; .name == $n)' > /dev/null; }
if there; then echo "$WARPZONE_SERVER has $name"; exit 0; fi
tag=$(sed -n 's/^warpzone-core = .*tag = "\(v[^"]*\)".*/\1/p' warpzone/Cargo.toml)
if [ "$(printf '%s\n' v0.3.89 "$tag" | sort -V | head -1)" != v0.3.89 ]; then
  echo "$WARPZONE_SERVER stays without $name: Warpzone $tag cannot add to a published version (0.3.89 can)"
  exit 0
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL -o "$work/wz" "https://github.com/warpzone-gg/warpzone/releases/download/$tag/wz-${tag#v}-x86_64-unknown-linux-musl"
chmod +x "$work/wz"
"$work/wz" publish wusel-engine "$version" --add "$file" >&2
there || { echo "$WARPZONE_SERVER does not show $name" >&2; exit 1; }
echo "$WARPZONE_SERVER has $name now, later than the rest"
