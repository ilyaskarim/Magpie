<div align="center">

<img src="docs/images/icon.png" width="96" alt="The Magpie icon: a small bird">

# Magpie

**A clipboard manager that remembers what you copy, and keeps it to itself.**

No account, no telemetry, no network calls. Your history never leaves your computer.

[**Download for macOS**](https://github.com/ilyaskarim/Magpie/releases/latest) ·
[Features](#features) · [Shortcuts](#shortcuts) · [Development](#development) ·
[Changelog](changelog.md)

[![Latest release](https://img.shields.io/github/v/release/ilyaskarim/Magpie?label=release&color=8a5a00)](https://github.com/ilyaskarim/Magpie/releases/latest)
[![Checks](https://github.com/ilyaskarim/Magpie/actions/workflows/checks.yml/badge.svg?branch=main)](https://github.com/ilyaskarim/Magpie/actions/workflows/checks.yml)

</div>

![The Magpie panel at the bottom of the screen, with a text, a picture, a link, a colour and a PDF as cards](docs/images/panel.webp)

<p align="center"><sub>The screenshots show example content.</sub></p>

## Features

- **Everything you copy:** text, links, colours, pictures and files, each with
  a fitting preview.
- **Find it again:** search as you type, or filter by type, app and date.
- **Search the text in screenshots (macOS):** copy a screenshot, then find it
  by any word in it. A small "Processing…" loader shows until the picture is
  ready to be found. The text is read on your Mac and never leaves it.
- **Keep it in order:** pin items, sort them into named lists, give them a name
  and edit their text.
- **Paste your way:** one item or several at once, with or without formatting.
- **Your files stay where they are:** Magpie keeps a reference and a small
  picture, never a copy. If an original is deleted, its item stays, marked
  "Original deleted", but can no longer be pasted.
- **Passwords do not stay:** likely passwords, API keys, private keys and card
  numbers are recognised on your computer and deleted 1 minute after you
  copied them. In the settings you can choose 5, 10 or 30 minutes, never save
  them, or keep them. Pin one to keep it. Magpie [can miss some](#your-data).
- **Your rules:** pause capture, ignore apps (macOS), limit how much is kept,
  and choose the shortcuts and sounds.

### In the menu bar

Click the bird to see your history as a list, your lists and the settings.

![The menu bar window three times: the history, the settings and the choice of lists](docs/images/windows.webp)

### Name and edit

Fix a typo or give an item a name you will remember. The original stays as it
is.

![The editor above the cards, with a field for the name and one for the text](docs/images/edit.webp)

### Paste Stack

Copy several things in a row, then paste them one by one in any app. macOS only.

<p align="center"><img src="docs/images/stack.webp" width="520" alt="The Paste Stack window: one of four items is pasted and the next one is highlighted"></p>

## Install

1. Download the `.dmg` from the
   [latest release](https://github.com/ilyaskarim/Magpie/releases/latest), open
   it and drag Magpie to Applications.
2. Open Magpie. macOS blocks it the first time; see
   [Known issues](#known-issues) for how to open it.
3. To let Magpie paste for you, allow it under **Privacy & Security >
   Accessibility** when it asks.

Magpie has no Dock icon; look for the bird in the menu bar.

| System | Status |
| --- | --- |
| macOS | Available, for Apple and Intel chips. Tested on macOS 26. |
| Windows | In Progress (Can be tested). [Build it from source](#development); it does not paste by itself or ignore apps yet. |
| Linux | Planned. |

## Known issues

### macOS says "Magpie" Not Opened

The first time you open a downloaded version, macOS warns that "Apple could not
verify 'Magpie' is free of malware". This appears because Magpie is not yet
notarised by Apple; it does not mean that malware was found.

To open it:

1. Choose **Done** in the warning, not **Move to Trash**.
2. Go to **System Settings > Privacy & Security** and scroll down to
   **Security**.
3. Next to "Magpie was blocked to protect your Mac", choose **Open Anyway** and
   confirm.

You may need to do this again after downloading an update. I will work on fixing
this in a future release.

## Shortcuts

On Windows, use <kbd>Ctrl</kbd> instead of <kbd>Cmd</kbd>. On a Mac,
<kbd>Backspace</kbd> is the key labelled "delete".

| Keys | What they do |
| --- | --- |
| <kbd>Cmd</kbd> <kbd>Shift</kbd> <kbd>V</kbd> | Open the panel |
| <kbd>Cmd</kbd> <kbd>Shift</kbd> <kbd>C</kbd> | Open the Paste Stack (macOS) |
| <kbd>Enter</kbd> | Paste the selected items |
| <kbd>Shift</kbd> <kbd>Enter</kbd> | Paste without formatting |
| <kbd>Cmd</kbd> <kbd>1</kbd> to <kbd>9</kbd> | Paste one of the first nine; add <kbd>Shift</kbd> to leave out the formatting |
| <kbd>Shift</kbd> with an arrow key | Select several |
| <kbd>Tab</kbd> | Go through all items, pinned items and your lists |
| <kbd>Cmd</kbd> <kbd>F</kbd> | Filter |
| <kbd>Cmd</kbd> <kbd>P</kbd> | Pin or unpin |
| <kbd>Cmd</kbd> <kbd>L</kbd> | Add to a list |
| <kbd>Cmd</kbd> <kbd>E</kbd> | Name or edit |
| <kbd>Space</kbd> | Show the item large, in the panel (<kbd>Cmd</kbd> <kbd>Y</kbd> while searching) |
| <kbd>Delete</kbd> or <kbd>Backspace</kbd> | Delete (<kbd>Cmd</kbd> <kbd>Delete</kbd> while searching; on a Mac laptop, <kbd>Cmd</kbd> <kbd>Fn</kbd> <kbd>Backspace</kbd>) |
| <kbd>Cmd</kbd> <kbd>Backspace</kbd> | Clear the search (macOS) |
| <kbd>Option</kbd> <kbd>Backspace</kbd> | Remove one word from the search (<kbd>Ctrl</kbd> <kbd>Backspace</kbd> on Windows) |
| <kbd>Cmd</kbd> <kbd>Z</kbd> | Undo deleting, until the window closes |
| <kbd>Esc</kbd> | Close |

The first two can be changed in the settings.

## Your data

History is stored in SQLite, with images as files next to it, under the app's local data folder
(`~/Library/Application Support/app.magpie.desktop/` on macOS,
`%LOCALAPPDATA%\app.magpie.desktop\` on Windows).

Deleted items are also overwritten in the database.

Magpie skips copies that an app marks as private, as many password managers do.
Other passwords, keys and card numbers are recognised by how they look, so this
can miss some, such as short or simple passwords, and now and then it takes
something else for one. The item then shows "Deletes in under 1 min"; pin it or
add it to a list to keep it.

Passwords inside links are not recognised, and the system clipboard is not
cleared. Items from before version 0.4.0 are not checked and get no time limit
when you copy them again; delete them first. Magpie has to be running to delete
an item on time; otherwise it does so at the next start.

## Development

Magpie is built with [Tauri 2](https://v2.tauri.app), Rust, React and
TypeScript. The reasons behind less obvious choices are in
the [spec files](_bmad-output/specs/spec-magpie-mvp/decisions.md).

### Requirements

| Tool | Version |
| --- | --- |
| Rust (via [rustup](https://rustup.rs)) | stable, 1.90 or newer |
| Node.js | 20.12 or newer |
| npm | comes with Node |

Platform prerequisites for Tauri 2 are listed at
<https://v2.tauri.app/start/prerequisites/>. In short:

- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Windows:** Microsoft C++ Build Tools ("Desktop development with C++")
  and WebView2 (preinstalled on Windows 10 1803+ and Windows 11).

### Run

```sh
git clone https://github.com/ilyaskarim/Magpie.git
cd Magpie
npm install
npm run tauri dev
```

To keep test runs away from your real history, a debug build can use a
throwaway data folder (ignored by release builds). Such a run also leaves
launch at login alone.

```sh
MAGPIE_DATA_DIR=/tmp/magpie-dev npm run tauri dev
```

### Test

```sh
npm run test:ui                 # the interface, in your installed Chrome
cd src-tauri && cargo test      # the Rust side
```

### Build

```sh
npm run tauri build
```

To build and install it on your own Mac:

```sh
scripts/install-macos.sh
```

This replaces `/Applications/Magpie.app` and keeps your history. The first
run creates a self-signed certificate, "Magpie Local Signing", in your login
keychain and signs every build with it, so the Accessibility permission
survives updates. When macOS asks to use the key, choose *Always Allow*. The
certificate is for this Mac only, not for distributing the app.

The installer or app bundle is written to `src-tauri/target/release/bundle/`.

<details>
<summary><b>BMad Method</b></summary>

Planning and stories are run with the [BMad Method](https://docs.bmad-method.org/)
(v6.12.4, `bmm` module), set up for Claude Code. The installed skills live
in `.claude/skills/`, BMad's runtime and shared config in `_bmad/`, and
planning artifacts in `_bmad-output/`.

Per-user install answers (your name, skill level) are not committed. After
cloning, run this once to create them; it needs Node.js 20.12+, Python
3.10+ and [uv](https://docs.astral.sh/uv/):

```sh
npx bmad-method@6.12.4 install --directory . --modules bmm --tools claude-code --yes
```

Then start Claude Code in the repo and run `/bmad-help`.

</details>

<details>
<summary><b>Renaming the app</b></summary>

The user-facing name is `productName` in `src-tauri/tauri.conf.json`.
Rust reads it through `app_name()` and the frontend through
`getName()`. The crate name (`magpie`), npm package name and bundle
identifier (`app.magpie.desktop`) are internal identifiers. Change them
only if you also want a new identity on disk, because the identifier
decides where user data is stored.

</details>

## Licence

Magpie is free to use, change and share under the [MIT licence](LICENSE).
