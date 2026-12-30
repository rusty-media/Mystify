#!/bin/bash
# Makes the disk image and its checksum out of target/release/Mystify, for Macs with Apple silicon.
# Build with MACOSX_DEPLOYMENT_TARGET=12.0 first. MYSTIFY_SIGN_IDENTITY names a certificate to sign
# with; without one the signature is ad hoc, and macOS blocks the first start.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
program="$root/target/release/Mystify"
identity=${MYSTIFY_SIGN_IDENTITY:--}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
out="$root/dist/macos"
name="Mystify-$version-macos-arm64.dmg"

if [ "$(lipo -archs "$program")" != arm64 ]; then
    echo "$program is not for Apple silicon" >&2
    exit 1
fi
needs=$(vtool -show-build "$program" | awk '$1 == "minos" { print int($2) }')
if [ "$needs" -gt 12 ]; then
    echo "$program needs macOS $needs. Build it with MACOSX_DEPLOYMENT_TARGET=12.0" >&2
    exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/mystify-dmg.XXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/image/Mystify.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/licenses" "$work/Mystify.iconset" "$out"

cp "$program" "$app/Contents/MacOS/Mystify"
sed "s/@VERSION@/$version/" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

# The largest picture there is has 256 pixels.
icon() { sips -s format png -z "$1" "$1" "$root/assets/logo-256.png" --out "$work/Mystify.iconset/icon_$2.png" > /dev/null; }
icon 16 16x16
icon 32 16x16@2x
icon 32 32x32
icon 64 32x32@2x
icon 128 128x128
icon 256 128x128@2x
icon 256 256x256
iconutil -c icns "$work/Mystify.iconset" -o "$app/Contents/Resources/Mystify.icns"

licenses="$app/Contents/Resources/licenses"
cp "$root/LICENSE" "$licenses/LICENSE"
cp "$root/crates/mystify-core/src/cast/NOTICE.md" "$licenses/NOTICE-cast.md"
cp "$root/crates/mystify-core/src/playplay/data/NOTICE.md" "$licenses/NOTICE-playplay.md"
cp "$root/crates/mystify-core/src/readings/data/NOTICE.md" "$licenses/NOTICE-readings.md"
cp "$root/vendor/rust-glass/LICENSE-APACHE" "$licenses/rust-glass-LICENSE-APACHE"
cp "$root/vendor/rust-glass/LICENSE-MIT" "$licenses/rust-glass-LICENSE-MIT"

if [ "$identity" = - ]; then
    codesign --force --sign - "$app"
else
    codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --deep --strict "$app"

ln -s /Applications "$work/image/Applications"
# Now and then the system still holds the new image, on build machines above all.
for try in 1 2 3 4 5; do
    if hdiutil create -quiet -volname Mystify -srcfolder "$work/image" -fs HFS+ -format UDZO -ov "$work/$name"; then
        break
    fi
    [ "$try" -lt 5 ] || { echo "hdiutil could not make the image" >&2; exit 1; }
    sleep 3
done
hdiutil verify -quiet "$work/$name"
mv -f "$work/$name" "$out/$name"
(cd "$out" && shasum -a 256 "$name" > SHA256SUMS.txt && cat SHA256SUMS.txt)
