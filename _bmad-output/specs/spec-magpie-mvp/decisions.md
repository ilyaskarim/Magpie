# Decisions

Non-obvious choices, the alternatives considered, and why. Newest
decisions are added at the end of each section. Architecture decisions
with `AD-n` IDs are defined in
`_bmad-output/planning-artifacts/architecture/architecture-Magpie-2026-11-13/ARCHITECTURE-SPINE.md`.

## Tooling and process

### BMad Method v6.12.4 (stable), not v7

- **Chosen:** `npx bmad-method@6.12.4 install --directory . --modules bmm --tools claude-code --yes`.
- **Alternatives:** v7, which the install docs now lead with
  (`npx skills add …` then `bmad setup`).
- **Why:** the docs label v7 a "preview alpha" whose install path changes
  often, and offer v6.12 as the stable option. The stable CLI supports the
  exact non-interactive flags in the brief. Migrating to v7 later is a
  documented path (`bmad migrate`).

### Personal BMad config not committed

- **Chosen:** `_bmad/config.user.toml`, `_bmad/core/config.yaml` and
  `_bmad/bmm/config.yaml` are gitignored.
- **Why:** they contain the installing user's name. Skills resolve config
  from `_bmad/config.toml` plus optional user layers, and fall back to
  shared defaults when the personal file is missing (checked with
  `resolve_config.py`). The README tells new clones how to regenerate it.

### Lean BMad planning path

- **Chosen:** `bmad-spec` (SPEC.md + stories.yaml) then
  `bmad-architecture` (spine), one pass each.
- **Alternatives:** the full path `bmad-help` recommends: `bmad-prd` →
  `bmad-architecture` → `bmad-create-epics-and-stories` →
  `bmad-sprint-planning`.
- **Why:** the brief already fixes stack, scope, out-of-scope and build
  order and asks for proportionate planning. A PRD would restate the
  brief, and the stages a–g already are the epics. `bmad-help` itself
  names `bmad-spec` as the leaner alternative.

## App shell

### Product name in one place

- **Chosen:** `productName` in `src-tauri/tauri.conf.json`. Rust reads it
  via `app_name()`, the frontend via `getName()`.
- **Alternatives:** a Rust `const` plus a TS constant (two places), or a
  generated file.
- **Why:** Tauri already needs `productName` for the bundle and window
  title, so any other constant would be a second copy to keep in sync.

### Menu-bar-only app on macOS; single instance

- **Chosen:** `ActivationPolicy::Accessory` (no Dock icon), plus
  `tauri-plugin-single-instance` so a second launch opens the existing
  window.
- **Why:** a clipboard manager lives in the background. Two instances
  would both record the clipboard and fight over the hotkey.

### Two windows, hidden and shown

- **Chosen:** `preview` (the wide panel) and `main` (the list and settings
  under the tray icon) are declared in `tauri.conf.json` with
  `visible: false`; close and focus loss hide them. Only one is visible at
  a time. The paste-back app is forgotten only when both are hidden, so it
  survives going from one window to the other.
- **Alternative:** one window that changes size and content.
- **Why:** the brief's under-150 ms target. When the windows exist is decided
  in "Windows exist only while they are needed".

### Tray click: the list on left, the menu on right, on both systems

- **Chosen:** left click toggles the list under the icon; right click opens
  the menu. This replaces "any click opens the menu" on macOS.
- **Why:** the approved design. The list is the everyday action, and the
  same menu is also behind the bird button in both windows.
- A click on the icon first takes focus from the list, which hides it. A
  click within 300 ms of that counts as "close", so it does not reopen.

### No opener plugin; strict CSP

- **Chosen:** removed the scaffold's `tauri-plugin-opener`; the CSP allows
  only `'self'`, IPC and local asset/data images.
- **Why:** the app must make no network calls. The CSP makes an accidental
  remote request from the webview fail.

### Window corners rounded through the view's layer (macOS)

- **Chosen:** the content view's layer is clipped to a radius.
- **Alternative:** a transparent window, which on macOS needs Tauri's
  private-API feature.

## Clipboard

### Own watcher on `clipboard-rs`, not a community Tauri plugin

- **Chosen:** `clipboard-rs` 0.3.5 (MIT) for reading, writing and change
  watching, wrapped in our own `Clipboard` port.
- **Alternatives:**
  - `tauri-plugin-clipboard` (CrossCopy): no commits since 2024-10.
  - `tauri-plugin-clipboard-x`: one maintainer, pins `clipboard-rs` 0.2.
  - `clipboard-master` + `arboard`: signal only, plus a second crate to
    read.
  - The official `tauri-plugin-clipboard-manager`: no change notification.
- **Why:** both community plugins are thin wrappers over `clipboard-rs`,
  but they hide the list of available formats, and the privacy filter
  needs that list to see concealed markers before reading content. Using
  the crate directly gives us that list, raw custom-format buffers, and
  one dependency instead of two.

### macOS polls; Windows does not

- **Chosen:** macOS checks `NSPasteboard.changeCount` every 500 ms and
  reads contents only when it changes. Windows uses
  `AddClipboardFormatListener` / `WM_CLIPBOARDUPDATE` with no polling.
- **Why:** macOS has no clipboard-change notification API. Reading an
  integer every 500 ms is negligible CPU, and it is the interval
  established tools such as Maccy use.

### Synthetic paste without `enigo`

- **Chosen:** call `CGEventPost` (macOS) and `SendInput` (Windows)
  directly for the single Cmd/Ctrl+V keystroke.
- **Alternatives:** `enigo` (MIT, maintained).
- **Why:** we need one key chord. `enigo` does not export its Accessibility
  check, which we need for the first-run flow, and the direct calls are
  about 30 lines per OS.

## Architecture (from the BMad review gate)

The full set is AD-1 to AD-18 in the architecture spine. These are the
ones where a reasonable person might have chosen differently:

### Pause survives a restart

- **Chosen:** `paused` is a persisted setting.
- **Alternative:** reset to capturing on every launch.
- **Why:** people pause to protect something sensitive. Silently
  resuming after a reboot or crash would break that expectation. The tray
  shows the paused state, so it is easy to notice.

### Clipboard content present at launch is not captured

- **Why:** Magpie cannot know where it came from (no source app, possibly
  copied before the user's ignore rules applied), and it may be something
  the user copied before pausing.

### Own writes identified by clipboard sequence number

- **Chosen:** after writing to the clipboard for paste-back, record the
  OS sequence number (`changeCount` / `GetClipboardSequenceNumber`) and
  ignore changes at or below it.
- **Alternatives:** compare content hashes, or "skip the next change".
- **Why:** the OS can rewrite what we wrote (CF_HTML headers, image
  re-encoding), so a hash match fails. A skip flag can swallow a real
  copy that lands at the same moment.

### Storage in the local, non-roaming app data directory

- **Why:** on Windows the roaming profile is synced on domain networks.
  A clipboard history database must stay on the machine.

### macOS bindings from the `objc2` family

- **Chosen:** `objc2-app-kit`, `objc2-core-graphics`,
  `objc2-application-services`, rather than the older `core-graphics`
  crate.
- **Why:** Tauri already depends on the `objc2` crates, so this adds no
  second set of CoreFoundation types and keeps one binding family.

### Release builds unwind on panic

- **Chosen:** no `panic = "abort"` in `[profile.release]`.
- **Alternative:** keep the scaffold's `panic = "abort"` for a slightly
  smaller binary.
- **Why:** AD-18 restarts the capture watcher after a panic via
  `catch_unwind`, which does nothing when panics abort the process.

### Text dedupe uses the raw bytes

- **Chosen:** the dedupe key for text is the exact UTF-8 bytes; `hello`
  and `hello\n`, or CRLF and LF versions, are different items.
- **Alternative:** normalise line endings and trailing whitespace first.
- **Why:** paste-back must return exactly what was copied. Merging
  near-identical copies would silently change what gets pasted.

### Polling merges very fast copies (macOS)

- Copies made within one 500 ms poll keep only the last one, and copies
  made while the watcher is restarting after a crash are not captured.
  This is the cost of polling on macOS; Windows uses change notifications.

### Isolated debug runs

- **Chosen:** debug builds honour `MAGPIE_DATA_DIR` (history stored there)
  and then skip the single-instance check. Release builds ignore it.
- **Why:** test runs must never write to a user's real history, and must
  be able to run next to an installed copy.

### Accessibility explainer answered: a marker file

- **Chosen:** `<root>/accessibility-asked`, created after the system
  prompt was shown, after the settings pane actually opened, or on "Not
  now". Once it exists, "Open Accessibility settings" opens the pane
  directly instead of the one-time system prompt.
- **Alternatives:** a `settings` table now; an in-memory flag.
- **Why:** the settings table did not exist yet, and an in-memory flag
  would show the explainer on every launch. It stays a file: it is not
  something the user sets.

### Paste-back without the permission: copy, say so, then return focus

- **Chosen:** when Accessibility is not granted (or no app was saved), Enter
  copies the item and moves it to the top but keeps the window open. The
  window shows "Copied — press ⌘V to paste" (Ctrl+V off macOS; "Copied —
  paste it where you need it" when there is no saved app) for about 1.5 s,
  then `return_to_previous_app` hides it and reactivates the saved app.
  Only the trusted path hides at once and goes on to activate and paste;
  if that later fails (app gone, timeout, keystroke failed), the notice
  appears the next time the window opens.
- **Alternatives:** hide at once and show the notice only on the next open;
  hide at once and reactivate the saved app without telling the user.
- **Why:** the user has to learn at paste time that they must press paste
  themselves, and returning focus afterwards means that is one keystroke.
  The keystroke is sent only when the saved app (same pid and bundle id)
  is confirmed frontmost, so it never lands in the wrong app.

### Search: word-prefix matching, newest first

- **Choice:** each word typed becomes a quoted FTS5 prefix term, and all
  must match (`hel wor` finds "hello world"). Case and accents are
  ignored. Results stay in recency order, not relevance order. User input
  is always quoted, so FTS5 operators (`AND`, `NEAR`, `*`, `col:`) are
  plain text, and the query is passed as a bound parameter.
- **Alternatives:** substring matching inside words (`LIKE '%x%'` or a
  trigram index); ranking by relevance (bm25).
- **Why:** prefix matching uses the existing FTS5 index and stays under
  50 ms at 10,000 items (13 ms measured). A clipboard history is mostly
  recalled by "the thing I copied recently", so recency order beats
  relevance order.

### Settings load before retention at startup

- **Chosen:** open → migrate → orphan sweep → load settings → retention →
  hotkey → watcher.
- **Why:** AD-18 lists retention first, but it needs the user's limits;
  running it with the defaults could delete items the user chose to keep.

### Unreadable settings: defaults, but paused

- **Chosen:** if the stored settings cannot be used, Magpie starts with the
  defaults and with capture paused, and logs that without the contents.
- **Why:** the list of ignored apps is lost with them, so recording could
  store something private. The tray and both windows show the pause.

### Privacy is checked before anything is read

- Copies marked concealed or transient, copies from ignored apps and copies
  made while paused are recognised from the format names, the source app and
  the settings only. No app is ignored by default: password managers mark
  their copies themselves.

### Sounds are generated, not shipped

- **Chosen:** Chirp, Tap and Pop are synthesised as WAV data in Rust, with
  the tones from the design, and played by the OS (`NSSound`,
  `PlaySoundW`). The copy sound plays only after a copy was recorded, and
  also when a paste could only copy.
- **Alternative:** audio files and a playback crate.
- **Why:** no new dependency, no licences, and volume is just a factor.

### HTML previews are rebuilt from an allowlist

- **Chosen:** copied HTML is parsed into an inert document and rebuilt as
  React elements from a short list of tags, without any attribute.
- **Alternatives:** a sandboxed iframe per card; a sanitiser library.
- **Why:** nothing copied can run, load or style anything, and no
  dependency is needed. Colours and fonts are lost in the preview only;
  pasting gives back the original.

### A blocked paste stays on screen

- **Chosen:** when macOS has not granted Accessibility, the notice no longer
  goes away after 1.5 s. It stays with a "Fix…" button, and Esc returns to
  the previous app so that ⌘V works there. This replaces the timed return
  above for that case only; without a saved app the timer stays.
- **Why:** the owner missed the short notice and saw only a paste that did
  nothing. The fix also explains the entry of an older version, which looks
  switched on but does not count.

### Local installs are signed with a self-signed certificate

- **Chosen:** `scripts/install-macos.sh` signs with a certificate it creates
  once in the login keychain. `tauri.conf.json` is unchanged.
- **Alternatives:** ad hoc signing; an Apple Developer ID.
- **Why:** macOS ties the permission to the signature, and an ad hoc one
  changes with every build. A Developer ID is needed to distribute the app,
  not to use it on one Mac.

### File previews come from Quick Look

- **Chosen:** on macOS, `QLThumbnailGenerator` makes the pictures for copied
  files, as in the Finder: photos, video frames, first pages, else the icon
  of the type. They load when a card scrolls into view, stay in memory and
  are never stored. The UI asks by item and position, never by path.
- **Alternatives:** the asset protocol for the original files; decoding
  images and videos ourselves.
- **Why:** one API covers every file type, and the web view gets no access
  to the user's folders. New direct dependencies: `block2` and
  `objc2-quick-look-thumbnailing` (same family as the other bindings) and
  `base64`; all permissive.
- **Limits:** a file that was moved or deleted shows its name only, and so
  do all files on Windows for now.

### All cards are equally wide, and switching is animated

- **Chosen:** every card is 232 px wide, so five fill the panel; the approved
  design widened the selected one to 420 px. The strip glides to the next
  card, colours fade, and All/Pinned slides in. Deleted cards shrink away
  while the others close the gap; the deletion itself does not wait. Settings > Animations turns
  this off (on by default), and "Reduce motion" in the system always wins.
- **Why:** the owner found the changing width distracting. Reopening the
  panel and searching stay instant, so nothing delays a paste.

### Deleting is immediate, and undo lives in memory

- **Chosen:** Delete or Backspace removes the selected items at once, pinned
  ones too. ⌘Z brings them back until the window hides; what it needs is only
  in memory. While there is search text those keys edit it: ⌘⌫ clears it, as in
  other apps, and ⌘ with forward Delete (⌘⌦) deletes the items.
  A held key never deletes. Clearing the history asks first and is final.
- **Alternatives:** asking every time; a trash folder in the database.
- **Why:** the main reason to delete is a secret copied by accident, so
  nothing may stay on disk. SQLite and its search index overwrite deleted
  content (`secure_delete`) and the journal is emptied after each deletion.
  This is not a guarantee against forensic tools or backups.

### Several items are joined where the clipboard allows it

- **Chosen:** neighbouring texts become one plain text, one per line, and
  files one list of files. A mix is pasted one by one, 300 ms apart, because
  the other app reads the clipboard only when it handles the keystroke.
  Without permission or a target app a mix is refused, not half copied.
- **Alternatives:** always one by one, which is slower and depends on timing.

### Number shortcuts and the large preview

- **Chosen:** ⌘1 to ⌘9 and a large preview on Space, which grows the panel's
  window upwards. This reverses the Perch spec, which left ⌘1 to ⌘9 out; the
  owner approved it on 2026-12-27. The list window has no large preview.

### Videos play in the large preview

- **Chosen:** a copied mp4, m4v, mov or webm file gets the web view's own
  player. The UI asks by item and position; the backend finds the file and
  only then allows the asset protocol to read that one file, until Magpie
  quits. A video that cannot be played keeps its Quick Look picture.
- **Alternatives:** playing on its own, as Quick Look does, which would be
  loud by surprise; opening the video in another app.
- **Limits:** no full screen or picture in picture, because the preview
  closes when its window loses the focus. Space closes the preview, as for
  other items; it does not pause.

### Links and colours are decided when an item is stored

- **Chosen:** a `flavor` column next to `kind`, for text that is exactly one
  web address or colour code. `kind` stays part of the dedupe key.
- **Why:** filtering stays a plain indexed query. `#123` counts as text, since
  it is more often an issue number; `#fff` and `#000` are colours.
- **Limits:** link cards show no title or picture: Magpie makes no network
  calls.

### Text in pictures is read by Apple's Vision framework

- **Chosen:** a background thread reads one stored picture at a time, and the
  search index covers the result. New dependency: `objc2-vision` (same family
  as the other bindings, permissive).
- **Alternatives:** bundling Tesseract, which is large and less accurate.
- **Limits:** macOS only. Only pictures Magpie stores are read, not files it
  knows by path: opening those could make macOS ask for access to folders.
  The main process
  uses more memory once the framework has been loaded.

### Settings follow the system

- **Chosen:** "Open at login" is compared with the system each time a window
  is shown. On macOS that includes the switch in Login Items, through
  `SMAppService` (new dependency `objc2-service-management`), because the
  launch agent's file stays when the user turns it off there.
- A shortcut that could not be registered is tried again, and named in
  Settings if it still fails. macOS does not report every conflict: two apps
  can hold the same keys without an error.

### The V key is looked up in the current keyboard layout

- **Chosen:** Carbon's `UCKeyTranslate`, with Cmd held, before every paste;
  the usual key if a layout has no V. The few functions are declared by hand
  because no crate in use binds them.
- **Why:** on Dvorak, V is another key, and "Dvorak - QWERTY ⌘" changes with
  Cmd. Checked with the 251 layouts on the development Mac.

### Interface tests run in Chrome with a stand-in backend

- **Chosen:** Playwright (`tests/ui`), using the installed Chrome. GitHub runs
  them for every pull request, and the Rust checks on macOS and Windows.
- **Limits:** they do not cover the real windows, focus or pasting.

### Copied files are references, and a deleted original stays recognisable

- **Chosen:** for a copied file Magpie keeps the path, a macOS bookmark (about
  1 KB) and small pictures of the first three files. A renamed or moved file
  is found through its bookmark, and the history then takes over the new path.
  If the original is deleted for good, the item stays, marked "Original
  deleted", but cannot be pasted. A disk that is not connected is told apart
  from that. The owner approved this on 2026-12-27.
- **Alternatives:** copying the files, which would double the disk space of
  every copied video and keep files the user meant to delete.
- The path is tried before the bookmark, because many apps save by putting a
  new file in the old one's place.
- Pictures are stored in full only where there is no file, such as
  screenshots: at most 50 MB each and 1 GB together, after which the oldest
  go. Pinned items and items in lists do not count. The icon the Finder adds
  to copied files is no longer stored; pictures other apps add are, since
  screenshot tools often copy a temporary file with them.
- **Limits:** on Windows there are no bookmarks or kept pictures yet, so a
  moved file counts as deleted.

### Named lists keep their items, and edits replace the text

- **Chosen:** an item can be in several lists. Items in lists are kept like
  pinned ones: neither the limits nor "Clear history" remove them. Deleting a
  list leaves its items in the history.
- An edited text is stored as plain text, and copying that text again finds
  the edited item. A name survives the item being copied again and is part of
  the search.
- Texts over 100,000 characters can only be named: the window gets no more
  than that, so saving would cut them.

### The Paste Stack watches Cmd+V instead of taking it over

- **Chosen:** the next item always waits on the clipboard. A global monitor
  notices Cmd+V, and 300 ms later the item after it is put there.
- **Alternatives:** taking Cmd+V over with a hotkey and sending our own. A
  fault in Magpie would then break pasting in every app.
- **Limits:** macOS only. Nothing tells Magpie about "Paste" chosen from a
  menu, or about keys typed in password fields, so the stack does not move on
  after those. Two pastes within 300 ms paste the same item twice. Needs the
  Accessibility permission, like pasting itself.

### Windows exist only while they are needed

- **Chosen:** only the panel is loaded ahead. The list and the Paste Stack are
  made when they are opened. After two minutes without the list or the panel,
  the list goes, and a fresh hidden panel replaces the used one. The Paste
  Stack goes when it is closed. A window with an unsaved edit stays.
- **Why:** every window is a WebKit process of its own that grows with use
  (the panel from about 25 to 80-100 MB) and does not shrink when hidden.
  Before, Magpie used 208-246 MB when idle; now about 80 MB. The owner asked
  for this on 2026-12-27.
- **Cost:** a window that has to be made took 90-130 ms to appear on the
  development Mac, against under 10 ms for a hidden one. That is still within
  the brief's 150 ms.
- A window is shown only once its page reports that it has its content, so it
  never flashes empty.

### The version is set in package.json

- **Chosen:** `tauri.conf.json` points to `package.json`, so that is the app's
  version. `Cargo.toml` cannot read it from there and repeats it; a check on
  GitHub fails if the numbers differ.

### Likely secrets are recognised by how they look, and deleted soon

- **Chosen:** a pure function, `domain::secret::is_secret`, looks at newly
  copied text: the start of well-known keys (in up to 4,000 bytes), private key
  blocks with a key in them, card numbers with a known issuer and a right check digit, and single
  words that look like passwords. What it finds gets a time limit
  (`items.expires_at`), 1 minute by default.
- **Alternatives:** an entropy score alone, which also hits file names and
  identifiers; a library of rules, which is large and made for source code.
- When in doubt it is not a secret, because the item would be deleted. Plain
  words joined by dots, dashes or `&` ("iPhone-15-Pro"), versions, file names, paths, links,
  hashes, code and scripts written without spaces are left out. The kind of password that macOS suggests is a
  rule of its own, since it looks like joined words.
- **Limits:** it misses short and simple passwords, passphrases, keys in hex and
  secrets inside sentences or links. Random ids can be taken for a secret.
  Numbers with 13 digits are never cards, because barcodes have as many. An
  item from before 0.4.0 gets no time limit when it is copied again; it has to
  be deleted first. Magpie has to be running to delete an item on time;
  otherwise it does so at the next start.
- Pinning or adding to a list ends the time limit for good. Copying the item
  again starts it again; pasting, naming or editing it does not change it, and
  "Save as new" takes it over.
- A thread sleeps until the next time limit, at most 10 seconds at a time, as
  its sleep stands still while the computer sleeps. With nothing waiting it
  does not wake up. The journal is emptied after the deletion; if something
  else is reading the database, the thread tries again until it is.
- An open Paste Stack shows "Deleted" in place of a deleted item's text.
