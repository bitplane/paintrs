#!/usr/bin/env bash
# Prepare a GitHub runner, which has the Android SDK and NDK already, to build the Android app:
# the pinned toolchain's Android targets, cargo-ndk, and ANDROID_NDK_HOME for later steps.
set -euo pipefail

toolchain=$(python3 -c 'import tomllib; print(tomllib.load(open("rust-toolchain.toml", "rb"))["toolchain"]["channel"])')
rustup toolchain install "$toolchain" --profile minimal --component clippy --no-self-update \
    --target aarch64-linux-android --target armv7-linux-androideabi --target x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
ndk=${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-}}
if [[ -z "$ndk" ]]; then
    echo "error: no Android NDK on this runner" >&2
    exit 1
fi
echo "ANDROID_NDK_HOME=$ndk" >> "${GITHUB_ENV:-/dev/null}"
