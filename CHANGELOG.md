# Changelog

## 0.4.0

- **Free up space** is now one list with tick boxes: temporary files, build folders, old installers, device backups, big files you haven't opened in a year, and what deleted apps left behind. Only things that come back by themselves are ticked for you
- **Uninstall apps**: removes an app with its settings, caches and background helpers. It asks an open app to quit first, and never ticks anything another app shares
- **Put back** undoes the last removal, and **Empty Trash** gets the space back without leaving Void
- Things that need your password can go too. macOS asks for it, Void never sees it
- **Stats**: CPU, GPU, RAM, GPU RAM, charging, heat and the frame rate of each screen. Nothing is read until you press Start
- **Game overlay**: those numbers in a small box on top of any app, full-screen games included. ⌃⌥V shows or hides it, and you choose the numbers, the corner and the screen
- Void stays in the menu bar, with free space and stats when you open its menu. You can turn that off
- External drives show what they are and how much is free, always apart from your Mac
- Three themes: Terminal, Black and Light

## 0.3.0

- New layout built around one question: what's filling my Mac, and can I remove it?
- **Move to Trash**, from the side panel or with ⌘⌫. It always asks first, says if something has the item open, and never deletes for good
- Void refuses to move macOS, your main folders, keys and passwords, iCloud folders, or pieces of an app or photo library
- **Overview** says how much is safe to clear and where the space went, in plain groups
- Works like Finder: a sidebar, back and forward, click to see, double-click to open
- One answer per thing: safe to clear, re-downloads, check first, leave it, not sure
- **Biggest files** by type, with a "not changed in a year" filter
- External drives, and rescanning just the folder you're in
- Back and forward from mouse side buttons, keyboard browsing
- Explains Apple's aerial wallpaper videos

## 0.2.1

- The app now passes its signature check however it is unzipped
- No build folder paths left inside the program

## 0.2.0

- Runs on Intel Macs as well as Apple silicon (macOS 11 or later)
- Explains many more folders: iPhone backups, the Photos library, Steam, WhatsApp, virtual machines, Android and iOS developer files and more
- Open source under the MIT licence

## 0.1.0

First release. Read-only.

- **apps**: everything belonging to an app, added together
- **folders**: the whole disk, hidden folders included
- **reclaimable**: large things that can be rebuilt or downloaded again
- A plain explanation for each folder: what it is, what happens if you delete it, what's inside, what's using it
- Real on-disk sizes, and anything unmeasured shown as `unreadable`

Apple silicon only.
