#!/bin/sh
# Builds dist/Void.app, a normal double-clickable Mac app.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p void
app=dist/Void.app/Contents
rm -rf dist/Void.app
mkdir -p "$app/MacOS" "$app/Resources"
cp target/release/void "$app/MacOS/"
sips -s format icns src-tauri/icons/icon.png --out "$app/Resources/icon.icns" >/dev/null
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>me.tgoyal.void</string>
  <key>CFBundleName</key><string>Void</string>
  <key>CFBundleDisplayName</key><string>Void</string>
  <key>CFBundleExecutable</key><string>void</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - dist/Void.app
echo "Built dist/Void.app"
