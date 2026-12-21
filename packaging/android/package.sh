#!/usr/bin/env bash
# Builds JeraSim for Android into dist/:
#   jerasim-<version>-<build>-android-aarch64.apk   (Galaxy A54, Galaxy Tab S9 FE, other ARM64)
#   jerasim-<version>-<build>-android-x86_64.apk    (the emulator)
#   jerasim-<version>-<build>-android.aab           (the bundle to upload to Google Play)
# <build> is bNN-<commit> on CI (NN = the run number) or local-<commit>, so every build has its
# own file name and the app shows the same label in Ayuda.
#
# Needs: the Android SDK (ANDROID_HOME) with an NDK (ANDROID_NDK_HOME), Rust's
# aarch64-linux-android and x86_64-linux-android targets, cargo-ndk, Gradle 8.9+ and ImageMagick.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/packaging/android"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
# A label unique to this build: the CI run number (or «local») and the short commit.
run="${GITHUB_RUN_NUMBER:+b$GITHUB_RUN_NUMBER}"
sha="$(git -C "$root" rev-parse --short=7 HEAD 2>/dev/null || true)"
build="${run:-local}${sha:+-$sha}"
export JERASIM_BUILD="$build"
label="$version-$build"
dist="$root/dist"
profile="${PROFILE:-release}"

echo "JeraSim $version ($build) for Android ($profile)"

# 1. The Rust library, for each processor, straight into the APK's jniLibs.
rm -rf "$here/app/src/main/jniLibs"
cargo_args=(--locked -p jerasim --lib)
[[ "$profile" == "release" ]] && cargo_args+=(--release)
(cd "$root" && cargo ndk --platform 26 -t arm64-v8a -t x86_64 -o "$here/app/src/main/jniLibs" build "${cargo_args[@]}")

# 2. The icon at every Android density.
for pair in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
    density="${pair%%:*}"; size="${pair##*:}"
    mkdir -p "$here/app/src/main/res/mipmap-$density"
    convert "$root/assets/icon-1024.png" -resize "${size}x${size}" "$here/app/src/main/res/mipmap-$density/ic_launcher.png"
done

# 3. Package and sign. Without a release keystore (ANDROID_KEYSTORE_FILE) the APK is signed with
# the Android debug key, which Gradle only creates for debug builds: make it here if it's missing.
# A new debug key means an APK that can't update one signed with another key (uninstall first).
if [[ -z "${ANDROID_KEYSTORE_FILE:-}" ]]; then
    debug_keystore="${ANDROID_USER_HOME:-$HOME/.config/.android}/debug.keystore"
    [[ -f "$HOME/.android/debug.keystore" && ! -f "$debug_keystore" ]] && debug_keystore="$HOME/.android/debug.keystore"
    if [[ ! -f "$debug_keystore" ]]; then
        mkdir -p "$(dirname "$debug_keystore")"
        keytool -genkeypair -v -keystore "$debug_keystore" -storepass android -keypass android \
            -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
            -dname "CN=Android Debug,O=Android,C=US" >/dev/null
        echo "No release keystore: signed with a new debug key ($debug_keystore)"
    fi
fi
gradle_task="assembleRelease"
[[ "$profile" != "release" ]] && gradle_task="assembleDebug"
(cd "$here" && gradle --no-daemon -PappVersion="$version" ":app:$gradle_task")
# A release build also makes the Android App Bundle (.aab) that Google Play takes.
[[ "$profile" == "release" ]] && (cd "$here" && gradle --no-daemon -PappVersion="$version" ":app:bundleRelease")

# 4. Named by version and processor.
mkdir -p "$dist"
kind="$([[ "$profile" == "release" ]] && echo release || echo debug)"
for pair in arm64-v8a:aarch64 x86_64:x86_64; do
    abi="${pair%%:*}"; arch="${pair##*:}"
    apk="$(ls "$here/app/build/outputs/apk/$kind/"*"$abi"*.apk | head -1)"
    cp "$apk" "$dist/jerasim-$label-android-$arch.apk"
done
if [[ "$profile" == "release" ]]; then
    aab="$(ls "$here/app/build/outputs/bundle/release/"*.aab | head -1)"
    cp "$aab" "$dist/jerasim-$label-android.aab"
fi
(
    cd "$dist"
    files=(jerasim-*-android-*.apk)
    [[ "$profile" == "release" ]] && files+=(jerasim-*-android.aab)
    sha256sum "${files[@]}" | tee SHA256SUMS-android.txt
)
