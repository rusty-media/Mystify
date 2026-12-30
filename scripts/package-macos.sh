#!/bin/bash
# Builds Mystify.app and packs it, with its checksum, into dist/macos.
#
#   MYSTIFY_ARCHS          "aarch64 x86_64" for everyone, or one of them for a quick try
#   MYSTIFY_SIGN_IDENTITY  name of a signing certificate; without one the app is signed ad hoc
#   MYSTIFY_RELEASES_API   where the app looks for updates; without it there are none
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=12.0
read -ra archs <<< "${MYSTIFY_ARCHS:-aarch64 x86_64}"
identity=${MYSTIFY_SIGN_IDENTITY:--}
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
out=dist/macos
work=$(mktemp -d "${TMPDIR:-/tmp}/mystify.XXXXXX")
trap 'rm -rf "$work"' EXIT

programs=()
for arch in "${archs[@]}"; do
    cargo build --locked --release -p mystify --target "$arch-apple-darwin"
    programs+=("$target/$arch-apple-darwin/release/Mystify")
done

app=$work/Mystify.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/licenses"
lipo -create "${programs[@]}" -output "$app/Contents/MacOS/Mystify"
sed -e "s/@VERSION@/$version/" -e "s/@MINIMUM@/$MACOSX_DEPLOYMENT_TARGET/" \
    packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint -s "$app/Contents/Info.plist"

# The largest picture there is has 256 pixels, so larger icons are left to the system.
icons=$work/Mystify.iconset
mkdir "$icons"
for size in 16 32 128; do
    sips -z $size $size assets/logo-256.png --out "$icons/icon_${size}x$size.png" > /dev/null
    sips -z $((size * 2)) $((size * 2)) assets/logo-256.png --out "$icons/icon_${size}x$size@2x.png" > /dev/null
done
cp assets/logo-256.png "$icons/icon_256x256.png"
iconutil -c icns "$icons" -o "$app/Contents/Resources/Mystify.icns"

cp LICENSE "$app/Contents/Resources/licenses/Mystify.txt"
for name in cast playplay/data readings/data; do
    cp "crates/mystify-core/src/$name/NOTICE.md" "$app/Contents/Resources/licenses/${name%%/*}-NOTICE.md"
done
cp vendor/rust-glass/LICENSE-MIT "$app/Contents/Resources/licenses/rust-glass-MIT.txt"
cp vendor/rust-glass/LICENSE-APACHE "$app/Contents/Resources/licenses/rust-glass-APACHE.txt"

# Notarizing asks for the hardened runtime. The time of signing comes from Apple's server, which
# only a real certificate needs.
if [ "$identity" = - ]; then
    codesign --force --sign - "$app"
else
    codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --deep --strict "$app"

# The updater looks for exactly this name. See `asset_name` in crates/mystify/src/updater.rs.
kind=universal
[ ${#archs[@]} -gt 1 ] || kind=${archs[0]}
zip=Mystify-$version-macos-$kind.zip
rm -rf "$out"
mkdir -p "$out"
ditto -c -k --keepParent "$app" "$out/$zip"
(cd "$out" && shasum -a 256 "$zip" > SHA256SUMS.txt)
ls -l "$out"
