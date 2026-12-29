---
id: SPEC-magpie-mvp
companions:
  - stack.md
  - build-stages.md
  - ../../planning-artifacts/product-intent.md
  - ../../planning-artifacts/architecture/architecture-Magpie-2026-11-13/ARCHITECTURE-SPINE.md
  - decisions.md
sources: []
---

> **Canonical contract.** This SPEC and the files in `companions:` are the complete, preservation-validated contract for what to build, test, and validate. The owner brief (`product-intent.md`) is kept as a companion because it wins any disagreement with this spec.

# Magpie MVP

## Why

A vision plus an opportunity. Paste-style clipboard history is valuable, but the leading product is Apple-only and needs a subscription. Magpie gives the same everyday workflow (copy, find later, paste anywhere) on Windows and macOS, with all data kept on the user's machine and no account.

## Capabilities

- **CAP-1**
  - **intent:** The app records every clipboard change in the background: plain text, rich text/HTML, images and file paths, with timestamp and source app where the OS exposes it.
  - **success:** Copying each of the four types in another app produces one new history entry of the right type, with a timestamp and (where available) the source app name.
- **CAP-2**
  - **intent:** Copying content that is already in history moves the existing item to the top instead of adding a duplicate.
  - **success:** Copying the same content twice leaves one entry, now newest, with the same UUID.
- **CAP-3**
  - **intent:** A global hotkey (default CmdOrCtrl+Shift+V, user-configurable) opens a fully keyboard-driven history window listing items newest first with type-appropriate previews.
  - **success:** Hotkey shows the window in under 150 ms; arrows move the selection, Enter pastes, Esc dismisses, typing goes to search; text, HTML, image and file items each render a recognisable preview.
- **CAP-4**
  - **intent:** The user finds past text items by full-text search, with results updating as they type.
  - **success:** A query against 10,000 items returns in under 50 ms (measured in the Rust layer).
- **CAP-5**
  - **intent:** Choosing an item puts it on the clipboard, hides the window, returns focus to the previously active app and pastes there.
  - **success:** With permission granted, Enter on an item inserts it into the previously focused text field. On macOS a first-run flow explains and requests Accessibility; if refused, the item is still copied and the UI says "copied, press paste yourself".
- **CAP-6**
  - **intent:** The user can pin and unpin items, pinned items survive cleanup, and pinned items can be viewed on their own.
  - **success:** A pinned item survives a retention run that removes all its unpinned peers, and appears in the pinned view.
- **CAP-7**
  - **intent:** Sensitive copies are not recorded: concealed items from password managers, items from user-listed ignored apps, and anything copied while capture is paused. Copied text that is likely a password, API key, private key or card number is recognised on the computer and deleted after 1 minute by default; the user can choose 5, 10 or 30 minutes, never to save it, or to keep it.
  - **success:** Fake-clipboard tests show items with `org.nspasteboard.ConcealedType` / `ExcludeClipboardContentFromMonitorProcessing`, from an ignored app, or during pause are not stored. A likely secret is gone from the list, the search and the database file within 15 seconds of its time limit, also after a restart or sleep, unless it was pinned or put in a list; until then it shows the time left. With "never save" it is not written, makes no sound and does not join the Paste Stack. Recognition can miss secrets, and items from before are not checked.
- **CAP-8**
  - **intent:** History is trimmed by configurable maximum age and maximum count; pinned items are exempt; image data lives as files on disk and is deleted with its row.
  - **success:** After a retention run, no unpinned item is older than the age limit, the unpinned count is within the count limit, and no orphaned image files remain.
- **CAP-9**
  - **intent:** A tray/menu bar icon offers open, pause/resume capture, settings and quit; the app can optionally launch at login.
  - **success:** Each tray item works; enabling launch at login makes the app start after logging in again.
- **CAP-10**
  - **intent:** A settings screen lets the user change the hotkey, ignored apps, retention limits, launch at login and pause state.
  - **success:** Each setting changed in the UI takes effect without a restart and persists across restarts; invalid input (e.g. an unusable hotkey) shows a readable error.
- **CAP-11**
  - **intent:** Short sounds confirm that a copy was recorded and that an item was pasted; the user picks each sound (Chirp, Tap, Pop or None) and the volume.
  - **success:** The copy sound plays only when a copy was actually recorded (never for private copies or while paused), the paste sound when an item was pasted, and the copy sound when Magpie could only copy; None or volume 0 is silent.
- **CAP-12**
  - **intent:** The user can delete items, pinned or not, with Delete or Backspace, undo that while the window is open, and clear everything that is not pinned from Settings.
  - **success:** A deleted item is gone from the list, the search, the database file and the image folder; ⌘Z brings it back unchanged until the window hides; clearing asks first. Backspace never deletes an item while there is search text or while it is held down.
- **CAP-13**
  - **intent:** Shift with an arrow key selects several neighbouring items, to paste, delete or pin them together.
  - **success:** Texts arrive as one paste, one per line and without formatting; files as one paste; a mix is pasted one after another, in list order.
- **CAP-14**
  - **intent:** Text can be pasted without its formatting: once with Shift+Enter, or always with a setting.
  - **success:** Pasting a formatted item this way writes only its plain text to the clipboard.
- **CAP-15**
  - **intent:** Space shows the selected item large above the panel's cards, and Cmd/Ctrl+1 to 9 pastes one of the first nine items.
  - **success:** Arrows change the large preview, Space or Esc closes it, and the cards do not move; a copied video can be played there; holding Cmd/Ctrl shows the numbers.
- **CAP-16**
  - **intent:** The user can narrow items down by type, source app and date, on their own or with a search; links and colour codes are types of their own.
  - **success:** Every chosen filter holds for each result. A text that is one web address shows its site, one that is a colour code shows the colour. Nothing is loaded from a link.
- **CAP-17**
  - **intent:** Searching also finds pictures by the words in them (macOS).
  - **success:** A copied screenshot is found by a word in it shortly after the copy. The text is read on the Mac, and deleted with the picture.
- **CAP-18**
  - **intent:** A copied file is kept as a reference, never as a copy, and stays recognisable after its original is gone.
  - **success:** A renamed or moved file still pastes (macOS). A deleted one is marked "Original deleted" and shows the picture kept when it was copied. A disk that is not connected is not reported as a deletion. Stored pictures stay under 50 MB each and 1 GB together.
- **CAP-19**
  - **intent:** The user can sort items into named lists.
  - **success:** Cmd/Ctrl+L puts the selected items in lists, or takes them out. Tab goes through all, pinned and each list. Items in a list are never removed by limits or "Clear history", and undoing a deletion brings an item back to its lists.
- **CAP-20**
  - **intent:** The user can name any item and edit the text of text items.
  - **success:** Cmd/Ctrl+E changes the saved copy or adds a new item. The name is found by the search. An unsaved edit survives the window hiding.
- **CAP-21**
  - **intent:** A Paste Stack collects what is copied and pastes it again one by one (macOS).
  - **success:** Each Cmd+V in any app pastes the next item, first or last copied first; "Paste rest" pastes what is left at once. The items stay in the history.

## Constraints

- Stack is fixed: Tauri 2 + Rust, React + TypeScript + Vite, SQLite via rusqlite with FTS5. See `stack.md`.
- All capture, storage and search logic is in Rust; the frontend only renders and calls Tauri commands.
- No network calls, no telemetry, no account. Data never leaves the machine.
- Storage sits behind a trait and every item has a stable UUID, so sync can be added later.
- Idle CPU near zero: OS change notifications where they exist; polling only where they do not, at a documented, sane interval.
- The preview panel is always loaded, so it opens at once. The other windows exist only while they are used, and a used panel is replaced while hidden, to save memory.
- No `unwrap()` on anything touching the OS or disk; errors reach the UI as readable messages.
- The OS clipboard sits behind a trait; dedupe, retention, search and privacy tests run against a fake.
- The product name is defined in one place; nothing is copied from Paste's name, design, icons or copy.
- macOS and Windows for the MVP. Anything not run on a real machine for an OS is reported as untested.
- Adding an unmaintained or copyleft dependency, changing the stack, or cutting MVP scope requires the owner's approval first.

## Non-goals

- Cross-device sync, mobile apps, accounts, team sharing.
- AI features, payments, auto-update.
- Linux support (later; do not block it).

## Success signal

On a Mac and a Windows PC, a user copies text, a web snippet, a screenshot and a file, presses the hotkey, types a few letters of an earlier item, presses Enter, and that item is pasted into the app they were in, with the CPU near idle between copies and no network traffic from the app.

## Assumptions

- Settings persist locally in the app data directory.
- Rich text is stored as HTML plus its plain-text form; RTF-only copies keep the plain-text form.
- Default retention is 90 days and 5,000 items, both editable (the brief gives no defaults).
