//! What is kept about copied files, in `file_refs`.

use rusqlite::{OptionalExtension, params};

use super::{SqliteStore, db_err, parse_files, to_json};
use crate::domain::error::CoreResult;
use crate::domain::file_ref::FileRef;
use crate::domain::item::{dedupe_key, file_names, files_key};
use crate::domain::{ItemKind, Thumbnail};
use crate::ports::{FileStore, Store};

impl FileStore for SqliteStore {
    fn next_unkept_files(&self) -> CoreResult<Option<(String, Vec<String>)>> {
        let found: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT id, file_paths FROM items
                 WHERE kind = 'files' AND file_paths IS NOT NULL
                   AND NOT EXISTS (SELECT 1 FROM file_refs WHERE item_id = items.id)
                 ORDER BY last_copied_at DESC, seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        found
            .map(|(id, files)| Ok((id, parse_files(files)?)))
            .transpose()
    }

    fn keep_files(&mut self, id: &str, refs: &[FileRef]) -> CoreResult<()> {
        let tx = self.conn.transaction().map_err(db_err)?;
        insert_refs(&tx, id, refs).map_err(db_err)?;
        tx.commit().map_err(db_err)
    }

    fn file_ref(&self, id: &str, index: usize) -> CoreResult<Option<FileRef>> {
        self.conn
            .query_row(
                "SELECT bookmark, thumbnail, is_icon FROM file_refs
                 WHERE item_id = ?1 AND position = ?2",
                params![id, i64::try_from(index).unwrap_or(i64::MAX)],
                read_ref,
            )
            .optional()
            .map_err(db_err)
    }

    fn move_files(&mut self, id: &str, files: &[String]) -> CoreResult<()> {
        let old = self.get_files(id)?;
        let json = to_json(files)?;
        // The text is replaced only if it was made from the names.
        self.conn
            .execute(
                "UPDATE items SET file_paths = ?2,
                    plain_text = CASE plain_text WHEN ?3 THEN ?4 ELSE plain_text END
                 WHERE id = ?1",
                params![id, json, file_names(&old), file_names(files)],
            )
            .map_err(db_err)?;
        // Copying the file at its new place then finds this item. If that
        // was already done, there is another item with this key.
        let key = dedupe_key(ItemKind::Files, files_key(files).as_bytes());
        self.conn
            .execute(
                "UPDATE OR IGNORE items SET content_hash = ?2 WHERE id = ?1",
                params![id, key],
            )
            .map_err(db_err)?;
        Ok(())
    }
}

pub(super) fn insert_refs(
    conn: &rusqlite::Connection,
    id: &str,
    refs: &[FileRef],
) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO file_refs (item_id, position, bookmark, thumbnail, is_icon)
         SELECT id, ?2, ?3, ?4, ?5 FROM items WHERE id = ?1",
    )?;
    for (position, file) in refs.iter().enumerate() {
        let thumbnail = file.thumbnail.as_ref();
        insert.execute(params![
            id,
            i64::try_from(position).unwrap_or(i64::MAX),
            file.bookmark,
            thumbnail.map(|t| &t.png),
            thumbnail.is_some_and(|t| t.is_icon),
        ])?;
    }
    Ok(())
}

pub(super) fn read_refs(conn: &rusqlite::Connection, id: &str) -> rusqlite::Result<Vec<FileRef>> {
    conn.prepare_cached(
        "SELECT bookmark, thumbnail, is_icon FROM file_refs WHERE item_id = ?1 ORDER BY position",
    )?
    .query_map([id], read_ref)?
    .collect()
}

fn read_ref(r: &rusqlite::Row<'_>) -> rusqlite::Result<FileRef> {
    let png: Option<Vec<u8>> = r.get(1)?;
    let is_icon = r.get(2)?;
    Ok(FileRef {
        bookmark: r.get(0)?,
        thumbnail: png.map(|png| Thumbnail { png, is_icon }),
    })
}
