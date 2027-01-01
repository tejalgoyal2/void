#!/bin/sh
# Builds dist/Void.app, one app that runs on both Apple silicon and Intel Macs.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Keep this machine's folder names out of the program that gets shared.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
export MACOSX_DEPLOYMENT_TARGET=11.0
targets="aarch64-apple-darwin x86_64-apple-darwin"
rustup target add $targets >/dev/null 2>&1
cargo build --release -p void --target aarch64-apple-darwin --target x86_64-apple-darwin
app=dist/Void.app/Contents
rm -rf dist/Void.app
mkdir -p "$app/MacOS" "$app/Resources"
lipo -create -output "$app/MacOS/void" target/aarch64-apple-darwin/release/void target/x86_64-apple-darwin/release/void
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
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSRemovableVolumesUsageDescription</key><string>Void reads names and sizes on a drive you choose to look at.</string>
  <key>NSAppleEventsUsageDescription</key><string>Void asks Finder to empty the Trash, and to move things that need your password.</string>
  <key>NSDesktopFolderUsageDescription</key><string>So Void can add up what's on your Desktop. It only reads names and sizes.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>So Void can add up what's in Documents. It only reads names and sizes.</string>
  <key>NSDownloadsFolderUsageDescription</key><string>So Void can add up what's in Downloads. It only reads names and sizes.</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
PLIST
codesign --force --sign - dist/Void.app
echo "Built dist/Void.app"
