# Deferred work

- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Cap the size of a single captured item (e.g. skip text over a configurable limit) so a huge copy cannot bloat the database or hold the store lock for long.
  evidence: capture_once hashes and inserts any text length while holding the store mutex; belongs with retention and settings in stage f (medium).
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Add a frontend test runner and unit-test the selection rule (keep by id on history-changed, reset on window-shown, arrow clamping) as a pure function.
  evidence: package.json has no test script; acceptance criteria 2 and 3 are only verified manually.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Add a release-profile smoke test that a watcher panic is caught and the watcher restarts.
  evidence: cargo test always builds with unwinding, so re-adding panic = "abort" to the release profile would pass every check while breaking AD-18 in shipped builds.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Copies made within one 500 ms macOS poll are merged (only the last is kept), and copies made while the watcher is in restart backoff are not captured.
  evidence: inherent to changeCount polling and to restarting the clipboard-rs watcher from the current count; documented in DECISIONS.md; revisit if users report missed copies.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/2-stage-c-paste-back.md`
  summary: Resolve the key code for "V" in the current keyboard layout (UCKeyTranslate / TIS) instead of the fixed ANSI key code 9.
  evidence: On Dvorak and similar layouts, key code 9 is not V, so the synthetic Cmd+V sends a different shortcut.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/3-stage-d-search-dedupe-pins.md`
  summary: Test that `set_pinned` and `paste_item` emit `history-changed` (needs a Tauri mock-runtime harness).
  evidence: only the `_impl` functions are tested; removing the emit would pass every test.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/3-stage-d-search-dedupe-pins.md`
  summary: Run `cargo test --release search` automatically (CI) so the 50 ms budget is enforced, not just checked by hand.
  evidence: plain `cargo test` uses a 250 ms debug bound.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/3-stage-d-search-dedupe-pins.md`
  summary: Complete the ARIA tab pattern for the All/Pinned switch (arrow keys, aria-controls, tabpanel).
  evidence: only role="tablist"/"tab" are set; stage g polish.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/3-stage-d-search-dedupe-pins.md`
  summary: Split `src/App.tsx` (375 lines) — move keyboard handling and refresh logic into hooks — to meet the 250-line guideline in CLAUDE.md.
  evidence: App.tsx predates the guideline and grew with each stage; do it at the start of stage e before adding more.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Limit image size and total disk use, and use thumbnails in lists.
  evidence: capture stores any image size, retention limits only age and count, and list rows load the full PNG (medium).
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Reconcile "Open at login" with the real system state.
  evidence: the switch shows only the stored value; nothing calls the autostart plugin's is_enabled (medium).
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Let the user delete an item and clear the history.
  evidence: removal happens only through retention, and pinned items are exempt; a secret copied by accident cannot be removed. The approved design has no control for it (medium).
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Test that shell::settings::update trims history, refreshes the tray and emits settings-changed.
  evidence: removing the run_retention call passes every test; needs the Tauri mock-runtime harness.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Cover HtmlPreview's allowlist and the keyboard hooks once a frontend test runner exists.
  evidence: allowing img or passing attributes through would still build.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Show in Settings when the shortcut could not be registered at startup, including after re-recording the same keys.
  evidence: the failure only reaches stderr, so the shortcut looks active although it does nothing (medium).
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Keep history safe from the default limits after unreadable settings, also across a restart.
  evidence: saving any other setting stores the default limits with it, so the next launch trims to 90 days and 5,000 items (medium).
