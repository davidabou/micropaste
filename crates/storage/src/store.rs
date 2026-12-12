use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::Kind;

/// Run in order, once each: `user_version` counts those that ran. Append only, never edit or
/// reorder one.
const MIGRATIONS: [&str; 1] = ["
    CREATE TABLE clips (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        content TEXT NOT NULL UNIQUE,
        source_app TEXT,
        copied_at INTEGER NOT NULL,
        favorite INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX clips_by_copied_at ON clips (copied_at DESC);
"];

const DATA_FOLDER: &str = "Micropaste";
const DATABASE: &str = "micropaste.sqlite";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClipId(i64);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clip {
    pub id: ClipId,
    pub kind: Kind,
    pub content: String,
    pub source_app: Option<String>,
    /// Unix time, in milliseconds.
    pub copied_at: i64,
    pub favorite: bool,
}

impl Clip {
    fn read(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: ClipId(row.get("id")?),
            kind: Kind::read(&row.get::<_, String>("kind")?),
            content: row.get("content")?,
            source_app: row.get("source_app")?,
            copied_at: row.get("copied_at")?,
            favorite: row.get("favorite")?,
        })
    }
}

/// What recording a copy did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Recorded {
    pub clip: Clip,
    /// The same content as the latest clip: nothing new.
    pub duplicate: bool,
}

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Where the database lives: `%APPDATA%\Micropaste` on Windows.
    pub fn default_path() -> Option<PathBuf> {
        dirs::data_dir().map(|dir| dir.join(DATA_FOLDER).join(DATABASE))
    }

    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        }
        Self::setup(Connection::open(path)?)
    }

    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(connection: Connection) -> rusqlite::Result<Self> {
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let ran: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        for (i, migration) in MIGRATIONS.iter().enumerate().skip(ran as usize) {
            connection.execute_batch(migration)?;
            connection.pragma_update(None, "user_version", i as i64 + 1)?;
        }
        Ok(Self { connection })
    }

    /// Records a copy: a new clip on top, or the clip that already holds this content moved
    /// back on top.
    pub fn record(
        &self,
        content: &str,
        source_app: Option<&str>,
        at: i64,
    ) -> rusqlite::Result<Recorded> {
        let latest = self.recent(1)?.into_iter().next();
        let duplicate = latest.is_some_and(|clip| clip.content == content);
        self.connection.execute(
            "INSERT INTO clips (kind, content, source_app, copied_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (content) DO UPDATE SET
                 source_app = excluded.source_app,
                 copied_at = excluded.copied_at",
            params![Kind::of(content).as_str(), content, source_app, at],
        )?;
        let clip = self.connection.query_row(
            "SELECT * FROM clips WHERE content = ?1",
            [content],
            Clip::read,
        )?;
        Ok(Recorded { clip, duplicate })
    }

    /// The latest clips, newest first.
    pub fn recent(&self, limit: usize) -> rusqlite::Result<Vec<Clip>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT * FROM clips ORDER BY copied_at DESC, id DESC LIMIT ?1")?;
        statement.query_map([limit as i64], Clip::read)?.collect()
    }

    /// The latest clips whose text or source app contains `query`, ignoring ASCII case.
    pub fn search(&self, query: &str, limit: usize) -> rusqlite::Result<Vec<Clip>> {
        let pattern = format!("%{}%", escape_like(query));
        let mut statement = self.connection.prepare_cached(
            "SELECT * FROM clips
             WHERE content LIKE ?1 ESCAPE '\\' OR source_app LIKE ?1 ESCAPE '\\'
             ORDER BY copied_at DESC, id DESC LIMIT ?2",
        )?;
        statement
            .query_map(rusqlite::params![pattern, limit as i64], Clip::read)?
            .collect()
    }

    pub fn count(&self) -> rusqlite::Result<usize> {
        self.connection
            .query_row("SELECT COUNT(*) FROM clips", [], |row| row.get::<_, i64>(0))
            .map(|count| count as usize)
    }

    pub fn get(&self, id: ClipId) -> rusqlite::Result<Option<Clip>> {
        self.connection
            .query_row("SELECT * FROM clips WHERE id = ?1", [id.0], Clip::read)
            .optional()
    }

    /// Moves a clip back on top, as when it is pasted.
    pub fn touch(&self, id: ClipId, at: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE clips SET copied_at = ?2 WHERE id = ?1",
            params![id.0, at],
        )?;
        Ok(())
    }

    pub fn set_favorite(&self, id: ClipId, favorite: bool) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE clips SET favorite = ?2 WHERE id = ?1",
            params![id.0, favorite],
        )?;
        Ok(())
    }
}

/// Makes `%`, `_` and the escape itself match literally in a LIKE pattern.
fn escape_like(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_case_and_matches_the_source_app() {
        let store = Store::in_memory().unwrap();
        store.record("Hello World", Some("Notepad"), 1).unwrap();
        store.record("goodbye", Some("Edge"), 2).unwrap();
        store.record("100% sure", None, 3).unwrap();
        let found = |query| {
            store
                .search(query, 10)
                .unwrap()
                .into_iter()
                .map(|clip| clip.content)
                .collect::<Vec<_>>()
        };
        assert_eq!(found("hello"), ["Hello World"]);
        assert_eq!(found("edge"), ["goodbye"]);
        assert_eq!(found("0%"), ["100% sure"]);
        assert!(found("_").is_empty());
    }

    #[test]
    fn a_new_copy_goes_on_top() {
        let store = Store::in_memory().unwrap();
        store.record("first", Some("Notepad"), 1).unwrap();
        let recorded = store.record("https://zed.dev", None, 2).unwrap();
        assert!(!recorded.duplicate);
        assert_eq!(recorded.clip.kind, Kind::Link);
        let recent = store.recent(10).unwrap();
        assert_eq!(
            recent
                .iter()
                .map(|c| c.content.as_str())
                .collect::<Vec<_>>(),
            ["https://zed.dev", "first"]
        );
        assert_eq!(recent[1].source_app.as_deref(), Some("Notepad"));
    }

    #[test]
    fn copying_again_moves_the_clip_back_on_top() {
        let store = Store::in_memory().unwrap();
        let first = store.record("first", None, 1).unwrap().clip;
        store.record("second", None, 2).unwrap();
        let again = store.record("first", Some("Edge"), 3).unwrap();
        assert!(!again.duplicate);
        assert_eq!(again.clip.id, first.id);
        assert_eq!(store.count().unwrap(), 2);
        assert_eq!(store.recent(1).unwrap()[0].id, first.id);
    }

    #[test]
    fn copying_the_latest_clip_again_is_a_duplicate() {
        let store = Store::in_memory().unwrap();
        store.record("same", None, 1).unwrap();
        assert!(store.record("same", None, 2).unwrap().duplicate);
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn favorites_and_touches_are_kept() {
        let store = Store::in_memory().unwrap();
        let a = store.record("a", None, 1).unwrap().clip;
        store.record("b", None, 2).unwrap();
        store.set_favorite(a.id, true).unwrap();
        store.touch(a.id, 3).unwrap();
        let top = &store.recent(1).unwrap()[0];
        assert_eq!(top.id, a.id);
        assert!(top.favorite);
    }
}
