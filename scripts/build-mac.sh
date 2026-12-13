#!/bin/sh
# Builds a universal (Apple Silicon + Intel) "Worship Pads.app" and a zip of it in dist/.
# Run on a Mac with Rust installed (https://rustup.rs) and the Xcode Command Line Tools.
set -eu
cd "$(dirname "$0")/.."
project_root="$(pwd)"

# Executables contain source paths for error messages. Rewriting them keeps your user name and
# folder names out of the app, so a locally built copy is safe to share.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
path_remapping="['--remap-path-prefix=$cargo_home=cargo', '--remap-path-prefix=$project_root=worship-pads']"

rustup target add aarch64-apple-darwin x86_64-apple-darwin
for build_target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$build_target" --config "target.$build_target.rustflags=$path_remapping"
done

app_bundle="dist/Worship Pads.app"
app_zip="WorshipPads-macos-universal.zip"
app_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
rm -rf "$app_bundle"
mkdir -p "$app_bundle/Contents/MacOS"
lipo -create -output "$app_bundle/Contents/MacOS/worship-pads" \
    target/aarch64-apple-darwin/release/worship-pads \
    target/x86_64-apple-darwin/release/worship-pads

# LSAppNapIsDisabled keeps MIDI and audio responsive while the window is in the background.
cat > "$app_bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Worship Pads</string>
    <key>CFBundleDisplayName</key><string>Worship Pads</string>
    <key>CFBundleIdentifier</key><string>app.worshippads.desktop</string>
    <key>CFBundleExecutable</key><string>worship-pads</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>$app_version</string>
    <key>CFBundleShortVersionString</key><string>$app_version</string>
    <key>LSMinimumSystemVersion</key><string>10.15</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
    <key>LSAppNapIsDisabled</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# An ad-hoc signature is required to run on Apple Silicon; it is not a Developer ID signature.
codesign --force --deep --sign - "$app_bundle"
(cd dist && rm -f "$app_zip" && ditto -c -k --keepParent "Worship Pads.app" "$app_zip")
echo "Done: $app_bundle and dist/$app_zip"
