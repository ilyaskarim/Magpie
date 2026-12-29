//! The Paste Stack: everything copied while it is open is pasted again one
//! by one. The next item always waits on the clipboard, so the app being
//! pasted into handles Cmd+V as usual; Magpie only sees that it was pressed.

use std::sync::Mutex;

use serde::Serialize;

use super::capture::lock;
use crate::domain::CoreError;
use crate::ports::Store;

/// What an entry says once its item is gone.
const DELETED: &str = "Deleted";

/// Those of `ids` that are still in the history, in the same order.
pub fn still_there<S: Store + ?Sized>(store: &Mutex<S>, mut ids: Vec<String>) -> Vec<String> {
    ids.retain(|id| !matches!(lock(store).summary(id), Err(CoreError::NotFound)));
    ids
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// The item in the history; the same one can be in the stack twice.
    id: String,
    label: String,
    pasted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stack {
    /// In the order they were copied.
    entries: Vec<Entry>,
    last_first: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryState {
    Pasted,
    Next,
    Waiting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryView {
    pub label: String,
    pub state: EntryState,
}

impl Stack {
    pub fn push(&mut self, id: String, label: String) {
        self.entries.push(Entry {
            id,
            label,
            pasted: false,
        });
    }

    /// The positions of the entries, in the order they are pasted.
    fn order(&self) -> Vec<usize> {
        let all = 0..self.entries.len();
        if self.last_first {
            all.rev().collect()
        } else {
            all.collect()
        }
    }

    fn next_index(&self) -> Option<usize> {
        self.order().into_iter().find(|i| !self.entries[*i].pasted)
    }

    /// The id of the item to paste next.
    pub fn next(&self) -> Option<&str> {
        self.next_index().map(|i| self.entries[i].id.as_str())
    }

    /// Marks the next entry as pasted.
    pub fn advance(&mut self) {
        if let Some(i) = self.next_index() {
            self.entries[i].pasted = true;
        }
    }

    /// The ids of everything not pasted yet, in order.
    pub fn rest(&self) -> Vec<String> {
        self.order()
            .into_iter()
            .map(|i| &self.entries[i])
            .filter(|e| !e.pasted)
            .map(|e| e.id.clone())
            .collect()
    }

    /// The ids of all entries.
    pub fn ids(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.id.clone()).collect()
    }

    /// Forgets the text of the entries whose item is not in `left`; nothing
    /// else changes. `ids` is what was looked up: later entries stay as they
    /// are. Returns whether there were any.
    pub fn label_deleted(&mut self, ids: &[String], left: &[String]) -> bool {
        let mut any = false;
        for entry in &mut self.entries {
            if ids.contains(&entry.id) && !left.contains(&entry.id) && entry.label != DELETED {
                entry.label = DELETED.into();
                any = true;
            }
        }
        any
    }

    pub fn finish(&mut self) {
        self.entries.iter_mut().for_each(|e| e.pasted = true);
    }

    pub fn restart(&mut self) {
        self.entries.iter_mut().for_each(|e| e.pasted = false);
    }

    pub fn is_finished(&self) -> bool {
        !self.entries.is_empty() && self.next_index().is_none()
    }

    pub fn last_first(&self) -> bool {
        self.last_first
    }

    pub fn set_last_first(&mut self, last_first: bool) {
        self.last_first = last_first;
    }

    /// In the order they are pasted.
    pub fn view(&self) -> Vec<EntryView> {
        let next = self.next_index();
        self.order()
            .into_iter()
            .map(|i| EntryView {
                label: self.entries[i].label.clone(),
                state: if self.entries[i].pasted {
                    EntryState::Pasted
                } else if next == Some(i) {
                    EntryState::Next
                } else {
                    EntryState::Waiting
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NewCapture;
    use crate::ports::store::fakes::MemoryStore;

    fn stack() -> Stack {
        let mut stack = Stack::default();
        for id in ["a", "b", "c"] {
            stack.push(id.into(), id.to_uppercase());
        }
        stack
    }

    #[test]
    fn pastes_in_the_order_copied_and_ends() {
        let mut s = stack();
        assert_eq!(s.next(), Some("a"));
        s.advance();
        assert_eq!(s.rest(), ["b", "c"]);
        // Copied while pasting: comes last.
        s.push("a".into(), "A".into());
        s.advance();
        s.advance();
        assert_eq!(s.next(), Some("a"));
        assert!(!s.is_finished());
        s.advance();
        assert!(s.is_finished());
        s.advance();
        s.restart();
        assert_eq!(s.rest().len(), 4);
        assert!(!Stack::default().is_finished());
    }

    /// A store with these texts, of which the "expired" ones are gone, and
    /// the ids of all.
    fn after_expiry(texts: &[&str]) -> (Mutex<MemoryStore>, Vec<String>) {
        let mut store = MemoryStore::default();
        let ids = texts.iter().map(|text| {
            let mut copy = NewCapture::text((*text).into(), None, 1);
            copy.expires_at = text.starts_with("expired").then_some(2);
            store.record(&copy).unwrap().id
        });
        let ids = ids.collect();
        store.remove_expired(2).unwrap();
        (Mutex::new(store), ids)
    }

    #[test]
    fn the_rest_leaves_out_what_is_gone() {
        let (store, ids) = after_expiry(&["kept 1", "expired", "kept 2"]);
        let left = [ids[0].clone(), ids[2].clone()];
        assert_eq!(still_there(&store, ids), left);
        let (store, ids) = after_expiry(&["expired 1", "expired 2"]);
        assert!(still_there(&store, ids).is_empty());
    }

    #[test]
    fn a_deleted_item_loses_only_its_label() {
        let (store, ids) = after_expiry(&["kept", "expired", "expired too"]);
        let mut s = Stack::default();
        for id in &ids {
            s.push(id.clone(), format!("text of {id}"));
        }
        s.advance();
        let mut expected = s.clone();
        for i in [1, 2] {
            expected.entries[i].label = "Deleted".into();
        }
        let left = still_there(&store, s.ids());
        // Copied after the look-up.
        for stack in [&mut s, &mut expected] {
            stack.push("later".into(), "later".into());
        }
        assert!(s.label_deleted(&ids, &left));
        assert_eq!(s, expected);
        assert!(!s.label_deleted(&ids, &left), "nothing new");
    }

    #[test]
    fn last_copied_first() {
        let mut s = stack();
        s.set_last_first(true);
        s.advance();
        let states: Vec<_> = s.view().into_iter().map(|e| (e.label, e.state)).collect();
        assert_eq!(
            states,
            [
                ("C".to_string(), EntryState::Pasted),
                ("B".to_string(), EntryState::Next),
                ("A".to_string(), EntryState::Waiting)
            ]
        );
    }
}
