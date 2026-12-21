# Void

See what is using your Mac's storage, and find out what each thing actually is.

Most cleaners show you sizes and a delete button. Void answers the question that comes first: **what is this folder, and what happens if I remove it?**

Void is read-only. It has no delete button.

## What it does

| Tab | What you get |
|---|---|
| **apps** | Everything belonging to one app, added together: the app, its data, its caches |
| **folders** | The whole disk, hidden folders included |
| **reclaimable** | Large things that can be rebuilt or downloaded again |

Select anything to see:

- what it is and which app it belongs to
- what happens if you delete it, and how to get it back
- what kind of files are inside
- which running programs are using it

Each folder is labelled `safe`, `re-downloads`, `careful`, `keep` or `unknown`. If Void can't identify something, it says so. It does not guess that a stranger is safe to delete.

## Download

Get the latest build from [Releases](https://github.com/tejalgoyal2/void/releases/latest) (Apple silicon Macs). Unzip it and move **Void** to Applications.

Void is not signed with an Apple developer account yet, so macOS blocks it the first time. Open it once, then go to System Settings > Privacy & Security and choose **Open Anyway**.

## Build it yourself

Needs macOS and [Rust](https://rustup.rs). Tested on an Apple silicon Mac.

```bash
./scripts/bundle.sh
```

```bash
open dist/Void.app
```

### Full Disk Access

macOS hides some folders from every app. To see more, open System Settings > Privacy & Security > Full Disk Access, turn on Void, and reopen it. After rebuilding, you may need to turn it off and on again.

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

Add an explanation by adding one line to `engine/src/know.rs`.

```bash
cargo test -p engine
```

```bash
cargo run --release -p engine --bin scan -- --unknown
```

The first runs the tests. The second lists large folders that still have no explanation.

[RESEARCH.md](RESEARCH.md) lists what people complain about in other storage tools, and what Void does about each.
