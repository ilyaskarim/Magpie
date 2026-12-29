# Deferred work

- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Cap the size of a single captured item (e.g. skip text over a configurable limit) so a huge copy cannot bloat the database or hold the store lock for long.
  evidence: capture_once hashes and inserts any text length while holding the store mutex; belongs with retention and settings in stage f (medium).
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Add a release-profile smoke test that a watcher panic is caught and the watcher restarts.
  evidence: cargo test always builds with unwinding, so re-adding panic = "abort" to the release profile would pass every check while breaking AD-18 in shipped builds.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/stories/1-stage-b-capture-text-into-sqlite.md`
  summary: Copies made within one 500 ms macOS poll are merged (only the last is kept), and copies made while the watcher is in restart backoff are not captured.
  evidence: inherent to changeCount polling and to restarting the clipboard-rs watcher from the current count; documented in the spec's decisions.md; revisit if users report missed copies.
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
- source_spec: `_bmad-output/specs/spec-magpie-mvp/SPEC.md`
  summary: Find moved files and keep their pictures on Windows, and offer the Paste Stack there.
  evidence: `SystemFileLocator`, `KEEPS_FILES` and `WATCHES_PASTE` are stubs off macOS; belongs with stage g.
- source_spec: `_bmad-output/specs/spec-magpie-mvp/SPEC.md`
  summary: Test the Paste Stack's steps (copy, Cmd+V, paste rest) without a real clipboard and app.
  evidence: only the pure `services::stack` is tested; `shell::stack` needs the Tauri mock-runtime harness.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Test that shell::settings::update trims history, refreshes the tray and emits settings-changed.
  evidence: removing the run_retention call passes every test; needs the Tauri mock-runtime harness.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Cover HtmlPreview's allowlist and the keyboard hooks once a frontend test runner exists.
  evidence: allowing img or passing attributes through would still build.
- source_spec: `_bmad-output/implementation-artifacts/spec-perch-ui.md`
  summary: Keep history safe from the default limits after unreadable settings, also across a restart.
  evidence: saving any other setting stores the default limits with it, so the next launch trims to 90 days and 5,000 items (medium).
- source_spec: `_bmad-output/implementation-artifacts/spec-processing-loader-clear-search.md`
  summary: Test that the reader emits `history-changed` after each picture.
  evidence: the interface tests only flip a stand-in `processing` flag; needs the Tauri mock-runtime harness.
- source_spec: `_bmad-output/implementation-artifacts/spec-password-protection.md`
  summary: Keep the Paste Stack in step when a copy that is not recorded replaces the item it had put on the clipboard.
  evidence: `shell::stack::copied` only hears of recorded copies, so after a private, ignored, paused or "never save" copy, Cmd+V pastes that copy while the stack marks its own next item as pasted (medium).
