#!/bin/sh
# Build the Android app on another machine that has the SDK and NDK.
#
#   BUILD_HOST=user@host android/tools/remote-build.sh assembleDebug -Pabis=x86_64
#
# Copies the working tree (not build output or caches) to $BUILD_DIR on $BUILD_HOST, runs
# ./gradlew in android/ there with the arguments given, then copies the APKs back to
# android/app/build/outputs. Remote paths are relative to the remote home unless absolute.
#
#   BUILD_HOST  where to build; required
#   BUILD_DIR   where the copy goes; default paintrs
#   BUILD_ENV   a script to source first, to set JAVA_HOME, ANDROID_HOME, ANDROID_NDK_HOME and
#               PATH for cargo; optional
#
# The remote needs cargo-ndk and the Android Rust targets for the pinned toolchain.
set -eu

host=${BUILD_HOST:?set BUILD_HOST to the machine to build on, such as user@host}
dir=${BUILD_DIR:-paintrs}
setup=
if [ -n "${BUILD_ENV:-}" ]; then
    setup=". '$BUILD_ENV' && "
fi
root=$(cd "$(dirname "$0")/../.." && pwd)

rsync -a --delete \
    --exclude=/.git/ --exclude=/target/ --exclude=/android/local.properties \
    --exclude=build/ --exclude=.gradle/ \
    "$root/" "$host:$dir/"

status=0
ssh "$host" "${setup}cd '$dir/android' && ./gradlew --console=plain $*" || status=$?

mkdir -p "$root/android/app/build"
rsync -a --delete "$host:$dir/android/app/build/outputs" "$root/android/app/build/" 2>/dev/null || true
exit $status
