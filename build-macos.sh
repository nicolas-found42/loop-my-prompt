#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --locked --release
app="${CARGO_TARGET_DIR:-target}/release/Loop My Prompt.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp macos/Info.plist "$app/Contents/"
cp macos/AppIcon.icns "$app/Contents/Resources/"
cp upstream/LICENSE "$app/Contents/Resources/Microsoft-LICENSE.txt"
cp "${CARGO_TARGET_DIR:-target}/release/loop-my-prompt" "$app/Contents/MacOS/"
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
echo "$app"
