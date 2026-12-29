#!/bin/sh
# Builds what installed Quest apps update from: the arm64 loader, every plugin,
# and the version.json that lists them, laid out as assets.sunbird.tools is.
# .github/workflows/quest-updates.yml runs it on each push to main and puts the
# result on the quest-updates branch.
# usage: SUNBIRD_ASSETS=<base URL ending in /> ANDROID_NDK_ROOT=<ndk> sh quest/updates.sh <out dir>
# Needs rustup, node, a recent wasm-opt (npm's binaryen has one).
set -eu
: "${SUNBIRD_ASSETS:?the URL the result will be served from}"
export SUNBIRD_ASSETS
out=$1
cd "$(dirname "$0")/.."

llvm=$(echo "$ANDROID_NDK_ROOT"/toolchains/llvm/prebuilt/*)
target=aarch64-linux-android
export CC_aarch64_linux_android="$llvm/bin/${target}28-clang"
export CXX_aarch64_linux_android="$llvm/bin/${target}28-clang++"
export AR_aarch64_linux_android="$llvm/bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--target=${target}28 --sysroot=$llvm/sysroot"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$llvm/lib}"
rustup target add "$target"
built=${CARGO_TARGET_DIR:-target}/$target/release
# sunhook-sys's build script puts the probe there, but CI's cache restores the
# script as already run and leaves the probe out.
[ -f "$built/libshadowhook_nothing.so" ] ||
   cargo clean --locked --release --target "$target" -p sunhook-sys
cargo build --locked --release --target "$target" -p phoenix-loader

cp "$built/libphoenix.so" web/plugins/libphoenix-android-arm64.so
cp "$built/libshadowhook_nothing.so" web/plugins/libshadowhook_nothing-arm64.so
node web/tools/bundle-plugins.ts

mkdir -p "$out/plugins"
cp web/version.json web/discord.json LICENSE "$out/"
cp web/plugins/index.json web/plugins/*-arm64.so web/plugins/*.wasm "$out/plugins/"
