//! The app's state, shared by the views: the clips, kept in step with the system clipboard,
//! with the icons of the sites they link to, and the settings.

mod favicon;
mod settings;

use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use gpui::{
    App, AppContext, ClipboardEntry, ClipboardItem, Context, Entity, EventEmitter, Global, Image,
    ImageFormat, Subscription, Task,
};
pub use settings::Settings;
pub use storage::{Clip, ClipId, ClipImage, Collection, CollectionId, Kind};
use storage::{Picture, Recorded, Store};

/// How often the clipboard is checked for a new copy.
const POLL: Duration = Duration::from_millis(150);
/// How many clips stay in memory: the latest, or the latest that match the search.
const SHOWN: usize = 100;
/// Tries to read a copy the clipboard keeps locked, before giving up on it.
const READ_TRIES: u8 = 4;
/// Some apps write the clipboard twice for one copy: the second write is not a copy again.
const SAME_COPY_WITHIN: Duration = Duration::from_secs(1);
/// How often clips past the history's period are forgotten, besides at each copy.
const FORGET_EVERY: Duration = Duration::from_secs(60 * 60);
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a site found without an icon is left alone before it is looked at again.
const FAVICON_RECHECK_MS: i64 = 7 * DAY_MS;

#[derive(Clone, Debug)]
pub enum ClipsEvent {
    /// A copy was recorded: a new clip, an older one back on top, or the latest one again.
    Copied { clip: Clip, duplicate: bool },
    /// A copy its app marked as private, such as a password, left out of the history.
    Ignored,
}

/// What the panel lists: every copy, or one collection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    History,
    Collection(CollectionId),
}

pub struct Clips {
    store: Store,
    tab: Tab,
    collections: Vec<Collection>,
    query: String,
    shown: Vec<Clip>,
    count: usize,
    /// The clipboard change last handled.
    sequence: u32,
    /// The clipboard change made by pasting a clip, which is not a copy.
    own_write: Option<u32>,
    read_tries: u8,
    last_copy: Option<(ClipId, Instant)>,
    settings: Entity<Settings>,
    forgotten_at: Instant,
    /// The sites whose icon was looked for since launch, found or not.
    favicons_tried: HashSet<String>,
    _watch: Task<()>,
    _settings: Subscription,
}

struct GlobalClips(Entity<Clips>);

impl Global for GlobalClips {}

impl EventEmitter<ClipsEvent> for Clips {}

/// Opens the database, loads the settings and starts watching the clipboard.
pub fn init(cx: &mut App) {
    let settings = settings::init(cx);
    let clips = cx.new(|cx| Clips::new(settings, cx));
    cx.set_global(GlobalClips(clips));
}

/// The database in the data folder, else one in memory: nothing is then saved.
fn open_store() -> Store {
    Store::default_path()
        .ok_or_else(|| "no data folder".to_string())
        .and_then(|path| Store::open(&path).map_err(|error| error.to_string()))
        .unwrap_or_else(|error| {
            eprintln!("micropaste: nothing is saved ({error})");
            Store::in_memory().expect("an in-memory database")
        })
}

impl Clips {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalClips>().0.clone()
    }

    fn new(settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        let store = open_store();
        let observe = cx.observe(&settings, |this, _, cx| {
            this.trim(cx);
            this.reload(cx);
            cx.notify();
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
            tab: Tab::History,
            collections: Vec::new(),
            query: String::new(),
            shown: Vec::new(),
            count: 0,
            // What is on the clipboard at launch was copied before: it is not a new copy.
            sequence: platform::clipboard_sequence(),
            own_write: None,
            read_tries: 0,
            last_copy: None,
            settings,
            forgotten_at: Instant::now(),
            favicons_tried: HashSet::new(),
            _watch: watch,
            _settings: observe,
        };
        clips.trim(cx);
        clips.reload(cx);
        clips
    }

    /// The tab's latest clips, or the latest that match the search, newest first.
    pub fn shown(&self) -> &[Clip] {
        &self.shown
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if tab == self.tab {
            return;
        }
        self.tab = tab;
        self.reload(cx);
        cx.notify();
    }

    pub fn collections(&self) -> &[Collection] {
        &self.collections
    }

    /// Makes a collection, or finds the one already named so, and shows it.
    pub fn create_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        match self.store.create_collection(name, now()) {
            Ok(id) => self.tab = Tab::Collection(id),
            Err(error) => eprintln!("micropaste: the collection was not made ({error})"),
        }
        self.reload(cx);
        cx.notify();
    }

    /// Puts a clip in a collection. Whether it was not there yet.
    pub fn add_to_collection(
        &mut self,
        collection: CollectionId,
        clip: ClipId,
        cx: &mut Context<Self>,
    ) -> bool {
        let added = self
            .store
            .add_to_collection(collection, clip, now())
            .unwrap_or_else(|error| {
                eprintln!("micropaste: the clip was not added ({error})");
                false
            });
        if added {
            self.reload(cx);
            cx.notify();
        }
        added
    }

    /// Renames a collection, unless another one has the name. Whether it was renamed.
    pub fn rename_collection(
        &mut self,
        collection: CollectionId,
        name: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let renamed = self
            .store
            .rename_collection(collection, name)
            .unwrap_or_else(|error| {
                eprintln!("micropaste: the collection was not renamed ({error})");
                false
            });
        self.reload(cx);
        cx.notify();
        renamed
    }

    /// Deletes a collection: its clips stay where else they are. The history shows if it was
    /// the tab shown.
    pub fn delete_collection(&mut self, collection: CollectionId, cx: &mut Context<Self>) {
        self.log(self.store.delete_collection(collection));
        self.reload(cx);
        cx.notify();
    }

    /// Moves a clip of the shown collection to `to`, counted from the top.
    pub fn move_in_collection(&mut self, clip: ClipId, to: usize, cx: &mut Context<Self>) {
        let Tab::Collection(collection) = self.tab else {
            return;
        };
        self.log(self.store.move_in_collection(collection, clip, to));
        self.reload(cx);
        cx.notify();
    }

    /// Takes a clip out of the shown tab: left nowhere, it is deleted.
    pub fn remove(&mut self, id: ClipId, cx: &mut Context<Self>) {
        self.log(match self.tab {
            Tab::History => self.store.remove_from_history(id),
            Tab::Collection(collection) => self.store.remove_from_collection(collection, id),
        });
        self.reload(cx);
        cx.notify();
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// Searches the tab: only the clips containing `query` are shown.
    pub fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.reload(cx);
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
        if clip.kind == Kind::Image {
            let Some(png) = self.store.image(id).unwrap_or_else(|error| {
                eprintln!("micropaste: the image could not be read ({error})");
                None
            }) else {
                return;
            };
            let bitmap = storage::pixels(&png);
            cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
                ImageFormat::Png,
                png,
            )));
            if let Some((width, height, rgba)) = bitmap {
                platform::add_bitmap_to_clipboard(width, height, &rgba);
            }
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(clip.content.clone()));
        }
        let sequence = platform::clipboard_sequence();
        self.own_write = Some(sequence);
        self.sequence = sequence;
        self.log(self.store.touch(id, now()));
        self.reload(cx);
        cx.notify();
    }

    pub fn set_favorite(&mut self, id: ClipId, favorite: bool, cx: &mut Context<Self>) {
        self.log(self.store.set_favorite(id, favorite, now()));
        self.reload(cx);
        cx.notify();
    }

    /// Deletes every clip but those in a collection.
    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.log(self.store.forget_before(i64::MAX));
        self.reload(cx);
        cx.notify();
    }

    /// Forgets the clips older than the period the settings keep.
    fn trim(&mut self, cx: &App) {
        self.forgotten_at = Instant::now();
        if let Some(days) = self.settings.read(cx).keep_history_days() {
            self.log(self.store.forget_before(now() - i64::from(days) * DAY_MS));
        }
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        if self.forgotten_at.elapsed() > FORGET_EVERY {
            self.trim(cx);
            self.reload(cx);
            cx.notify();
        }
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
        let source = platform::clipboard_source();
        // Text first: apps such as Excel add a picture of what they copy.
        if let Some(text) = item.text().filter(|text| !text.trim().is_empty()) {
            let recorded = self.store.record(&text, source.as_deref(), now());
            self.recorded(recorded, cx);
        } else if let Some(bytes) = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image.bytes().to_vec()),
            _ => None,
        }) {
            let at = now();
            cx.spawn(async move |this, cx| {
                let picture = cx
                    .background_executor()
                    .spawn(async move { Picture::read(&bytes) })
                    .await;
                let Some(picture) = picture else {
                    eprintln!("micropaste: a copied image could not be read");
                    return;
                };
                let _ = this.update(cx, |this, cx| {
                    let recorded = this.store.record_image(&picture, source.as_deref(), at);
                    this.recorded(recorded, cx);
                });
            })
            .detach();
        }
    }

    fn recorded(&mut self, recorded: Result<Recorded, storage::Error>, cx: &mut Context<Self>) {
        match recorded {
            Ok(recorded) => {
                self.trim(cx);
                self.reload(cx);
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

    fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.collections() {
            Ok(collections) => self.collections = collections,
            Err(error) => eprintln!("micropaste: the collections could not be read ({error})"),
        }
        if let Tab::Collection(id) = self.tab
            && !self
                .collections
                .iter()
                .any(|collection| collection.id == id)
        {
            self.tab = Tab::History;
        }
        let query = self.query.trim();
        let (shown, count) = match self.tab {
            Tab::History if query.is_empty() => (self.store.recent(SHOWN), self.store.count()),
            Tab::History => (self.store.search(query, SHOWN), self.store.count()),
            Tab::Collection(id) => (
                self.store.collection_clips(id, query, SHOWN),
                self.store.collection_count(id),
            ),
        };
        match (shown, count) {
            (Ok(shown), Ok(count)) => {
                self.shown = shown;
                self.count = count;
            }
            (Err(error), _) | (_, Err(error)) => {
                eprintln!("micropaste: the clips could not be read ({error})");
            }
        }
        self.fetch_favicons(cx);
    }

    /// Looks for the icons of the sites the shown links go to, one site after another, away
    /// from the UI thread.
    fn fetch_favicons(&mut self, cx: &mut Context<Self>) {
        let sites: Vec<(String, bool)> = self
            .shown
            .iter()
            .filter(|clip| clip.kind == Kind::Link && clip.favicon.is_none())
            .filter_map(|clip| {
                let host = Kind::host(&clip.content)?;
                Some((host, !clip.content.trim().starts_with("http://")))
            })
            .filter(|(host, _)| self.favicons_tried.insert(host.clone()))
            .filter(|(host, _)| {
                self.store
                    .favicon_checked_at(host)
                    .ok()
                    .flatten()
                    .is_none_or(|at| now() - at > FAVICON_RECHECK_MS)
            })
            .collect();
        if sites.is_empty() {
            return;
        }
        let (sender, mut found) = futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            for (host, secure) in sites {
                let favicon = favicon::fetch(&host, secure);
                if sender.unbounded_send((host, favicon)).is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some((host, favicon)) = found.next().await {
                // Unreachable now, maybe not at the next launch: nothing is saved.
                let Ok(png) = favicon else {
                    continue;
                };
                let updated = this.update(cx, |this, cx| {
                    this.log(this.store.set_favicon(&host, png.as_deref(), now()));
                    if png.is_some() {
                        this.reload(cx);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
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
