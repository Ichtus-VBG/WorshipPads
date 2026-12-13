#!/bin/bash
# Double-click this file on a Mac to build Worship Pads from source and install it.
# It installs what building needs (Apple's Command Line Tools and Rust, both only once),
# builds the app, puts it in Applications and starts it.
set -euo pipefail

source_directory="$(cd "$(dirname "$0")/.." && pwd)"
build_directory="$HOME/Library/Caches/worship-pads-build"
app_zip="WorshipPads-macos-universal.zip"

echo "== Worship Pads for Mac =="
echo

if ! xcode-select -p >/dev/null 2>&1; then
    echo "Step 1/4: installing Apple's Command Line Tools."
    echo "Click 'Install' in the window that appears and accept the license."
    echo "This script waits until the installation has finished (5 to 15 minutes)."
    xcode-select --install >/dev/null 2>&1 || true
    until xcode-select -p >/dev/null 2>&1; do
        sleep 10
    done
fi
echo "Step 1/4: Apple Command Line Tools are installed."

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
    echo "Step 2/4: installing Rust (for this user only, no administrator rights needed)."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
echo "Step 2/4: Rust is installed ($(rustc --version))."

echo "Step 3/4: building Worship Pads (5 to 15 minutes the first time)."
# Building on the Mac itself is much faster than on a USB stick; earlier builds are kept to speed up the next one.
mkdir -p "$build_directory/source"
rsync -a --delete --exclude '._*' --exclude '.DS_Store' --exclude '.git' --exclude 'target' --exclude 'dist' \
    "$source_directory/" "$build_directory/source/"
cd "$build_directory/source"
sh ./scripts/build-mac.sh

echo "Step 4/4: installing."
applications_directory="/Applications"
if [ ! -w "$applications_directory" ]; then
    applications_directory="$HOME/Applications"
    mkdir -p "$applications_directory"
fi
rm -rf "$applications_directory/Worship Pads.app"
ditto "dist/Worship Pads.app" "$applications_directory/Worship Pads.app"

# A ready-made copy for other Macs, next to the source (for example on a USB stick).
if [ -w "$source_directory" ]; then
    ditto "dist/$app_zip" "$source_directory/$app_zip"
    echo "Copy for other Macs: $source_directory/$app_zip"
fi

echo
echo "Done! Worship Pads is in $applications_directory and is starting now."
open "$applications_directory/Worship Pads.app"
