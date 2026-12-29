//! Named lists, and renaming and editing items.

use rusqlite::{ErrorCode, params};

use super::{SqliteStore, db_err};
use crate::domain::error::CoreResult;
use crate::domain::flavor::Flavor;
use crate::domain::item::dedupe_key;
use crate::domain::organize::NamedList;
use crate::domain::{CoreError, ItemKind};
use crate::ports::Organizer;

/// `message` if a unique value was already taken.
fn taken(message: &'static str) -> impl Fn(rusqlite::Error) -> CoreError {
    move |e| match e.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => CoreError::Rejected(message.into()),
        _ => db_err(e),
    }
}

const LIST_TAKEN: &str = "You already have a list with this name.";
const TEXT_TAKEN: &str = "Another item already has exactly this text.";

/// [`CoreError::NotFound`] if nothing was changed.
fn found(changed: usize) -> CoreResult<()> {
    if changed == 0 {
        return Err(CoreError::NotFound);
    }
    Ok(())
}

impl Organizer for SqliteStore {
    fn lists(&self) -> CoreResult<Vec<NamedList>> {
        self.conn
            .prepare_cached("SELECT id, name FROM lists ORDER BY position, id")
            .and_then(|mut stmt| {
                stmt.query_map([], |r| {
                    Ok(NamedList {
                        id: r.get(0)?,
                        name: r.get(1)?,
                    })
                })?
                .collect()
            })
            .map_err(db_err)
    }

    fn create_list(&mut self, list: &NamedList) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO lists (id, name, position)
                 VALUES (?1, ?2, (SELECT coalesce(max(position), 0) + 1 FROM lists))",
                params![list.id, list.name],
            )
            .map_err(taken(LIST_TAKEN))?;
        Ok(())
    }

    fn rename_list(&mut self, id: &str, name: &str) -> CoreResult<()> {
        self.conn
            .execute("UPDATE lists SET name = ?2 WHERE id = ?1", [id, name])
            .map_err(taken(LIST_TAKEN))
            .and_then(found)
    }

    fn delete_list(&mut self, id: &str) -> CoreResult<()> {
        self.conn
            .execute("DELETE FROM lists WHERE id = ?1", [id])
            .map_err(db_err)?;
        Ok(())
    }

    fn lists_with(&self, items: &[String]) -> CoreResult<Vec<String>> {
        let mut with = self
            .lists()?
            .into_iter()
            .map(|l| l.id)
            .collect::<Vec<String>>();
        let mut stmt = self
            .conn
            .prepare_cached("SELECT 1 FROM list_items WHERE list_id = ?1 AND item_id = ?2")
            .map_err(db_err)?;
        for item in items {
            let mut kept = Vec::with_capacity(with.len());
            for list in with {
                if stmt.exists([&list, item]).map_err(db_err)? {
                    kept.push(list);
                }
            }
            with = kept;
        }
        Ok(with)
    }

    fn set_in_list(&mut self, list: &str, items: &[String], included: bool) -> CoreResult<()> {
        // Selecting both ids skips what has been deleted meanwhile.
        let sql = if included {
            "INSERT OR IGNORE INTO list_items (list_id, item_id)
             SELECT lists.id, items.id FROM lists, items WHERE lists.id = ?1 AND items.id = ?2"
        } else {
            "DELETE FROM list_items WHERE list_id = ?1 AND item_id = ?2"
        };
        let tx = self.conn.transaction().map_err(db_err)?;
        for item in items {
            tx.execute(sql, [list, item]).map_err(db_err)?;
            if included {
                // What is in a list is kept for good.
                tx.execute(
                    "UPDATE items SET expires_at = NULL WHERE id IN
                        (SELECT item_id FROM list_items WHERE list_id = ?1 AND item_id = ?2)",
                    [list, item],
                )
                .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)
    }

    fn rename_item(&mut self, id: &str, name: Option<&str>) -> CoreResult<()> {
        self.conn
            .execute(
                "UPDATE items SET name = ?2 WHERE id = ?1",
                params![id, name],
            )
            .map_err(db_err)
            .and_then(found)
    }

    fn edit_item(&mut self, id: &str, name: Option<&str>, text: &str) -> CoreResult<()> {
        self.conn
            .execute(
                "UPDATE items SET kind = 'text', content_hash = ?2, plain_text = ?3, html = NULL,
                    flavor = ?4, name = ?5
                 WHERE id = ?1 AND kind IN ('text', 'html')",
                params![
                    id,
                    dedupe_key(ItemKind::Text, text.as_bytes()),
                    text,
                    Flavor::of(text).map(Flavor::as_str),
                    name
                ],
            )
            .map_err(taken(TEXT_TAKEN))
            .and_then(found)?;
        // The journal still holds the old text.
        self.empty_journal();
        Ok(())
    }

    fn add_edited(
        &mut self,
        id: &str,
        new_id: &str,
        name: Option<&str>,
        text: &str,
        at: i64,
    ) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO items (id, kind, content_hash, plain_text, flavor, name,
                                    source_app, created_at, last_copied_at, expires_at)
                 SELECT ?2, 'text', ?3, ?4, ?5, ?6, source_app, ?7, ?7, expires_at FROM items WHERE id = ?1",
                params![
                    id,
                    new_id,
                    dedupe_key(ItemKind::Text, text.as_bytes()),
                    text,
                    Flavor::of(text).map(Flavor::as_str),
                    name,
                    at
                ],
            )
            .map_err(taken(TEXT_TAKEN))
            .and_then(found)
    }
}
