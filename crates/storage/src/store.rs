use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{Kind, Picture};

/// Run in order, once each: `user_version` counts those that ran. Append only, never edit or
/// reorder one.
const MIGRATIONS: [&str; 7] = [
    "
    CREATE TABLE clips (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        content TEXT NOT NULL UNIQUE,
        source_app TEXT,
        copied_at INTEGER NOT NULL,
        favorite INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX clips_by_copied_at ON clips (copied_at DESC);
",
    "
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    // An image clip's content is its key: copying the same pixels again finds it.
    "
    CREATE TABLE images (
        clip_id INTEGER PRIMARY KEY REFERENCES clips (id) ON DELETE CASCADE,
        png BLOB NOT NULL,
        thumbnail BLOB NOT NULL,
        width INTEGER NOT NULL,
        height INTEGER NOT NULL
    );
",
    // One icon per site, shared by its links. No PNG: the site has none.
    "
    CREATE TABLE favicons (
        host TEXT PRIMARY KEY,
        png BLOB,
        checked_at INTEGER NOT NULL
    );
",
    // The favorites become the first collection.
    "
    CREATE TABLE collections (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        created_at INTEGER NOT NULL
    );
    CREATE TABLE collection_clips (
        collection_id INTEGER NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
        clip_id INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
        added_at INTEGER NOT NULL,
        PRIMARY KEY (collection_id, clip_id)
    );
    CREATE INDEX collection_clips_by_clip ON collection_clips (clip_id);
    INSERT INTO collections (id, name, created_at) VALUES (1, 'Favorites', 0);
    INSERT INTO collection_clips (collection_id, clip_id, added_at)
        SELECT 1, id, copied_at FROM clips WHERE favorite = 1;
    ALTER TABLE clips DROP COLUMN favorite;
",
    // A clip taken out of the history stays in its collections.
    "
    ALTER TABLE clips ADD COLUMN in_history INTEGER NOT NULL DEFAULT 1;
",
    // A collection is in the order it is arranged in, highest rank on top: the last added
    // first until then.
    "
    ALTER TABLE collection_clips ADD COLUMN rank INTEGER NOT NULL DEFAULT 0;
    UPDATE collection_clips SET rank = added_at;
",
];

/// Clips with their image's thumbnail, if they hold one.
macro_rules! select_clips {
    ($($rest:literal)?) => {
        concat!(
            "SELECT clips.*, images.thumbnail, images.width, images.height,
                 EXISTS (
                     SELECT 1 FROM collection_clips AS favorites
                     WHERE favorites.clip_id = clips.id AND favorites.collection_id = 1
                 ) AS favorite
             FROM clips LEFT JOIN images ON images.clip_id = clips.id ",
            $($rest)?
        )
    };
}

const DATA_FOLDER: &str = "Micropaste";
const DATABASE: &str = "micropaste.sqlite";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClipId(i64);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CollectionId(i64);

impl CollectionId {
    /// Made with the database: Ctrl+D puts a clip there.
    pub const FAVORITES: Self = Self(1);

    /// Unique among the collections, for telling them apart in the UI.
    pub fn number(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Collection {
    pub id: CollectionId,
    pub name: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clip {
    pub id: ClipId,
    pub kind: Kind,
    pub content: String,
    pub source_app: Option<String>,
    /// Unix time, in milliseconds.
    pub copied_at: i64,
    /// In the Favorites collection.
    pub favorite: bool,
    pub image: Option<ClipImage>,
    /// A link's site icon, as PNG, once it was fetched.
    pub favicon: Option<Arc<[u8]>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClipImage {
    /// A small PNG, for the list.
    pub thumbnail: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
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
            image: match row.get::<_, Option<Vec<u8>>>("thumbnail")? {
                Some(thumbnail) => Some(ClipImage {
                    thumbnail: thumbnail.into(),
                    width: row.get("width")?,
                    height: row.get("height")?,
                }),
                None => None,
            },
            favicon: None,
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
        // Off by default in SQLite: an image goes with its clip.
        connection.pragma_update(None, "foreign_keys", "ON")?;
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
        self.insert(Kind::of(content), content, source_app, at, |_| Ok(()))
    }

    /// Records a copied image, like [`Store::record`] does text.
    pub fn record_image(
        &self,
        picture: &Picture,
        source_app: Option<&str>,
        at: i64,
    ) -> rusqlite::Result<Recorded> {
        self.insert(Kind::Image, &picture.key, source_app, at, |id| {
            self.connection.execute(
                "INSERT INTO images (clip_id, png, thumbnail, width, height)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (clip_id) DO UPDATE SET thumbnail = excluded.thumbnail",
                params![
                    id,
                    picture.png,
                    picture.thumbnail,
                    picture.width,
                    picture.height
                ],
            )?;
            Ok(())
        })
    }

    /// The full image of an image clip, as PNG.
    pub fn image(&self, id: ClipId) -> rusqlite::Result<Option<Vec<u8>>> {
        self.connection
            .query_row("SELECT png FROM images WHERE clip_id = ?1", [id.0], |row| {
                row.get(0)
            })
            .optional()
    }

    fn insert(
        &self,
        kind: Kind,
        content: &str,
        source_app: Option<&str>,
        at: i64,
        attach: impl FnOnce(i64) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<Recorded> {
        let latest = self.recent(1)?.into_iter().next();
        let duplicate = latest.is_some_and(|clip| clip.content == content);
        let id: i64 = self.connection.query_row(
            "INSERT INTO clips (kind, content, source_app, copied_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (content) DO UPDATE SET
                 source_app = excluded.source_app,
                 copied_at = excluded.copied_at,
                 in_history = 1
             RETURNING id",
            params![kind.as_str(), content, source_app, at],
            |row| row.get(0),
        )?;
        attach(id)?;
        let clip = self
            .connection
            .query_row(select_clips!("WHERE id = ?1"), [id], Clip::read)?;
        Ok(Recorded {
            clip: self.with_favicon(clip)?,
            duplicate,
        })
    }

    /// The history's latest clips, newest first.
    pub fn recent(&self, limit: usize) -> rusqlite::Result<Vec<Clip>> {
        let mut statement = self.connection.prepare_cached(select_clips!(
            "WHERE in_history = 1 ORDER BY copied_at DESC, id DESC LIMIT ?1"
        ))?;
        let clips = statement.query_map([limit as i64], Clip::read)?;
        clips.map(|clip| self.with_favicon(clip?)).collect()
    }

    /// The history's latest clips whose text or source app contains `query`, ignoring ASCII
    /// case. Images match on the word "image".
    pub fn search(&self, query: &str, limit: usize) -> rusqlite::Result<Vec<Clip>> {
        let pattern = format!("%{}%", escape_like(query));
        let mut statement = self.connection.prepare_cached(select_clips!(
            "WHERE in_history = 1
                AND ((CASE kind WHEN 'image' THEN 'image' ELSE content END) LIKE ?1 ESCAPE '\\'
                    OR source_app LIKE ?1 ESCAPE '\\')
             ORDER BY copied_at DESC, id DESC LIMIT ?2"
        ))?;
        let clips = statement.query_map(rusqlite::params![pattern, limit as i64], Clip::read)?;
        clips.map(|clip| self.with_favicon(clip?)).collect()
    }

    pub fn count(&self) -> rusqlite::Result<usize> {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM clips WHERE in_history = 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count as usize)
    }

    /// The collections, oldest first.
    pub fn collections(&self) -> rusqlite::Result<Vec<Collection>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT id, name FROM collections ORDER BY id")?;
        let collections = statement.query_map([], |row| {
            Ok(Collection {
                id: CollectionId(row.get(0)?),
                name: row.get(1)?,
            })
        })?;
        collections.collect()
    }

    /// Makes a collection, or finds the one already named so, whatever its case.
    pub fn create_collection(&self, name: &str, at: i64) -> rusqlite::Result<CollectionId> {
        self.connection
            .query_row(
                "INSERT INTO collections (name, created_at) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET name = name
                 RETURNING id",
                params![name, at],
                |row| row.get(0),
            )
            .map(CollectionId)
    }

    /// The clips of a collection, in their order, that contain `query` as
    /// [`Store::search`] matches it.
    pub fn collection_clips(
        &self,
        collection: CollectionId,
        query: &str,
        limit: usize,
    ) -> rusqlite::Result<Vec<Clip>> {
        let pattern = format!("%{}%", escape_like(query));
        let mut statement = self.connection.prepare_cached(select_clips!(
            "JOIN collection_clips AS member ON member.clip_id = clips.id
             WHERE member.collection_id = ?1
                AND ((CASE kind WHEN 'image' THEN 'image' ELSE content END) LIKE ?2 ESCAPE '\\'
                    OR source_app LIKE ?2 ESCAPE '\\')
             ORDER BY member.rank DESC, clips.id DESC LIMIT ?3"
        ))?;
        let clips =
            statement.query_map(params![collection.0, pattern, limit as i64], Clip::read)?;
        clips.map(|clip| self.with_favicon(clip?)).collect()
    }

    pub fn collection_count(&self, collection: CollectionId) -> rusqlite::Result<usize> {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM collection_clips WHERE collection_id = ?1",
                [collection.0],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count as usize)
    }

    /// Puts a clip in a collection, on top of it. Whether it was not there yet.
    pub fn add_to_collection(
        &self,
        collection: CollectionId,
        clip: ClipId,
        at: i64,
    ) -> rusqlite::Result<bool> {
        let added = self.connection.execute(
            "INSERT OR IGNORE INTO collection_clips (collection_id, clip_id, added_at, rank)
             VALUES (?1, ?2, ?3, (
                 SELECT COALESCE(MAX(rank), 0) + 1 FROM collection_clips WHERE collection_id = ?1
             ))",
            params![collection.0, clip.0, at],
        )?;
        Ok(added > 0)
    }

    /// Moves a clip of a collection to `to`, counted from the top of its order.
    pub fn move_in_collection(
        &self,
        collection: CollectionId,
        clip: ClipId,
        to: usize,
    ) -> rusqlite::Result<()> {
        let mut statement = self.connection.prepare_cached(
            "SELECT clip_id FROM collection_clips WHERE collection_id = ?1
             ORDER BY rank DESC, clip_id DESC",
        )?;
        let mut order = statement
            .query_map([collection.0], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let Some(from) = order.iter().position(|id| *id == clip.0) else {
            return Ok(());
        };
        let moved = order.remove(from);
        order.insert(to.min(order.len()), moved);
        let transaction = self.connection.unchecked_transaction()?;
        for (i, id) in order.iter().enumerate() {
            transaction.execute(
                "UPDATE collection_clips SET rank = ?3 WHERE collection_id = ?1 AND clip_id = ?2",
                params![collection.0, id, (order.len() - i) as i64],
            )?;
        }
        transaction.commit()
    }

    /// Takes a clip out of a collection: left nowhere, it is deleted.
    pub fn remove_from_collection(
        &self,
        collection: CollectionId,
        clip: ClipId,
    ) -> rusqlite::Result<()> {
        self.connection.execute(
            "DELETE FROM collection_clips WHERE collection_id = ?1 AND clip_id = ?2",
            params![collection.0, clip.0],
        )?;
        self.delete_unkept()
    }

    /// Takes a clip out of the history, not out of its collections: left nowhere, it is
    /// deleted. Copied again, it is back.
    pub fn remove_from_history(&self, clip: ClipId) -> rusqlite::Result<()> {
        self.connection
            .execute("UPDATE clips SET in_history = 0 WHERE id = ?1", [clip.0])?;
        self.delete_unkept()
    }

    /// Renames a collection. Whether the name was free: two collections never share one,
    /// whatever its case.
    pub fn rename_collection(
        &self,
        collection: CollectionId,
        name: &str,
    ) -> rusqlite::Result<bool> {
        let taken: bool = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM collections WHERE name = ?1 AND id != ?2)",
            params![name, collection.0],
            |row| row.get(0),
        )?;
        if !taken {
            self.connection.execute(
                "UPDATE collections SET name = ?2 WHERE id = ?1",
                params![collection.0, name],
            )?;
        }
        Ok(!taken)
    }

    /// Deletes a collection, and its clips that are in no other one nor in the history. The
    /// favorites are always kept.
    pub fn delete_collection(&self, collection: CollectionId) -> rusqlite::Result<()> {
        if collection == CollectionId::FAVORITES {
            return Ok(());
        }
        self.connection
            .execute("DELETE FROM collections WHERE id = ?1", [collection.0])?;
        self.delete_unkept()
    }

    /// Deletes the clips out of the history and of every collection.
    fn delete_unkept(&self) -> rusqlite::Result<()> {
        self.connection.execute(
            "DELETE FROM clips
             WHERE in_history = 0 AND id NOT IN (SELECT clip_id FROM collection_clips)",
            [],
        )?;
        Ok(())
    }

    pub fn get(&self, id: ClipId) -> rusqlite::Result<Option<Clip>> {
        self.connection
            .query_row(select_clips!("WHERE id = ?1"), [id.0], Clip::read)
            .optional()?
            .map(|clip| self.with_favicon(clip))
            .transpose()
    }

    /// When a site's icon was last looked for (Unix milliseconds), found or not.
    pub fn favicon_checked_at(&self, host: &str) -> rusqlite::Result<Option<i64>> {
        self.connection
            .query_row(
                "SELECT checked_at FROM favicons WHERE host = ?1",
                [host],
                |row| row.get(0),
            )
            .optional()
    }

    /// Saves a site's icon, or that it has none.
    pub fn set_favicon(&self, host: &str, png: Option<&[u8]>, at: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO favicons (host, png, checked_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (host) DO UPDATE SET png = excluded.png, checked_at = excluded.checked_at",
            params![host, png, at],
        )?;
        Ok(())
    }

    fn with_favicon(&self, mut clip: Clip) -> rusqlite::Result<Clip> {
        if let Some(host) = (clip.kind == Kind::Link)
            .then(|| Kind::host(&clip.content))
            .flatten()
        {
            let mut statement = self
                .connection
                .prepare_cached("SELECT png FROM favicons WHERE host = ?1")?;
            clip.favicon = statement
                .query_row([host], |row| row.get::<_, Option<Vec<u8>>>(0))
                .optional()?
                .flatten()
                .map(Into::into);
        }
        Ok(clip)
    }

    /// Moves a clip back on top, as when it is pasted.
    pub fn touch(&self, id: ClipId, at: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE clips SET copied_at = ?2 WHERE id = ?1",
            params![id.0, at],
        )?;
        Ok(())
    }

    pub fn set_favorite(&self, id: ClipId, favorite: bool, at: i64) -> rusqlite::Result<()> {
        if favorite {
            self.add_to_collection(CollectionId::FAVORITES, id, at)?;
        } else {
            self.remove_from_collection(CollectionId::FAVORITES, id)?;
        }
        Ok(())
    }

    /// Deletes the clips last copied before `before` (Unix milliseconds). The clips in a
    /// collection are always kept.
    pub fn forget_before(&self, before: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "DELETE FROM clips
             WHERE copied_at < ?1 AND id NOT IN (SELECT clip_id FROM collection_clips)",
            [before],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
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
    fn forgetting_keeps_the_recent_clips_and_every_favorite() {
        let store = Store::in_memory().unwrap();
        let old = store.record("old", None, 1).unwrap().clip;
        store.record("older", None, 0).unwrap();
        store.record("new", None, 2).unwrap();
        store.record("newest", None, 3).unwrap();
        store.set_favorite(old.id, true, 4).unwrap();
        store.forget_before(2).unwrap();
        let mut left: Vec<_> = store
            .recent(10)
            .unwrap()
            .into_iter()
            .map(|clip| clip.content)
            .collect();
        left.sort();
        assert_eq!(left, ["new", "newest", "old"]);
        store.forget_before(i64::MAX).unwrap();
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn settings_are_saved_and_replaced() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.setting("sounds").unwrap(), None);
        store.set_setting("sounds", "on").unwrap();
        store.set_setting("sounds", "off").unwrap();
        assert_eq!(store.setting("sounds").unwrap().as_deref(), Some("off"));
    }

    fn picture(key: &str) -> Picture {
        Picture {
            png: vec![1, 2, 3],
            thumbnail: vec![4, 5],
            width: 40,
            height: 30,
            key: key.to_owned(),
        }
    }

    #[test]
    fn an_image_is_kept_with_its_clip_and_found_again() {
        let store = Store::in_memory().unwrap();
        let first = store.record_image(&picture("a1"), Some("Edge"), 1).unwrap();
        assert_eq!(first.clip.kind, Kind::Image);
        let image = first.clip.image.clone().unwrap();
        assert_eq!((image.width, image.height), (40, 30));
        assert_eq!(&*image.thumbnail, [4, 5]);
        assert_eq!(store.image(first.clip.id).unwrap(), Some(vec![1, 2, 3]));

        store.record("text", None, 2).unwrap();
        let again = store.record_image(&picture("a1"), None, 3).unwrap();
        assert_eq!(again.clip.id, first.clip.id);
        assert_eq!(store.count().unwrap(), 2);
        assert_eq!(store.search("imag", 10).unwrap()[0].id, first.clip.id);
        assert!(store.search("a1", 10).unwrap().is_empty());

        store.forget_before(i64::MAX).unwrap();
        assert_eq!(store.image(first.clip.id).unwrap(), None);
    }

    #[test]
    fn favorites_and_touches_are_kept() {
        let store = Store::in_memory().unwrap();
        let a = store.record("a", None, 1).unwrap().clip;
        store.record("b", None, 2).unwrap();
        store.set_favorite(a.id, true, 3).unwrap();
        store.touch(a.id, 3).unwrap();
        let top = &store.recent(1).unwrap()[0];
        assert_eq!(top.id, a.id);
        assert!(top.favorite);
    }

    #[test]
    fn a_collection_keeps_its_clips_last_added_first() {
        let store = Store::in_memory().unwrap();
        let a = store.record("alpha", None, 1).unwrap().clip;
        let b = store.record("beta", None, 2).unwrap().clip;
        let work = store.create_collection("Work", 3).unwrap();
        assert_eq!(store.create_collection("work", 4).unwrap(), work);
        assert!(store.add_to_collection(work, b.id, 5).unwrap());
        assert!(store.add_to_collection(work, a.id, 6).unwrap());
        assert!(!store.add_to_collection(work, a.id, 7).unwrap());
        let names = |query| {
            store
                .collection_clips(work, query, 10)
                .unwrap()
                .into_iter()
                .map(|clip| clip.content)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(""), ["alpha", "beta"]);
        assert_eq!(names("bet"), ["beta"]);
        assert_eq!(store.collection_count(work).unwrap(), 2);

        store.forget_before(i64::MAX).unwrap();
        assert_eq!(store.count().unwrap(), 2);
        store.remove_from_collection(work, a.id).unwrap();
        store.forget_before(i64::MAX).unwrap();
        assert_eq!(names(""), ["beta"]);
        assert_eq!(
            store
                .collections()
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Favorites", "Work"]
        );
    }

    #[test]
    fn a_collection_keeps_the_order_it_is_arranged_in() {
        let store = Store::in_memory().unwrap();
        let work = store.create_collection("Work", 0).unwrap();
        for (at, content) in ["a", "b", "c", "d"].into_iter().enumerate() {
            let clip = store.record(content, None, at as i64).unwrap().clip;
            store.add_to_collection(work, clip.id, at as i64).unwrap();
        }
        let order = || {
            store
                .collection_clips(work, "", 10)
                .unwrap()
                .into_iter()
                .map(|clip| clip.content)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(), ["d", "c", "b", "a"]);
        let a = store.collection_clips(work, "a", 1).unwrap()[0].id;
        store.move_in_collection(work, a, 1).unwrap();
        assert_eq!(order(), ["d", "a", "c", "b"]);
        let d = store.collection_clips(work, "d", 1).unwrap()[0].id;
        store.move_in_collection(work, d, 9).unwrap();
        assert_eq!(order(), ["a", "c", "b", "d"]);
        let e = store.record("e", None, 9).unwrap().clip;
        store.add_to_collection(work, e.id, 0).unwrap();
        assert_eq!(order()[0], "e");
    }

    #[test]
    fn a_removed_clip_is_deleted_once_it_is_nowhere() {
        let store = Store::in_memory().unwrap();
        let a = store.record("alpha", None, 1).unwrap().clip;
        let b = store.record("beta", None, 2).unwrap().clip;
        let work = store.create_collection("Work", 3).unwrap();
        store.add_to_collection(work, a.id, 4).unwrap();

        store.remove_from_history(a.id).unwrap();
        store.remove_from_history(b.id).unwrap();
        assert_eq!(store.count().unwrap(), 0);
        assert!(store.search("alpha", 10).unwrap().is_empty());
        assert_eq!(store.collection_clips(work, "", 10).unwrap()[0].id, a.id);
        assert_eq!(store.get(b.id).unwrap(), None);

        store.record("alpha", None, 5).unwrap();
        assert_eq!(store.recent(10).unwrap()[0].id, a.id);
        store.remove_from_history(a.id).unwrap();
        store.remove_from_collection(work, a.id).unwrap();
        assert_eq!(store.get(a.id).unwrap(), None);
    }

    #[test]
    fn a_collection_is_renamed_and_deleted_but_not_the_favorites() {
        let store = Store::in_memory().unwrap();
        let a = store.record("alpha", None, 1).unwrap().clip;
        let b = store.record("beta", None, 2).unwrap().clip;
        let work = store.create_collection("Work", 3).unwrap();
        store.create_collection("Home", 3).unwrap();
        assert!(!store.rename_collection(work, "home").unwrap());
        assert!(store.rename_collection(work, "Job").unwrap());
        assert!(store.rename_collection(work, "JOB").unwrap());

        store.add_to_collection(work, a.id, 4).unwrap();
        store.add_to_collection(work, b.id, 4).unwrap();
        store.remove_from_history(b.id).unwrap();
        store.delete_collection(work).unwrap();
        store.delete_collection(CollectionId::FAVORITES).unwrap();
        let names: Vec<_> = store
            .collections()
            .unwrap()
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["Favorites", "Home"]);
        assert!(store.get(a.id).unwrap().is_some());
        assert_eq!(store.get(b.id).unwrap(), None);
    }

    #[test]
    fn favorites_move_into_their_collection() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATIONS[0]).unwrap();
        connection
            .execute(
                "INSERT INTO clips (kind, content, copied_at, favorite) VALUES ('text', 'kept', 1, 1)",
                [],
            )
            .unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        let store = Store::setup(connection).unwrap();
        let clip = &store.recent(1).unwrap()[0];
        assert!(clip.favorite);
        assert_eq!(
            store
                .collection_clips(CollectionId::FAVORITES, "", 10)
                .unwrap()[0]
                .id,
            clip.id
        );
    }

    #[test]
    fn links_of_a_site_share_its_favicon() {
        let store = Store::in_memory().unwrap();
        let link = store
            .record("https://GitHub.com/zed", None, 1)
            .unwrap()
            .clip;
        assert_eq!(link.favicon, None);
        assert_eq!(store.favicon_checked_at("github.com").unwrap(), None);

        store.set_favicon("github.com", Some(&[7, 8]), 2).unwrap();
        store.record("github.com/rust-lang", None, 3).unwrap();
        let clips = store.recent(10).unwrap();
        assert!(
            clips
                .iter()
                .all(|clip| clip.favicon.as_deref() == Some(&[7, 8][..]))
        );
        assert_eq!(store.favicon_checked_at("github.com").unwrap(), Some(2));

        store.set_favicon("github.com", None, 4).unwrap();
        assert_eq!(store.get(link.id).unwrap().unwrap().favicon, None);
    }
}
