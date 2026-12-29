#!/bin/bash
# Builds keyfix, wraps it in KeyFix.app, signs it, installs it to /Applications and opens it.
# Signs with your Developer ID certificate if you have one, which keeps the macOS permissions across updates. Without one it signs
# ad hoc, and macOS may ask for the permissions again after an update. SIGN_ID="..." picks another certificate, SIGN_ID=- is ad hoc.
set -euo pipefail
cd "$(dirname "$0")/.."
APP=/Applications/KeyFix.app
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ -z "${SIGN_ID:-}" ]; then
  if security find-identity -v -p codesigning | grep "Developer ID Application" >/dev/null; then SIGN_ID="Developer ID Application"
  else SIGN_ID=-; echo "No Developer ID certificate found: signing ad hoc. macOS may ask for the permissions again after an update."; fi
fi
command -v cargo >/dev/null || { echo "Rust is needed to build KeyFix. Get it from https://rustup.rs and run this again."; exit 1; }

cargo build --release
[ -f assets/KeyFix.icns ] || swift tools/make_icon.swift

# quit the installed copy first: replacing the binary of a running app makes macOS kill it
pkill -f "^$APP/Contents/MacOS/keyfix" && sleep 1 || true
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/keyfix "$APP/Contents/MacOS/keyfix"
cp assets/KeyFix.icns "$APP/Contents/Resources/KeyFix.icns"
cp LICENSE THIRD_PARTY.md "$APP/Contents/Resources/"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.yaire.keyfix</string>
  <key>CFBundleName</key><string>KeyFix</string>
  <key>CFBundleExecutable</key><string>keyfix</string>
  <key>CFBundleIconFile</key><string>KeyFix</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSUIElement</key><true/>
</dict></plist>
PLIST
codesign --force --options runtime --sign "$SIGN_ID" "$APP"
codesign --verify --strict "$APP"
open "$APP"
echo "Installed and opened $APP"
