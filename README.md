# Void

[![What is UBF8T346G9.Office? Know what's filling your Mac before you delete it.](site/og.png)](https://void.tgoyal.me)

See what is using your Mac's storage, and find out what each thing actually is.

**[Download for Mac](https://github.com/tejalgoyal2/void/releases/latest/download/Void.zip)** · [void.tgoyal.me](https://void.tgoyal.me) · free and open source

Most cleaners show you sizes and a delete button. Void answers the question that comes first: **what is this folder, and what happens if I remove it?**

Void is read-only. It has no delete button.

## What it does

It answers one question: **my Mac is full, so what is all this, and what can I remove?**

- **Overview:** how much you can clear safely, then where your space went, in plain groups.
- **Apps:** each app with everything it keeps.
- **Biggest files:** videos, photos, audio, zips, installers, documents.
- **Free up space:** what comes back by itself, and what you'd have to download again.
- **All folders:** the whole disk, hidden folders included, with plain names.

It works like Finder: click to see what something is, double-click to go inside. Each thing gets one answer: `safe to clear`, `re-downloads`, `check first`, `leave it` or `not sure`. Void never deletes anything, and never guesses that a stranger is safe.

External drives appear in the sidebar. Changed something? **Rescan** updates just the folder you're in.

| Do this | With |
|---|---|
| Back, forward | Mouse side buttons, or ⌘[ and ⌘] |
| Select, open | ↑ ↓, then Enter or → |
| Up a folder | ⌘↑ |
| Rescan here | ⌘R |

## Install

Runs on Apple silicon and Intel Macs, macOS 11 or later. It has been tested on Apple silicon; the Intel build has been run through Rosetta, not yet on an Intel Mac.

1. [Download Void](https://github.com/tejalgoyal2/void/releases/latest/download/Void.zip), unzip it and move it to Applications.
2. Open it. macOS blocks it the first time, because the app isn't signed with a paid Apple developer account.
3. Go to System Settings > Privacy & Security and choose **Open Anyway**.

### Full Disk Access

macOS hides some folders from every app. To see more, open System Settings > Privacy & Security > Full Disk Access, turn on Void, and reopen it. After updating, you may need to turn it off and on again.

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
- Anything that could not be measured is shown as `unreadable`, not hidden.

## Limits

- No deleting or app removal yet.
- APFS clones are counted once per copy, so totals can read high.
- Snapshots and admin-only folders land in `unreadable`.
- Explanations cover common folders. The rest show as `unknown`.

## Code

| Path | What's in it |
|---|---|
| `engine/` | Scanning, app matching and explanations (Rust) |
| `src-tauri/` | The window and its read-only commands |
| `ui/` | The screens (plain HTML, CSS and JavaScript) |
| `site/` | The web page at void.tgoyal.me |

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

Found a folder Void doesn't know? Add one line to `engine/src/know.rs` and open a pull request. If you're not sure it is safe to delete, mark it `Think`.

```bash
cargo test -p engine
```

```bash
cargo run --release -p engine --bin scan -- --unknown
```

The first runs the tests. The second lists large folders that still have no explanation.

## Licence

[MIT](LICENSE)
