#!/usr/bin/env bash
# Download libwarpzone (the Warpzone platform's C library, loaded at run time
# for seamless game switching) of the release that warpzone/Cargo.toml pins,
# for one target, into target/libwarpzone/.
#   fetch-libwarpzone.sh x86_64-linux-gnu | x86_64-windows-gnu
set -euo pipefail
target=$1
tag=$(sed -n 's/^warpzone-core = .*tag = "\(v[^"]*\)".*/\1/p' warpzone/Cargo.toml)
ver=${tag#v}
name="libwarpzone-$ver-$target"
dest=target/libwarpzone
rm -rf "$dest" && mkdir -p "$dest"
curl -fsSL -o "$dest/$name.tar.gz" "https://github.com/warpzone-gg/warpzone/releases/download/$tag/$name.tar.gz"
tar -xzf "$dest/$name.tar.gz" -C "$dest"
src="$dest/$name"
[ -d "$src" ] || src="$dest"
for f in libwarpzone.so warpzone.dll; do
  [ -f "$src/lib/$f" ] && cp "$src/lib/$f" "$dest/"
done
mkdir -p "$dest/licenses"
cp "$src"/LICENSE-MIT "$src"/LICENSE-APACHE "$src"/THIRD-PARTY-NOTICES.html "$dest/licenses/"
ls -la "$dest"
