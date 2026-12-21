#!/usr/bin/env bash
# Build the Android APK (arm64, NativeActivity) from android/, or with
# `warpzone` the Warpzone build (gg.warpzone.wusel_engine) from warpzone/android/.
#   build-apk.sh <version> <versionCode> <out.apk> [warpzone]
# Needs ANDROID_HOME (build-tools, a platform), ANDROID_NDK_HOME and a JDK.
# Signing: ANDROID_KEYSTORE (path) and ANDROID_KEYSTORE_PASS; without them
# a throwaway key signs it (pull requests, forks).
set -euo pipefail
version=$1 code=$2 out=$3
if [ "${4:-}" = warpzone ]; then
  crate=wusel-warpzone-android lib=wusel_engine_wz dir=warpzone/android
else
  crate=wusel-engine-android lib=wusel_engine dir=android
fi
API=26
TC="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$TC/aarch64-linux-android$API-clang"
export AR_aarch64_linux_android="$TC/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
# 16 KB pages (Android 15+ devices)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --release -p $crate --target aarch64-linux-android
so=target/aarch64-linux-android/release/lib$lib.so

BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n1)
JAR=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -n1)/android.jar
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/lib/arm64-v8a" "$work/classes"
"$TC/llvm-strip" --strip-debug -o "$work/lib/arm64-v8a/lib$lib.so" "$so"
"$BT/aapt2" compile --dir $dir/res -o "$work/res.zip"
javac -source 8 -target 8 -nowarn -Xlint:-options -cp "$JAR" -d "$work/classes" $(find $dir/java -name '*.java')
"$BT/d8" --release --min-api $API --lib "$JAR" --output "$work" $(find "$work/classes" -name '*.class')
"$BT/aapt2" link -o "$work/base.apk" -I "$JAR" --manifest $dir/AndroidManifest.xml "$work/res.zip" \
  --min-sdk-version $API --target-sdk-version 35 --version-code "$code" --version-name "$version"
(cd "$work" && zip -q base.apk lib/arm64-v8a/lib$lib.so classes.dex)
"$BT/zipalign" -P 16 -f 4 "$work/base.apk" "$work/aligned.apk"
ks=${ANDROID_KEYSTORE:-}
pass=${ANDROID_KEYSTORE_PASS:-}
if [ -z "$ks" ] || [ ! -s "$ks" ]; then
  echo "no release key: signing with a throwaway key"
  ks="$work/throwaway.keystore" pass=throwaway
  keytool -genkeypair -keystore "$ks" -alias wusel-engine -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=wusel-engine" -storepass "$pass" -keypass "$pass" >/dev/null
fi
KS_PASS="$pass" "$BT/apksigner" sign --ks "$ks" --ks-key-alias wusel-engine \
  --ks-pass env:KS_PASS --key-pass env:KS_PASS --out "$out" "$work/aligned.apk"
"$BT/apksigner" verify "$out"
echo "built $out ($version, code $code)"
