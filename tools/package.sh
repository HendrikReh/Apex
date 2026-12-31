#!/bin/zsh
# Builds dist/Apex.app for Apple silicon and signs it for local use.
set -e
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The same texts as in the game's About dialog.
about() { sed -n "s/^pub const $1: &str = \"\(.*\)\";/\1/p" src/about.rs }
# The compiler writes the paths of its sources into the program, and with them the name of whoever built it.
# Of several that fit it takes the last. A path may have spaces, so the flags are kept apart by a control character.
paths=("$HOME=home" "${CARGO_HOME:-$HOME/.cargo}=cargo" "$PWD=apex")
CARGO_ENCODED_RUSTFLAGS=${(pj:\x1f:)${(@)paths/#/--remap-path-prefix=}} cargo build --locked --release
for own in "$HOME/" "$PWD"; do
  if grep -aqF -- "$own" target/release/apex; then echo "The program still contains $own" >&2; exit 1; fi
done
# The game is played offline.
imports=$(nm -u target/release/apex)
if print -r -- "$imports" | grep -E '^ *_(socket|connect|getaddrinfo|nw_connection_create|OBJC_CLASS_\$_NSURLSession)$'; then
  echo "The program can reach a network" >&2; exit 1
fi
app=dist/Apex.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/apex "$app/Contents/MacOS/Apex"
cp -R assets "$app/Contents/Resources/assets"
cp LICENSE.md "$app/Contents/Resources/"
find "$app" -name .DS_Store -delete

set=$(mktemp -d)/Apex.iconset
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s tools/icon.png --out "$set/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) tools/icon.png --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/Apex.icns"

cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Apex</string>
  <key>CFBundleDisplayName</key><string>Apex</string>
  <key>CFBundleIdentifier</key><string>local.apex.game</string>
  <key>CFBundleExecutable</key><string>Apex</string>
  <key>CFBundleIconFile</key><string>Apex</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHumanReadableCopyright</key><string>$(about COPYRIGHT)</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.simulation-games</string>
  <key>LSArchitecturePriority</key><array><string>arm64</string></array>
  <key>NSHighResolutionCapable</key><true/>
  <key>GCSupportsControllerUserInteraction</key><true/>
  <key>GCSupportedGameControllers</key><array><dict><key>ProfileName</key><string>ExtendedGamepad</string></dict></array>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
P
# macOS shows this file in "About Apex", between the version and the copyright.
cat > "$app/Contents/Resources/Credits.html" <<P
<meta charset="utf-8">
<div style="font: 11px -apple-system; text-align: center">
<p>$(about TAGLINE)</p>
<p>$(about LICENCE)</p>
<p>$(about ENGINE)<br>$(about THANKS)</p>
</div>
P
codesign --force --deep --sign - "$app"
echo "Built $app ($(du -sh "$app" | cut -f1 | tr -d ' '))"
