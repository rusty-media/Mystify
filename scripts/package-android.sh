#!/bin/bash
# Names the signed APK of android/gradlew assembleRelease for a release, and makes its checksum.
# Without the key of the owner the build is not signed, and no phone would take it: this stops then.
# MYSTIFY_ANDROID_CERT is the SHA-256 fingerprint of the certificate it has to be signed with, if set.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
built="$root/android/app/build/outputs/apk/release"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
out="$root/dist/android"
name="Mystify-$version-android-arm64.apk"

if [ ! -f "$built/app-release.apk" ]; then
    echo "There is no signed APK. Set MYSTIFY_ANDROID_KEYSTORE and MYSTIFY_ANDROID_KEYSTORE_PASSWORD, see README.md" >&2
    exit 1
fi
tools=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)
certificates=$("$tools/apksigner" verify --print-certs "$built/app-release.apk")
signer=$(sed -n 's/.*certificate SHA-256 digest: //p' <<< "$certificates" | head -1)
if grep -q 'CN=Android Debug' <<< "$certificates"; then
    echo "The APK is signed with a debug key" >&2
    exit 1
fi
wanted=$(tr -d ': \n' <<< "${MYSTIFY_ANDROID_CERT:-}" | tr '[:upper:]' '[:lower:]')
if [ -n "$wanted" ] && [ "$wanted" != "$signer" ]; then
    echo "The APK is signed with another key than the versions before: $signer" >&2
    exit 1
fi
badging=$("$tools/aapt2" dump badging "$built/app-release.apk")
for part in "versionName='$version'" "native-code: 'arm64-v8a'"; do
    if ! grep -qF "$part" <<< "$badging"; then
        echo "The APK does not have $part" >&2
        exit 1
    fi
done

mkdir -p "$out"
cp "$built/app-release.apk" "$out/$name"
echo "Signed by $signer"
if command -v sha256sum > /dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
(cd "$out" && "${sum[@]}" "$name" > SHA256SUMS.txt && cat SHA256SUMS.txt)
