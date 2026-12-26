#!/usr/bin/env bash
# One file for Linux from the finished program: Wusel-Engine-x86_64.AppImage, and beside it what
# tools for AppImages load to get only the differences of a new version (.zsync).
#   appimage.sh <version> <program> <folder for the result>
# Needs python3-pil; checks the entry and the description if desktop-file-utils and appstream are
# there (CHECK=1: they have to be). Nothing of the system goes in: the program needs only the
# sound and device libraries every desktop has, as in the .tar.gz.
set -euo pipefail
version=$1 program=$2 out=$3
top=$(cd "$(dirname "$0")/../.." && pwd)
id=io.github.wusel_engine name=Wusel-Engine-x86_64.AppImage
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

# the tool and the beginning of the file (which needs no library of the system), always the same ones
get() { # <what> <address> <sha256>
  local to=${TOOLS:-$work}/$1
  [ -f "$to" ] || curl -sSfL --retry 3 -o "$to" "https://github.com/AppImage/$2"
  echo "$3  $to" | sha256sum -c --quiet
}
get tool appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
get runtime type2-runtime/releases/download/20251108/runtime-x86_64 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
cp "${TOOLS:-$work}/tool" "$work/appimagetool"; chmod +x "$work/appimagetool"

d=$work/AppDir share=$work/AppDir/usr/share
mkdir -p "$d/usr/bin" "$share"/{applications,metainfo,licenses/wusel-engine} "$share"/icons/hicolor/{256x256,512x512}/apps
install -m 755 "$program" "$d/usr/bin/wusel-engine"
# (crates/wusel-formats/src/home.rs knows an AppImage by these two places)
ln -s usr/bin/wusel-engine "$d/AppRun"
sed "/^Terminal=/a X-AppImage-Version=$version" "$top/packaging/linux/$id.desktop" > "$share/applications/$id.desktop"
ln -s "usr/share/applications/$id.desktop" "$d/$id.desktop"
date=$(git -C "$top" log -1 --format=%cs)
sed "s/@VERSION@/$version/; s/@DATE@/$date/" "$top/packaging/linux/$id.appdata.xml" > "$share/metainfo/$id.appdata.xml"
cp "$top/packaging/icon-256.png" "$share/icons/hicolor/256x256/apps/$id.png"
python3 -c 'import sys; from PIL import Image; Image.open(sys.argv[1]).resize((512, 512), Image.LANCZOS).save(sys.argv[2], optimize=True)' \
  "$top/packaging/icon.png" "$share/icons/hicolor/512x512/apps/$id.png"
# (files, no links: file managers take the picture out without the rest)
cp "$top/packaging/icon-256.png" "$d/$id.png"
cp "$top/packaging/icon-256.png" "$d/.DirIcon"
cp "$top/LICENSE" "$top/NOTICE.md" "$share/licenses/wusel-engine/"
cp "$top/assets/fonts/LICENSE" "$share/licenses/wusel-engine/LICENSE-fonts"

check() { if [ -n "${CHECK:-}" ] || command -v "$1" > /dev/null; then "$@"; fi; }
check desktop-file-validate "$share/applications/$id.desktop"
check appstreamcli validate --no-net "$share/metainfo/$id.appdata.xml"

mkdir -p "$out"; out=$(cd "$out" && pwd); cd "$out"
export SOURCE_DATE_EPOCH; SOURCE_DATE_EPOCH=$(git -C "$top" log -1 --format=%ct)
# (this file finds newer ones under the name that stays)
ARCH=x86_64 "$work/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "${TOOLS:-$work}/runtime" \
  --updateinformation "gh-releases-zsync|wusel-engine|wusel-engine|latest|$name.zsync" "$d" "$name"
[ -s "$name" ] && [ -s "$name.zsync" ]
ls -l "$name" "$name.zsync"
