#!/bin/sh
# Publishes site/ to void.tgoyal.me, stamped with the current version.
set -e
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist/site && mkdir -p dist/site
cp site/* dist/site/
cp src-tauri/icons/icon.png dist/site/
sed -i '' "s/__VERSION__/$version/g" dist/site/index.html
${WRANGLER:-npx --yes wrangler@4} deploy
