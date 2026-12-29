#!/bin/sh
# Builds a stand-in for Discord's splits, patches it with sunbird-quest and checks
# the APK with Android's own tools, so the whole path runs without Discord's files.
# usage: ANDROID_BUILD_TOOLS=<sdk>/build-tools/<v> ANDROID_JAR=<sdk>/platforms/<v>/android.jar \
#        ANDROID_NDK_ROOT=<ndk> sh quest/stand-in/test.sh [out dir]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$(mktemp -d)}
mkdir -p "$out/classes"
tools=$ANDROID_BUILD_TOOLS
clang=$(echo "$ANDROID_NDK_ROOT"/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android28-clang)
tool() { (cd "$here/.." && cargo run --quiet --locked -- "$@"); }

javac -nowarn --release 11 -cp "$ANDROID_JAR" -d "$out/classes" "$here"/*.java
"$tools/d8" --min-api 28 --lib "$ANDROID_JAR" --output "$out" \
   "$out"/classes/com/discord/phoenix_launch/*.class
mkdir -p "$out/res/values"
echo '<resources><string name="app_name">Discord</string></resources>' > "$out/res/values/strings.xml"
"$tools/aapt2" compile -o "$out" "$out/res/values/strings.xml"
"$tools/aapt2" link -I "$ANDROID_JAR" --manifest "$here/AndroidManifest.xml" -o "$out/base.apk" \
   "$out/values_strings.arsc.flat"
"$tools/aapt2" link -I "$ANDROID_JAR" --manifest "$here/abi.xml" -o "$out/config.arm64_v8a.apk"
mkdir -p "$out/lib/arm64-v8a"
"$clang" -shared -O1 -o "$out/lib/arm64-v8a/libapp.so" "$here/host.c" -llog
cp "$out/base.apk" "$out/whole.apk"
(cd "$out" \
   && zip -q -0 base.apk classes.dex \
   && zip -q -0 config.arm64_v8a.apk lib/arm64-v8a/libapp.so \
   && zip -q -0 whole.apk classes.dex lib/arm64-v8a/libapp.so)

check() {
   apk=$1
   "$tools/apksigner" verify --min-sdk-version 32 --print-certs "$apk" > "$out/signature.txt"
   "$tools/zipalign" -c -P 16 4 "$apk"
   "$tools/aapt2" dump xmltree --file AndroidManifest.xml "$apk" > "$out/manifest.txt"
   "$tools/aapt2" dump badging "$apk" > "$out/badging.txt"
   for wanted in com.oculus.supportedDevices 'quest3|quest3s' E:\ layout defaultWidth; do
      grep -qF "$wanted" "$out/manifest.txt" || { echo "manifest lacks $wanted"; exit 1; }
   done
   grep -qF "package: name='com.discord.phoenix'" "$out/badging.txt"
   grep -qF "native-code: 'arm64-v8a'" "$out/badging.txt"
   unzip -l "$apk" > "$out/files.txt"
   for library in libapp.so libplm.so libshadowhook_nothing.so; do
      grep -q "lib/arm64-v8a/$library" "$out/files.txt" || { echo "no $library"; exit 1; }
   done
   echo "ok: $(basename "$apk")"
}

tool build --out "$out/splits-quest.apk" "$out/base.apk" "$out/config.arm64_v8a.apk"
check "$out/splits-quest.apk"
tool build --out "$out/whole-quest.apk" "$out/whole.apk"
check "$out/whole-quest.apk"
