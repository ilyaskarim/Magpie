//! SQLite history store (AD-16): `seq` primary key, stable `id`, FTS5 index
//! kept in sync by triggers, WAL journal.

#[cfg(test)]
mod expiry_tests;
mod files;
mod images;
#[cfg(test)]
mod kinds_tests;
mod migrations;
mod organize;
#[cfg(test)]
mod organize_tests;

use std::cell::Cell;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::error::CoreResult;
use crate::domain::filter::{Filter, TypeFilter};
use crate::domain::flavor::Flavor;
use crate::domain::item::label;
use crate::domain::search::fts_query;
use crate::domain::{
    CoreError, DeletedItem, ImageData, ImageRef, ItemContent, ItemKind, ItemSummary, NewCapture,
    Recorded,
};
use crate::ports::{Organizer, Store};
use images::ImageFiles;

/// Characters fetched from SQLite per row (after trimming leading space, tab,
/// LF and CR) before the domain caps the preview, so a 1 MB item is never
/// loaded for a list.
const PREVIEW_FETCH_CHARS: i64 = 2000;

/// How long to wait for others that use the database.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// The columns [`SummaryRow::read`] expects; `?1` is [`PREVIEW_FETCH_CHARS`].
const SELECT_SUMMARY: &str = "
    SELECT id, kind, substr(ltrim(plain_text, ' ' || char(9, 10, 13)), 1, ?1), source_app,
           created_at, last_copied_at, pinned,
           image_path, image_width, image_height, file_paths, flavor, name,
           image_path IS NOT NULL AND image_text IS NULL, expires_at
    FROM items";

pub(crate) fn db_err(e: rusqlite::Error) -> CoreError {
    CoreError::Storage(e.to_string())
}

pub struct SqliteStore {
    conn: Connection,
    images: ImageFiles,
    /// The journal may still hold deleted content; so it may after a crash.
    journal_dirty: Cell<bool>,
}

impl SqliteStore {
    /// Opens (creating if needed) the database at `path` and migrates it.
    /// Image files live in `images/` next to it.
    pub fn open(path: &Path) -> CoreResult<Self> {
        let mut conn = Connection::open(path)
            .map_err(|e| CoreError::Storage(format!("could not open {}: {e}", path.display())))?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(db_err)?;
        // journal_mode returns the resulting mode as a row.
        let _mode: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .map_err(db_err)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(db_err)?;
        // Deleting an item takes what refers to it along.
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(db_err)?;
        // Deleted content is overwritten, not just marked as free: it may be
        // a password. Returns the resulting setting as a row.
        let _secure: i64 = conn
            .query_row("PRAGMA secure_delete = ON", [], |r| r.get(0))
            .map_err(db_err)?;
        migrations::migrate(&mut conn)?;
        // The same for the search index, which has a setting of its own.
        conn.execute(
            "INSERT INTO items_fts (items_fts, rank) VALUES ('secure-delete', 1)",
            [],
        )
        .map_err(db_err)?;
        let images = ImageFiles::open(path.parent().unwrap_or(Path::new("")))?;
        let store = Self {
            conn,
            images,
            journal_dirty: Cell::new(true),
        };
        store.fill_image_sizes().map_err(db_err)?;
        Ok(store)
    }

    /// For pictures stored before their size was.
    fn fill_image_sizes(&self) -> rusqlite::Result<()> {
        let unknown: Vec<String> = self
            .conn
            .prepare(
                "SELECT image_path FROM items WHERE image_path IS NOT NULL AND image_bytes IS NULL",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for path in unknown {
            self.conn.execute(
                "UPDATE items SET image_bytes = ?2 WHERE image_path = ?1",
                params![path, self.images.size(&path)],
            )?;
        }
        Ok(())
    }

    /// Deletes image files that no row refers to (AD-5), left behind by a
    /// crash. Returns how many.
    pub fn sweep_orphans(&self) -> CoreResult<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT image_path FROM items WHERE image_path IS NOT NULL")
            .map_err(db_err)?;
        let known = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .and_then(Iterator::collect)
            .map_err(db_err)?;
        self.images.sweep(&known)
    }

    /// Before a row is inserted, writes its image file; for a repeated copy,
    /// restores the file if it went missing. Returns the path to store and
    /// whether the file belongs to a row that does not exist yet.
    fn save_image(&self, c: &NewCapture) -> CoreResult<(Option<String>, bool)> {
        let Some(image) = &c.image else {
            return Ok((None, false));
        };
        let existing: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT image_path FROM items WHERE content_hash = ?1",
                [&c.content_hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        let is_new = existing.is_none();
        let path = match existing {
            None => ImageFiles::relative_path(&c.id),
            Some(Some(path)) if !self.images.exists(&path) => path,
            Some(_) => return Ok((None, false)),
        };
        self.images.write(&path, &image.png)?;
        Ok((Some(path), is_new))
    }

    /// Empties the journal, which still holds what was just deleted. A
    /// failure is logged and remembered for [`Store::clean_journal`].
    fn empty_journal(&self) {
        let result = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                // Whether something else still reads from it.
                r.get::<_, bool>(0)
            });
        if let Err(e) = &result {
            eprintln!("could not empty the database journal: {e}");
        }
        self.journal_dirty.set(!matches!(result, Ok(false)));
    }

    #[cfg(test)]
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}

impl Store for SqliteStore {
    fn record(&mut self, c: &NewCapture) -> CoreResult<Recorded> {
        // Never INSERT OR REPLACE (AD-16): that would delete the row and give
        // it a new `seq`. On a dedupe hit only the recency and source change;
        // an unknown source keeps the known one.
        let files = (!c.files.is_empty())
            .then(|| to_json(&c.files))
            .transpose()?;
        let (image_path, new_file) = self.save_image(c)?;
        let result = self.conn.query_row(
            "INSERT INTO items
                (id, kind, content_hash, plain_text, html, image_path, image_width,
                 image_height, file_paths, source_app, created_at, last_copied_at, flavor,
                 image_bytes, expires_at)
             VALUES (?1, ?2, ?3, nullif(?4, ''), ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?12, ?13,
                     ?14)
             ON CONFLICT (content_hash) DO UPDATE SET
                last_copied_at = excluded.last_copied_at,
                source_app = COALESCE(excluded.source_app, items.source_app),
                expires_at = iif(items.expires_at IS NULL, NULL, excluded.expires_at)
             RETURNING id",
            params![
                c.id,
                c.kind.as_str(),
                c.content_hash,
                c.plain_text,
                c.html,
                image_path,
                c.image.as_ref().map(|i| i.width),
                c.image.as_ref().map(|i| i.height),
                files,
                c.source_app,
                c.at,
                c.flavor().map(Flavor::as_str),
                c.image.as_ref().map(byte_count),
                c.expires_at
            ],
            |r| r.get(0),
        );
        let id: String = match result {
            Ok(id) => id,
            Err(e) => {
                if let Some(path) = image_path.filter(|_| new_file) {
                    self.images.delete(&path);
                }
                return Err(db_err(e));
            }
        };
        let inserted = id == c.id;
        if !inserted && !c.files.is_empty() {
            // The same path can be another file by now: look at it again.
            self.conn
                .execute("DELETE FROM file_refs WHERE item_id = ?1", [&id])
                .map_err(db_err)?;
        }
        Ok(Recorded { id, inserted })
    }

    fn summary(&self, id: &str) -> CoreResult<ItemSummary> {
        self.conn
            .prepare_cached(&format!("{SELECT_SUMMARY} WHERE id = ?2"))
            .and_then(|mut stmt| {
                stmt.query_row(params![PREVIEW_FETCH_CHARS, id], SummaryRow::read)
                    .optional()
            })
            .map_err(db_err)?
            .ok_or(CoreError::NotFound)?
            .into_summary()
    }

    fn source_apps(&self) -> CoreResult<Vec<String>> {
        self.conn
            .prepare_cached(
                "SELECT DISTINCT source_app FROM items WHERE source_app IS NOT NULL
                 ORDER BY source_app COLLATE NOCASE",
            )
            .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
            .map_err(db_err)
    }

    fn next_unread_image(&self) -> CoreResult<Option<(String, Option<Vec<u8>>)>> {
        let found: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT id, image_path FROM items
                 WHERE image_text IS NULL AND image_path IS NOT NULL
                 ORDER BY last_copied_at DESC, seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        // One that cannot be opened must not hold up the others.
        Ok(found.map(|(id, path)| {
            let png = self.images.read(&path).unwrap_or_else(|e| {
                eprintln!("{e}");
                None
            });
            (id, png)
        }))
    }

    fn set_image_text(&mut self, id: &str, text: &str) -> CoreResult<()> {
        self.conn
            .execute(
                "UPDATE items SET image_text = ?2 WHERE id = ?1",
                params![id, text],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn find(
        &self,
        query: Option<&str>,
        filter: &Filter,
        limit: usize,
    ) -> CoreResult<Vec<ItemSummary>> {
        // The user's text only ever reaches SQLite as a bound parameter, and
        // `fts_query` quotes every token, so it cannot inject FTS5 syntax or
        // SQL (AD-8). Ordering is by recency, not relevance.
        let fts = query.and_then(fts_query);
        let matches = if fts.is_some() {
            "seq IN (SELECT rowid FROM items_fts WHERE items_fts MATCH ?3)"
        } else {
            "?3 IS NULL"
        };
        // Fixed texts only; the values are bound.
        let of_type = match filter.kind {
            None => "?7 IS NULL",
            Some(TypeFilter::Text) => "?7 IS NULL AND kind IN ('text', 'html') AND flavor IS NULL",
            Some(TypeFilter::Link | TypeFilter::Color) => "flavor = ?7",
            Some(TypeFilter::Image) => "?7 IS NULL AND kind = 'image'",
            Some(TypeFilter::File) => "?7 IS NULL AND kind = 'files'",
        };
        let flavor = filter.kind.and_then(TypeFilter::flavor).map(Flavor::as_str);
        let sql = format!(
            "{SELECT_SUMMARY}
             WHERE {matches} AND (?4 = 0 OR pinned = 1) AND {of_type}
               AND (?5 IS NULL OR source_app = ?5)
               AND (?6 IS NULL OR last_copied_at >= ?6)
               AND (?8 IS NULL OR id IN (SELECT item_id FROM list_items WHERE list_id = ?8))
             ORDER BY last_copied_at DESC, seq DESC
             LIMIT ?2"
        );
        let mut stmt = self.conn.prepare_cached(&sql).map_err(db_err)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = stmt
            .query_map(
                params![
                    PREVIEW_FETCH_CHARS,
                    limit,
                    fts,
                    filter.pinned_only,
                    filter.app,
                    filter.since,
                    flavor,
                    filter.list
                ],
                SummaryRow::read,
            )
            .map_err(db_err)?;
        rows.map(|row| row.map_err(db_err)?.into_summary())
            .collect()
    }

    fn set_pinned(&mut self, id: &str, pinned: bool) -> CoreResult<()> {
        // An UPDATE keeps `seq` and does not touch `plain_text`, so the FTS
        // row is untouched and the recency does not change.
        let changed = self
            .conn
            .execute(
                "UPDATE items SET pinned = ?2, expires_at = iif(?2, NULL, expires_at) WHERE id = ?1",
                params![id, pinned],
            )
            .map_err(db_err)?;
        if changed == 0 {
            return Err(CoreError::NotFound);
        }
        Ok(())
    }

    fn get_content(&self, id: &str) -> CoreResult<ItemContent> {
        let (text, html, image, files) = self
            .conn
            .query_row(
                "SELECT plain_text, html, image_path, image_width, image_height, file_paths
                 FROM items WHERE id = ?1",
                [id],
                |r| {
                    let image = read_image_ref(r, 2)?;
                    let text: Option<String> = r.get(0)?;
                    let html: Option<String> = r.get(1)?;
                    let files: Option<String> = r.get(5)?;
                    Ok((text, html, image, files))
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or(CoreError::NotFound)?;
        let files = parse_files(files)?;
        let image = match image {
            None => None,
            Some(i) => match self.images.read(&i.path)? {
                Some(png) => Some(ImageData {
                    png,
                    width: i.width,
                    height: i.height,
                }),
                None if text.is_none() && html.is_none() && files.is_empty() => {
                    return Err(CoreError::Storage(
                        "the image file of this item is missing".into(),
                    ));
                }
                None => None,
            },
        };
        Ok(ItemContent {
            text,
            html,
            image,
            files,
        })
    }

    fn get_html(&self, id: &str, max_chars: usize) -> CoreResult<Option<String>> {
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        self.conn
            .query_row(
                "SELECT substr(html, 1, ?2) FROM items WHERE id = ?1",
                params![id, max],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or(CoreError::NotFound)
    }

    fn get_files(&self, id: &str) -> CoreResult<Vec<String>> {
        let files = self
            .conn
            .query_row("SELECT file_paths FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db_err)?
            .ok_or(CoreError::NotFound)?;
        parse_files(files)
    }

    fn touch(&mut self, id: &str, at: i64) -> CoreResult<()> {
        // Only the recency changes; `source_app`, `id` and `pinned` stay
        // (AD-7). An UPDATE keeps `seq`, so the FTS row is untouched.
        let changed = self
            .conn
            .execute(
                "UPDATE items SET last_copied_at = ?2 WHERE id = ?1",
                params![id, at],
            )
            .map_err(db_err)?;
        if changed == 0 {
            return Err(CoreError::NotFound);
        }
        Ok(())
    }

    fn prune(&mut self, cutoff: i64, max_items: usize, max_bytes: i64) -> CoreResult<usize> {
        let max = i64::try_from(max_items).unwrap_or(i64::MAX);
        let tx = self.conn.transaction().map_err(db_err)?;
        let removed: Vec<Option<String>> = tx
            .prepare_cached(
                "WITH loose AS (
                    SELECT seq, last_copied_at, image_bytes,
                           row_number() OVER newest AS place,
                           sum(coalesce(image_bytes, 0)) OVER newest AS bytes
                    FROM items
                    WHERE pinned = 0 AND id NOT IN (SELECT item_id FROM list_items)
                    WINDOW newest AS (ORDER BY last_copied_at DESC, seq DESC
                                      ROWS UNBOUNDED PRECEDING)
                 )
                 DELETE FROM items WHERE seq IN (
                    SELECT seq FROM loose
                    WHERE last_copied_at < ?1 OR place > ?2
                       OR (bytes > ?3 AND image_bytes > 0)
                 )
                 RETURNING image_path",
            )
            .and_then(|mut stmt| {
                stmt.query_map(params![cutoff, max, max_bytes], |r| r.get(0))?
                    .collect()
            })
            .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        // Only after the commit (AD-5): a rollback must not lose files.
        for path in removed.iter().flatten() {
            self.images.delete(path);
        }
        if !removed.is_empty() {
            self.empty_journal();
        }
        Ok(removed.len())
    }

    fn remove_expired(&mut self, now: i64) -> CoreResult<usize> {
        // Only text has a time limit, so no image files go with it.
        let removed = self
            .conn
            .execute("DELETE FROM items WHERE expires_at <= ?1", [now])
            .map_err(db_err)?;
        if removed > 0 {
            self.journal_dirty.set(true);
        }
        Ok(removed)
    }

    fn clean_journal(&mut self) -> bool {
        if !self.journal_dirty.get() {
            return true;
        }
        // The caller tries again, so the store is not held up meanwhile.
        if let Err(e) = self.conn.busy_timeout(Duration::ZERO) {
            eprintln!("could not empty the database journal: {e}");
            return false;
        }
        self.empty_journal();
        if let Err(e) = self.conn.busy_timeout(BUSY_TIMEOUT) {
            eprintln!("could not set how long to wait for the database: {e}");
        }
        !self.journal_dirty.get()
    }

    fn next_expiry(&self) -> CoreResult<Option<i64>> {
        self.conn
            .query_row(
                "SELECT min(expires_at) FROM items WHERE expires_at IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)
    }

    fn delete(&mut self, ids: &[String]) -> CoreResult<Vec<DeletedItem>> {
        let mut deleted = Vec::new();
        let mut image_paths = Vec::new();
        let tx = self.conn.transaction().map_err(db_err)?;
        for id in ids {
            // Read first: they go with the item.
            let file_refs = files::read_refs(&tx, id).map_err(db_err)?;
            let lists = tx
                .prepare_cached("SELECT list_id FROM list_items WHERE item_id = ?1")
                .and_then(|mut stmt| stmt.query_map([id], |r| r.get(0))?.collect())
                .map_err(db_err)?;
            let row = tx
                .query_row(
                    "DELETE FROM items WHERE id = ?1
                     RETURNING kind, content_hash, plain_text, html, file_paths, source_app,
                               created_at, last_copied_at, pinned,
                               image_path, image_width, image_height, image_text, flavor, name,
                               expires_at",
                    [id],
                    |r| {
                        let item = DeletedItem {
                            id: id.clone(),
                            kind: ItemKind::Text,
                            content_hash: r.get(1)?,
                            content: ItemContent {
                                text: r.get(2)?,
                                html: r.get(3)?,
                                ..ItemContent::default()
                            },
                            name: r.get(14)?,
                            lists: Vec::new(),
                            file_refs: Vec::new(),
                            image_text: r.get(12)?,
                            flavor: r
                                .get::<_, Option<String>>(13)?
                                .as_deref()
                                .and_then(Flavor::parse),
                            source_app: r.get(5)?,
                            created_at: r.get(6)?,
                            last_copied_at: r.get(7)?,
                            pinned: r.get(8)?,
                            expires_at: r.get(15)?,
                        };
                        let kind: String = r.get(0)?;
                        let files: Option<String> = r.get(4)?;
                        Ok((item, kind, files, read_image_ref(r, 9)?))
                    },
                )
                .optional()
                .map_err(db_err)?;
            let Some((mut item, kind, files, image)) = row else {
                continue;
            };
            item.lists = lists;
            item.file_refs = file_refs;
            item.kind = parse_kind(&kind)?;
            item.content.files = parse_files(files)?;
            if let Some(image) = image {
                item.content.image = self.images.read(&image.path)?.map(|png| ImageData {
                    png,
                    width: image.width,
                    height: image.height,
                });
                image_paths.push(image.path);
            }
            deleted.push(item);
        }
        tx.commit().map_err(db_err)?;
        // Only after the commit (AD-5): a rollback must not lose files.
        for path in &image_paths {
            self.images.delete(path);
        }
        if !deleted.is_empty() {
            self.empty_journal();
        }
        Ok(deleted)
    }

    fn restore(&mut self, items: &[DeletedItem]) -> CoreResult<()> {
        for item in items {
            let files = (!item.content.files.is_empty())
                .then(|| to_json(&item.content.files))
                .transpose()?;
            let image = item.content.image.as_ref();
            let path = image.map(|_| ImageFiles::relative_path(&item.id));
            if let (Some(image), Some(path)) = (image, &path) {
                self.images.write(path, &image.png)?;
            }
            let result = self.conn.execute(
                "INSERT INTO items
                    (id, kind, content_hash, plain_text, html, image_path, image_width,
                     image_height, file_paths, source_app, created_at, last_copied_at, pinned,
                     image_text, flavor, name, image_bytes, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                         ?16, ?17, ?18)
                 ON CONFLICT DO NOTHING",
                params![
                    item.id,
                    item.kind.as_str(),
                    item.content_hash,
                    item.content.text,
                    item.content.html,
                    path,
                    image.map(|i| i.width),
                    image.map(|i| i.height),
                    files,
                    item.source_app,
                    item.created_at,
                    item.last_copied_at,
                    item.pinned,
                    item.image_text,
                    item.flavor.map(Flavor::as_str),
                    item.name,
                    image.map(byte_count),
                    item.expires_at
                ],
            );
            // Not inserted: nothing refers to the file just written.
            if !matches!(result, Ok(1))
                && let Some(path) = &path
            {
                self.images.delete(path);
            }
            if result.map_err(db_err)? == 0 {
                continue;
            }
            files::insert_refs(&self.conn, &item.id, &item.file_refs).map_err(db_err)?;
            for list in &item.lists {
                self.set_in_list(list, std::slice::from_ref(&item.id), true)?;
            }
        }
        Ok(())
    }

    fn load_settings(&self) -> CoreResult<Option<String>> {
        self.conn
            .query_row("SELECT json FROM settings WHERE id = 1", [], |r| r.get(0))
            .optional()
            .map_err(db_err)
    }

    fn save_settings(&mut self, json: &str) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO settings (id, json) VALUES (1, ?1)
                 ON CONFLICT (id) DO UPDATE SET json = excluded.json",
                [json],
            )
            .map_err(db_err)?;
        Ok(())
    }
}

/// A list row before its kind and file list are parsed.
struct SummaryRow {
    kind: String,
    text: Option<String>,
    files: Option<String>,
    item: ItemSummary,
}

impl SummaryRow {
    fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            kind: r.get(1)?,
            text: r.get(2)?,
            files: r.get(10)?,
            item: ItemSummary {
                id: r.get(0)?,
                kind: ItemKind::Text,
                name: r.get(12)?,
                preview: String::new(),
                flavor: r
                    .get::<_, Option<String>>(11)?
                    .as_deref()
                    .and_then(Flavor::parse),
                image: read_image_ref(r, 7)?,
                files: Vec::new(),
                source_app: r.get(3)?,
                created_at: r.get(4)?,
                last_copied_at: r.get(5)?,
                pinned: r.get::<_, i64>(6)? != 0,
                unread_image: r.get(13)?,
                expires_at: r.get(14)?,
            },
        })
    }

    fn into_summary(self) -> CoreResult<ItemSummary> {
        let mut item = self.item;
        item.kind = parse_kind(&self.kind)?;
        item.files = parse_files(self.files)?;
        item.preview = label(
            item.kind,
            self.text.as_deref().unwrap_or_default(),
            item.image.as_ref(),
            &item.files,
        );
        Ok(item)
    }
}

fn parse_kind(kind: &str) -> CoreResult<ItemKind> {
    ItemKind::parse(kind).ok_or_else(|| CoreError::Storage(format!("unknown item kind {kind:?}")))
}

/// Reads `image_path, image_width, image_height` starting at column `first`.
fn read_image_ref(r: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Option<ImageRef>> {
    let Some(path) = r.get(first)? else {
        return Ok(None);
    };
    Ok(Some(ImageRef {
        path,
        width: r.get::<_, Option<u32>>(first + 1)?.unwrap_or(0),
        height: r.get::<_, Option<u32>>(first + 2)?.unwrap_or(0),
    }))
}

fn byte_count(image: &ImageData) -> i64 {
    i64::try_from(image.png.len()).unwrap_or(i64::MAX)
}

fn to_json(files: &[String]) -> CoreResult<String> {
    serde_json::to_string(files).map_err(|e| CoreError::Storage(e.to_string()))
}

fn parse_files(json: Option<String>) -> CoreResult<Vec<String>> {
    json.map_or(Ok(Vec::new()), |j| {
        serde_json::from_str(&j)
            .map_err(|_| CoreError::Storage("a stored file list is unreadable".into()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (tempfile::TempDir, SqliteStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
        (dir, store)
    }

    fn count(store: &SqliteStore, sql: &str) -> i64 {
        store.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn opens_with_wal_and_latest_schema() {
        let (_d, s) = temp_store();
        let mode: String = s
            .conn()
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        assert_eq!(count(&s, "PRAGMA user_version"), migrations::LATEST);
    }

    #[test]
    fn reopening_keeps_history_and_does_not_remigrate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("magpie.db");
        {
            let mut s = SqliteStore::open(&path).unwrap();
            s.record(&NewCapture::text("persisted".into(), None, 1))
                .unwrap();
        }
        let s = SqliteStore::open(&path).unwrap();
        let items = s.list_recent(10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].preview, "persisted");
    }

    #[test]
    fn newer_schema_is_refused_with_readable_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("magpie.db");
        {
            let c = Connection::open(&path).unwrap();
            c.pragma_update(None, "user_version", 99).unwrap();
        }
        let err = SqliteStore::open(&path).err().unwrap().to_string();
        assert!(err.contains("newer version"), "{err}");
    }

    #[test]
    fn unopenable_path_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("sub").join("magpie.db");
        assert!(matches!(
            SqliteStore::open(&path),
            Err(CoreError::Storage(_))
        ));
    }

    #[test]
    fn insert_then_recopy_bumps_same_row() {
        let (_d, mut s) = temp_store();
        let first = s
            .record(&NewCapture::text("hello".into(), Some("Notes".into()), 100))
            .unwrap();
        assert!(first.inserted);
        s.record(&NewCapture::text("other".into(), None, 200))
            .unwrap();

        let again = s
            .record(&NewCapture::text(
                "hello".into(),
                Some("Safari".into()),
                300,
            ))
            .unwrap();
        assert!(!again.inserted);
        assert_eq!(again.id, first.id);
        assert_eq!(count(&s, "SELECT count(*) FROM items"), 2);

        let items = s.list_recent(10).unwrap();
        assert_eq!(items[0].id, first.id);
        assert_eq!(items[0].last_copied_at, 300);
        assert_eq!(items[0].created_at, 100);
        assert_eq!(items[0].source_app.as_deref(), Some("Safari"));
        assert_eq!(items[1].preview, "other");
    }

    #[test]
    fn bump_with_unknown_source_keeps_known_source() {
        let (_d, mut s) = temp_store();
        s.record(&NewCapture::text("hello".into(), Some("Notes".into()), 1))
            .unwrap();
        s.record(&NewCapture::text("hello".into(), None, 2))
            .unwrap();
        let items = s.list_recent(1).unwrap();
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
        assert_eq!(items[0].last_copied_at, 2);
    }

    #[test]
    fn preview_skips_long_leading_whitespace() {
        let (_d, mut s) = temp_store();
        let text = format!("{}hello", " \t\r\n".repeat(1000));
        s.record(&NewCapture::text(text, None, 1)).unwrap();
        assert_eq!(s.list_recent(1).unwrap()[0].preview, "hello");
    }

    #[test]
    fn equal_timestamps_list_newest_insert_first() {
        let (_d, mut s) = temp_store();
        s.record(&NewCapture::text("first".into(), None, 5))
            .unwrap();
        s.record(&NewCapture::text("second".into(), None, 5))
            .unwrap();
        let previews: Vec<_> = s
            .list_recent(10)
            .unwrap()
            .into_iter()
            .map(|i| i.preview)
            .collect();
        assert_eq!(previews, ["second", "first"]);
    }

    #[test]
    fn negative_schema_version_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("magpie.db");
        {
            let c = Connection::open(&path).unwrap();
            c.pragma_update(None, "user_version", -1).unwrap();
        }
        let err = SqliteStore::open(&path).err().unwrap().to_string();
        assert!(err.contains("invalid schema version"), "{err}");
    }

    #[test]
    fn list_is_newest_first_and_limited() {
        let (_d, mut s) = temp_store();
        for (i, t) in ["a", "b", "c"].iter().enumerate() {
            s.record(&NewCapture::text((*t).into(), None, i as i64))
                .unwrap();
        }
        let items = s.list_recent(2).unwrap();
        let previews: Vec<_> = items.iter().map(|i| i.preview.as_str()).collect();
        assert_eq!(previews, ["c", "b"]);
        assert_eq!(items[0].kind, ItemKind::Text);
        assert!(!items[0].pinned);
    }

    #[test]
    fn long_text_is_stored_in_full_and_previewed_short() {
        let (_d, mut s) = temp_store();
        let big = "x".repeat(1024 * 1024);
        let r = s.record(&NewCapture::text(big.clone(), None, 1)).unwrap();
        assert_eq!(s.get_content(&r.id).unwrap().text, Some(big));
        let items = s.list_recent(1).unwrap();
        assert_eq!(items[0].preview.chars().count(), 200);
    }

    #[test]
    fn get_content_returns_full_text_or_not_found() {
        let (_d, mut s) = temp_store();
        let r = s
            .record(&NewCapture::text("  hello\n".into(), None, 1))
            .unwrap();
        let content = s.get_content(&r.id).unwrap();
        assert_eq!(content.text.as_deref(), Some("  hello\n"));
        assert!(matches!(s.get_content("missing"), Err(CoreError::NotFound)));
    }

    #[test]
    fn touch_moves_item_to_top_and_keeps_everything_else() {
        let (_d, mut s) = temp_store();
        let old = s
            .record(&NewCapture::text("old".into(), Some("Notes".into()), 1))
            .unwrap();
        s.record(&NewCapture::text("new".into(), Some("Safari".into()), 2))
            .unwrap();
        let seq_before = count(
            &s,
            "SELECT seq FROM items WHERE content_hash IS NOT NULL ORDER BY created_at LIMIT 1",
        );
        s.touch(&old.id, 3).unwrap();

        let items = s.list_recent(10).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, old.id);
        assert_eq!(items[0].last_copied_at, 3);
        assert_eq!(items[0].created_at, 1);
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
        assert_eq!(
            count(
                &s,
                "SELECT seq FROM items WHERE content_hash IS NOT NULL ORDER BY created_at LIMIT 1"
            ),
            seq_before
        );
        assert!(matches!(s.touch("missing", 4), Err(CoreError::NotFound)));
    }

    #[test]
    fn fts_follows_inserts_and_is_not_duplicated_by_bumps() {
        let (_d, mut s) = temp_store();
        s.record(&NewCapture::text("héllo world".into(), None, 1))
            .unwrap();
        s.record(&NewCapture::text("héllo world".into(), None, 2))
            .unwrap();
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM items_fts WHERE items_fts MATCH '\"hello\"*'"
            ),
            1
        );
        s.conn().execute("DELETE FROM items", []).unwrap();
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM items_fts WHERE items_fts MATCH 'world'"
            ),
            0
        );
    }

    fn previews(items: Vec<ItemSummary>) -> Vec<String> {
        items.into_iter().map(|i| i.preview).collect()
    }

    fn seeded(texts: &[&str]) -> (tempfile::TempDir, SqliteStore, Vec<String>) {
        let (d, mut s) = temp_store();
        let ids = texts
            .iter()
            .enumerate()
            .map(|(i, t)| {
                s.record(&NewCapture::text((*t).into(), None, i as i64))
                    .unwrap()
                    .id
            })
            .collect();
        (d, s, ids)
    }

    #[test]
    fn search_prefix_matches_newest_first() {
        let (_d, s, _) = seeded(&["hello world", "help me", "yellow"]);
        assert_eq!(
            previews(s.search(Some("hel"), false, 10).unwrap()),
            ["help me", "hello world"]
        );
    }

    #[test]
    fn search_tokens_are_anded() {
        let (_d, s, _) = seeded(&["hello world", "help me", "yellow"]);
        assert_eq!(
            previews(s.search(Some("wor hel"), false, 10).unwrap()),
            ["hello world"]
        );
    }

    #[test]
    fn search_ignores_case_and_diacritics() {
        let (_d, s, _) = seeded(&["Café Crème", "tea"]);
        assert_eq!(
            previews(s.search(Some("cafe"), false, 10).unwrap()),
            ["Café Crème"]
        );
        assert_eq!(
            previews(s.search(Some("CRÈME"), false, 10).unwrap()),
            ["Café Crème"]
        );
    }

    #[test]
    fn search_treats_fts_syntax_as_literal_text() {
        let (_d, s, _) = seeded(&["say \"hi\" AND bye", "near(x) col:x -x ^x *star*", "plain"]);
        for q in [
            "\"",
            "*",
            "AND",
            "NEAR(",
            "col:x",
            "-x",
            "^",
            "OR",
            "NOT",
            "(",
            ")",
            "'",
            ";",
            "' OR 1=1 --",
            "a\"b",
            "x NEAR y",
            "{x}",
            ":",
            "+",
        ] {
            let res = s.search(Some(q), false, 10);
            assert!(res.is_ok(), "{q:?}: {:?}", res.err());
        }
        // Operators match only as words, never as syntax.
        assert_eq!(
            previews(s.search(Some("AND"), false, 10).unwrap()),
            ["say \"hi\" AND bye"]
        );
        assert_eq!(
            previews(s.search(Some("col:x"), false, 10).unwrap()),
            ["near(x) col:x -x ^x *star*"]
        );
        assert_eq!(
            previews(s.search(Some("NEAR("), false, 10).unwrap()),
            ["near(x) col:x -x ^x *star*"]
        );
        // `-x` is not "NOT x": it does not return everything without x.
        assert_eq!(
            previews(s.search(Some("-x"), false, 10).unwrap()),
            ["near(x) col:x -x ^x *star*"]
        );
        // Punctuation-only input has no words to match; it is not an error.
        assert!(s.search(Some("\""), false, 10).unwrap().is_empty());
        assert!(s.search(Some("*"), false, 10).unwrap().is_empty());
    }

    #[test]
    fn search_with_nul_is_not_an_error() {
        let (_d, s, _) = seeded(&["hello world", "other"]);
        assert_eq!(
            previews(s.search(Some("hel\0wor"), false, 10).unwrap()),
            ["hello world"]
        );
        assert_eq!(s.search(Some("\0"), false, 10).unwrap().len(), 2);
        assert!(s.search(Some("\0\"\0*"), false, 10).is_ok());
    }

    #[test]
    fn empty_or_blank_query_is_the_recency_list() {
        let (_d, s, _) = seeded(&["a", "b", "c"]);
        for q in [None, Some(""), Some("   ")] {
            assert_eq!(previews(s.search(q, false, 10).unwrap()), ["c", "b", "a"]);
        }
        assert_eq!(previews(s.search(Some(""), false, 2).unwrap()), ["c", "b"]);
    }

    #[test]
    fn pinned_view_lists_and_searches_pinned_only() {
        let (_d, mut s, ids) = seeded(&["alpha one", "alpha two", "beta"]);
        s.set_pinned(&ids[0], true).unwrap();
        let pinned = s.search(None, true, 10).unwrap();
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].id, ids[0]);
        assert!(pinned[0].pinned);
        assert_eq!(
            previews(s.search(Some("alp"), true, 10).unwrap()),
            ["alpha one"]
        );
        assert!(s.search(Some("beta"), true, 10).unwrap().is_empty());
        // The All view still shows everything, with the flag.
        let all = s.search(Some("alpha"), false, 10).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all[1].pinned && !all[0].pinned);
    }

    #[test]
    fn set_pinned_toggles_and_keeps_order_and_fts() {
        let (_d, mut s, ids) = seeded(&["old", "new"]);
        s.set_pinned(&ids[0], true).unwrap();
        let items = s.list_recent(10).unwrap();
        assert_eq!(
            previews(items.clone()),
            ["new", "old"],
            "pinning does not reorder"
        );
        assert!(items[1].pinned);
        assert_eq!(items[1].last_copied_at, 0);
        assert_eq!(s.search(Some("old"), false, 10).unwrap().len(), 1);
        s.set_pinned(&ids[0], false).unwrap();
        assert!(s.search(None, true, 10).unwrap().is_empty());
        assert!(matches!(
            s.set_pinned("missing", true),
            Err(CoreError::NotFound)
        ));
    }

    #[test]
    fn recopied_pinned_item_keeps_id_and_pin_and_moves_to_top() {
        let (_d, mut s, ids) = seeded(&["x", "y"]);
        s.set_pinned(&ids[0], true).unwrap();
        let again = s
            .record(&NewCapture::text("x".into(), Some("Safari".into()), 10))
            .unwrap();
        assert!(!again.inserted);
        assert_eq!(again.id, ids[0]);
        let items = s.list_recent(10).unwrap();
        assert_eq!(items[0].id, ids[0]);
        assert!(items[0].pinned);
        assert_eq!(items[0].last_copied_at, 10);
        assert_eq!(count(&s, "SELECT count(*) FROM items"), 2);
    }

    /// 10,000 items; each typical query must take under 50 ms in a release
    /// build (`cargo test --release search`). Debug builds compile SQLite
    /// unoptimised, so there the bound is relaxed and the test says so.
    #[test]
    fn search_is_fast_at_10k_items() {
        const WORDS: &[&str] = &[
            "hello",
            "world",
            "help",
            "yellow",
            "lorem",
            "ipsum",
            "dolor",
            "sit",
            "amet",
            "function",
            "return",
            "const",
            "let",
            "async",
            "await",
            "https",
            "example",
            "com",
            "invoice",
            "meeting",
            "tomorrow",
            "password",
            "address",
            "street",
            "café",
            "crème",
            "naïve",
            "résumé",
            "data",
            "error",
            "warning",
            "build",
            "release",
            "magpie",
            "clipboard",
            "search",
            "token",
            "query",
            "index",
            "table",
        ];
        let (_d, mut s) = temp_store();
        // Deterministic pseudo-random text, 5–60 words per item.
        let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        s.conn().execute_batch("BEGIN").unwrap();
        for i in 0..10_000 {
            let n = 5 + (next() % 56) as usize;
            let mut text: Vec<String> = (0..n)
                .map(|_| WORDS[(next() % WORDS.len() as u64) as usize].to_string())
                .collect();
            text.push(format!("item{i}"));
            s.record(&NewCapture::text(text.join(" "), None, i))
                .unwrap();
        }
        s.conn().execute_batch("COMMIT").unwrap();
        for i in (0..10_000).step_by(50) {
            let id: String = s
                .conn()
                .query_row("SELECT id FROM items WHERE seq = ?1", [i + 1], |r| r.get(0))
                .unwrap();
            s.set_pinned(&id, true).unwrap();
        }

        let limit_ms = if cfg!(debug_assertions) {
            eprintln!(
                "search_is_fast_at_10k_items: debug build, bound relaxed to 250 ms; \
                 run `cargo test --release search` for the real 50 ms check"
            );
            250
        } else {
            50
        };
        let queries = [
            "",
            "h",
            "hel",
            "wor hel",
            "cafe",
            "lorem ipsum dolor",
            "item9999",
            "zzz",
            "e",
            "return const",
        ];
        let mut slowest = (0.0_f64, "", false);
        for pinned_only in [false, true] {
            for q in queries {
                s.search(Some(q), pinned_only, 500).unwrap(); // warm the cache
                for _ in 0..3 {
                    let t = std::time::Instant::now();
                    let res = s.search(Some(q), pinned_only, 500).unwrap();
                    let ms = t.elapsed().as_secs_f64() * 1000.0;
                    assert!(
                        ms < limit_ms as f64,
                        "query {q:?} (pinned_only={pinned_only}) took {ms:.1} ms, {} results",
                        res.len()
                    );
                    if ms > slowest.0 {
                        slowest = (ms, q, pinned_only);
                    }
                }
            }
        }
        eprintln!(
            "search_is_fast_at_10k_items: slowest {:.2} ms for {:?} (pinned_only={}), bound {limit_ms} ms",
            slowest.0, slowest.1, slowest.2
        );
        assert_eq!(s.search(Some("item9999"), false, 500).unwrap().len(), 1);
        assert_eq!(s.search(None, true, 500).unwrap().len(), 200);
    }
}
