#!/usr/bin/env bash
# Build the macOS version on Linux: programs for Apple Silicon and Intel in one
# "Wusel Engine.app", ad-hoc signed and packed, the public and the Warpzone
# build.
#   build-macos.sh <version> [arm64 | x86_64]
# Writes wusel-engine[-wz]-<version>-macos-universal.zip into the current
# folder. With one architecture it only builds and checks the programs.
# Needs curl, python3 with Pillow (python3-pil) and Rust with the targets
# aarch64-apple-darwin and x86_64-apple-darwin.
#
# Nothing of Apple's SDK is used: Rust brings a linker for macOS, zig a C
# compiler with headers, and packaging/macos/stubs.py writes what the linker
# has to know of the system's libraries from packaging/macos/symbols.txt.
set -euo pipefail
version=$1
mac=$PWD/packaging/macos
target=${CARGO_TARGET_DIR:-$PWD/target}
tools=${MACOS_TOOLS:-$target/macos-tools}

# fetch <folder> <sha256> <url> [other places…]: unpack an archive once (its top folder becomes <folder>)
fetch() {
  [ ! -e "$tools/$1/.complete" ] || return 0
  rm -rf "${tools:?}/$1" && mkdir -p "$tools/$1"
  local url
  for url in "${@:3}"; do
    if curl -fsSL --retry 3 -o "$tools/$1.tar" "$url" && echo "$2  $tools/$1.tar" | sha256sum -c --quiet; then break; fi
    rm -f "$tools/$1.tar"
  done
  tar -xf "$tools/$1.tar" -C "$tools/$1" --strip-components=1
  rm "$tools/$1.tar"
  touch "$tools/$1/.complete"
}
fetch zig-0.17.1 3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a \
  https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz \
  https://pkg.hexops.org/zig/zig-x86_64-linux-0.17.1.tar.xz \
  https://zig.linus.dev/zig/zig-x86_64-linux-0.17.1.tar.xz
fetch rcodesign-0.29.0 dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002 \
  https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign%2F0.29.0/apple-codesign-0.29.0-x86_64-unknown-linux-musl.tar.gz

# the oldest macOS that can start the program, and the version it says it was
# made for (macOS turns new behaviour on by it: the same as in 0.3.7)
export MACOSX_DEPLOYMENT_TARGET=11.0
made_for=26.5

export SDKROOT=$target/macos-sdk
python3 -I "$mac/stubs.py" "$mac/symbols.txt" "$SDKROOT" "$tools/zig-0.17.1/lib/libc/darwin/libSystem.tbd"

export ZIG=$tools/zig-0.17.1/zig ZIG_GLOBAL_CACHE_DIR=$tools/zig-cache ZIG_LOCAL_CACHE_DIR=$tools/zig-cache
export CC_aarch64_apple_darwin="$mac/cc arm64" CC_x86_64_apple_darwin="$mac/cc x86_64"
export AR_aarch64_apple_darwin="$ZIG ar" AR_x86_64_apple_darwin="$ZIG ar"
# (functions are looked up when they are first called, as on a Mac for this deployment
# target; and all missing symbols are listed, not only the first 20)
link="-Clinker=rust-lld -Clinker-flavor=ld64.lld -Clink-args=-platform_version -Clink-args=macos \
  -Clink-args=$MACOSX_DEPLOYMENT_TARGET -Clink-args=$made_for -Clink-args=-no_fixup_chains \
  -Clink-args=--error-limit=0"
export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS=$link CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS=$link

# (--keep-going: all missing symbols of all programs at once)
build() { cargo build --release --keep-going -p wusel-engine -p wusel-warpzone "$@"; }
arm=$target/aarch64-apple-darwin/release intel=$target/x86_64-apple-darwin/release
case ${2:-} in
  arm64) build --target aarch64-apple-darwin; exit ;;
  x86_64) build --target x86_64-apple-darwin; exit ;;
esac
build --target aarch64-apple-darwin --target x86_64-apple-darwin
for name in wusel-engine wusel-engine-wz; do
  zip=$name-$version-macos-universal.zip
  python3 "$mac/bundle.py" "$version" "$tools/rcodesign-0.29.0/rcodesign" "$arm/$name" "$intel/$name" "$zip"
  python3 "$mac/check.py" "$mac/symbols.txt" "$zip"
done
