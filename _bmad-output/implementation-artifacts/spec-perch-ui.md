---
title: 'Perch UI: preview panel, menu bar list, settings, sounds, rich previews'
type: 'feature'
created: '2026-12-27'
status: 'done'
baseline_commit: '1c4c6dd0e74b00b1dbb1e94aaffacdfce7e9fa20'
route: 'dispatch'
review_loop_iteration: 0
context:
  - '{project-root}/CLAUDE.md'
  - '{project-root}/_bmad-output/planning-artifacts/architecture/architecture-Magpie-2026-11-13/ARCHITECTURE-SPINE.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Magpie has one plain centred window that shows text only; Pause and Settings are disabled in the tray, and it still uses the Tauri logo. The owner approved a new design ("Perch") and asked for it to be built.

**Approach:** Build the approved screens in `_bmad-output/planning-artifacts/ux/perch/*.dc.html` with real behaviour behind every control: a wide preview panel on the shortcut, a list under the menu bar icon, tray and in-window menus, a settings screen, copy and paste sounds, image/HTML/file items, and the bird as logo.

## Boundaries & Constraints

**Always:**
- Shortcut (default Cmd/Ctrl+Shift+V), "Open Magpie" and a second launch open the **preview panel**: 1240×196 logical px, bottom centre, 24 px above the work area's bottom edge, on the monitor with the cursor; on narrower monitors, work-area width minus 32 px.
- Left click on the tray icon toggles the **list**: 380×600, directly under the icon (above it if the bar is at the bottom), kept inside the work area. Right click shows the native menu: Open Magpie, Pause/Resume capture, Settings…, separator, Quit; when paused, a disabled "Capture is paused" line on top. Same on macOS and Windows.
- The bird button in both windows opens the in-window menu from the design. "Settings…" always opens the list window on its Settings tab.
- Pasting moves the item to the top, never duplicates it.
- Copy sound: only when a copy was actually recorded. Paste sound: when pasted. When Magpie could only copy, play the copy sound. Chirp, Tap, Pop, None; volume 0–100; play buttons in settings. Defaults: Chirp, Chirp, 60.
- Settings take effect at once, persist, and follow AD-10. Defaults: 90 days, 5,000 items, launch at login off, not paused, no ignored apps.
- Concealed and transient copies, copies from ignored apps, and copies while paused are never read or stored (AD-6). Pinned items are exempt from retention.
- Light and dark follow the system. No network access; the font is bundled.
- Existing guarantees stay: AD-1 to AD-18, no `unwrap()` on OS/disk paths outside tests, readable errors.

**Never:** Named lists, timed pause, ⌘1–9 paste, colour-headed cards or anything else copied from Paste. No new dependencies beyond `tauri-plugin-autostart` and `@fontsource-variable/figtree`. No injected clipboard HTML (`dangerouslySetInnerHTML`). No AI attribution. No push, merge or PR. Do not implement Windows paste-back (stage g).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Kinds | Clipboard has files, image, HTML, text in any mix | Kind = first of files > image > html > text; all representations stored and written back together | A representation that fails to read is skipped; none left → nothing recorded |
| Same copy twice | Same image, HTML or files again | One item, now newest, same id, still pinned if it was | N/A |
| Private copy | Concealed/transient marker, ignored app (case-insensitive), or paused | Nothing read, stored or played | N/A |
| Bad shortcut | Unparsable, no Cmd/Ctrl/Alt, or taken by another app | Old shortcut keeps working; settings unchanged | Readable error under the field |
| Bad limits | 0, negative, over 3,650 days or 100,000 items | Settings unchanged | Readable error |
| Retention | Items too old or over the count | Unpinned ones removed with their image files; pinned kept and not counted | Missing file ignored |
| Old database | Schema v1 with items | Migrates, keeps every item, default settings | Existing newer-schema error |
| Corrupt settings row | Invalid JSON | Defaults used, except capture starts paused | Logged without contents |
| Panel to list | One window open, the other is opened | First one hides; the paste target app is kept | N/A |
| Tray click with list open | Click on the icon while the list is open | List closes and does not reopen | N/A |

</frozen-after-approval>

## Code Map

- `src-tauri/src/shell/window.rs` -- single `main` window; `show/hide/toggle`, `remember`, `forget_target`. Trap: the blur handler clears `target`, so switching windows would lose the paste app. Clear only when neither window is visible. Trap: a tray click blurs (hides) the list before the click event arrives; ignore a click within ~300 ms of a blur-hide.
- `src-tauri/src/shell/{tray,hotkey,mod,state,commands,error}.rs`, `src-tauri/src/lib.rs` -- wiring; startup order is AD-18.
- `src-tauri/src/services/capture.rs` -- `capture_once`: own-write checks before and after reading stay; the privacy filter goes right after `formats()`. `watch` calls `notify` once per recorded change (hook for the copy sound).
- `src-tauri/src/services/paste.rs` -- `paste()` uses `get_text`/`write_text`; keep its order (AD-7, AD-12).
- `src-tauri/src/ports/{clipboard,store}.rs` -- traits plus fakes used by all service tests.
- `src-tauri/src/adapters/sqlite/{mod,migrations}.rs` -- V1 already has `html`, `image_path`, `file_paths`. Never edit V1; add V2 (`settings` table; `image_width`, `image_height`).
- `src-tauri/src/adapters/clipboard.rs` -- clipboard-rs 0.3.5: `get_html`, `get_image` (`RustImageData`: `to_png`, `to_rgba8`, `get_size`, `from_bytes`), `get_files`, `set(Vec<ClipboardContent>)`.
- `src-tauri/src/adapters/macos.rs` -- objc2 patterns; `dispatch2::run_on_main` for AppKit.
- `src/App.tsx` (375 lines, over the limit), `src/components/*`, `src/api.ts` (only `invoke`/`listen` caller), `src/App.css`.
- Design files: sizes, colours (`themes` in each script), text and states (`screen` prop: list, search, pinned, firstrun, copied, paused, error, menu) are exact. Their `play()` gives the tone frequencies and lengths. Bird path: the 24×24 `<path>` in `PerchLogo.dc.html`.

## Tasks & Acceptance

**Execution:** (tests first for domain and services)
- [x] `src-tauri/src/domain/{settings,privacy,sound,item}.rs` -- `Settings` with validation; pure `should_capture`; WAV synthesis of the three sounds for copy/paste at a volume; payload type for all four kinds and their dedupe keys (AD-3)
- [x] `src-tauri/src/ports/*` -- read/write all representations; settings load/save, `prune`, full-item read on `Store`; `SoundPlayer` port; fakes
- [x] `src-tauri/src/adapters/sqlite/*` -- V2 migration, image files under `images/<id>.png` (AD-5) with orphan sweep, prune in one transaction
- [x] `src-tauri/src/adapters/*` -- clipboard kinds; sound (macOS `NSSound` from data on the main thread, kept alive while playing; Windows `PlaySoundW` from memory); macOS rounded window corners via the content view's layer (no private API)
- [x] `src-tauri/src/services/{settings,retention,capture,paste}.rs` -- AD-10 `SettingsService`, AD-15 retention, filter and kinds in capture, all representations on paste
- [x] `src-tauri/src/shell/*`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json` -- windows `preview` and `main` (created once, hidden; pure tested functions for placement); tray per above with rebuilt menu and paused icon; `get_settings`, `update_settings`, `set_paused`, `play_sound`, `open_window`, `quit`; pause the global shortcut while one is being recorded, always restoring it when recording ends or the window hides; asset protocol scoped to the images folder only; autostart (skipped in isolated dev runs); events sent to the window concerned
- [x] `src/` -- split `App.tsx` into hooks and components; `Preview` and `List` windows by window label, Settings tab, bird menu, item previews (HTML rebuilt as React elements from an attribute-free allowlist via `DOMParser`; capped size), keyboard as in the design, permission and notice states kept; every file under 250 lines
- [x] `src-tauri/icons/*` -- bird app icon (amber `#f5b942` rounded square, dark bird) through `npx tauri icon` from a committed SVG; macOS template tray icons, normal and paused; coloured tray icon on Windows. Do not keep generated mobile icons
- [x] `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and lockfiles -- version 0.3.0
- [x] `README.md`, `DECISIONS.md`, `_bmad-output/specs/spec-magpie-mvp/SPEC.md` -- how to open each window; decisions made (two windows, tray click on macOS, sounds, privacy defaults); add a sounds capability

**Acceptance Criteria:**
- Given any other app in front, when the shortcut is pressed, then the panel shows as designed with the newest item selected, and Enter pastes into that app.
- Given the panel, when the user types, uses arrows, Tab, Cmd/Ctrl+P or Esc, then it searches, moves, switches All/Pinned, pins, or closes; left/right move only while the search is empty.
- Given the tray menu or in-window menu, when capture is paused, then both windows, tray icon and menu show it, and it survives a restart.
- Given each design state, when it applies, then both windows show it with the design's text (with Ctrl instead of ⌘ off macOS).

## Implementation Notes

- Settings load before the first retention run, because retention needs the limits; recorded in `DECISIONS.md` as a refinement of AD-18.
- Clicking the tray icon while the panel is open blurs (hides) the panel first. The blur keeps a copy of the paste target for one second so that opening the list still pastes into the right app.
- Placement works in points on macOS and physical pixels on Windows (`shell/placement.rs`, pure and tested); `shell/screens.rs` converts from Tauri's values.
- Not tested on a real desktop: shortcut, tray clicks, window placement, real paste, sounds, launch at login, and everything on Windows.

## Spec Change Log

## Review Triage Log

Prefixes: B blind-hunter, G and O verification-gap, E edge-case-hunter.

| Finding | Claim | Verdict | Route | Evidence |
|---|---|---|---|---|
| B1 / O2 (two layers) | Ignored apps do nothing on Windows | medium | patch | `app_name()` returns None there while Settings promises the copies are never saved. Lookup itself is stage g; the UI and README must say so. |
| B2 | Clipboard changing mid-read can mix or keep a private copy | high | patch | `capture_once` re-checks only the final state. |
| E2 | Same: mixed representations | high | patch | Same root cause as B2. |
| B3 | Marker list incomplete | medium | patch | `Clipboard Viewer Ignore` is missing. `AutoGeneratedType` is not a privacy marker, so it stays out. |
| B4 | Unreadable settings are not explained, all-or-nothing | medium | patch | The harmful part is confirmed: default limits then trim history. Salvaging fields and extra UI are rejected as added complexity; the matrix asks for defaults plus paused. |
| B5 | Lower limit deletes at once on blur | high | patch | `onBlur={commit}` followed by `run_retention`; permanent loss from a half-typed number. |
| E15 | Same: partial number committed on blur | high | patch | Same root cause as B5. |
| B6 | Image key ignores size | medium | patch | Only `rgba` is hashed; the second image is never stored. |
| E1 | Same: image key | medium | patch | Same root cause as B6. |
| B7 | Some files missing on paste is silent | low | reject | Real but uncommon, and a notice needs a new outcome through paste, DTO and UI. |
| E4 | Same: some files missing | low | reject | Same as B7. |
| B8 | File cards hide the total | medium | patch | DTO cuts names to three and sends no count. |
| B9 | Strip scroll ignores the permission prompt | medium | patch | `(index - 1) * CARD_STEP` assumes the cards start at 0. |
| E14 | Same: strip scroll | medium | patch | Same root cause as B9. |
| B10 | Strip snaps back on every refetch | medium | patch | The effect depends on `items`, a new array each time. |
| B11 | Hidden windows refetch | low | reject | One bounded local query per window per copy; not idle work. |
| B12 | No image size limit or thumbnails | medium | defer | Extends the existing deferred per-item size cap. |
| B13 | Open at login can drift from the system | medium | defer | Nothing reads the real state; needs a decision on which side wins. |
| B14 | Risky shortcuts accepted | low | reject | Needs a deliberate recording by the user, and the matrix accepts Alt. |
| B15 | Missing-modifier error omits the kept shortcut | low | patch | Wrong error variant; direct correction. |
| B16 | HTML allowlist, hooks and `cf_html` untested | medium | patch / defer | `cf_html` with G6; frontend part with G7. |
| B17 | No way to delete an item or clear history | medium | defer | True; the approved design has no such control. Needs an owner decision. |
| G1 | Privacy re-check untested | medium | patch | Pre-verified by mutation. |
| G2 | Pause on failed settings load untested | medium | patch | Pre-verified by mutation. |
| G3 | Missing-files guard untested | medium | patch | Pre-verified by mutation. |
| G4 | View names shared with the UI untested | medium | patch | Pre-verified by mutation. |
| G5 | Immediate trim on limit change untested | medium | defer | Needs the mock-runtime harness already deferred. |
| G6 | `cf_html` offsets untested | medium | patch | Pre-verified. |
| G7 | HTML allowlist untested | medium | defer | Needs a frontend test runner, already deferred. |
| O1 | Copied `<constructor>` tag crashes the window | high | patch | `ALLOWED[name]` finds inherited object members and there is no error boundary. |
| E3 | Interrupted image write is never repaired | medium | patch | `fs::write` goes straight to the final path and `exists()` then hides it. |
| E5 | List may open on the wrong monitor | medium | patch | The first monitor whose scale happens to fit is taken. |
| E6 | Double-click on the Windows tray only flashes the list | medium | patch | `DoubleClick` is ignored, and the second Up closes. |
| E7 | Tray refresh race | low | reject | Needs two setting changes within milliseconds. |
| E8 | Failed pause from the tray is only logged | low | reject | Needs a failed database write; icon and menu keep showing capture as running. |
| E9 | Shortcut taken at startup is only logged | medium | defer | Existed before this change; needs new state and UI. |
| E10 | Re-recording the same dead shortcut reports success | low | defer | Same root cause as E9. |
| E11 | Old notice timer hides the other window | medium | patch | `return_to_previous_app` hides both windows. |
| E12 | Enter pastes from the previous result list | high | patch | The old selection stays active until the search answers; the wrong item is pasted. |
| E13 | HTML that rebuilds to white space shows a blank card | medium | patch | Only `content.length` is checked. |
| E16 | Two quick ignored-app edits lose one | low | reject | Needs a second click before a local save returns. |
| E17 | `window-shown` lost before the UI subscribed | low | reject | Only in the first moments after launch. |
| E18 | Missing image file shows a broken picture | low | reject | Needs files deleted outside the app. |
| E19 | List keeps its old scroll on reopening | medium | patch | The effect runs only when `selected` changes. |
| E20 | No fallback app name | low | patch | Direct correction in `main.tsx`. |
| E21 | An error hides "Capture is paused" in the panel | medium | patch | `Status` returns early; breaks the third acceptance criterion. |

After the patches (reported by the implementer):

| Finding | Claim | Verdict | Route | Evidence |
|---|---|---|---|---|
| P1 | Unreadable settings: trimming resumes after a restart once another setting was saved | medium | defer | The protection lasts one session; a lasting one needs a stored state. |
| P2 | A copy landing mid-read can play the copy sound twice | low | reject | Needs two copies within one read; the item is not duplicated. |

## Design Notes

The mock's click stands in for paste: in the app a single click on an item pastes, as today; the Pin and Paste buttons act on the selected item, and hovering does not select. In the mock "Pasted…" is a message; in the app the window closes instead, so it is not shown. Buttons inside items must not trigger the item's own click.

## Verification

**Commands** (run independent ones at the same time; the cargo commands share a build lock, so run those in sequence beside the npm build):
- `cd src-tauri && cargo fmt --check` -- clean
- `cd src-tauri && cargo clippy --all-targets -- -D warnings` -- clean
- `cd src-tauri && cargo test` -- all pass
- `npm run build` -- type-checks and builds
- `wc -l src/*.ts* src/*/*.ts*` -- every file under 250

**Smoke test:** run with `MAGPIE_DATA_DIR` set to a new temp folder; confirm it starts, creates schema v2 and logs no errors, then stop it. Do not write to the user's clipboard, turn on launch at login, or touch `~/Library/Application Support/app.magpie.desktop`. The user's keyboard, tray clicks and paste cannot be tested from here: report them as untested.
