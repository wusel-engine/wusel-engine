#!/usr/bin/env bash
# Starts an AppImage once, without a window, in a home that is made up: it draws the menu.
#   try-appimage.sh <file>
# (A machine for builds may not be able to look into such a file: then it is unpacked for the start.)
set -euo pipefail
image=$(realpath "$1") home=$(mktemp -d); trap 'rm -rf "$home"' EXIT
unset DISPLAY WAYLAND_DISPLAY XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME WUSEL_HOME
export HOME=$home APPIMAGE_EXTRACT_AND_RUN=1 WUSEL_UPDATES=off WUSEL_NO_VIDEOS=1
WUSEL_PAGES="wait 3; shot $home/menu.png" timeout 200 "$image" --size 1280x800 || { echo "it does not start"; exit 1; }
[ "$(stat -c %s "$home/menu.png")" -gt 100000 ] || { echo "it has drawn nothing"; exit 1; }
# nobody was asked yet: nothing of it is in the start menu
[ -z "$(find "$home/.local/share/applications" -type f 2> /dev/null)" ] || { echo "it has put itself into the start menu"; exit 1; }
[ -z "${PICTURE:-}" ] || cp "$home/menu.png" "$PICTURE"
echo "it starts"
