//! What was copied and pasted, and when, for the year in review. It outlives the clips, so it
//! never holds what was in them: only the time, the kind and the source app.

use rusqlite::{OptionalExtension, params};

use crate::{Clip, ClipId, Kind, Store};

/// Fewer uses than this, and no clip stands out.
const REUSED_FROM: i64 = 3;
const COLORS: usize = 5;

/// What happened over a period.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Activity {
    /// When each copy was made (Unix milliseconds), oldest first.
    pub copied_at: Vec<i64>,
    pub pastes: usize,
    /// Copies left out of the history because their app marked them as private.
    pub ignored: usize,
    /// How many copies of each kind, the most first.
    pub kinds: Vec<(Kind, usize)>,
    /// How many copies from each app, the most first.
    pub apps: Vec<(String, usize)>,
    /// The clip copied and pasted the most among those still kept, and how many times.
    pub most_used: Option<(ClipId, usize)>,
    /// The colors copied the most among those still kept, as `0xRRGGBBAA`.
    pub colors: Vec<u32>,
}

impl Store {
    pub fn log_copy(&self, clip: &Clip) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO activity (at, action, kind, app, clip_id) VALUES (?1, 'copy', ?2, ?3, ?4)",
            params![
                clip.copied_at,
                clip.kind.as_str(),
                clip.source_app,
                clip.id.0
            ],
        )?;
        Ok(())
    }

    pub fn log_paste(&self, clip: ClipId, at: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO activity (at, action, kind, app, clip_id)
             SELECT ?2, 'paste', kind, source_app, id FROM clips WHERE id = ?1",
            params![clip.0, at],
        )?;
        Ok(())
    }

    /// Notes that a private copy went by, and nothing else about it.
    pub fn log_ignored(&self, at: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO activity (at, action) VALUES (?1, 'ignored')",
            [at],
        )?;
        Ok(())
    }

    pub fn copies_since(&self, from: i64) -> rusqlite::Result<usize> {
        self.connection.query_row(
            "SELECT COUNT(*) FROM activity WHERE at >= ?1 AND action = 'copy'",
            [from],
            |row| row.get::<_, i64>(0).map(|count| count as usize),
        )
    }

    /// When the first copy was made (Unix milliseconds).
    pub fn first_copy_at(&self) -> rusqlite::Result<Option<i64>> {
        self.connection
            .query_row(
                "SELECT at FROM activity WHERE action = 'copy' ORDER BY at LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
    }

    /// What happened from `from` until `to`, in Unix milliseconds.
    pub fn activity(&self, from: i64, to: i64) -> rusqlite::Result<Activity> {
        let count = |action: &str| {
            self.connection.query_row(
                "SELECT COUNT(*) FROM activity WHERE at >= ?1 AND at < ?2 AND action = ?3",
                params![from, to, action],
                |row| row.get::<_, i64>(0).map(|count| count as usize),
            )
        };
        let copied_at = self
            .connection
            .prepare(
                "SELECT at FROM activity WHERE at >= ?1 AND at < ?2 AND action = 'copy'
                 ORDER BY at",
            )?
            .query_map([from, to], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let kinds = self
            .connection
            .prepare(
                "SELECT kind, COUNT(*) AS copies FROM activity
                 WHERE at >= ?1 AND at < ?2 AND action = 'copy'
                 GROUP BY kind ORDER BY copies DESC, kind",
            )?
            .query_map([from, to], |row| {
                Ok((
                    Kind::read(&row.get::<_, String>(0)?),
                    row.get::<_, i64>(1)? as usize,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let apps = self
            .connection
            .prepare(
                "SELECT app, COUNT(*) AS copies FROM activity
                 WHERE at >= ?1 AND at < ?2 AND action = 'copy' AND app IS NOT NULL
                 GROUP BY app ORDER BY copies DESC, app",
            )?
            .query_map([from, to], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)? as usize))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let most_used = self
            .connection
            .query_row(
                "SELECT clip_id, COUNT(*) AS uses FROM activity
                 WHERE at >= ?1 AND at < ?2 AND clip_id IS NOT NULL
                 GROUP BY clip_id HAVING uses >= ?3 ORDER BY uses DESC, MAX(at) DESC LIMIT 1",
                [from, to, REUSED_FROM],
                |row| Ok((ClipId(row.get(0)?), row.get::<_, i64>(1)? as usize)),
            )
            .optional()?;
        let mut colors = Vec::new();
        let mut statement = self.connection.prepare(
            "SELECT clips.content FROM activity JOIN clips ON clips.id = activity.clip_id
             WHERE activity.at >= ?1 AND activity.at < ?2 AND clips.kind = 'color'
             GROUP BY clips.id ORDER BY COUNT(*) DESC, MAX(activity.at) DESC",
        )?;
        for content in statement.query_map([from, to], |row| row.get::<_, String>(0))? {
            // The same color may have been copied in two notations.
            if let Some(color) = Kind::color(&content?)
                && !colors.contains(&color)
            {
                colors.push(color);
            }
            if colors.len() == COLORS {
                break;
            }
        }
        Ok(Activity {
            copied_at,
            pastes: count("paste")?,
            ignored: count("ignored")?,
            kinds,
            apps,
            most_used,
            colors,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(store: &Store, content: &str, app: &str, at: i64) -> ClipId {
        let clip = store.record(content, Some(app), at).unwrap().clip;
        store.log_copy(&clip).unwrap();
        clip.id
    }

    #[test]
    fn counts_what_happened_in_the_period() {
        let store = Store::in_memory().unwrap();
        copy(&store, "before", "Notepad", 5);
        copy(&store, "https://github.com", "Edge", 10);
        copy(&store, "a word", "Edge", 11);
        let again = copy(&store, "another", "Code", 12);
        store.log_paste(again, 13).unwrap();
        store.log_paste(again, 14).unwrap();
        store.log_ignored(15).unwrap();
        copy(&store, "after", "Notepad", 20);

        let activity = store.activity(10, 20).unwrap();
        assert_eq!(activity.copied_at, [10, 11, 12]);
        assert_eq!((activity.pastes, activity.ignored), (2, 1));
        assert_eq!(activity.kinds, [(Kind::Text, 2), (Kind::Link, 1)]);
        assert_eq!(activity.apps, [("Edge".into(), 2), ("Code".into(), 1)]);
        assert_eq!(activity.most_used, Some((again, 3)));
    }

    #[test]
    fn copies_are_counted_even_once_deleted() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.first_copy_at().unwrap(), None);
        for (i, at) in [5, 10, 11].into_iter().enumerate() {
            copy(&store, &format!("clip {i}"), "Notepad", at);
        }
        store.log_ignored(12).unwrap();
        store.forget_before(100).unwrap();
        assert_eq!(store.copies_since(i64::MIN).unwrap(), 3);
        assert_eq!(store.copies_since(10).unwrap(), 2);
        assert_eq!(store.first_copy_at().unwrap(), Some(5));
    }

    #[test]
    fn a_deleted_clip_still_counts_without_its_content() {
        let store = Store::in_memory().unwrap();
        for at in 1..=3 {
            copy(&store, "#ff0000", "Figma", at);
        }
        assert_eq!(store.activity(0, 10).unwrap().colors, [0xff0000ff]);
        store.forget_before(10).unwrap();
        let activity = store.activity(0, 10).unwrap();
        assert_eq!(activity.copied_at.len(), 3);
        assert_eq!(activity.apps, [("Figma".into(), 3)]);
        assert_eq!((activity.most_used, activity.colors), (None, Vec::new()));
    }

    #[test]
    fn a_color_in_two_notations_is_one_color() {
        let store = Store::in_memory().unwrap();
        copy(&store, "#ff0000", "Figma", 1);
        copy(&store, "rgb(255, 0, 0)", "Figma", 2);
        assert_eq!(store.activity(0, 10).unwrap().colors, [0xff0000ff]);
    }
}
