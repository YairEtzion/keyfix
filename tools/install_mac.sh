#!/bin/bash
# Builds keyfix, wraps it in KeyFix.app, signs it, installs it to /Applications and opens it.
# Signing with a real identity keeps the macOS permissions across rebuilds. Override with SIGN_ID=...
set -euo pipefail
cd "$(dirname "$0")/.."
APP=/Applications/KeyFix.app
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
SIGN_ID=${SIGN_ID:-Developer ID Application}

cargo build --release
[ -f assets/KeyFix.icns ] || swift tools/make_icon.swift

# quit the installed copy first: replacing the binary of a running app makes macOS kill it
pkill -f "^$APP/Contents/MacOS/keyfix" && sleep 1 || true
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/keyfix "$APP/Contents/MacOS/keyfix"
cp assets/KeyFix.icns "$APP/Contents/Resources/KeyFix.icns"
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
