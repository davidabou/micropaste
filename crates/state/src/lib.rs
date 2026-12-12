//! The app's state, shared by the views: the clips, kept in step with the system clipboard.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{App, AppContext, ClipboardItem, Context, Entity, EventEmitter, Global, Task};
use storage::Store;
pub use storage::{Clip, ClipId, Kind};

/// How often the clipboard is checked for a new copy.
const POLL: Duration = Duration::from_millis(150);
/// How many clips stay in memory: the latest, or the latest that match the search.
const SHOWN: usize = 100;
/// Tries to read a copy the clipboard keeps locked, before giving up on it.
const READ_TRIES: u8 = 4;
/// Some apps write the clipboard twice for one copy: the second write is not a copy again.
const SAME_COPY_WITHIN: Duration = Duration::from_secs(1);

#[derive(Clone, Debug)]
pub enum ClipsEvent {
    /// A copy was recorded: a new clip, an older one back on top, or the latest one again.
    Copied { clip: Clip, duplicate: bool },
    /// A copy its app marked as private, such as a password, left out of the history.
    Ignored,
}

pub struct Clips {
    store: Store,
    query: String,
    shown: Vec<Clip>,
    count: usize,
    /// The clipboard change last handled.
    sequence: u32,
    /// The clipboard change made by pasting a clip, which is not a copy.
    own_write: Option<u32>,
    read_tries: u8,
    last_copy: Option<(ClipId, Instant)>,
    _watch: Task<()>,
}

struct GlobalClips(Entity<Clips>);

impl Global for GlobalClips {}

impl EventEmitter<ClipsEvent> for Clips {}

/// Opens the clips database and starts watching the clipboard.
pub fn init(cx: &mut App) {
    let clips = cx.new(Clips::new);
    cx.set_global(GlobalClips(clips));
}

impl Clips {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalClips>().0.clone()
    }

    fn new(cx: &mut Context<Self>) -> Self {
        let store = Store::default_path()
            .ok_or_else(|| "no data folder".to_string())
            .and_then(|path| Store::open(&path).map_err(|error| error.to_string()))
            .unwrap_or_else(|error| {
                eprintln!("micropaste: the clips are not saved ({error})");
                Store::in_memory().expect("an in-memory database")
            });
        let watch = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        });
        let mut clips = Self {
            store,
            query: String::new(),
            shown: Vec::new(),
            count: 0,
            // What is on the clipboard at launch was copied before: it is not a new copy.
            sequence: platform::clipboard_sequence(),
            own_write: None,
            read_tries: 0,
            last_copy: None,
            _watch: watch,
        };
        clips.reload();
        clips
    }

    /// The latest clips, or the latest that match the search, newest first.
    pub fn shown(&self) -> &[Clip] {
        &self.shown
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// Searches the whole history: only the clips containing `query` are shown.
    pub fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.reload();
        cx.notify();
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Puts a clip on the clipboard, ready to paste, and moves it back on top.
    pub fn write_to_clipboard(&mut self, id: ClipId, cx: &mut Context<Self>) {
        let Some(clip) = self.shown.iter().find(|clip| clip.id == id) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(clip.content.clone()));
        let sequence = platform::clipboard_sequence();
        self.own_write = Some(sequence);
        self.sequence = sequence;
        self.log(self.store.touch(id, now()));
        self.reload();
        cx.notify();
    }

    pub fn set_favorite(&mut self, id: ClipId, favorite: bool, cx: &mut Context<Self>) {
        self.log(self.store.set_favorite(id, favorite));
        self.reload();
        cx.notify();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let sequence = platform::clipboard_sequence();
        if sequence == self.sequence || Some(sequence) == self.own_write {
            return;
        }
        if platform::clipboard_is_private() {
            self.handled(sequence);
            cx.emit(ClipsEvent::Ignored);
            return;
        }
        let Some(item) = cx.read_from_clipboard() else {
            // Another app may still hold the clipboard open: try again on the next tick.
            self.read_tries += 1;
            if self.read_tries >= READ_TRIES {
                self.handled(sequence);
            }
            return;
        };
        self.handled(sequence);
        // Images and files come later.
        let Some(text) = item.text().filter(|text| !text.trim().is_empty()) else {
            return;
        };
        match self
            .store
            .record(&text, platform::clipboard_source().as_deref(), now())
        {
            Ok(recorded) => {
                self.reload();
                cx.notify();
                let id = recorded.clip.id;
                let rewritten = self
                    .last_copy
                    .is_some_and(|(last, at)| last == id && at.elapsed() < SAME_COPY_WITHIN);
                self.last_copy = Some((id, Instant::now()));
                if recorded.duplicate && rewritten {
                    return;
                }
                cx.emit(ClipsEvent::Copied {
                    clip: recorded.clip,
                    duplicate: recorded.duplicate,
                });
            }
            Err(error) => eprintln!("micropaste: a copy was not saved ({error})"),
        }
    }

    fn handled(&mut self, sequence: u32) {
        self.sequence = sequence;
        self.read_tries = 0;
    }

    fn reload(&mut self) {
        let query = self.query.trim();
        let shown = if query.is_empty() {
            self.store.recent(SHOWN)
        } else {
            self.store.search(query, SHOWN)
        };
        match (shown, self.store.count()) {
            (Ok(shown), Ok(count)) => {
                self.shown = shown;
                self.count = count;
            }
            (Err(error), _) | (_, Err(error)) => {
                eprintln!("micropaste: the clips could not be read ({error})");
            }
        }
    }

    fn log(&self, result: Result<(), storage::Error>) {
        if let Err(error) = result {
            eprintln!("micropaste: the clips were not updated ({error})");
        }
    }
}

/// Unix time, in milliseconds.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}
