---
title: 'Processing loader on pictures, and Cmd+Delete clears the search'
type: 'feature'
created: '2026-12-28'
status: 'done'
route: 'oneshot'
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Nothing shows that Magpie is still reading the text in a copied picture. In the search box, Cmd+Delete deletes the selected item instead of the typed text.

**Approach:** Show a small loader on a picture until its text has been read, in the menu bar list and the panel; hovering it says "Processing…". Cmd+Delete removes the whole search text, and Option+Delete keeps removing one word.

</frozen-after-approval>

## Implementation Notes

- The owner asked for both changes together, and for "Processing" rather than "Detecting text".
- The loader never shows where text is not recognised (Windows).
- History is refreshed after each picture, not after the whole backlog, so that each loader goes when its picture is done.
- Cmd+Backspace used to delete the selected item while searching. Cmd with forward Delete still does.
- On Windows Ctrl+Backspace is left to the web view, where it removes a word.
- The Mac key labelled "delete" is Backspace; forward Delete is Fn+Delete on a laptop.
- Undo wakes the reader, and a picture that cannot be opened counts as one without text, so that no loader stays for good.

## Review Triage Log

- Undo leaves a loader on an unread picture -- medium, patched: nothing woke the reader after a restore.
- An unreadable picture keeps its loader and blocks older ones -- medium, patched. The part about `keep_once` is low, rejected: it fails only if the database does.
- An event after every copied-files item -- low, rejected: there is a backlog only after an upgrade, and each refresh is one indexed query.
- A second Cmd+Backspace deletes the selected item -- low, rejected: plain Backspace does the same on an empty search, and Undo brings it back.
- Cmd+Z restores a deleted item before the cleared search -- low, rejected: undoing deletions already came first.
- The undo test bypasses the app's keys -- low, rejected: Cmd+Z is native editing, which does not exist on the Linux test runner.
- Ctrl+Backspace on Windows is untested -- low, patched with a test.
- No test for the event after each picture -- low, deferred: needs the Tauri mock-runtime harness.
- The loader is still with animations off -- low, rejected: it follows the setting, and has a label.
- No loader in the large preview -- low, rejected: the owner asked for the two lists.
- Spec status and key names -- low, patched.
