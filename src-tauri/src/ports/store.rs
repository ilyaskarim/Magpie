use crate::domain::error::CoreResult;
use crate::domain::filter::Filter;
use crate::domain::{DeletedItem, ItemContent, ItemSummary, NewCapture, Recorded};

/// Persistent clipboard history.
pub trait Store {
    /// Inserts `capture`, or, if an item with the same `content_hash` exists,
    /// bumps its `last_copied_at` and `source_app` and keeps its `id` and
    /// `pinned` (AD-3). A time limit starts again; an item without one never
    /// gets one.
    fn record(&mut self, capture: &NewCapture) -> CoreResult<Recorded>;

    /// The most recent items, newest `last_copied_at` first (AD-4). The UI
    /// uses `search` with an empty query; this shorthand serves tests.
    #[cfg(test)]
    fn list_recent(&self, limit: usize) -> CoreResult<Vec<ItemSummary>> {
        self.search(None, false, limit)
    }

    /// Items matching `query` (free text as the user typed it; every token
    /// must prefix-match a word, AD-8), optionally pinned ones only, ordered
    /// by `last_copied_at` then insertion, newest first. `None` or a blank
    /// query lists by recency.
    /// `filter` narrows this down further.
    fn find(
        &self,
        query: Option<&str>,
        filter: &Filter,
        limit: usize,
    ) -> CoreResult<Vec<ItemSummary>>;

    /// [`Store::find`] without any filter but the pinned one, for tests.
    #[cfg(test)]
    fn search(
        &self,
        query: Option<&str>,
        pinned_only: bool,
        limit: usize,
    ) -> CoreResult<Vec<ItemSummary>> {
        let filter = Filter {
            pinned_only,
            ..Filter::default()
        };
        self.find(query, &filter, limit)
    }

    /// One item. [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn summary(&self, id: &str) -> CoreResult<ItemSummary>;

    /// The names of the apps items were copied from, in alphabetical order.
    fn source_apps(&self) -> CoreResult<Vec<String>>;

    /// The newest item whose picture has not been searched for text yet; its
    /// PNG is `None` if the file is gone.
    fn next_unread_image(&self) -> CoreResult<Option<(String, Option<Vec<u8>>)>>;

    /// Stores the text found in an item's picture, for the search. Does
    /// nothing if the item is gone by now.
    fn set_image_text(&mut self, id: &str, text: &str) -> CoreResult<()>;

    /// Pins or unpins an item. Pinning ends its time limit for good; nothing
    /// else changes.
    /// [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn set_pinned(&mut self, id: &str, pinned: bool) -> CoreResult<()>;

    /// Every stored representation of an item. An image whose file is gone is
    /// left out if something else can stand in for it.
    /// [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn get_content(&self, id: &str) -> CoreResult<ItemContent>;

    /// The first `max_chars` characters of an item's HTML, or `None` if it
    /// has none. [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn get_html(&self, id: &str, max_chars: usize) -> CoreResult<Option<String>>;

    /// The paths of an item's files; empty if it has none.
    /// [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn get_files(&self, id: &str) -> CoreResult<Vec<String>>;

    /// Moves an item to the top: sets `last_copied_at` to `at` and changes
    /// nothing else (AD-7). [`CoreError::NotFound`] if no item has this id.
    ///
    /// [`CoreError::NotFound`]: crate::domain::CoreError::NotFound
    fn touch(&mut self, id: &str, at: i64) -> CoreResult<()>;

    /// Deletes items and their image files, whether pinned or not, and
    /// returns them for [`Store::restore`]. Unknown ids are skipped.
    fn delete(&mut self, ids: &[String]) -> CoreResult<Vec<DeletedItem>>;

    /// Puts deleted items back as they were. One that was copied again in
    /// the meantime is left alone.
    fn restore(&mut self, items: &[DeletedItem]) -> CoreResult<()>;

    /// Removes unpinned items last copied before `cutoff`, and the oldest
    /// unpinned ones beyond the newest `max_items`, with their image files
    /// (AD-5, AD-15). The oldest pictures go too once all of them together
    /// exceed `max_bytes`. Items in lists stay, like pinned ones. Returns how
    /// many were removed.
    fn prune(&mut self, cutoff: i64, max_items: usize, max_bytes: i64) -> CoreResult<usize>;

    /// Deletes the items whose time limit has passed, for good. Returns how
    /// many. What they leave in the journal is for [`Store::clean_journal`].
    fn remove_expired(&mut self, now: i64) -> CoreResult<usize>;

    /// Overwrites what deleted items left in the journal, without waiting for
    /// others that use the database. Returns `false` if it has to be tried
    /// again; does nothing if there is nothing to overwrite.
    fn clean_journal(&mut self) -> bool;

    /// When the next item is due, or `None` if none has a time limit.
    fn next_expiry(&self) -> CoreResult<Option<i64>>;

    /// The stored settings as JSON, or `None` if none were ever saved.
    fn load_settings(&self) -> CoreResult<Option<String>>;

    fn save_settings(&mut self, json: &str) -> CoreResult<()>;
}

#[cfg(test)]
pub mod fakes {
    use super::*;
    use crate::domain::item::label;
    use crate::domain::{CoreError, ImageRef};

    #[derive(Default)]
    pub struct MemoryStore {
        rows: Vec<(String, ItemSummary)>, // (content_hash, summary)
        texts: Vec<(String, String)>,     // (id, full plain text)
        contents: Vec<(String, ItemContent)>,
        pub settings: Option<String>,
        /// Loading settings fails.
        pub load_fails: bool,
        /// Saving settings fails.
        pub save_fails: bool,
        /// Removing expired items fails this many times.
        pub remove_failures: usize,
    }

    impl Store for MemoryStore {
        fn record(&mut self, c: &NewCapture) -> CoreResult<Recorded> {
            if let Some((_, row)) = self.rows.iter_mut().find(|(h, _)| *h == c.content_hash) {
                row.last_copied_at = c.at;
                row.expires_at = row.expires_at.and(c.expires_at);
                if c.source_app.is_some() {
                    row.source_app = c.source_app.clone();
                }
                return Ok(Recorded {
                    id: row.id.clone(),
                    inserted: false,
                });
            }
            let image = c.image.as_ref().map(|i| ImageRef {
                path: format!("images/{}.png", c.id),
                width: i.width,
                height: i.height,
            });
            self.rows.push((
                c.content_hash.clone(),
                ItemSummary {
                    id: c.id.clone(),
                    name: None,
                    kind: c.kind,
                    preview: label(c.kind, &c.plain_text, image.as_ref(), &c.files),
                    image,
                    flavor: c.flavor(),
                    files: c.files.clone(),
                    source_app: c.source_app.clone(),
                    created_at: c.at,
                    last_copied_at: c.at,
                    pinned: false,
                    unread_image: c.image.is_some(),
                    expires_at: c.expires_at,
                },
            ));
            self.texts.push((c.id.clone(), c.plain_text.clone()));
            let content = ItemContent {
                text: Some(c.plain_text.clone()).filter(|t| !t.is_empty()),
                html: c.html.clone(),
                image: c.image.clone(),
                files: c.files.clone(),
            };
            self.contents.push((c.id.clone(), content));
            Ok(Recorded {
                id: c.id.clone(),
                inserted: true,
            })
        }

        fn source_apps(&self) -> CoreResult<Vec<String>> {
            unimplemented!("tested against SQLite")
        }

        fn next_unread_image(&self) -> CoreResult<Option<(String, Option<Vec<u8>>)>> {
            unimplemented!("tested against SQLite")
        }

        fn set_image_text(&mut self, _id: &str, _text: &str) -> CoreResult<()> {
            unimplemented!("tested against SQLite")
        }

        /// Of the filter, it knows only the pinned one.
        fn find(
            &self,
            query: Option<&str>,
            filter: &Filter,
            limit: usize,
        ) -> CoreResult<Vec<ItemSummary>> {
            // A simple stand-in for FTS5: case-insensitive, every token must
            // prefix some word of the full text.
            // Query and text are split the same way, on anything not
            // alphanumeric, like SQLite's unicode61 (so `col:x` is `col` AND
            // `x`). Unlike SQLite, the fake does not fold diacritics.
            let words_of = |t: &str| -> Vec<String> {
                t.to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            let tokens = words_of(query.unwrap_or(""));
            let matches = |id: &str| {
                let words = self
                    .texts
                    .iter()
                    .find(|(i, _)| i == id)
                    .map(|(_, t)| words_of(t))
                    .unwrap_or_default();
                tokens
                    .iter()
                    .all(|t| words.iter().any(|w| w.starts_with(t.as_str())))
            };
            // Newest insert first on ties, like SQLite's `seq DESC`.
            let mut v: Vec<_> = self
                .rows
                .iter()
                .rev()
                .map(|(_, r)| r)
                .filter(|r| !filter.pinned_only || r.pinned)
                .filter(|r| matches(&r.id))
                .cloned()
                .collect();
            v.sort_by_key(|r| std::cmp::Reverse(r.last_copied_at)); // stable
            v.truncate(limit);
            Ok(v)
        }

        fn get_content(&self, id: &str) -> CoreResult<ItemContent> {
            self.contents
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, c)| c.clone())
                .ok_or(CoreError::NotFound)
        }

        fn get_html(&self, id: &str, max_chars: usize) -> CoreResult<Option<String>> {
            let html = self.get_content(id)?.html;
            Ok(html.map(|h| h.chars().take(max_chars).collect()))
        }

        fn get_files(&self, id: &str) -> CoreResult<Vec<String>> {
            Ok(self.get_content(id)?.files)
        }

        fn delete(&mut self, _ids: &[String]) -> CoreResult<Vec<DeletedItem>> {
            unimplemented!("tested against SQLite")
        }

        fn restore(&mut self, _items: &[DeletedItem]) -> CoreResult<()> {
            unimplemented!("tested against SQLite")
        }

        fn prune(&mut self, cutoff: i64, max_items: usize, _bytes: i64) -> CoreResult<usize> {
            let newest: Vec<String> = self
                .search(None, false, usize::MAX)?
                .into_iter()
                .filter(|r| !r.pinned)
                .take(max_items)
                .map(|r| r.id)
                .collect();
            let before = self.rows.len();
            self.rows.retain(|(_, r)| {
                r.pinned || (r.last_copied_at >= cutoff && newest.contains(&r.id))
            });
            Ok(before - self.rows.len())
        }

        fn remove_expired(&mut self, now: i64) -> CoreResult<usize> {
            if self.remove_failures > 0 {
                self.remove_failures -= 1;
                return Err(CoreError::Storage("fake failure".into()));
            }
            let before = self.rows.len();
            self.rows
                .retain(|(_, r)| r.expires_at.is_none_or(|at| at > now));
            Ok(before - self.rows.len())
        }

        fn clean_journal(&mut self) -> bool {
            true
        }

        fn next_expiry(&self) -> CoreResult<Option<i64>> {
            Ok(self.rows.iter().filter_map(|(_, r)| r.expires_at).min())
        }

        fn summary(&self, id: &str) -> CoreResult<ItemSummary> {
            let found = self.rows.iter().find(|(_, r)| r.id == id);
            found.map(|(_, r)| r.clone()).ok_or(CoreError::NotFound)
        }

        fn load_settings(&self) -> CoreResult<Option<String>> {
            if self.load_fails {
                return Err(CoreError::Storage("fake failure".into()));
            }
            Ok(self.settings.clone())
        }

        fn save_settings(&mut self, json: &str) -> CoreResult<()> {
            if self.save_fails {
                return Err(CoreError::Storage("fake failure".into()));
            }
            self.settings = Some(json.into());
            Ok(())
        }

        fn touch(&mut self, id: &str, at: i64) -> CoreResult<()> {
            let (_, row) = self
                .rows
                .iter_mut()
                .find(|(_, r)| r.id == id)
                .ok_or(CoreError::NotFound)?;
            row.last_copied_at = at;
            Ok(())
        }

        fn set_pinned(&mut self, id: &str, pinned: bool) -> CoreResult<()> {
            let (_, row) = self
                .rows
                .iter_mut()
                .find(|(_, r)| r.id == id)
                .ok_or(CoreError::NotFound)?;
            row.pinned = pinned;
            if pinned {
                row.expires_at = None;
            }
            Ok(())
        }
    }

    #[test]
    fn fake_search_prefix_and_pins() {
        let mut s = MemoryStore::default();
        let hello = s
            .record(&NewCapture::text("Hello world".into(), None, 1))
            .unwrap();
        s.record(&NewCapture::text("yellow".into(), None, 2))
            .unwrap();
        let ids = |v: Vec<ItemSummary>| v.into_iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(
            ids(s.search(Some("wor hel"), false, 10).unwrap()),
            std::slice::from_ref(&hello.id)
        );
        assert_eq!(s.search(Some("  "), false, 10).unwrap().len(), 2);
        assert!(s.search(None, true, 10).unwrap().is_empty());
        // Punctuation splits query tokens as it splits stored text.
        assert_eq!(
            ids(s.search(Some("hello:wor"), false, 10).unwrap()),
            std::slice::from_ref(&hello.id)
        );
        s.set_pinned(&hello.id, true).unwrap();
        assert_eq!(
            ids(s.search(None, true, 10).unwrap()),
            std::slice::from_ref(&hello.id)
        );
        assert!(matches!(
            s.set_pinned("missing", true),
            Err(CoreError::NotFound)
        ));
    }
}
