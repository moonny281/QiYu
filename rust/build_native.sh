#!/usr/bin/env bash
# Build libime_ffi.so for Android into android/app/src/main/jniLibs (needs Rust, cargo-ndk, Android NDK r27+).
#   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
#   cargo install cargo-ndk
#   export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/<version>
set -euo pipefail
cd "$(dirname "$0")"
OUT="../android/app/src/main/jniLibs"
[ -d "$OUT/.." ] || OUT="../app/src/main/jniLibs"
ABIS=("$@")
[ ${#ABIS[@]} -eq 0 ] && ABIS=(arm64-v8a)
ARGS=()
for a in "${ABIS[@]}"; do ARGS+=(-t "$a"); done
cargo ndk "${ARGS[@]}" --platform 26 -o "$OUT" build --release -p ime-ffi -p tinyime_core
ls -lh "$OUT"/*/libime_ffi.so
