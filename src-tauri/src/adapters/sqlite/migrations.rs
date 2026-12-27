//! Ordered schema migrations, tracked with `PRAGMA user_version`. Step `n`
//! (1-based) moves the database from version `n - 1` to `n`. Never edit a
//! step that has shipped; append a new one.

use rusqlite::{Connection, Transaction};

use super::db_err;
use crate::domain::CoreError;
use crate::domain::error::CoreResult;
use crate::domain::flavor::Flavor;

const V1: &str = r#"
CREATE TABLE items (
    seq            INTEGER PRIMARY KEY,
    id             TEXT    NOT NULL UNIQUE,
    kind           TEXT    NOT NULL CHECK (kind IN ('text', 'html', 'image', 'files')),
    content_hash   TEXT    NOT NULL UNIQUE,
    plain_text     TEXT,
    html           TEXT,
    image_path     TEXT,
    file_paths     TEXT,
    source_app     TEXT,
    created_at     INTEGER NOT NULL,
    last_copied_at INTEGER NOT NULL,
    pinned         INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX items_last_copied_at ON items (last_copied_at DESC);

CREATE VIRTUAL TABLE items_fts USING fts5(
    plain_text,
    content = 'items',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER items_fts_ai AFTER INSERT ON items BEGIN
    INSERT INTO items_fts (rowid, plain_text) VALUES (new.seq, new.plain_text);
END;

CREATE TRIGGER items_fts_ad AFTER DELETE ON items BEGIN
    INSERT INTO items_fts (items_fts, rowid, plain_text)
        VALUES ('delete', old.seq, old.plain_text);
END;

CREATE TRIGGER items_fts_au AFTER UPDATE OF plain_text ON items BEGIN
    INSERT INTO items_fts (items_fts, rowid, plain_text)
        VALUES ('delete', old.seq, old.plain_text);
    INSERT INTO items_fts (rowid, plain_text) VALUES (new.seq, new.plain_text);
END;
"#;

/// Settings (AD-10) and image sizes, so lists never open the image files.
const V2: &str = r#"
CREATE TABLE settings (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    json TEXT    NOT NULL
);

ALTER TABLE items ADD COLUMN image_width INTEGER;
ALTER TABLE items ADD COLUMN image_height INTEGER;
"#;

/// Links and colours, and the text in pictures (null until it was looked
/// for), which the search index now covers too.
const V3: &str = r#"
ALTER TABLE items ADD COLUMN flavor TEXT;
ALTER TABLE items ADD COLUMN image_text TEXT;

CREATE INDEX items_source_app ON items (source_app);

DROP TRIGGER items_fts_ai;
DROP TRIGGER items_fts_ad;
DROP TRIGGER items_fts_au;
DROP TABLE items_fts;

CREATE VIRTUAL TABLE items_fts USING fts5(
    plain_text,
    image_text,
    content = 'items',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2'
);
INSERT INTO items_fts (items_fts) VALUES ('rebuild');

CREATE TRIGGER items_fts_ai AFTER INSERT ON items BEGIN
    INSERT INTO items_fts (rowid, plain_text, image_text)
        VALUES (new.seq, new.plain_text, new.image_text);
END;

CREATE TRIGGER items_fts_ad AFTER DELETE ON items BEGIN
    INSERT INTO items_fts (items_fts, rowid, plain_text, image_text)
        VALUES ('delete', old.seq, old.plain_text, old.image_text);
END;

CREATE TRIGGER items_fts_au AFTER UPDATE OF plain_text, image_text ON items BEGIN
    INSERT INTO items_fts (items_fts, rowid, plain_text, image_text)
        VALUES ('delete', old.seq, old.plain_text, old.image_text);
    INSERT INTO items_fts (rowid, plain_text, image_text)
        VALUES (new.seq, new.plain_text, new.image_text);
END;
"#;

/// Finds the links and colours among the items stored before V3.
fn fill_flavors(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let texts: Vec<(i64, String)> = tx
        .prepare(
            "SELECT seq, plain_text FROM items
             WHERE kind IN ('text', 'html') AND length(plain_text) <= 2000",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut update = tx.prepare("UPDATE items SET flavor = ?2 WHERE seq = ?1")?;
    for (seq, text) in texts {
        if let Some(flavor) = Flavor::of(&text) {
            update.execute((seq, flavor.as_str()))?;
        }
    }
    Ok(())
}

const MIGRATIONS: &[&str] = &[V1, V2, V3];

/// The schema version this build expects.
pub const LATEST: i64 = MIGRATIONS.len() as i64;

pub fn migrate(conn: &mut Connection) -> CoreResult<()> {
    let current: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(db_err)?;
    if current < 0 {
        return Err(CoreError::Storage(format!(
            "the database has an invalid schema version ({current})"
        )));
    }
    if current > LATEST {
        return Err(CoreError::Storage(format!(
            "the database was created by a newer version (schema {current}, this build knows {LATEST})"
        )));
    }
    for (i, step) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let version = i as i64 + 1;
        let tx = conn.transaction().map_err(db_err)?;
        tx.execute_batch(step).map_err(db_err)?;
        if version == 3 {
            fill_flavors(&tx).map_err(db_err)?;
        }
        tx.pragma_update(None, "user_version", version)
            .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) const V1_FOR_TESTS: &str = V1;
