# What's This?

A small Mac app that shows where your storage went, and tells you in plain words what each thing is.

It only looks. There is no delete button.

## Run it

```bash
./scripts/bundle.sh
```

```bash
open dist/WhatsThis.app
```

Give it Full Disk Access (System Settings > Privacy & Security) to see more. After a rebuild you may need to turn that off and on again.

## Tabs

- **By app**: everything belonging to an app, added together
- **All folders**: the whole disk, hidden folders included
- **Easy wins**: big things that come back by themselves or re-download

## Not done yet

- Deleting and full app removal
- Cloned files (APFS) are counted once per copy, so totals can read a bit high
- Snapshots and admin-only folders show up as "couldn't see"

## Code

- `engine/`: scanning and explanations. Add new ones in `engine/src/know.rs`
- `src-tauri/`: the window
- `ui/`: the screens
