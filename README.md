# Magpie

A local-first, cross-platform clipboard manager. Magpie records what you
copy, keeps it searchable, and pastes any past item into the app you're
working in. No account, no telemetry, no network calls: your history never
leaves your machine.

Status: early development. Windows and macOS first; Linux later.

## Requirements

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

## Setup

```sh
git clone https://github.com/ilyaskarim/Magpie.git
cd Magpie
npm install
```

## Run (development)

```sh
npm run tauri dev
```

Magpie runs in the background. It has no Dock icon on macOS; look for it
in the menu bar (macOS) or the system tray (Windows).

- **Open the preview panel** at the bottom of the screen:
  <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd> on macOS,
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd> on Windows, or "Open Magpie"
  from the tray menu.
- **Open the list:** left-click the tray icon; click again to close it.
- **Open the menu:** right-click the tray icon, or click the bird in either
  window. It pauses capture, opens the settings and quits.
- **Paste an item:** click it, or select it with the arrow keys and press
  <kbd>Enter</kbd>. Type to search, <kbd>Tab</kbd> goes through all
  items, pinned items and your lists, <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>P</kbd> pins.
  <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>9</kbd> pastes one of
  the first nine at once. Add <kbd>Shift</kbd> to leave out the formatting.
- **Filter:** <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>F</kbd> narrows items down
  by type, app or date. On macOS, searching also finds pictures by the words
  in them.
- **Select several:** hold <kbd>Shift</kbd> with the arrow keys, then paste,
  delete or pin them together.
- **Delete:** <kbd>Delete</kbd> or <kbd>Backspace</kbd>; while there is search
  text, <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Backspace</kbd>.
  <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it until the window
  closes. "Clear history" is in the settings.
- **Look closer:** <kbd>Space</kbd> in the panel shows the selected item large
  (<kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Y</kbd> while searching).
- **Lists:** <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>L</kbd> puts the selected
  items in named lists. They stay there, like pinned items.
- **Name or edit:** <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>E</kbd> gives an item a
  name and changes its text, or saves it as a new item.
- **Paste Stack** (macOS): <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> or the
  menu opens it. Copy several things, then press <kbd>Cmd</kbd>+<kbd>V</kbd>
  once for each, in any app.
- **Dismiss a window:** <kbd>Esc</kbd>, or click anywhere else.

Copied files are kept as references, not copies. If an original is deleted,
its item stays, marked "Original deleted", but can no longer be pasted.

The shortcuts, plain text, sounds, animations, limits, ignored apps and launch
at login are in the Settings tab of the list. Ignoring apps does not work on Windows yet: Magpie
cannot tell there which app a copy came from.

To keep test runs away from your real history, a debug build can use a
throwaway data folder (ignored by release builds):

```sh
MAGPIE_DATA_DIR=/tmp/magpie-dev npm run tauri dev
```

Such a run also leaves launch at login alone.

History is stored in SQLite, with images as files next to it, under the app's local data folder
(`~/Library/Application Support/app.magpie.desktop/` on macOS,
`%LOCALAPPDATA%\app.magpie.desktop\` on Windows).

## Build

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

## Tests

```sh
cd src-tauri
cargo test
```

## BMad Method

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

## Renaming the app

The user-facing name is `productName` in `src-tauri/tauri.conf.json`.
Rust reads it through `app_name()` and the frontend through
`getName()`. The crate name (`magpie`), npm package name and bundle
identifier (`app.magpie.desktop`) are internal identifiers. Change them
only if you also want a new identity on disk, because the identifier
decides where user data is stored.
