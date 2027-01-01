# Void

[![Void showing where the space on a Mac went, and how much is safe to clear](site/og.png)](https://void.tgoyal.me)

See what's filling your Mac, and clear it. Apps go with everything they left behind.

**[Download for Mac](https://github.com/tejalgoyal2/void/releases/latest/download/Void.zip)** or [try it in your browser](https://void.tgoyal.me). Free and open source.

## What it does

- **Overview:** how much is safe to clear, and where your space went.
- **Free up space:** temporary files, old build folders, installers, device backups, forgotten big files, and what deleted apps left behind. Tick what should go. Only things that come back by themselves are ticked for you.
- **Uninstall apps:** each app with everything it keeps on your Mac, removed together.
- **All folders:** the whole disk, hidden folders included, with plain names.
- **Biggest files:** videos, photos, audio, zips, installers and documents, wherever they are.
- **External drives:** each gets its own place, never counted with your Mac.

It works like Finder: click to see what something is, double-click to go inside. Each folder gets one answer: `safe to clear`, `re-downloads`, `check first`, `leave it` or `not sure`. Void never guesses that a stranger is safe.

## Removing things

Void always asks first, and things only go to the Trash. **Put back** undoes it. **Empty Trash** gets you the space.

When you uninstall an app, Void asks it to quit, then removes the app with its settings, caches and background helpers. Anything another app also uses is shown but not ticked. If part of it belongs to the whole Mac, macOS asks for your password.

Void will not move:

- macOS, or anything shared by the whole Mac, apart from the apps you remove and their own files
- anything it labels `leave it`, and your keys and passwords
- your main folders, such as Documents or Library (what's inside them can go)
- iCloud Drive and other synced folders, where deleting would delete everywhere
- pieces inside an app or a photo library

| Do this | With |
|---|---|
| Back, forward | Mouse side buttons, or ⌘[ and ⌘] |
| Select, open | ↑ ↓, then Enter or → |
| Up a folder | ⌘↑ |
| Rescan here | ⌘R |
| Move to Trash | ⌘⌫ |
| Game overlay | ⌃⌥V, from any app |

## Stats and the game overlay

**Stats** shows CPU, GPU, RAM, GPU RAM, charging, heat, and the frame rate of each screen. The **game overlay** puts the ones you choose in a small box on top of everything, full-screen games included. Pick the corner, and which screen if you have more than one. Clicks go through it.

Nothing is measured until you turn it on. Stats used about 2.5% of one processor core on an M4 Pro, and next to nothing when off.

The frame rate is how often the screen really got a new picture, so it can't go above the screen's refresh rate. Frame rates and some sensors need Apple silicon.

## Install

Runs on Apple silicon and Intel Macs, macOS 11 or later. It has been tested on Apple silicon; the Intel build has been run through Rosetta, not yet on an Intel Mac.

1. [Download Void](https://github.com/tejalgoyal2/void/releases/latest/download/Void.zip), unzip it and move it to Applications.
2. Open it. macOS blocks it the first time, because the app isn't signed with a paid Apple developer account.
3. Go to System Settings > Privacy & Security and choose **Open Anyway**.

### Full Disk Access

Without it, the first scan makes macOS ask about a few folders, and some stay hidden. To see more, open System Settings > Privacy & Security > Full Disk Access, turn on Void, and reopen it. After updating, you may need to turn it off and on again.

### Build it yourself

Needs [Rust](https://rustup.rs).

```bash
./scripts/bundle.sh
```

```bash
open dist/Void.app
```

## How it works

- Sizes are the space really used on disk, not the size a file claims. A virtual disk can claim 460 GB and use 8.
- Hard links are counted once. Cloud-only files are skipped, so a scan never downloads anything.
- Explanations are built in. Nothing is sent anywhere, and no network is used.
- Leftovers are matched by bundle id, by the shared folders an app is signed to use, and by exact name. Anything weaker is shown but never ticked.
- Anything that could not be measured is shown as `Hidden from Void`, not left out.

## Limits

- macOS asks for its permissions again after you update, because the app isn't signed with a paid Apple developer account.
- APFS clones are counted once per copy, so totals can read high.
- Snapshots and admin-only folders land in `Hidden from Void`.
- Explanations cover common folders. The rest show as `not sure`.

## Code

| Path | What's in it |
|---|---|
| `engine/` | Scanning, app matching, explanations and sensors (Rust) |
| `src-tauri/` | The window, menu bar, overlay and everything that removes |
| `ui/` | The screens (plain HTML, CSS and JavaScript) |
| `site/` | The web page at void.tgoyal.me, and the made-up Mac it runs the app on |

## Releasing

Versions follow [semantic versioning](https://semver.org). Set the number in `Cargo.toml`, add a section to `CHANGELOG.md`, commit, then:

```bash
./scripts/release.sh
```

```bash
./scripts/site.sh
```

The first tags the version and publishes it on GitHub. The second updates the web page.

## Contributing

Found a folder Void doesn't know? Add one line to `engine/src/know.rs` and open a pull request. If you're not sure it is safe to delete, mark it `Think`. What Void refuses to move is in `engine/src/remove.rs`.

```bash
cargo test -p engine
```

```bash
cargo run --release -p engine --bin scan -- --unknown
```

The first runs the tests. The second lists large folders that still have no explanation.

## Licence

[MIT](LICENSE)
