use std::{collections::HashMap, path::Path};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{CoreError, ParseStatus, ParsedMarkdown, Result, WorkspaceObject, markdown::revision};

/// How long a connection waits for another process (the MCP server shares
/// this index) to release a lock before it reports `index_error`.
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

// The index is derived from workspace files and can always be rebuilt, so
// WAL with synchronous=NORMAL trades the last transactions on power loss for
// fewer fsyncs. Canonical files keep their own full durability.
const SCHEMA: &str = r#"
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY);
INSERT OR IGNORE INTO schema_migrations(version) VALUES(1);
CREATE TABLE IF NOT EXISTS files(
  id INTEGER PRIMARY KEY, relative_path TEXT NOT NULL UNIQUE, kind TEXT NOT NULL,
  size INTEGER NOT NULL, mtime_ns INTEGER NOT NULL, hash TEXT NOT NULL,
  parse_status TEXT NOT NULL, parse_error TEXT, indexed_at TEXT NOT NULL,
  ctime_ns INTEGER NOT NULL DEFAULT 0, inode INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS files_recent ON files(kind, mtime_ns DESC, relative_path);
CREATE INDEX IF NOT EXISTS files_recent_all ON files(mtime_ns DESC, relative_path);
CREATE TABLE IF NOT EXISTS objects(
  file_id INTEGER PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE,
  stable_id TEXT NOT NULL, object_type TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
  frontmatter_json TEXT NOT NULL, created TEXT, updated TEXT, identity_status TEXT NOT NULL DEFAULT 'unique'
);
CREATE INDEX IF NOT EXISTS objects_stable_id ON objects(stable_id);
CREATE INDEX IF NOT EXISTS objects_type ON objects(object_type);
CREATE TABLE IF NOT EXISTS object_properties(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  property_name TEXT NOT NULL, value_text TEXT, value_type TEXT NOT NULL,
  PRIMARY KEY(file_id, property_name)
);
CREATE INDEX IF NOT EXISTS object_properties_lookup ON object_properties(property_name, value_text);
CREATE TABLE IF NOT EXISTS object_links(
  source_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  relation TEXT NOT NULL, target_stable_id TEXT NOT NULL,
  PRIMARY KEY(source_file_id, relation, target_stable_id)
);
CREATE INDEX IF NOT EXISTS object_links_target ON object_links(relation, target_stable_id);
CREATE TABLE IF NOT EXISTS object_tags(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  tag TEXT NOT NULL,
  PRIMARY KEY(file_id, tag)
);
CREATE INDEX IF NOT EXISTS object_tags_tag ON object_tags(tag);
CREATE TABLE IF NOT EXISTS file_links(
  source_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  target TEXT NOT NULL, name TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS file_links_name ON file_links(name);
CREATE INDEX IF NOT EXISTS file_links_source ON file_links(source_file_id);
CREATE TABLE IF NOT EXISTS file_aliases(
  source_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  alias TEXT NOT NULL, alias_lower TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS file_aliases_lower ON file_aliases(alias_lower);
CREATE INDEX IF NOT EXISTS file_aliases_source ON file_aliases(source_file_id);
-- Older versions created these tables, and nothing reads them.
DROP TABLE IF EXISTS plugin_state;
DROP TABLE IF EXISTS reconciliation_runs;
CREATE VIRTUAL TABLE IF NOT EXISTS object_fts USING fts5(stable_id UNINDEXED, relative_path, filename, title, body, metadata, tokenize='unicode61 remove_diacritics 2');
"#;

/// Every row the index derives from workspace files.
const CLEAR_FILES: &str = "DELETE FROM object_fts; DELETE FROM object_tags; DELETE FROM file_links; \
     DELETE FROM file_aliases; DELETE FROM object_links; DELETE FROM object_properties; \
     DELETE FROM objects; DELETE FROM files;";

/// The version of what the index derives from each file. Version 2 adds
/// tags, the frontmatter of notes without an ID, and paths without `.md`
/// for search. Version 3 adds each file's `[[…]]` links. Version 4 adds
/// each file's aliases. Version 5 indexes non-Markdown files with their
/// size and modification time for recent-file queries.
const INDEX_VERSION: i64 = 5;

/// An index from an older version lacks rows this version reads, and a
/// walk reads again only the files that changed, so the index forgets
/// every file and the next walk reads them all. One transaction forgets
/// the files and records the version, so an interrupted upgrade runs again
/// on the next open.
fn forget_older_files(connection: &mut Connection) -> rusqlite::Result<()> {
    let current = |connection: &Connection| {
        connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)",
            [INDEX_VERSION],
            |row| row.get::<_, bool>(0),
        )
    };
    if current(connection)? {
        return Ok(());
    }
    // Another process, such as the MCP server, may open the index at the
    // same time: the write lock lets only one of them start over.
    let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !current(&tx)? {
        tx.execute_batch(CLEAR_FILES)?;
        tx.execute(
            "INSERT INTO schema_migrations(version) VALUES(?1)",
            [INDEX_VERSION],
        )?;
    }
    tx.commit()
}

/// Give an index from a version that compared only sizes and modification
/// times the columns this one compares too. Its rows hold zeros there, so
/// the next walk reads each file once more and fills them in.
fn add_stamp_columns(connection: &Connection) -> rusqlite::Result<()> {
    for column in ["ctime_ns", "inode"] {
        let held = |connection: &Connection| {
            connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('files') WHERE name=?1)",
                [column],
                |row| row.get::<_, bool>(0),
            )
        };
        if held(connection)? {
            continue;
        }
        let added = connection.execute_batch(&format!(
            "ALTER TABLE files ADD COLUMN {column} INTEGER NOT NULL DEFAULT 0"
        ));
        // Another process may have added it meanwhile.
        if added.is_err() && !held(connection)? {
            return added;
        }
    }
    Ok(())
}

/// What a file's metadata says about its content without reading it. A
/// program can write a file and set its modification time back, but not the
/// time the system last changed it, so the stamp holds both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileStamp {
    pub size: i64,
    /// When the file was modified, in nanoseconds since 1970.
    pub modified: i64,
    /// When the system last changed the file or its metadata, in
    /// nanoseconds since 1970. Zero on Windows, whose folder listings
    /// don't tell it.
    pub changed: i64,
    /// The file's inode, or zero on Windows.
    pub inode: i64,
}

impl FileStamp {
    fn read(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            size: row.get(first)?,
            modified: row.get(first + 1)?,
            changed: row.get(first + 2)?,
            inode: row.get(first + 3)?,
        })
    }

    /// Whether only what a program can't set back differs from `other`: the
    /// file may hold other text, or something changed its metadata alone,
    /// as iCloud does.
    pub(crate) fn may_be_untouched(&self, other: &Self) -> bool {
        self.size == other.size && self.modified == other.modified
    }
}

#[derive(Debug)]
pub struct IndexStore {
    connection: Connection,
    /// Tells this store from the ones opened before it, as a rebuild
    /// replaces the store.
    instance: u64,
}

/// The number the next store opened in this process gets.
static NEXT_INSTANCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Debug, Clone)]
pub(crate) struct IndexedFileMetadata {
    pub parse_status: ParseStatus,
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    pub revision: Option<String>,
}

/// One stable ID that several files use. Operations on that ID stop with
/// `identity_conflict` until only one file keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityConflict {
    pub object_id: String,
    /// The files that use the ID, in path order.
    pub relative_paths: Vec<String>,
}

/// Identity, location, and revision of one indexed object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ObjectHead {
    pub id: String,
    pub object_type: String,
    pub relative_path: String,
    pub revision: String,
}

/// Exact-match filters for object queries, applied in SQL. The index
/// knows no object type's fields: a filter names the property it reads.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ObjectFilter {
    #[serde(rename = "type")]
    pub object_type: Option<String>,
    pub path_prefix: Option<String>,
    /// Keep objects whose property holds this value.
    pub property: Option<PropertyValue>,
}

/// A property and one value of it, as the frontmatter holds it: a string,
/// a number, `true` or `false`, `null`, or a list or mapping that must
/// match as a whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyValue {
    pub name: String,
    pub value: serde_json::Value,
}

/// A bounded, body-free object query for overview screens such as Home.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ObjectSummaryQuery {
    #[serde(rename = "type")]
    pub object_type: Option<String>,
    /// Leave out objects whose property holds this value. Objects without
    /// the property stay.
    pub property_not: Option<PropertyValue>,
    /// Keep objects whose property holds a date, read from its first ten
    /// characters, on or before this value, a `YYYY-MM-DD` date.
    pub date_on_or_before: Option<PropertyValue>,
    /// Order by this property's text, objects without it first, then by
    /// the most recently updated. Without it, the most recently updated
    /// come first.
    pub order_by: Option<String>,
    /// At most this many results; defaults to 50 and never exceeds 500.
    pub limit: Option<u32>,
}

/// An indexed object without its body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub object_type: String,
    pub title: String,
    pub relative_path: String,
    pub revision: String,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub properties: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Path, modification time and bounded body excerpt for one recent note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentNoteSummary {
    pub relative_path: String,
    pub mtime_ns: i64,
    pub body_excerpt: String,
}

/// Path, index kind, modification time and bounded body excerpt for one
/// recent workspace file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFileSummary {
    pub relative_path: String,
    pub kind: String,
    pub mtime_ns: i64,
    pub body_excerpt: String,
}

/// How many leading body characters [`IndexStore::recent_note_summaries`]
/// reads from the index for one note's preview.
const RECENT_NOTE_EXCERPT_CHARS: i64 = 2048;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchInput {
    pub query: String,
    #[serde(rename = "type")]
    pub object_type: Option<String>,
    /// Only files in this workspace-relative folder and its subfolders,
    /// matched as written. An absolute folder or one that climbs out with
    /// `..` is refused.
    pub folder: Option<String>,
    /// Only files whose `tags` property holds this tag, as a list or a
    /// single value. A leading `#` and the case don't matter.
    pub tag: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    pub relative_path: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    pub revision: String,
}

impl IndexStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| CoreError::io(error, "index_open", path.to_str()))?;
        }
        let connection =
            Connection::open(path).map_err(|error| CoreError::index(error, "index_open"))?;
        Self::prepare(connection)
    }

    pub fn in_memory() -> Result<Self> {
        let connection =
            Connection::open_in_memory().map_err(|error| CoreError::index(error, "index_open"))?;
        Self::prepare(connection)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(|error| CoreError::index(error, "index_open"))?;
        connection.execute_batch(SCHEMA).map_err(|error| {
            let damaged = matches!(
                error.sqlite_error_code(),
                Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
            );
            let mut value = CoreError::index(error, "index_migrate");
            if damaged {
                value.code = "index_damaged".into();
            }
            value
        })?;
        add_stamp_columns(&connection).map_err(|error| CoreError::index(error, "index_migrate"))?;
        forget_older_files(&mut connection)
            .map_err(|error| CoreError::index(error, "index_migrate"))?;
        connection.set_prepared_statement_cache_capacity(64);
        Ok(Self {
            connection,
            instance: NEXT_INSTANCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        })
    }

    /// Replace the database at `path` with a copy of `source`, page by page
    /// in one write transaction, and return a store open on it.
    ///
    /// A rebuild used to rename a new file over the index. Another process
    /// with the index open, such as the MCP server, kept the old file's
    /// write-ahead log and shared memory beside the new file, and SQLite
    /// laid the log's pages over it, bringing back rows the rebuild had
    /// dropped. A copy through SQLite's backup API is an ordinary write to
    /// the live database: other connections see the whole new index once
    /// it commits, and nothing of it if it doesn't.
    pub(crate) fn replace_with(path: &Path, source: &IndexStore) -> Result<Self> {
        let mut target = Self::open(path)?;
        let step = rusqlite::backup::Backup::new(&source.connection, &mut target.connection)
            .and_then(|backup| backup.step(-1))
            .map_err(|error| CoreError::index(error, "index_rebuild"))?;
        // A step over every page either finishes or, after the busy timeout
        // for another connection's write lock, stops and rolls back.
        if step == rusqlite::backup::StepResult::Done {
            return Ok(target);
        }
        Err(CoreError::index(
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                None,
            ),
            "index_rebuild",
        ))
    }

    /// Test hook: take the database's write lock and keep it until this
    /// store drops, as another process writing would.
    #[cfg(test)]
    pub(crate) fn hold_write_lock_for_testing(&self) {
        self.connection.execute_batch("BEGIN IMMEDIATE").unwrap();
    }

    /// Every row the index derives from the files, by path instead of row
    /// ID and without the time it was indexed, sorted, so two indexes of
    /// the same files compare equal.
    #[cfg(test)]
    pub(crate) fn derived_rows(&self) -> Vec<String> {
        let queries = [
            "SELECT 'file',relative_path,kind,size,mtime_ns,hash,parse_status,parse_error FROM files",
            "SELECT 'object',f.relative_path,o.stable_id,o.object_type,o.title,o.body,o.frontmatter_json,o.created,o.updated,o.identity_status FROM objects o JOIN files f ON f.id=o.file_id",
            "SELECT 'property',f.relative_path,p.property_name,p.value_text,p.value_type FROM object_properties p JOIN files f ON f.id=p.file_id",
            "SELECT 'link',f.relative_path,l.relation,l.target_stable_id FROM object_links l JOIN files f ON f.id=l.source_file_id",
            "SELECT 'tag',f.relative_path,t.tag FROM object_tags t JOIN files f ON f.id=t.file_id",
            "SELECT 'file link',f.relative_path,l.target,l.name FROM file_links l JOIN files f ON f.id=l.source_file_id",
            "SELECT 'alias',f.relative_path,a.alias,a.alias_lower FROM file_aliases a JOIN files f ON f.id=a.source_file_id",
            "SELECT 'search',f.relative_path,s.stable_id,s.relative_path,s.filename,s.title,s.body,s.metadata FROM object_fts s JOIN files f ON f.id=s.rowid",
        ];
        let mut rows = Vec::new();
        for sql in queries {
            let mut statement = self.connection.prepare(sql).unwrap();
            let columns = statement.column_count();
            let found = statement
                .query_map([], |row| {
                    (0..columns)
                        .map(|column| {
                            row.get::<_, rusqlite::types::Value>(column)
                                .map(|value| format!("{value:?}"))
                        })
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .map(|values| values.join(" | "))
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            rows.extend(found);
        }
        rows.sort();
        rows
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) -> Result<()> {
        self.connection
            .execute_batch(CLEAR_FILES)
            .map_err(|error| CoreError::index(error, "index_clear"))
    }

    pub fn upsert_markdown(
        &mut self,
        relative_path: &str,
        bytes: &[u8],
        stamp: FileStamp,
        parsed: &ParsedMarkdown,
    ) -> Result<()> {
        let tx = self
            .connection
            .transaction()
            .map_err(|error| CoreError::index(error, "index_upsert"))?;
        let mut affected = std::collections::BTreeSet::new();
        upsert_markdown_tx(&tx, relative_path, bytes, stamp, parsed, &mut affected)?;
        update_identity_status(&tx, &affected)
            .map_err(|error| CoreError::index(error, "index_identity"))?;
        tx.commit()
            .map_err(|error| CoreError::index(error, "index_upsert"))
    }

    pub fn file_metadata(&self) -> Result<HashMap<String, FileStamp>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT relative_path,size,mtime_ns,ctime_ns,inode FROM files")
            .map_err(|error| CoreError::index(error, "index_metadata"))?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, FileStamp::read(row, 1)?)))
            .map_err(|error| CoreError::index(error, "index_metadata"))?;
        rows.collect::<std::result::Result<HashMap<_, _>, _>>()
            .map_err(|error| CoreError::index(error, "index_metadata"))
    }

    /// A value that differs whenever the rows may have changed since it was
    /// read: through this store, through another connection such as the
    /// MCP server's, or because a rebuild replaced the store.
    pub(crate) fn change_stamp(&self) -> Result<(u64, u64, i64)> {
        let data_version = self
            .connection
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "index_read"))?;
        Ok((self.instance, self.connection.total_changes(), data_version))
    }

    /// [`Self::file_metadata`] for the files at `paths` and under them.
    pub(crate) fn file_metadata_under(
        &self,
        paths: &[String],
    ) -> Result<HashMap<String, FileStamp>> {
        let mut found = HashMap::new();
        let mut at = self
            .connection
            .prepare_cached("SELECT relative_path,size,mtime_ns,ctime_ns,inode FROM files WHERE relative_path=?1")
            .map_err(|error| CoreError::index(error, "index_metadata"))?;
        // '0' follows '/', so the range holds every path under the folder.
        let mut under = self
            .connection
            .prepare_cached(
                "SELECT relative_path,size,mtime_ns,ctime_ns,inode FROM files \
                 WHERE relative_path>=?1 AND relative_path<?2",
            )
            .map_err(|error| CoreError::index(error, "index_metadata"))?;
        for path in paths {
            let rows = at
                .query_map([path], |row| Ok((row.get(0)?, FileStamp::read(row, 1)?)))
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<(String, _)>>>())
                .map_err(|error| CoreError::index(error, "index_metadata"))?;
            found.extend(rows);
            let rows = under
                .query_map([format!("{path}/"), format!("{path}0")], |row| {
                    Ok((row.get(0)?, FileStamp::read(row, 1)?))
                })
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<(String, _)>>>())
                .map_err(|error| CoreError::index(error, "index_metadata"))?;
            found.extend(rows);
        }
        Ok(found)
    }

    /// The revision the index holds of the Markdown file at `relative_path`.
    pub(crate) fn revision_at(&self, relative_path: &str) -> Result<Option<String>> {
        self.connection
            .prepare_cached("SELECT hash FROM files WHERE relative_path=?1")
            .and_then(|mut statement| {
                statement
                    .query_row([relative_path], |row| row.get(0))
                    .optional()
            })
            .map_err(|error| CoreError::index(error, "index_metadata"))
    }

    /// Note that the file at `relative_path`, whose content stayed the same,
    /// has `stamp` now.
    pub(crate) fn restamp(&self, relative_path: &str, stamp: FileStamp) -> Result<()> {
        self.connection
            .prepare_cached(
                "UPDATE files SET size=?2,mtime_ns=?3,ctime_ns=?4,inode=?5 WHERE relative_path=?1",
            )
            .and_then(|mut statement| {
                statement.execute(params![
                    relative_path,
                    stamp.size,
                    stamp.modified,
                    stamp.changed,
                    stamp.inode
                ])
            })
            .map(|_| ())
            .map_err(|error| CoreError::index(error, "index_metadata"))
    }

    pub fn reconcile_markdown(
        &mut self,
        changed: &[(String, Vec<u8>, FileStamp, ParsedMarkdown)],
        removed: &[String],
    ) -> Result<()> {
        self.reconcile_files(changed, &[], removed)
    }

    pub fn reconcile_files(
        &mut self,
        changed_markdown: &[(String, Vec<u8>, FileStamp, ParsedMarkdown)],
        changed_other: &[(String, FileStamp)],
        removed: &[String],
    ) -> Result<()> {
        let tx = self
            .connection
            .transaction()
            .map_err(|error| CoreError::index(error, "index_reconcile"))?;
        let mut affected = std::collections::BTreeSet::new();
        for relative_path in removed {
            let row: Option<(i64, Option<String>)> = tx
                .prepare_cached(
                    "SELECT f.id,o.stable_id FROM files f LEFT JOIN objects o ON o.file_id=f.id \
                     WHERE f.relative_path=?1",
                )
                .and_then(|mut statement| {
                    statement
                        .query_row([relative_path], |row| Ok((row.get(0)?, row.get(1)?)))
                        .optional()
                })
                .map_err(|error| CoreError::index(error, "index_reconcile"))?;
            if let Some((file_id, stable_id)) = row {
                affected.extend(stable_id);
                tx.prepare_cached("DELETE FROM object_fts WHERE rowid=?1")
                    .and_then(|mut statement| statement.execute([file_id]))
                    .map_err(|error| CoreError::index(error, "index_reconcile"))?;
                tx.prepare_cached("DELETE FROM files WHERE id=?1")
                    .and_then(|mut statement| statement.execute([file_id]))
                    .map_err(|error| CoreError::index(error, "index_reconcile"))?;
            }
        }
        for (relative_path, bytes, stamp, parsed) in changed_markdown {
            upsert_markdown_tx(&tx, relative_path, bytes, *stamp, parsed, &mut affected)?;
        }
        for (relative_path, stamp) in changed_other {
            upsert_other_file_tx(&tx, relative_path, *stamp)?;
        }
        update_identity_status(&tx, &affected)
            .map_err(|error| CoreError::index(error, "index_identity"))?;
        tx.commit()
            .map_err(|error| CoreError::index(error, "index_reconcile"))
    }

    pub fn replace_markdown(
        &mut self,
        files: &[(String, Vec<u8>, FileStamp, ParsedMarkdown)],
    ) -> Result<()> {
        let existing = self.file_metadata()?.into_keys().collect::<Vec<_>>();
        self.reconcile_markdown(files, &existing)
    }

    /// Stable IDs currently indexed at these paths, whatever their identity
    /// status. Reconciliation uses them to diff only the objects it touches.
    pub(crate) fn stable_ids_at_paths(
        &self,
        paths: &[String],
    ) -> Result<std::collections::BTreeSet<String>> {
        let mut ids = std::collections::BTreeSet::new();
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE f.relative_path=?1",
            )
            .map_err(|error| CoreError::index(error, "index_lookup"))?;
        for path in paths {
            let found: Option<String> = statement
                .query_row([path], |row| row.get(0))
                .optional()
                .map_err(|error| CoreError::index(error, "index_lookup"))?;
            ids.extend(found);
        }
        Ok(ids)
    }

    /// Location and revision of each uniquely identified object among `ids`.
    /// Bodies stay in SQLite: event diffs only need identity and revision.
    pub(crate) fn object_heads(
        &self,
        ids: &std::collections::BTreeSet<String>,
    ) -> Result<HashMap<String, ObjectHead>> {
        let mut heads = HashMap::with_capacity(ids.len());
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id,o.object_type,f.relative_path,f.hash FROM objects o \
                 JOIN files f ON f.id=o.file_id WHERE o.stable_id=?1 AND o.identity_status='unique'",
            )
            .map_err(|error| CoreError::index(error, "index_lookup"))?;
        for id in ids {
            let head = statement
                .query_row([id], |row| {
                    Ok(ObjectHead {
                        id: row.get(0)?,
                        object_type: row.get(1)?,
                        relative_path: row.get(2)?,
                        revision: row.get(3)?,
                    })
                })
                .optional()
                .map_err(|error| CoreError::index(error, "index_lookup"))?;
            if let Some(head) = head {
                heads.insert(head.id.clone(), head);
            }
        }
        Ok(heads)
    }

    /// Every path the index holds one of `ids` at.
    pub(crate) fn paths_of_ids(&self, ids: &[String]) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE o.stable_id=?1",
            )
            .map_err(|error| CoreError::index(error, "workspace_reconcile"))?;
        let mut paths = Vec::new();
        for id in ids {
            let found = statement
                .query_map([id], |row| row.get::<_, String>(0))
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
                .map_err(|error| CoreError::index(error, "workspace_reconcile"))?;
            paths.extend(found);
        }
        Ok(paths)
    }

    /// Path and revision recorded for one stable ID, without loading the body.
    pub(crate) fn object_location(&self, id: &str) -> Result<Option<(String, String)>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path,f.hash,o.identity_status FROM objects o \
                 JOIN files f ON f.id=o.file_id WHERE o.stable_id=?1",
            )
            .map_err(|error| CoreError::index(error, "object_get"))?;
        let rows = statement
            .query_map([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| CoreError::index(error, "object_get"))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_get"))?;
        match rows.as_slice() {
            [] => Ok(None),
            [(path, revision, _)] => Ok(Some((path.clone(), revision.clone()))),
            _ => Err(CoreError::new(
                "identity_conflict",
                crate::ErrorCategory::Identity,
                "More than one file uses this stable ID",
                "object_get",
            )),
        }
    }

    /// Paths of the chat messages that belong to one chat, found through the
    /// derived `chat_id` relation instead of loading every message.
    pub(crate) fn chat_message_paths(&self, chat_id: &str) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path FROM object_links l \
                 JOIN files f ON f.id=l.source_file_id JOIN objects o ON o.file_id=f.id \
                 WHERE l.relation='chat' AND l.target_stable_id=?1 \
                 AND o.object_type='chat-message' AND o.identity_status='unique' \
                 ORDER BY f.relative_path",
            )
            .map_err(|error| CoreError::index(error, "chat_read"))?;
        let rows = statement
            .query_map([chat_id], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "chat_read"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "chat_read"))
    }

    /// Objects matching `filter`, filtered and ordered in SQL.
    pub fn query_objects_filtered(&self, filter: &ObjectFilter) -> Result<Vec<WorkspaceObject>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id,o.object_type,o.title,o.body,f.relative_path,f.hash,o.created,o.updated,o.frontmatter_json \
                 FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE (?1 IS NULL OR o.object_type=?1) AND o.identity_status='unique' \
                 AND (?2 IS NULL OR EXISTS(SELECT 1 FROM object_properties p WHERE p.file_id=o.file_id AND p.property_name=?2 AND p.value_type=?3 AND p.value_text=?4)) \
                 AND (?5 IS NULL OR substr(f.relative_path,1,length(?5))=?5) \
                 ORDER BY o.updated DESC,o.title",
            )
            .map_err(|error| CoreError::index(error, "object_query"))?;
        let (name, value_type, value_text) = property_match(filter.property.as_ref());
        let rows = statement
            .query_map(
                params![
                    filter.object_type,
                    name,
                    value_type,
                    value_text,
                    filter.path_prefix
                ],
                row_to_object,
            )
            .map_err(|error| CoreError::index(error, "object_query"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_query"))
    }

    /// Bounded object summaries without bodies, for overview screens.
    pub fn query_object_summaries(&self, query: &ObjectSummaryQuery) -> Result<Vec<ObjectSummary>> {
        let order = match query.order_by {
            Some(_) => "ordered.value_text ASC,o.updated DESC,o.title",
            None => "o.updated DESC,o.title",
        };
        let sql = format!(
            "SELECT o.stable_id,o.object_type,o.title,f.relative_path,f.hash,o.created,o.updated,o.frontmatter_json \
             FROM objects o JOIN files f ON f.id=o.file_id \
             LEFT JOIN object_properties ordered ON ordered.file_id=o.file_id AND ordered.property_name=?8 AND ordered.value_type='string' \
             WHERE o.identity_status='unique' AND (?1 IS NULL OR o.object_type=?1) \
             AND (?2 IS NULL OR NOT EXISTS(SELECT 1 FROM object_properties p WHERE p.file_id=o.file_id AND p.property_name=?2 AND p.value_type=?3 AND p.value_text=?4)) \
             AND (?5 IS NULL OR EXISTS(SELECT 1 FROM object_properties p WHERE p.file_id=o.file_id AND p.property_name=?5 AND p.value_type='string' AND substr(p.value_text,1,10)<=?6)) \
             ORDER BY {order} LIMIT ?7"
        );
        let limit = query.limit.unwrap_or(50).min(500);
        let (excluded, excluded_type, excluded_text) = property_match(query.property_not.as_ref());
        let (dated, date) = match &query.date_on_or_before {
            Some(bound) => (Some(bound.name.as_str()), bound.value.as_str()),
            None => (None, None),
        };
        let mut statement = self
            .connection
            .prepare_cached(&sql)
            .map_err(|error| CoreError::index(error, "object_summaries"))?;
        let rows = statement
            .query_map(
                params![
                    query.object_type,
                    excluded,
                    excluded_type,
                    excluded_text,
                    dated,
                    date,
                    limit,
                    query.order_by
                ],
                row_to_summary,
            )
            .map_err(|error| CoreError::index(error, "object_summaries"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_summaries"))
    }

    /// Every object of `object_type` whose stable ID no other file holds,
    /// without its body, in the order of their paths.
    pub fn object_summaries_of_type(&self, object_type: &str) -> Result<Vec<ObjectSummary>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id,o.object_type,o.title,f.relative_path,f.hash,o.created,o.updated,o.frontmatter_json \
                 FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE o.object_type=?1 AND o.identity_status='unique' ORDER BY f.relative_path",
            )
            .map_err(|error| CoreError::index(error, "object_summaries"))?;
        let rows = statement
            .query_map([object_type], row_to_summary)
            .map_err(|error| CoreError::index(error, "object_summaries"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_summaries"))
    }

    pub fn remove_path(&mut self, relative_path: &str) -> Result<()> {
        self.reconcile_markdown(&[], &[relative_path.to_owned()])
    }

    pub fn get_object(&self, id: &str) -> Result<Option<WorkspaceObject>> {
        let count: i64 = self
            .connection
            .query_row(
                "SELECT COUNT(*) FROM objects WHERE stable_id=?1",
                [id],
                |row| row.get(0),
            )
            .map_err(|error| CoreError::index(error, "object_get"))?;
        if count > 1 {
            return Err(CoreError::new(
                "identity_conflict",
                crate::ErrorCategory::Identity,
                "More than one file uses this stable ID",
                "object_get",
            ));
        }
        self.connection.query_row("SELECT o.stable_id,o.object_type,o.title,o.body,f.relative_path,f.hash,o.created,o.updated,o.frontmatter_json FROM objects o JOIN files f ON f.id=o.file_id WHERE o.stable_id=?1", [id], row_to_object).optional().map_err(|error| CoreError::index(error,"object_get"))
    }

    /// Every object of `object_type`, each with the stamp of its file when
    /// the index read it.
    pub(crate) fn objects_with_stamps(
        &self,
        object_type: &str,
    ) -> Result<Vec<(WorkspaceObject, FileStamp)>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id,o.object_type,o.title,o.body,f.relative_path,f.hash,o.created,o.updated,o.frontmatter_json,f.size,f.mtime_ns,f.ctime_ns,f.inode \
                 FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE o.object_type=?1 AND o.identity_status='unique' \
                 ORDER BY o.updated DESC,o.title",
            )
            .map_err(|error| CoreError::index(error, "object_query"))?;
        let rows = statement
            .query_map([object_type], |row| {
                Ok((row_to_object(row)?, FileStamp::read(row, 9)?))
            })
            .map_err(|error| CoreError::index(error, "object_query"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_query"))
    }

    pub fn query_objects(&self, object_type: Option<&str>) -> Result<Vec<WorkspaceObject>> {
        self.query_objects_filtered(&ObjectFilter {
            object_type: object_type.map(str::to_owned),
            ..ObjectFilter::default()
        })
    }

    pub(crate) fn workspace_entry_metadata(&self) -> Result<HashMap<String, IndexedFileMetadata>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path,f.parse_status,o.stable_id,o.object_type,f.hash \
                 FROM files f LEFT JOIN objects o ON o.file_id=f.id",
            )
            .map_err(|error| CoreError::index(error, "files_list"))?;
        let rows = statement
            .query_map([], |row| {
                let status: String = row.get(1)?;
                let hash: String = row.get(4)?;
                Ok((
                    row.get(0)?,
                    IndexedFileMetadata {
                        parse_status: stored_parse_status(&status)?,
                        object_id: row.get(2)?,
                        object_type: row.get(3)?,
                        revision: (!hash.is_empty()).then_some(hash),
                    },
                ))
            })
            .map_err(|error| CoreError::index(error, "files_list"))?;
        rows.collect::<std::result::Result<HashMap<_, _>, _>>()
            .map_err(|error| CoreError::index(error, "files_list"))
    }

    /// [`Self::workspace_entry_metadata`] for the files at `paths` and
    /// under them.
    pub(crate) fn workspace_entry_metadata_under(
        &self,
        paths: &[String],
    ) -> Result<HashMap<String, IndexedFileMetadata>> {
        const COLUMNS: &str = "SELECT f.relative_path,f.parse_status,o.stable_id,o.object_type,\
             f.hash FROM files f LEFT JOIN objects o ON o.file_id=f.id";
        let read = |row: &rusqlite::Row<'_>| {
            let status: String = row.get(1)?;
            let hash: String = row.get(4)?;
            Ok((
                row.get::<_, String>(0)?,
                IndexedFileMetadata {
                    parse_status: stored_parse_status(&status)?,
                    object_id: row.get(2)?,
                    object_type: row.get(3)?,
                    revision: (!hash.is_empty()).then_some(hash),
                },
            ))
        };
        let failed = |error| CoreError::index(error, "files_list");
        let mut at = self
            .connection
            .prepare_cached(&format!("{COLUMNS} WHERE f.relative_path=?1"))
            .map_err(failed)?;
        // '0' follows '/', so the range holds every path under the folder.
        let mut under = self
            .connection
            .prepare_cached(&format!(
                "{COLUMNS} WHERE f.relative_path>=?1 AND f.relative_path<?2"
            ))
            .map_err(failed)?;
        let mut found = HashMap::new();
        for path in paths {
            let rows = at
                .query_map([path], read)
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
                .map_err(failed)?;
            found.extend(rows);
            let rows = under
                .query_map([format!("{path}/"), format!("{path}0")], read)
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
                .map_err(failed)?;
            found.extend(rows);
        }
        Ok(found)
    }

    /// Files whose text holds every word of `input.query`, read as plain
    /// text. A match in the file name, which is the note's title, ranks
    /// above a match anywhere else, then the full-text rank decides. A
    /// heading inside the file ranks as ordinary body text. A chat keeps
    /// its title in its `title` property, so a chat and each of its
    /// messages come back with that title. So does the record of a run in
    /// it, unless the record has a title of its own.
    pub fn search(&self, input: &SearchInput) -> Result<Vec<SearchResult>> {
        self.search_page(input, 0)
    }

    /// The files [`IndexStore::search`] finds, skipping the first
    /// `offset`, at most `input.limit` of them.
    pub fn search_page(&self, input: &SearchInput, offset: u32) -> Result<Vec<SearchResult>> {
        let folder = match input.folder.as_deref() {
            None | Some("") => None,
            Some(folder) => Some(search_folder(folder)?),
        };
        let tag = input.tag.as_deref().and_then(tag_key);
        let Some(query) = PlainTextQuery::new(&input.query) else {
            return Ok(Vec::new());
        };
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT NULLIF(fts.stable_id,''),o.object_type,f.relative_path,\
                 COALESCE(CASE o.object_type WHEN 'orb-run' \
                   THEN NULLIF(trim(json_extract(o.frontmatter_json,'$.title')),'') END,\
                   (SELECT json_extract(c.frontmatter_json,'$.title') FROM objects c \
                   WHERE c.object_type='chat' AND c.stable_id=CASE o.object_type \
                   WHEN 'chat' THEN o.stable_id \
                   WHEN 'chat-message' THEN json_extract(o.frontmatter_json,'$.chat_id') \
                   WHEN 'orb-run' THEN json_extract(o.frontmatter_json,'$.chat_id') END \
                   AND json_type(c.frontmatter_json,'$.title')='text' \
                   AND trim(json_extract(c.frontmatter_json,'$.title'))<>'' LIMIT 1),fts.title),\
                 snippet(object_fts,4,char(2),char(3),' … ',?8),\
                 bm25(object_fts,0.0,2.0,8.0,1.0,1.0,3.0),f.hash,\
                 fts.rowid IN (SELECT rowid FROM object_fts WHERE object_fts MATCH ?5),\
                 snippet(object_fts,3,char(2),char(3),' … ',?8) \
                 FROM object_fts fts JOIN files f ON f.id=fts.rowid \
                 LEFT JOIN objects o ON o.file_id=f.id \
                 WHERE object_fts MATCH ?1 AND (?2 IS NULL OR o.object_type=?2) \
                 AND (?3 IS NULL OR substr(f.relative_path,1,length(?3)+1)=?3||'/') \
                 AND (?6 IS NULL OR EXISTS(SELECT 1 FROM object_tags t \
                   WHERE t.file_id=f.id AND t.tag=?6)) \
                 ORDER BY 8 DESC,6 LIMIT ?4 OFFSET ?7",
            )
            .map_err(|error| CoreError::index(error, "search_query"))?;
        let rows = statement
            .query_map(
                params![
                    query.all_words,
                    input.object_type,
                    folder,
                    input.limit.unwrap_or(50),
                    query.any_word_in_file_name,
                    tag,
                    offset,
                    FRAGMENT_TOKENS
                ],
                |row| {
                    Ok(SearchResult {
                        object_id: row.get(0)?,
                        object_type: row.get(1)?,
                        relative_path: row.get(2)?,
                        title: row.get(3)?,
                        snippet: matching_text(row.get(4)?, row.get(8)?),
                        score: row.get(5)?,
                        revision: row.get(6)?,
                    })
                },
            )
            .map_err(|error| CoreError::index(error, "search_query"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "search_query"))
    }

    /// How many files [`IndexStore::search`] finds for `input` in all,
    /// however many its limit lets through.
    pub fn search_count(&self, input: &SearchInput) -> Result<u64> {
        let folder = match input.folder.as_deref() {
            None | Some("") => None,
            Some(folder) => Some(search_folder(folder)?),
        };
        let tag = input.tag.as_deref().and_then(tag_key);
        let Some(query) = PlainTextQuery::new(&input.query) else {
            return Ok(0);
        };
        self.connection
            .prepare_cached(
                "SELECT count(*) FROM object_fts fts JOIN files f ON f.id=fts.rowid \
                 LEFT JOIN objects o ON o.file_id=f.id \
                 WHERE object_fts MATCH ?1 AND (?2 IS NULL OR o.object_type=?2) \
                 AND (?3 IS NULL OR substr(f.relative_path,1,length(?3)+1)=?3||'/') \
                 AND (?4 IS NULL OR EXISTS(SELECT 1 FROM object_tags t \
                   WHERE t.file_id=f.id AND t.tag=?4))",
            )
            .and_then(|mut statement| {
                statement.query_row(
                    params![query.all_words, input.object_type, folder, tag],
                    |row| row.get(0),
                )
            })
            .map_err(|error| CoreError::index(error, "search_count"))
    }

    /// The object types the index holds, sorted.
    pub fn object_types(&self) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT DISTINCT object_type FROM objects ORDER BY 1")
            .map_err(|error| CoreError::index(error, "object_types"))?;
        let rows = statement
            .query_map([], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "object_types"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "object_types"))
    }

    /// The paths of the `limit` notes whose files changed last, newest
    /// first: Markdown files without an ID or with properties Noura can't
    /// read, and managed notes, but no other managed type, such as tasks.
    pub fn recent_notes(&self, limit: usize) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path FROM files f LEFT JOIN objects o ON o.file_id=f.id \
                 WHERE f.kind='markdown' AND (o.object_type IS NULL OR o.object_type='note') \
                 ORDER BY f.mtime_ns DESC,f.relative_path LIMIT ?1",
            )
            .map_err(|error| CoreError::index(error, "recent_notes"))?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = statement
            .query_map([limit], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "recent_notes"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "recent_notes"))
    }

    /// Path, modification time and bounded body excerpt of the `limit`
    /// notes whose files changed last, newest first.
    pub fn recent_note_summaries(&self, limit: usize) -> Result<Vec<RecentNoteSummary>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path,f.mtime_ns,COALESCE(substr(fts.body,1,?2),'') \
                 FROM files f LEFT JOIN objects o ON o.file_id=f.id \
                 LEFT JOIN object_fts fts ON fts.rowid=f.id \
                 WHERE f.kind='markdown' AND (o.object_type IS NULL OR o.object_type='note') \
                 ORDER BY f.mtime_ns DESC,f.relative_path LIMIT ?1",
            )
            .map_err(|error| CoreError::index(error, "recent_note_summaries"))?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = statement
            .query_map(params![limit, RECENT_NOTE_EXCERPT_CHARS], |row| {
                Ok(RecentNoteSummary {
                    relative_path: row.get(0)?,
                    mtime_ns: row.get(1)?,
                    body_excerpt: row.get(2)?,
                })
            })
            .map_err(|error| CoreError::index(error, "recent_note_summaries"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "recent_note_summaries"))
    }

    /// Path, index kind, modification time and bounded body excerpt of the
    /// `limit` workspace files that changed last, newest first. Includes
    /// ordinary non-Markdown files and Markdown notes, while leaving out
    /// managed objects of other types such as tasks and chats, and the
    /// files attached to chats.
    pub fn recent_file_summaries(&self, limit: usize) -> Result<Vec<RecentFileSummary>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path,f.kind,f.mtime_ns,COALESCE(substr(fts.body,1,?2),'') \
                 FROM files f LEFT JOIN objects o ON o.file_id=f.id \
                 LEFT JOIN object_fts fts ON fts.rowid=f.id \
                 WHERE (o.object_type IS NULL OR o.object_type='note') \
                 AND f.relative_path NOT LIKE 'Chats/%/files/%' \
                 ORDER BY f.mtime_ns DESC,f.relative_path LIMIT ?1",
            )
            .map_err(|error| CoreError::index(error, "recent_file_summaries"))?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = statement
            .query_map(params![limit, RECENT_NOTE_EXCERPT_CHARS], |row| {
                Ok(RecentFileSummary {
                    relative_path: row.get(0)?,
                    kind: row.get(1)?,
                    mtime_ns: row.get(2)?,
                    body_excerpt: row.get(3)?,
                })
            })
            .map_err(|error| CoreError::index(error, "recent_file_summaries"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "recent_file_summaries"))
    }

    pub fn file_count(&self) -> Result<u64> {
        self.connection
            .query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "index_count"))
    }

    /// Every stable ID that more than one file uses, with those files'
    /// paths in order.
    pub fn identity_conflicts(&self) -> Result<Vec<IdentityConflict>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT o.stable_id,f.relative_path FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE o.identity_status='conflict' ORDER BY o.stable_id,f.relative_path",
            )
            .map_err(|error| CoreError::index(error, "diagnostics"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| CoreError::index(error, "diagnostics"))?;
        let mut conflicts: Vec<IdentityConflict> = Vec::new();
        for row in rows {
            let (id, path) = row.map_err(|error| CoreError::index(error, "diagnostics"))?;
            match conflicts.last_mut() {
                Some(conflict) if conflict.object_id == id => conflict.relative_paths.push(path),
                _ => conflicts.push(IdentityConflict {
                    object_id: id,
                    relative_paths: vec![path],
                }),
            }
        }
        Ok(conflicts)
    }

    /// The type of the object the file at `path` holds, if it holds one.
    pub(crate) fn object_type_at(&self, path: &str) -> Result<Option<String>> {
        self.connection
            .prepare_cached(
                "SELECT o.object_type FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE f.relative_path=?1",
            )
            .and_then(|mut statement| statement.query_row([path], |row| row.get(0)).optional())
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// Every file the index holds, by path: whether it's Markdown, and
    /// the stable ID and type of the object it holds.
    #[allow(clippy::type_complexity, reason = "one row, read in one place")]
    pub(crate) fn graph_files(
        &self,
    ) -> Result<Vec<(String, bool, Option<String>, Option<String>)>> {
        self.graph_rows(
            "SELECT f.relative_path,f.kind='markdown',o.stable_id,o.object_type FROM files f \
             LEFT JOIN objects o ON o.file_id=f.id ORDER BY f.relative_path",
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
    }

    /// Every `[[link]]`: the file that holds it and its target as written.
    pub(crate) fn graph_links(&self) -> Result<Vec<(String, String)>> {
        self.graph_rows(
            "SELECT f.relative_path,l.target FROM file_links l \
             JOIN files f ON f.id=l.source_file_id",
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    /// Every property that holds a stable ID: the file that holds it and
    /// the ID.
    pub(crate) fn graph_relations(&self) -> Result<Vec<(String, String)>> {
        self.graph_rows(
            "SELECT f.relative_path,l.target_stable_id FROM object_links l \
             JOIN files f ON f.id=l.source_file_id",
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    fn graph_rows<T>(
        &self,
        query: &str,
        read: impl Fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        self.connection
            .prepare_cached(query)
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| read(row))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// Every file the index holds, of any kind, by path.
    pub(crate) fn file_paths(&self) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT relative_path FROM files ORDER BY relative_path")
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let rows = statement
            .query_map([], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "links_read"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// The files that hold an object of the type `object_type`.
    pub(crate) fn paths_of_type(&self, object_type: &str) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path FROM objects o JOIN files f ON f.id=o.file_id \
                 WHERE o.object_type=?1",
            )
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let rows = statement
            .query_map([object_type], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "links_read"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// Every Markdown file the index holds, by path.
    pub fn markdown_paths(&self) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT relative_path FROM files WHERE kind='markdown' ORDER BY relative_path",
            )
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let rows = statement
            .query_map([], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "links_read"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// The files holding a link whose file name is one of `names`, as
    /// [`workspace_format::links::link_name`] gives it, each with its
    /// revision and the targets of those links.
    pub(crate) fn link_sources(
        &self,
        names: &[String],
    ) -> Result<Vec<(String, String, Vec<String>)>> {
        let mut found: std::collections::BTreeMap<String, (String, Vec<String>)> =
            Default::default();
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path,f.hash,l.target FROM file_links l \
                 JOIN files f ON f.id=l.source_file_id WHERE l.name=?1",
            )
            .map_err(|error| CoreError::index(error, "links_read"))?;
        for name in names {
            let rows = statement
                .query_map([name], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|error| CoreError::index(error, "links_read"))?;
            for row in rows {
                let (path, hash, target) =
                    row.map_err(|error| CoreError::index(error, "links_read"))?;
                found
                    .entry(path)
                    .or_insert_with(|| (hash, Vec::new()))
                    .1
                    .push(target);
            }
        }
        Ok(found
            .into_iter()
            .map(|(path, (hash, targets))| (path, hash, targets))
            .collect())
    }

    /// Every alias a file's `aliases` property gives it, with the file's
    /// path, in path order and then in the order the property lists them.
    pub(crate) fn aliases(&self) -> Result<Vec<(String, String)>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT a.alias,f.relative_path FROM file_aliases a \
                 JOIN files f ON f.id=a.source_file_id ORDER BY f.relative_path,a.rowid",
            )
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| CoreError::index(error, "links_read"))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "links_read"))
    }

    /// The Markdown files other than `except` and those in the Chats
    /// folder whose body holds the words of one of `names`, one after
    /// another, and whether that's all of them. Files without a link whose
    /// file name is one of `linked`, as [`workspace_format::links::link_name`] gives
    /// it, come first, then the rest, each part in path order, at most
    /// `limit` files in all. Search reads each name as plain text, so no
    /// character in it acts as query syntax. A file found here may still
    /// not mention the name as a whole word: callers read the file to be
    /// sure.
    pub(crate) fn mention_candidates(
        &self,
        names: &[String],
        except: &str,
        linked: &[String],
        limit: usize,
    ) -> Result<(Vec<String>, bool)> {
        let phrases: Vec<String> = names.iter().filter_map(|name| phrase(name)).collect();
        if phrases.is_empty() {
            return Ok((Vec::new(), true));
        }
        let query = format!("body : ({})", phrases.join(" OR "));
        // A list of strings always serializes.
        let linked = serde_json::to_string(linked).unwrap_or_else(|_| "[]".to_owned());
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT f.relative_path FROM object_fts fts JOIN files f ON f.id=fts.rowid \
                 WHERE object_fts MATCH ?1 AND f.relative_path<>?2 \
                 AND f.relative_path NOT LIKE 'Chats/%' \
                 ORDER BY EXISTS(SELECT 1 FROM file_links l WHERE l.source_file_id=f.id \
                 AND l.name IN (SELECT value FROM json_each(?3))),f.relative_path LIMIT ?4",
            )
            .map_err(|error| CoreError::index(error, "links_read"))?;
        // One more than the limit says whether the limit cut the list.
        let fetch = i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX);
        let rows = statement
            .query_map(params![query, except, linked, fetch], |row| row.get(0))
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let mut found = rows
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| CoreError::index(error, "links_read"))?;
        let complete = found.len() <= limit;
        found.truncate(limit);
        Ok((found, complete))
    }

    pub fn diagnostics(&self) -> Result<Vec<crate::Diagnostic>> {
        let mut values = Vec::new();
        let mut malformed = self
            .connection
            .prepare_cached(
                "SELECT relative_path,parse_error FROM files WHERE parse_error IS NOT NULL",
            )
            .map_err(|error| CoreError::index(error, "diagnostics"))?;
        for row in malformed
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| CoreError::index(error, "diagnostics"))?
        {
            let (path, message) = row.map_err(|error| CoreError::index(error, "diagnostics"))?;
            values.push(crate::Diagnostic {
                code: "parse_error".into(),
                message,
                relative_path: Some(path),
                object_id: None,
            });
        }
        let mut conflicts=self.connection.prepare_cached("SELECT stable_id,group_concat(f.relative_path, ', ') FROM objects o JOIN files f ON f.id=o.file_id WHERE o.identity_status='conflict' GROUP BY stable_id").map_err(|error|CoreError::index(error,"diagnostics"))?;
        for row in conflicts
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| CoreError::index(error, "diagnostics"))?
        {
            let (id, paths) = row.map_err(|error| CoreError::index(error, "diagnostics"))?;
            values.push(crate::Diagnostic {
                code: "identity_conflict".into(),
                message: format!("Multiple files use this stable ID: {paths}"),
                relative_path: None,
                object_id: Some(id),
            });
        }
        // The default Orb has no file, and every plain chat's run names it,
        // so a link to it is never broken.
        let mut broken=self.connection.prepare_cached("SELECT o.stable_id,f.relative_path,l.target_stable_id FROM object_links l JOIN objects o ON o.file_id=l.source_file_id JOIN files f ON f.id=l.source_file_id LEFT JOIN objects target ON target.stable_id=l.target_stable_id WHERE target.stable_id IS NULL AND l.target_stable_id<>?1").map_err(|error|CoreError::index(error,"diagnostics"))?;
        for row in broken
            .query_map([workspace_format::orb::DEFAULT_ORB_ID], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| CoreError::index(error, "diagnostics"))?
        {
            let (id, path, target) = row.map_err(|error| CoreError::index(error, "diagnostics"))?;
            values.push(crate::Diagnostic {
                code: "broken_reference".into(),
                message: format!("Referenced object does not exist: {target}"),
                relative_path: Some(path),
                object_id: Some(id),
            });
        }
        Ok(values)
    }
}

/// A search's folder as the index writes paths: its parts joined by `/`,
/// without a trailing slash. An absolute folder, or one with `.` or `..`
/// parts, is refused.
fn search_folder(folder: &str) -> Result<String> {
    let path = crate::path::validate_relative(folder, "search_query")?;
    Ok(path
        .components()
        .filter_map(|part| part.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/"))
}

/// The tags a note's `tags` property holds: each string in a list, or a
/// single string. Other values, such as numbers, nested lists and empty
/// strings, hold no tag.
fn tags(value: Option<&serde_json::Value>) -> std::collections::BTreeSet<String> {
    let strings: Vec<&str> = match value {
        Some(serde_json::Value::String(tag)) => vec![tag],
        Some(serde_json::Value::Array(items)) => {
            items.iter().filter_map(serde_json::Value::as_str).collect()
        }
        _ => Vec::new(),
    };
    strings.into_iter().filter_map(tag_key).collect()
}

/// A tag as the index compares it: trimmed, without a leading `#`, and in
/// lowercase, as Obsidian reads tags. `None` for an empty tag.
fn tag_key(tag: &str) -> Option<String> {
    let tag = tag.trim();
    let tag = tag.strip_prefix('#').unwrap_or(tag).trim();
    (!tag.is_empty()).then(|| tag.to_lowercase())
}

/// The text a hit shows: the body around the match, or the heading when
/// only the heading matches, since a heading is ordinary text. The index
/// marks matched words with STX and ETX, which this removes.
fn matching_text(body: String, heading: String) -> String {
    let text = if !body.contains(MATCH_START) && heading.contains(MATCH_START) {
        heading
    } else {
        body
    };
    around_match(&text)
}

/// Where FTS5 marks a match in a fragment it returns, and where it cut the
/// fragment out of the text.
const MATCH_START: char = '\u{2}';
const MATCH_END: char = '\u{3}';
const FTS_CUT: &str = " \u{2026} ";

/// How many tokens of text around a match the index hands back, more than
/// [`AROUND_MATCH`] keeps so it has words on both sides to choose from.
const FRAGMENT_TOKENS: u32 = 40;

/// How many words a hit's matching text keeps, the match among them.
const AROUND_MATCH: usize = 13;

/// The words around the first match in `fragment`, a fragment FTS5 cut
/// with its matches marked: the match's own line, from which a list
/// marker, a heading's hashes or a quote's mark is dropped, cut to
/// [`AROUND_MATCH`] words with the match as near their middle as the line
/// allows. An ellipsis stands for text cut on either side. A fragment
/// without a match gives the start of its first line that holds text.
fn around_match(fragment: &str) -> String {
    let cut_before = fragment.starts_with(FTS_CUT);
    let cut_after = fragment.ends_with(FTS_CUT);
    let fragment = fragment.strip_prefix(FTS_CUT).unwrap_or(fragment);
    let fragment = fragment.strip_suffix(FTS_CUT).unwrap_or(fragment);
    let at = fragment
        .find(MATCH_START)
        .unwrap_or_else(|| fragment.len() - fragment.trim_start().len());
    let start = fragment[..at].rfind('\n').map_or(0, |newline| newline + 1);
    let end = fragment[at..]
        .find('\n')
        .map_or(fragment.len(), |newline| at + newline);
    let opens_inside = start == 0 && cut_before;
    let mut line = &fragment[start..end];
    if !opens_inside {
        line = without_block_marker(line);
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let found = words
        .iter()
        .position(|word| word.contains(MATCH_START))
        .unwrap_or(0);
    let first = found
        .saturating_sub(AROUND_MATCH / 2)
        .min(words.len().saturating_sub(AROUND_MATCH));
    let last = (first + AROUND_MATCH).min(words.len());
    let mut text = words[first..last].join(" ");
    if first > 0 || (opens_inside && !text.is_empty()) {
        text.insert(0, '\u{2026}');
    }
    if last < words.len() || (end == fragment.len() && cut_after && !text.is_empty()) {
        text.push('\u{2026}');
    }
    text.replace([MATCH_START, MATCH_END], "")
}

/// `line` without the Markdown that opens it: a heading's hashes, a
/// quote's marks, a list's bullet or number, and a task's checkbox.
fn without_block_marker(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        let before = rest;
        rest = rest.trim_start_matches(['#', '>']).trim_start();
        for bullet in ["- ", "* ", "+ ", "[ ] ", "[x] ", "[X] "] {
            rest = rest.strip_prefix(bullet).unwrap_or(rest).trim_start();
        }
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0
            && let Some(after) = rest[digits..]
                .strip_prefix(". ")
                .or_else(|| rest[digits..].strip_prefix(") "))
        {
            rest = after.trim_start();
        }
        if rest == before {
            return rest;
        }
    }
}

/// A search typed by a person, turned into full-text expressions that
/// treat every character as text. Each word becomes a quoted phrase that
/// matches as a prefix, so quotes, asterisks, parentheses, colons, carets
/// and the words AND, OR, NOT and NEAR never act as query syntax.
struct PlainTextQuery {
    /// Every word, anywhere in the file.
    all_words: String,
    /// Any word, in the file name, which is the note's title.
    any_word_in_file_name: String,
}

impl PlainTextQuery {
    fn new(text: &str) -> Option<Self> {
        let words: Vec<String> = text
            // A NUL or another control character would end or break the
            // expression, so it separates words like a space.
            .split(|character: char| character.is_whitespace() || character.is_control())
            // A word without a letter or digit holds no token, and an
            // empty phrase would match nothing at all.
            .filter(|word| word.chars().any(char::is_alphanumeric))
            .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
            .collect();
        if words.is_empty() {
            return None;
        }
        Some(Self {
            all_words: words.join(" AND "),
            any_word_in_file_name: format!("filename : ({})", words.join(" OR ")),
        })
    }
}

/// `text` as one full-text phrase that matches its words one after
/// another, every character read as text, or `None` when it holds no
/// letter or digit to match.
fn phrase(text: &str) -> Option<String> {
    let words: Vec<&str> = text
        // A NUL or another control character would end or break the
        // expression, so it separates words like a space.
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    words
        .iter()
        .any(|word| word.chars().any(char::is_alphanumeric))
        .then(|| format!("\"{}\"", words.join(" ").replace('"', "\"\"")))
}

/// The targets of the `[[…]]` links a parsed file holds, in its body and
/// in its properties, each once.
fn file_link_targets(parsed: &ParsedMarkdown) -> std::collections::BTreeSet<String> {
    use workspace_format::links::{body_links, property_links};
    let (body, properties) = match parsed {
        ParsedMarkdown::Managed(object) => (object.body.as_str(), Some(&object.properties)),
        ParsedMarkdown::Unmanaged {
            body, frontmatter, ..
        } => (body.as_str(), frontmatter.as_ref()),
        ParsedMarkdown::Malformed { body, .. } => (body.as_str(), None),
    };
    let mut targets: std::collections::BTreeSet<String> = body_links(body)
        .into_iter()
        .map(|link| body[link.target].to_owned())
        .collect();
    for value in properties
        .into_iter()
        .flat_map(|properties| properties.values())
    {
        targets.extend(property_links(value).into_iter().map(str::to_owned));
    }
    targets
}

fn upsert_other_file_tx(
    tx: &rusqlite::Transaction<'_>,
    relative_path: &str,
    stamp: FileStamp,
) -> Result<()> {
    tx.prepare_cached(
        "INSERT INTO files(relative_path,kind,size,mtime_ns,hash,parse_status,parse_error,indexed_at,ctime_ns,inode) \
         VALUES(?1,'file',?2,?3,'','binary',NULL,?4,?5,?6) \
         ON CONFLICT(relative_path) DO UPDATE SET \
         kind='file',size=excluded.size,mtime_ns=excluded.mtime_ns,hash='',\
         parse_status='binary',parse_error=NULL,indexed_at=excluded.indexed_at,\
         ctime_ns=excluded.ctime_ns,inode=excluded.inode",
    )
    .and_then(|mut statement| statement.execute(params![relative_path, stamp.size, stamp.modified, crate::now_rfc3339(), stamp.changed, stamp.inode]))
    .map_err(|error| CoreError::index(error, "index_upsert"))?;
    Ok(())
}

fn upsert_markdown_tx(
    tx: &rusqlite::Transaction<'_>,
    relative_path: &str,
    bytes: &[u8],
    stamp: FileStamp,
    parsed: &ParsedMarkdown,
    affected: &mut std::collections::BTreeSet<String>,
) -> Result<()> {
    // Never a note or an object, whatever it holds.
    if workspace_format::chat_files::chat_of_file(relative_path).is_some() {
        let size = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        return upsert_other_file_tx(tx, relative_path, FileStamp { size, ..stamp });
    }
    let run = |sql: &str, values: &[&dyn rusqlite::ToSql]| {
        tx.prepare_cached(sql)
            .and_then(|mut statement| statement.execute(values))
            .map_err(|error| CoreError::index(error, "index_upsert"))
    };
    let (status, parse_error) = match parsed {
        ParsedMarkdown::Managed(_) => ("managed", None),
        ParsedMarkdown::Unmanaged { .. } => ("unmanaged", None),
        ParsedMarkdown::Malformed { error, .. } => ("malformed", Some(error.as_str())),
    };
    run(
        "INSERT INTO files(relative_path,kind,size,mtime_ns,hash,parse_status,parse_error,indexed_at,ctime_ns,inode) VALUES(?1,'markdown',?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(relative_path) DO UPDATE SET size=excluded.size,mtime_ns=excluded.mtime_ns,hash=excluded.hash,parse_status=excluded.parse_status,parse_error=excluded.parse_error,indexed_at=excluded.indexed_at,ctime_ns=excluded.ctime_ns,inode=excluded.inode",
        params![
            relative_path,
            bytes.len() as i64,
            stamp.modified,
            revision(bytes),
            status,
            parse_error,
            crate::now_rfc3339(),
            stamp.changed,
            stamp.inode
        ],
    )?;
    let (file_id, previous_id): (i64, Option<String>) = tx
        .prepare_cached(
            "SELECT f.id,o.stable_id FROM files f LEFT JOIN objects o ON o.file_id=f.id \
             WHERE f.relative_path=?1",
        )
        .and_then(|mut statement| {
            statement.query_row([relative_path], |row| Ok((row.get(0)?, row.get(1)?)))
        })
        .map_err(|error| CoreError::index(error, "index_upsert"))?;
    affected.extend(previous_id);
    run("DELETE FROM object_fts WHERE rowid=?1", params![file_id])?;
    run(
        "DELETE FROM object_links WHERE source_file_id=?1",
        params![file_id],
    )?;
    run(
        "DELETE FROM object_properties WHERE file_id=?1",
        params![file_id],
    )?;
    run("DELETE FROM objects WHERE file_id=?1", params![file_id])?;
    run("DELETE FROM object_tags WHERE file_id=?1", params![file_id])?;
    run(
        "DELETE FROM file_links WHERE source_file_id=?1",
        params![file_id],
    )?;
    for target in file_link_targets(parsed) {
        let name = workspace_format::links::link_name(&target);
        run(
            "INSERT INTO file_links(source_file_id,target,name) VALUES(?1,?2,?3)",
            params![file_id, target, name],
        )?;
    }
    run(
        "DELETE FROM file_aliases WHERE source_file_id=?1",
        params![file_id],
    )?;
    let properties = match parsed {
        ParsedMarkdown::Managed(object) => Some(&object.properties),
        ParsedMarkdown::Unmanaged { frontmatter, .. } => frontmatter.as_ref(),
        ParsedMarkdown::Malformed { .. } => None,
    };
    for alias in properties
        .map(workspace_format::links::aliases)
        .unwrap_or_default()
    {
        run(
            "INSERT INTO file_aliases(source_file_id,alias,alias_lower) VALUES(?1,?2,?3)",
            params![file_id, alias, alias.to_lowercase()],
        )?;
    }
    let tags = match properties {
        Some(properties) => tags(properties.get("tags")),
        None => Default::default(),
    };
    for tag in tags {
        run(
            "INSERT INTO object_tags(file_id,tag) VALUES(?1,?2)",
            params![file_id, tag],
        )?;
    }
    match parsed {
        ParsedMarkdown::Managed(object) => {
            affected.insert(object.id.clone());
            let frontmatter =
                serde_json::to_string(&object.properties).unwrap_or_else(|_| "{}".into());
            run(
                "INSERT INTO objects(file_id,stable_id,object_type,title,body,frontmatter_json,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    file_id,
                    object.id,
                    object.object_type,
                    object.title,
                    object.body,
                    frontmatter,
                    object.created,
                    object.updated
                ],
            )?;
            for (key, value) in &object.properties {
                let (value_type, value_text) = scalar(value);
                run(
                    "INSERT INTO object_properties(file_id,property_name,value_text,value_type) VALUES(?1,?2,?3,?4)",
                    params![file_id, key, value_text, value_type],
                )?;
                // A property that holds a stable ID links to that object,
                // whatever the property's name and the object's type. A
                // chat message's chat_id is the chat relation that chat
                // reads look up.
                if let Some(target) = value.as_str()
                    && let Some(relation) = match key.as_str() {
                        "chat_id" => Some("chat"),
                        key if is_stable_id(target) => Some(key),
                        _ => None,
                    }
                {
                    run(
                        "INSERT OR IGNORE INTO object_links(source_file_id,relation,target_stable_id) VALUES(?1,?2,?3)",
                        params![file_id, relation, target],
                    )?;
                }
            }
            let metadata = object
                .properties
                .values()
                .map(value_text)
                .collect::<Vec<_>>()
                .join(" ");
            run(
                "INSERT INTO object_fts(rowid,stable_id,relative_path,filename,title,body,metadata) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    file_id,
                    object.id,
                    searchable_path(relative_path),
                    filename(relative_path),
                    object.title,
                    object.body,
                    metadata
                ],
            )?;
        }
        ParsedMarkdown::Unmanaged {
            title,
            body,
            frontmatter,
        } => {
            // Frontmatter without an ID, as Obsidian writes it, is
            // searchable like a managed object's properties.
            let metadata = frontmatter
                .iter()
                .flat_map(|properties| properties.values())
                .map(value_text)
                .collect::<Vec<_>>()
                .join(" ");
            run(
                "INSERT INTO object_fts(rowid,stable_id,relative_path,filename,title,body,metadata) VALUES(?1,'',?2,?3,?4,?5,?6)",
                params![
                    file_id,
                    searchable_path(relative_path),
                    filename(relative_path),
                    title,
                    body,
                    metadata
                ],
            )?;
        }
        ParsedMarkdown::Malformed { title, body, .. } => {
            run(
                "INSERT INTO object_fts(rowid,stable_id,relative_path,filename,title,body,metadata) VALUES(?1,'',?2,?3,?4,?5,'')",
                params![
                    file_id,
                    searchable_path(relative_path),
                    filename(relative_path),
                    title,
                    body
                ],
            )?;
        }
    }
    Ok(())
}

/// The file's name as search reads it: its title, without `.md`.
fn filename(path: &str) -> &str {
    let name = Path::new(path)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(path);
    searchable_path(name)
}

/// A path as search reads it: without the `.md` every note shares, so
/// typing "md" doesn't find every note.
fn searchable_path(path: &str) -> &str {
    let cut = path.len().saturating_sub(3);
    match path.get(cut..) {
        Some(extension) if cut > 0 && extension.eq_ignore_ascii_case(".md") => &path[..cut],
        _ => path,
    }
}

fn stored_parse_status(value: &str) -> rusqlite::Result<ParseStatus> {
    match value {
        "managed" => Ok(ParseStatus::Managed),
        "unmanaged" => Ok(ParseStatus::Unmanaged),
        "malformed" => Ok(ParseStatus::Malformed),
        "binary" => Ok(ParseStatus::Binary),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
fn value_text(value: &serde_json::Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}
/// The name, value type and value text a property filter compares, or
/// three `NULL`s without a filter.
fn property_match(
    filter: Option<&PropertyValue>,
) -> (Option<&str>, Option<&'static str>, Option<String>) {
    match filter {
        Some(filter) => {
            let (kind, text) = scalar(&filter.value);
            (Some(filter.name.as_str()), Some(kind), Some(text))
        }
        None => (None, None, None),
    }
}

/// Whether `value` is the stable ID of an object of the type its prefix
/// names.
fn is_stable_id(value: &str) -> bool {
    value
        .split_once('_')
        .is_some_and(|(object_type, _)| workspace_format::valid_object_id(value, object_type))
}

fn scalar(value: &serde_json::Value) -> (&'static str, String) {
    let kind = match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    };
    (kind, value_text(value))
}
/// Recompute duplicate-ID status for the stable IDs a transaction touched.
/// Other rows cannot change status because their ID groups did not change.
fn update_identity_status(
    connection: &Connection,
    affected: &std::collections::BTreeSet<String>,
) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(
        "UPDATE objects SET identity_status=CASE WHEN (SELECT COUNT(*) FROM objects b WHERE b.stable_id=?1)>1 THEN 'conflict' ELSE 'unique' END WHERE stable_id=?1",
    )?;
    for id in affected {
        statement.execute([id])?;
    }
    Ok(())
}
fn row_to_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<ObjectSummary> {
    let json: String = row.get(7)?;
    let properties: std::collections::BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&json).unwrap_or_default();
    Ok(ObjectSummary {
        id: row.get(0)?,
        object_type: row.get(1)?,
        title: row.get(2)?,
        relative_path: row.get(3)?,
        revision: row.get(4)?,
        created: row.get(5)?,
        updated: row.get(6)?,
        properties,
    })
}

fn row_to_object(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkspaceObject> {
    let json: String = row.get(8)?;
    let properties: HashMap<String, serde_json::Value> =
        serde_json::from_str(&json).unwrap_or_default();
    Ok(WorkspaceObject {
        id: row.get(0)?,
        object_type: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        relative_path: row.get(4)?,
        revision: row.get(5)?,
        created: row.get(6)?,
        updated: row.get(7)?,
        properties: properties.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stamp of a file modified at `modified`.
    fn at(modified: i64) -> FileStamp {
        FileStamp {
            modified,
            ..FileStamp::default()
        }
    }
    use crate::chat::serialize_chat_message;
    use crate::{
        ChatMessage, ChatMessageKind, ChatMessageStatus, new_object_id, now_rfc3339,
        parse_markdown, serialize_object,
    };
    use std::collections::BTreeMap;

    /// `text` with `word` marked as FTS5 marks a match.
    fn marked(text: &str, word: &str) -> String {
        text.replace(word, &format!("{MATCH_START}{word}{MATCH_END}"))
    }

    #[test]
    fn matching_text_is_the_matchs_line_with_the_match_in_the_middle() {
        // The match sits on the line after the one the fragment opens on.
        let fragment = format!(
            "{FTS_CUT}second on a phone over 4G\n{}{FTS_CUT}",
            marked("- Move the journal off the old CMS", "journal")
        );
        assert_eq!(
            around_match(&fragment),
            "Move the journal off the old CMS\u{2026}"
        );

        // A long line keeps as many words on each side of the match.
        let line = "one two three four five six seven eight nine ten eleven twelve \
                    thirteen fourteen fifteen sixteen seventeen eighteen";
        assert_eq!(
            around_match(&marked(line, "ten")),
            "\u{2026}four five six seven eight nine ten eleven twelve thirteen fourteen \
             fifteen sixteen\u{2026}"
        );
        // Near the line's start, the words after it fill the rest.
        assert_eq!(
            around_match(&marked(line, "two")),
            "one two three four five six seven eight nine ten eleven twelve thirteen\u{2026}"
        );

        // A heading, a quote, a numbered item and a task lose their marks.
        for (line, shown) in [
            ("## Open journal", "Open journal"),
            ("> journal entry", "journal entry"),
            ("12. Read the journal", "Read the journal"),
            ("- [x] Archive the journal", "Archive the journal"),
        ] {
            assert_eq!(around_match(&marked(line, "journal")), shown, "{line}");
        }
        // A line FTS5 cut into keeps what it starts with.
        assert_eq!(
            around_match(&format!("{FTS_CUT}- {} ends", marked("journal", "journal"))),
            "\u{2026}- journal ends"
        );

        // Without a match, the first line that holds text.
        assert_eq!(
            around_match(&format!("\n\n# Plan\nThe rest{FTS_CUT}")),
            "Plan"
        );
        assert_eq!(around_match(""), "");
    }

    fn upsert(index: &mut IndexStore, path: &str, text: &str) {
        let bytes = text.as_bytes();
        index
            .upsert_markdown(path, bytes, at(1), &parse_markdown(path, bytes))
            .unwrap();
    }

    #[test]
    fn an_index_from_version_3_forgets_its_files_so_the_next_walk_reads_aliases() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("index.sqlite");
        let mut index = IndexStore::open(&path).unwrap();
        upsert(
            &mut index,
            "Garden.md",
            "---\naliases: [Plot]\n---\nBody.\n",
        );
        assert_eq!(
            index.aliases().unwrap(),
            [("Plot".to_owned(), "Garden.md".to_owned())]
        );
        // Version 3 had no aliases table and recorded no version 4 or 5.
        index
            .connection
            .execute_batch(
                "DROP TABLE file_aliases; DELETE FROM schema_migrations WHERE version>=4;",
            )
            .unwrap();
        drop(index);

        let mut index = IndexStore::open(&path).unwrap();
        assert_eq!(index.file_count().unwrap(), 0);
        assert!(index.aliases().unwrap().is_empty());
        upsert(
            &mut index,
            "Garden.md",
            "---\naliases: [Plot]\n---\nBody.\n",
        );
        assert_eq!(index.aliases().unwrap().len(), 1);
    }

    /// The plan SQLite picks for `sql`, one step per line.
    fn query_plan(index: &IndexStore, sql: &str) -> String {
        let mut statement = index
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let steps = statement
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        steps.join("\n")
    }

    #[test]
    fn chat_reads_and_recent_notes_use_an_index_instead_of_scanning() {
        let mut index = IndexStore::in_memory().unwrap();
        upsert(&mut index, "A.md", "# A\n");
        let chat = query_plan(
            &index,
            "SELECT f.relative_path FROM object_links l \
             JOIN files f ON f.id=l.source_file_id JOIN objects o ON o.file_id=f.id \
             WHERE l.relation='chat' AND l.target_stable_id='chat_x' \
             AND o.object_type='chat-message' AND o.identity_status='unique' \
             ORDER BY f.relative_path",
        );
        assert!(chat.contains("object_links_target"), "{chat}");
        let recent = query_plan(
            &index,
            "SELECT f.relative_path FROM files f LEFT JOIN objects o ON o.file_id=f.id \
             WHERE f.kind='markdown' AND (o.object_type IS NULL OR o.object_type='note') \
             ORDER BY f.mtime_ns DESC,f.relative_path LIMIT 10",
        );
        assert!(recent.contains("files_recent"), "{recent}");
        assert!(!recent.contains("TEMP B-TREE"), "{recent}");
        let summaries = query_plan(
            &index,
            "SELECT f.relative_path,f.mtime_ns,COALESCE(substr(fts.body,1,2048),'') \
             FROM files f LEFT JOIN objects o ON o.file_id=f.id \
             LEFT JOIN object_fts fts ON fts.rowid=f.id \
             WHERE f.kind='markdown' AND (o.object_type IS NULL OR o.object_type='note') \
             ORDER BY f.mtime_ns DESC,f.relative_path LIMIT 60",
        );
        assert!(summaries.contains("files_recent"), "{summaries}");
        assert!(!summaries.contains("TEMP B-TREE"), "{summaries}");
        let all_files = query_plan(
            &index,
            "SELECT f.relative_path,f.kind,f.mtime_ns,COALESCE(substr(fts.body,1,2048),'') \
             FROM files f LEFT JOIN objects o ON o.file_id=f.id \
             LEFT JOIN object_fts fts ON fts.rowid=f.id \
             WHERE o.object_type IS NULL OR o.object_type='note' \
             ORDER BY f.mtime_ns DESC,f.relative_path LIMIT 60",
        );
        assert!(all_files.contains("files_recent_all"), "{all_files}");
        assert!(!all_files.contains("TEMP B-TREE"), "{all_files}");
    }

    #[test]
    fn an_older_index_drops_the_tables_nothing_reads() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("index.sqlite");
        let mut index = IndexStore::open(&path).unwrap();
        upsert(&mut index, "Kept.md", "# Kept\n");
        index
            .connection
            .execute_batch(
                "CREATE TABLE plugin_state(plugin_id TEXT NOT NULL, key TEXT NOT NULL, \
                 value_json TEXT NOT NULL, PRIMARY KEY(plugin_id,key)); \
                 INSERT INTO plugin_state VALUES('tasks','view','\"board\"'); \
                 CREATE TABLE reconciliation_runs(id INTEGER PRIMARY KEY, started_at TEXT NOT NULL);",
            )
            .unwrap();
        drop(index);

        let index = IndexStore::open(&path).unwrap();
        let left: i64 = index
            .connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master \
                 WHERE name IN ('plugin_state','reconciliation_runs')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
        assert_eq!(index.file_count().unwrap(), 1);
    }

    #[test]
    fn aliases_follow_each_upsert_and_malformed_frontmatter_has_none() {
        let mut index = IndexStore::in_memory().unwrap();
        upsert(&mut index, "A.md", "---\naliases: [One, one, Two]\n---\n");
        upsert(&mut index, "B.md", "---\naliases: [Three\n---\n");
        upsert(&mut index, "A.md", "---\naliases: Four\n---\n");
        assert_eq!(
            index.aliases().unwrap(),
            [("Four".to_owned(), "A.md".to_owned())]
        );
        index.clear().unwrap();
        assert!(index.aliases().unwrap().is_empty());
    }

    #[test]
    fn mention_candidates_read_names_as_plain_text() {
        let mut index = IndexStore::in_memory().unwrap();
        upsert(&mut index, "A.md", "Near goals or not draft.\n");
        upsert(&mut index, "B.md", "---\ntitle: goals\n---\nGarden.\n");
        upsert(&mut index, "C.md", "Nothing.\n");
        for name in [
            "NEAR(goals) OR NOT -draft^",
            "\"goals\" *",
            "body : Garden",
            "a\0b",
            "***",
            "",
        ] {
            index
                .mention_candidates(&[name.to_owned()], "", &[], 10)
                .unwrap();
        }
        let found = |names: &[&str], except: &str| {
            let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            let (found, complete) = index.mention_candidates(&names, except, &[], 10).unwrap();
            assert!(complete);
            found
        };
        assert_eq!(found(&["near(goals) or not -draft^"], ""), ["A.md"]);
        assert_eq!(found(&["garden", "goals"], ""), ["A.md", "B.md"]);
        assert_eq!(found(&["garden", "goals"], "B.md"), ["A.md"]);
        // Only the body counts, not the frontmatter.
        assert_eq!(found(&["title goals"], ""), Vec::<String>::new());
        assert!(found(&["***"], "").is_empty());
    }

    #[test]
    fn mention_candidates_put_files_that_link_the_name_last_and_say_when_they_stop() {
        let mut index = IndexStore::in_memory().unwrap();
        upsert(&mut index, "A.md", "Garden and [[Garden]].\n");
        upsert(&mut index, "B.md", "Garden and [[Plan]].\n");
        upsert(&mut index, "C.md", "Garden.\n");
        let names = ["Garden".to_owned()];
        let linked = ["garden.md".to_owned()];
        let paths = |limit: usize| {
            index
                .mention_candidates(&names, "", &linked, limit)
                .unwrap()
        };
        assert_eq!(
            paths(3),
            (vec!["B.md".into(), "C.md".into(), "A.md".into()], true)
        );
        assert_eq!(paths(2), (vec!["B.md".into(), "C.md".into()], false));
    }

    #[test]
    fn fts_and_rebuildable_index_work() {
        let mut index = IndexStore::in_memory().unwrap();
        let now = now_rfc3339();
        let object = WorkspaceObject {
            id: new_object_id("note"),
            object_type: "note".into(),
            title: "Delta Search".into(),
            body: "rareword body".into(),
            relative_path: "notes/delta.md".into(),
            revision: String::new(),
            created: Some(now.clone()),
            updated: Some(now),
            properties: BTreeMap::new(),
        };
        let bytes = serialize_object(&object).unwrap();
        let parsed = parse_markdown(&object.relative_path, &bytes);
        index
            .upsert_markdown(&object.relative_path, &bytes, at(0), &parsed)
            .unwrap();
        let found = index
            .search(&SearchInput {
                query: "rareword".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].object_id.as_deref(), Some(object.id.as_str()));
        index.clear().unwrap();
        assert!(index.query_objects(None).unwrap().is_empty());
    }

    #[test]
    fn upsert_removes_properties_that_disappeared_from_a_file() {
        let mut index = IndexStore::in_memory().unwrap();
        let now = now_rfc3339();
        let mut object = WorkspaceObject {
            id: new_object_id("task"),
            object_type: "task".into(),
            title: "Task".into(),
            body: String::new(),
            relative_path: "task.md".into(),
            revision: String::new(),
            created: Some(now.clone()),
            updated: Some(now),
            properties: BTreeMap::from([("due".into(), serde_json::json!("2026-09-04"))]),
        };
        let bytes = serialize_object(&object).unwrap();
        index
            .upsert_markdown("task.md", &bytes, at(1), &parse_markdown("task.md", &bytes))
            .unwrap();
        let dated = ObjectFilter {
            property: Some(PropertyValue {
                name: "due".into(),
                value: serde_json::json!("2026-09-04"),
            }),
            ..ObjectFilter::default()
        };
        assert_eq!(index.query_objects_filtered(&dated).unwrap().len(), 1);
        object.properties.clear();
        let bytes = serialize_object(&object).unwrap();
        index
            .upsert_markdown("task.md", &bytes, at(2), &parse_markdown("task.md", &bytes))
            .unwrap();
        assert!(index.query_objects_filtered(&dated).unwrap().is_empty());
    }

    #[test]
    fn chat_messages_create_rebuildable_chat_relations() {
        let mut index = IndexStore::in_memory().unwrap();
        let now = now_rfc3339();
        let chat_id = new_object_id("chat");
        let message = ChatMessage {
            id: new_object_id("chat-message"),
            chat_id: chat_id.clone(),
            run_id: "run_example".into(),
            kind: ChatMessageKind::User,
            status: ChatMessageStatus::Completed,
            content_type: "text/markdown".into(),
            content: "result".into(),
            relative_path: "chats/example--abc123/messages/2026-09-02/chat-message.md".into(),
            revision: String::new(),
            created: now.clone(),
            updated: now,
            provider_id: None,
            model_id: None,
            tool_call_id: None,
            tool_name: None,
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: BTreeMap::new(),
        };
        let bytes = serialize_chat_message(&message).unwrap();
        index
            .upsert_markdown(
                &message.relative_path,
                &bytes,
                at(1),
                &parse_markdown(&message.relative_path, &bytes),
            )
            .unwrap();

        let count: i64 = index
            .connection
            .query_row(
                "SELECT COUNT(*) FROM object_links WHERE relation='chat' AND target_stable_id=?1",
                [&chat_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    fn put(index: &mut IndexStore, object: &WorkspaceObject) {
        let bytes = serialize_object(object).unwrap();
        index
            .upsert_markdown(
                &object.relative_path,
                &bytes,
                at(1),
                &parse_markdown(&object.relative_path, &bytes),
            )
            .unwrap();
    }

    fn task(path: &str, updated: &str, properties: serde_json::Value) -> WorkspaceObject {
        WorkspaceObject {
            id: new_object_id("task"),
            object_type: "task".into(),
            title: path.into(),
            body: "a long body that summaries leave out".into(),
            relative_path: path.into(),
            revision: String::new(),
            created: Some(updated.into()),
            updated: Some(updated.into()),
            properties: serde_json::from_value(properties).unwrap(),
        }
    }

    #[test]
    fn summaries_filter_order_and_limit_in_sql() {
        let mut index = IndexStore::in_memory().unwrap();
        for object in [
            task(
                "late.md",
                "2026-09-01T00:00:00Z",
                serde_json::json!({"status": "todo", "due": "2026-09-30"}),
            ),
            task(
                "soon.md",
                "2026-09-02T00:00:00Z",
                serde_json::json!({"status": "todo", "due": "2026-09-28T09:00:00-04:00"}),
            ),
            task(
                "done.md",
                "2026-09-03T00:00:00Z",
                serde_json::json!({"status": "done", "due": "2026-09-20"}),
            ),
            task(
                "undated.md",
                "2026-09-04T00:00:00Z",
                serde_json::json!({"status": "todo"}),
            ),
        ] {
            put(&mut index, &object);
        }
        let due = index
            .query_object_summaries(&ObjectSummaryQuery {
                object_type: Some("task".into()),
                property_not: Some(PropertyValue {
                    name: "status".into(),
                    value: serde_json::json!("done"),
                }),
                date_on_or_before: Some(PropertyValue {
                    name: "due".into(),
                    value: serde_json::json!("2026-09-29"),
                }),
                order_by: Some("due".into()),
                limit: Some(10),
            })
            .unwrap();
        assert_eq!(
            due.iter()
                .map(|value| value.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["soon.md"]
        );
        let recent = index
            .query_object_summaries(&ObjectSummaryQuery {
                object_type: Some("task".into()),
                limit: Some(2),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            recent
                .iter()
                .map(|value| value.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["undated.md", "done.md"]
        );
        let json = serde_json::to_value(&recent[0]).unwrap();
        assert!(json.get("body").is_none());
        assert_eq!(json["type"], "task");
        let by_due = index
            .query_object_summaries(&ObjectSummaryQuery {
                order_by: Some("due".into()),
                ..Default::default()
            })
            .unwrap();
        // Without a due date first, then by the due date's text.
        assert_eq!(
            by_due
                .iter()
                .map(|value| value.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["undated.md", "done.md", "soon.md", "late.md"]
        );
        let every_task = index.object_summaries_of_type("task").unwrap();
        assert_eq!(
            every_task
                .iter()
                .map(|value| value.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["done.md", "late.md", "soon.md", "undated.md"]
        );
        assert!(index.object_summaries_of_type("note").unwrap().is_empty());
    }

    #[test]
    fn filtered_queries_match_exact_property_values() {
        let mut index = IndexStore::in_memory().unwrap();
        let project = new_object_id("project");
        put(
            &mut index,
            &task(
                "work/a.md",
                "2026-09-01T00:00:00Z",
                serde_json::json!({"status": "todo", "project": project}),
            ),
        );
        put(
            &mut index,
            &task(
                "home/b.md",
                "2026-09-02T00:00:00Z",
                serde_json::json!({"status": "done"}),
            ),
        );
        put(
            &mut index,
            &task(
                "home/c.md",
                "2026-09-03T00:00:00Z",
                serde_json::json!({"estimate": 3, "flagged": true, "status": null}),
            ),
        );
        let having = |name: &str, value: serde_json::Value| {
            index
                .query_objects_filtered(&ObjectFilter {
                    property: Some(PropertyValue {
                        name: name.into(),
                        value,
                    }),
                    ..Default::default()
                })
                .unwrap()
                .into_iter()
                .map(|object| object.relative_path)
                .collect::<Vec<_>>()
        };
        let by_project = index
            .query_objects_filtered(&ObjectFilter {
                object_type: Some("task".into()),
                property: Some(PropertyValue {
                    name: "project".into(),
                    value: serde_json::json!(project),
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_project.len(), 1);
        assert_eq!(by_project[0].relative_path, "work/a.md");
        let by_prefix = index
            .query_objects_filtered(&ObjectFilter {
                path_prefix: Some("home/".into()),
                property: Some(PropertyValue {
                    name: "status".into(),
                    value: serde_json::json!("done"),
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_prefix.len(), 1);
        assert!(having("priority", serde_json::json!("high")).is_empty());
        // A number, a boolean and null match only as themselves.
        assert_eq!(having("estimate", serde_json::json!(3)), ["home/c.md"]);
        assert!(having("estimate", serde_json::json!("3")).is_empty());
        assert_eq!(having("flagged", serde_json::json!(true)), ["home/c.md"]);
        assert!(having("flagged", serde_json::json!("true")).is_empty());
        assert_eq!(having("status", serde_json::Value::Null), ["home/c.md"]);
    }

    #[test]
    fn a_property_holding_a_stable_id_links_to_that_object() {
        let mut index = IndexStore::in_memory().unwrap();
        let gone = new_object_id("recipe");
        put(
            &mut index,
            &task(
                "a.md",
                "2026-09-01T00:00:00Z",
                serde_json::json!({"inspired_by": gone, "label": "recipe_not-an-id"}),
            ),
        );
        let broken = index
            .diagnostics()
            .unwrap()
            .into_iter()
            .filter(|diagnostic| diagnostic.code == "broken_reference")
            .map(|diagnostic| diagnostic.relative_path)
            .collect::<Vec<_>>();
        assert_eq!(broken, [Some("a.md".to_owned())]);
    }

    #[test]
    fn a_link_to_the_default_orb_is_never_broken() {
        let mut index = IndexStore::in_memory().unwrap();
        let missing = new_object_id("orb");
        put(
            &mut index,
            &task(
                "plain.md",
                "2026-09-01T00:00:00Z",
                serde_json::json!({ "orb_id": workspace_format::orb::DEFAULT_ORB_ID }),
            ),
        );
        put(
            &mut index,
            &task(
                "gone.md",
                "2026-09-01T00:00:00Z",
                serde_json::json!({ "orb_id": missing }),
            ),
        );
        let broken = index
            .diagnostics()
            .unwrap()
            .into_iter()
            .filter(|diagnostic| diagnostic.code == "broken_reference")
            .map(|diagnostic| diagnostic.relative_path)
            .collect::<Vec<_>>();
        assert_eq!(broken, [Some("gone.md".to_owned())]);
    }

    #[test]
    fn duplicate_ids_conflict_and_recover_when_one_copy_goes_away() {
        let mut index = IndexStore::in_memory().unwrap();
        let original = task("a.md", "2026-09-01T00:00:00Z", serde_json::json!({}));
        let mut copy = original.clone();
        copy.relative_path = "b.md".into();
        let other = task("c.md", "2026-09-01T00:00:00Z", serde_json::json!({}));
        put(&mut index, &original);
        put(&mut index, &other);
        put(&mut index, &copy);
        assert!(index.get_object(&original.id).is_err());
        assert!(index.get_object(&other.id).unwrap().is_some());
        assert_eq!(index.query_objects(Some("task")).unwrap().len(), 1);
        index.remove_path("b.md").unwrap();
        assert!(index.get_object(&original.id).unwrap().is_some());
        assert_eq!(index.query_objects(Some("task")).unwrap().len(), 2);
    }

    #[test]
    fn chat_message_paths_follow_the_chat_relation() {
        let mut index = IndexStore::in_memory().unwrap();
        let now = now_rfc3339();
        let chat_id = new_object_id("chat");
        let other_chat = new_object_id("chat");
        for (chat, path) in [
            (&chat_id, "chats/a/messages/2026-09-02/one.md"),
            (&other_chat, "chats/b/messages/2026-09-02/two.md"),
            (&chat_id, "chats/a/messages/2026-09-03/three.md"),
        ] {
            let message = ChatMessage {
                id: new_object_id("chat-message"),
                chat_id: chat.clone(),
                run_id: "run_example".into(),
                kind: ChatMessageKind::User,
                status: ChatMessageStatus::Completed,
                content_type: "text/markdown".into(),
                content: "hello".into(),
                relative_path: path.into(),
                revision: String::new(),
                created: now.clone(),
                updated: now.clone(),
                provider_id: None,
                model_id: None,
                tool_call_id: None,
                tool_name: None,
                error_code: None,
                summarizes_through_message_id: None,
                epoch: None,
                properties: BTreeMap::new(),
            };
            let bytes = serialize_chat_message(&message).unwrap();
            index
                .upsert_markdown(path, &bytes, at(1), &parse_markdown(path, &bytes))
                .unwrap();
        }
        assert_eq!(
            index.chat_message_paths(&chat_id).unwrap(),
            vec![
                "chats/a/messages/2026-09-02/one.md".to_owned(),
                "chats/a/messages/2026-09-03/three.md".to_owned(),
            ]
        );
    }

    #[test]
    fn an_index_without_change_times_opens_and_keeps_its_rows() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("index.sqlite");
        let bytes = b"# Plan\n";
        IndexStore::open(&path)
            .unwrap()
            .upsert_markdown("Plan.md", bytes, at(7), &parse_markdown("Plan.md", bytes))
            .unwrap();
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "ALTER TABLE files DROP COLUMN ctime_ns; ALTER TABLE files DROP COLUMN inode;",
            )
            .unwrap();
        let index = IndexStore::open(&path).unwrap();
        let stamp = index.file_metadata().unwrap()["Plan.md"];
        assert_eq!((stamp.modified, stamp.changed, stamp.inode), (7, 0, 0));
    }
}
