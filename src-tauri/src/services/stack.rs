//! The Paste Stack: everything copied while it is open is pasted again one
//! by one. The next item always waits on the clipboard, so the app being
//! pasted into handles Cmd+V as usual; Magpie only sees that it was pressed.

use serde::Serialize;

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
