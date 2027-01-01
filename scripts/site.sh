#!/bin/sh
# Publishes site/ to void.tgoyal.me, stamped with the current version. The app's
# own screens go to /app/, with site/demo.js standing in for a Mac.
set -e
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist/site && mkdir -p dist/site/app
cp site/_headers site/index.html site/style.css site/og.png src-tauri/icons/icon.png dist/site/
cp ui/* site/demo.js dist/site/app/
sed -i '' "s/__VERSION__/$version/g" dist/site/index.html
sed -i '' 's|  <script type="module"|  <script src="demo.js"></script>\
&|' dist/site/app/index.html
grep -q demo.js dist/site/app/index.html
[ -n "$DRY_RUN" ] || ${WRANGLER:-npx --yes wrangler@4} deploy
