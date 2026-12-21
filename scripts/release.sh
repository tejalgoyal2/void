#!/bin/sh
# Tags the version in Cargo.toml and publishes it as a GitHub release.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
fail() { echo "release: $1" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
tag="v$version"
notes=$(awk -v h="## $version" '$0 == h {on=1; next} /^## / {on=0} on' CHANGELOG.md)

[ -n "$notes" ] || fail "CHANGELOG.md has no '## $version' section"
[ -z "$(git status --porcelain)" ] || fail "commit your changes first"
git rev-parse -q --verify "refs/tags/$tag" >/dev/null && fail "$tag already exists. Raise the version in Cargo.toml"

cargo test -p engine

# Build a fresh copy somewhere neutral, so the program carries no folder names
# from this Mac and contains only what is committed.
# A fixed, neutral path: a temp folder's name is unique to the Mac that built it.
build=/Users/Shared/void-build
mkdir "$build" || fail "$build already exists. Remove it and rerun"
trap 'rm -rf "$build"' EXIT
git clone -q . "$build/void"
"$build/void/scripts/bundle.sh"
app="$build/void/dist/Void.app"
! LC_ALL=C grep -a -q -e "$(whoami)" -e /var/folders/ "$app/Contents/MacOS/void" || fail "the program still contains paths from this Mac"
codesign --verify --strict "$app"

# The name stays the same across versions, so the download link never changes.
mkdir -p dist
zip=dist/Void.zip
rm -f "$zip"
ditto -c -k --norsrc --noextattr --noacl --keepParent "$app" "$zip"
(cd dist && shasum -a 256 Void.zip > Void.zip.sha256)

git tag -a "$tag" -m "Void $version"
git push origin HEAD "$tag"
printf '%s\n\nFirst launch: macOS will block it. Go to System Settings > Privacy & Security and choose **Open Anyway**.\n' "$notes" |
  gh release create "$tag" "$zip" "$zip.sha256" --title "Void $version" --notes-file -
