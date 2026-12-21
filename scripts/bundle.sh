#!/bin/sh
# Builds dist/WhatsThis.app, a normal double-clickable Mac app.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p whatsthis
app=dist/WhatsThis.app/Contents
rm -rf dist/WhatsThis.app
mkdir -p "$app/MacOS" "$app/Resources"
cp target/release/whatsthis "$app/MacOS/"
sips -s format icns src-tauri/icons/icon.png --out "$app/Resources/icon.icns" >/dev/null
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>me.tgoyal.whatsthis</string>
  <key>CFBundleName</key><string>WhatsThis</string>
  <key>CFBundleDisplayName</key><string>What's This?</string>
  <key>CFBundleExecutable</key><string>whatsthis</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - dist/WhatsThis.app
echo "Built dist/WhatsThis.app"
