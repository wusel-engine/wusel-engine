#!/usr/bin/env bash
# The packages a release has, once more under names without a version, so that a page can lead to
# https://github.com/wusel-engine/wusel-engine/releases/latest/download/<name>. Packages that are
# not there yet are left out.
#   lasting-names.sh <version> <folder with the packages>
# None of the names may end like those an installed version looks for (`asset_suffix` in
# crates/wusel-engine/src/updater.rs), which count capitals. (That of the AppImage does: whoever
# looks for one asks for small letters at the beginning, too.) That of the setup says what it is
# (`is_setup_file` in crates/wusel-engine/src/setup.rs).
set -euo pipefail
version=$1
cd "$2"
while read -r from to; do
  [ ! -f "wusel-engine-$version-$from" ] || cp "wusel-engine-$version-$from" "Wusel-Engine-$to"
done <<'NAMES'
setup.exe Setup.exe
windows-x86_64.zip Windows.zip
linux-x86_64.tar.gz Linux.tar.gz
x86_64.AppImage x86_64.AppImage
macos-universal.zip macOS.zip
android.apk Android.apk
portmaster.zip PortMaster.zip
NAMES
