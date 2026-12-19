//! The app's state, shared by the views: the clips, kept in step with the system clipboard,
//! with the icons of the sites they link to, and the settings.

mod favicon;
mod image_text;
mod link_page;
mod milestone;
mod settings;
mod wrapped;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use gpui::{
    App, AppContext, ClipboardEntry, ClipboardItem, Context, Entity, EventEmitter, Global, Image,
    ImageFormat, Subscription, Task,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
pub use link_page::LinkPage;
pub use milestone::Milestone;
use platform::{DragOut, SourceApp};
pub use settings::Settings;
pub use storage::{
    Clip, ClipId, ClipImage, Collection, CollectionId, Color, Kind, LinkImage, draw_svg,
};
use storage::{Picture, Recorded, Store};
pub use wrapped::{Wrapped, WrappedApp};

/// How often the clipboard is checked for a new copy.
const POLL: Duration = Duration::from_millis(150);
/// How many clips are read at a time: the latest, or the latest that match the search, then the
/// older ones as the list is scrolled to them.
const PAGE: usize = 100;
/// The most pages read at once: a list thrown to its end is read over a few frames.
const PAGES_AT_ONCE: usize = 5;
/// Tries to read a copy the clipboard keeps locked, before giving up on it.
const READ_TRIES: u8 = 4;
/// Some apps write the clipboard twice for one copy: the second write is not a copy again.
const SAME_COPY_WITHIN: Duration = Duration::from_secs(1);
/// How often clips past the history's period are forgotten, besides at each copy.
const FORGET_EVERY: Duration = Duration::from_secs(60 * 60);
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a site found without an icon is left alone before it is looked at again.
const FAVICON_RECHECK_MS: i64 = 7 * DAY_MS;
const LINK_PAGE_RECHECK_MS: i64 = 7 * DAY_MS;
/// An app's icon side, for the row's glyph on a 300% screen.
const APP_ICON: u32 = 48;

#[derive(Clone, Debug)]
pub enum ClipsEvent {
    /// A copy was recorded: a new clip, an older one back on top, or the latest one again.
    Copied { clip: Clip, duplicate: bool },
    /// A copy its app marked as private, such as a password, left out of the history.
    Ignored,
    /// The copy just recorded passed one.
    Milestone(Milestone),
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
    /// The app the shown clips are narrowed to, by its name.
    source: Option<String>,
    /// The icon of the app the clips are narrowed to, even when none of them is shown.
    source_icon: Option<Arc<[u8]>>,
    shown: Vec<Clip>,
    /// How many rows of the list were asked for: fewer are shown when it has no more.
    wanted: usize,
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
    /// The previews drawn since launch, as PNG.
    previews: HashMap<Look, Arc<[u8]>>,
    /// Those tried, drawn or not. A file copied again is tried again.
    previews_tried: HashSet<Look>,
    /// The apps whose icon was saved since launch.
    app_icons_saved: HashSet<String>,
    reading_images: bool,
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

/// Where image clips are saved as files, for other apps to read them: dropped on them or
/// opened. Emptied at launch.
fn image_files() -> PathBuf {
    std::env::temp_dir().join("Mimiq")
}

/// The database in the data folder, else one in memory: nothing is then saved.
fn open_store() -> Store {
    Store::default_path()
        .ok_or_else(|| "no data folder".to_string())
        .and_then(|path| Store::open(&path).map_err(|error| error.to_string()))
        .unwrap_or_else(|error| {
            eprintln!("mimiq: nothing is saved ({error})");
            Store::in_memory().expect("an in-memory database")
        })
}

impl Clips {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalClips>().0.clone()
    }

    fn new(settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        let store = open_store();
        let _ = std::fs::remove_dir_all(image_files());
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
            source: None,
            source_icon: None,
            shown: Vec::new(),
            wanted: PAGE,
            count: 0,
            // What is on the clipboard at launch was copied before: it is not a new copy.
            sequence: platform::clipboard_sequence(),
            own_write: None,
            read_tries: 0,
            last_copy: None,
            settings,
            forgotten_at: Instant::now(),
            favicons_tried: HashSet::new(),
            previews: HashMap::new(),
            previews_tried: HashSet::new(),
            app_icons_saved: HashSet::new(),
            reading_images: false,
            _watch: watch,
            _settings: observe,
        };
        clips.trim(cx);
        clips.reload(cx);
        clips.read_image_texts(cx);
        clips
    }

    /// The tab's clips read so far, or those that match the search, newest first.
    pub fn shown(&self) -> &[Clip] {
        &self.shown
    }

    /// How many rows the list has, those not read yet included. What matches a search is only
    /// known as far as it was read.
    pub fn rows(&self) -> usize {
        if self.filtered() || self.all_read() {
            self.shown.len()
        } else {
            self.count.max(self.shown.len())
        }
    }

    fn all_read(&self) -> bool {
        self.shown.len() < self.wanted
    }

    /// Reads the list up to its first `rows`, where it is scrolled to.
    pub fn read_up_to(&mut self, rows: usize, cx: &mut Context<Self>) {
        if rows <= self.shown.len() || self.all_read() {
            return;
        }
        let from = self.shown.len();
        self.wanted = rows.next_multiple_of(PAGE).min(from + PAGES_AT_ONCE * PAGE);
        match self.read(from..self.wanted) {
            Ok(older) => self.shown.extend(older),
            Err(error) => eprintln!("mimiq: the older clips could not be read ({error})"),
        }
        self.look_up_shown(from, cx);
        cx.notify();
    }

    /// Lets go of the clips past the first ones, once the list is out of sight.
    pub fn read_less(&mut self) {
        self.wanted = PAGE;
        self.shown.truncate(PAGE);
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if tab == self.tab {
            return;
        }
        self.tab = tab;
        self.wanted = PAGE;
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
            Err(error) => eprintln!("mimiq: the collection was not made ({error})"),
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
                eprintln!("mimiq: the clip was not added ({error})");
                false
            });
        if added {
            self.reload(cx);
            cx.notify();
        }
        added
    }

    /// Puts files dropped from another app in a collection: they stay out of the history
    /// until they are copied. Whether they were not there yet.
    pub fn keep_files(
        &mut self,
        collection: CollectionId,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> bool {
        let added = self
            .store
            .keep_files(collection, paths, now())
            .unwrap_or_else(|error| {
                eprintln!("mimiq: the files were not kept ({error})");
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
                eprintln!("mimiq: the collection was not renamed ({error})");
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
        self.wanted = PAGE;
        self.reload(cx);
        cx.notify();
    }

    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// The icon of the app the clips are narrowed to.
    pub fn source_icon(&self) -> Option<Arc<[u8]>> {
        self.source_icon.clone()
    }

    /// Shows only the clips copied from this app, in every tab, or from any app again.
    pub fn set_source(&mut self, source: Option<String>, cx: &mut Context<Self>) {
        if source == self.source {
            return;
        }
        self.source_icon = source.as_deref().and_then(|app| {
            let icon = self.store.app_icon(app).unwrap_or_else(|error| {
                eprintln!("mimiq: the app's icon could not be read ({error})");
                None
            });
            icon.map(Into::into)
        });
        self.source = source;
        self.wanted = PAGE;
        self.reload(cx);
        cx.notify();
    }

    /// Whether some of the tab's clips are left out: by the search, or by the source app.
    pub fn filtered(&self) -> bool {
        !self.query.trim().is_empty() || self.source.is_some()
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The title and image a link's page shows when it is shared: those saved, else looked
    /// for away from the UI thread, then saved.
    pub fn link_page(&self, link: &str, cx: &mut Context<Self>) -> Task<LinkPage> {
        let link = link.trim().to_owned();
        let saved = self.store.link_page(&link).unwrap_or_else(|error| {
            eprintln!("mimiq: the link's page could not be read ({error})");
            None
        });
        let checked_at = saved.as_ref().map_or(i64::MIN, |saved| saved.checked_at);
        let page = saved.map_or_else(LinkPage::default, |saved| LinkPage {
            title: saved.title,
            image: saved.image.and_then(LinkImage::saved),
        });
        if now().saturating_sub(checked_at) < LINK_PAGE_RECHECK_MS {
            return Task::ready(page);
        }
        let fetch = cx.background_executor().spawn({
            let link = link.clone();
            async move { link_page::fetch(&link) }
        });
        cx.spawn(async move |this, cx| {
            // Unreachable now, maybe not later: nothing is saved.
            let Ok(found) = fetch.await else {
                return page;
            };
            let _ = this.update(cx, |this, _| {
                let bytes = found.image.as_ref().map(|image| image.bytes.as_slice());
                this.log(
                    this.store
                        .set_link_page(&link, found.title.as_deref(), bytes, now()),
                );
            });
            found
        })
    }

    /// An image clip's full image, as PNG.
    pub fn image(&self, id: ClipId) -> Option<Vec<u8>> {
        self.store.image(id).unwrap_or_else(|error| {
            eprintln!("mimiq: the image could not be read ({error})");
            None
        })
    }

    /// An image clip's full image saved as a PNG file, named after when it was copied.
    pub fn image_file(&self, clip: &Clip) -> Option<PathBuf> {
        let png = self.image(clip.id)?;
        let name = Timestamp::from_millisecond(clip.copied_at)
            .ok()?
            .to_zoned(TimeZone::system())
            .strftime("Image %Y-%m-%d %H%M%S.png")
            .to_string();
        let path = image_files().join(name);
        let saved =
            std::fs::create_dir_all(image_files()).and_then(|()| std::fs::write(&path, png));
        if let Err(error) = saved {
            eprintln!("mimiq: the image could not be saved as a file ({error})");
            return None;
        }
        Some(path)
    }

    /// What a shown clip gives when it is dragged out to another app: its files that are still
    /// there, its image saved as a PNG file, or its text.
    pub fn drag_out(&self, id: ClipId) -> Option<DragOut> {
        let clip = self.shown.iter().find(|clip| clip.id == id)?;
        match clip.kind {
            Kind::Files => {
                let paths = files_there(clip);
                (!paths.is_empty()).then_some(DragOut::Files(paths))
            }
            Kind::Image => Some(DragOut::Files(vec![self.image_file(clip)?])),
            _ => Some(DragOut::Text(clip.content.clone())),
        }
    }

    /// Copies `text`, as if from another app: it is recorded as a copy made in Mimiq.
    pub fn copy_text(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    /// Copies an image, as PNG, as if from another app.
    pub fn copy_image(&mut self, png: Vec<u8>, cx: &mut Context<Self>) {
        put_image(png, cx);
    }

    /// Counts a paste, or a drop in another app, for the year in review.
    pub fn count_paste(&mut self, id: ClipId) {
        self.log(self.store.log_paste(id, now()));
    }

    /// Puts a clip on the clipboard, ready to paste, and moves it back on top. Of its files,
    /// only those still there: without any, the clipboard is left as it is. Whether it was put.
    pub fn write_to_clipboard(&mut self, id: ClipId, cx: &mut Context<Self>) -> bool {
        let Some(clip) = self.shown.iter().find(|clip| clip.id == id) else {
            return false;
        };
        if clip.kind == Kind::Image {
            let Some(png) = self.image(id) else {
                return false;
            };
            put_image(png, cx);
        } else if clip.kind == Kind::Files {
            let paths = files_there(clip);
            if paths.is_empty() {
                return false;
            }
            platform::write_files_to_clipboard(paths.iter().map(PathBuf::as_path));
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(clip.content.clone()));
        }
        let sequence = platform::clipboard_sequence();
        self.own_write = Some(sequence);
        self.sequence = sequence;
        self.log(self.store.touch(id, now()));
        self.reload(cx);
        cx.notify();
        true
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
            self.log(self.store.log_ignored(now()));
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
        let source = platform::clipboard_source().map(|app| {
            self.save_app_icon(&app);
            app.name
        });
        let files = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) if !paths.paths().is_empty() => Some(paths),
            _ => None,
        });
        // Files first, whose text is only their paths run together; then text: apps such as
        // Excel add a picture of what they copy.
        if let Some(files) = files {
            // They may have changed since they were last copied.
            for path in files.paths() {
                self.previews_tried.remove(&Look::File(path.clone()));
            }
            let recorded = self
                .store
                .record_files(files.paths(), source.as_deref(), now());
            self.recorded(recorded, cx);
        } else if let Some(text) = item.text().filter(|text| !text.trim().is_empty()) {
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
                    eprintln!("mimiq: a copied image could not be read");
                    return;
                };
                let _ = this.update(cx, |this, cx| {
                    let recorded = this.store.record_image(&picture, source.as_deref(), at);
                    this.recorded(recorded, cx);
                    this.read_image_texts(cx);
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
                self.log(self.store.log_copy(&recorded.clip));
                cx.emit(ClipsEvent::Copied {
                    clip: recorded.clip,
                    duplicate: recorded.duplicate,
                });
                if let Some(milestone) = self.milestone() {
                    cx.emit(ClipsEvent::Milestone(milestone));
                }
            }
            Err(error) => eprintln!("mimiq: a copy was not saved ({error})"),
        }
    }

    fn handled(&mut self, sequence: u32) {
        self.sequence = sequence;
        self.read_tries = 0;
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.collections() {
            Ok(collections) => self.collections = collections,
            Err(error) => eprintln!("mimiq: the collections could not be read ({error})"),
        }
        if let Tab::Collection(id) = self.tab
            && !self
                .collections
                .iter()
                .any(|collection| collection.id == id)
        {
            self.tab = Tab::History;
        }
        let count = match self.tab {
            Tab::History => self.store.count(),
            Tab::Collection(id) => self.store.collection_count(id),
        };
        match (self.read(0..self.wanted), count) {
            (Ok(shown), Ok(count)) => {
                self.shown = shown;
                self.count = count;
            }
            (Err(error), _) | (_, Err(error)) => {
                eprintln!("mimiq: the clips could not be read ({error})");
            }
        }
        self.look_up_shown(0, cx);
    }

    /// These `rows` of the tab, or of what matches the search.
    fn read(&self, rows: Range<usize>) -> Result<Vec<Clip>, storage::Error> {
        let (query, source) = (self.query.trim(), self.source.as_deref());
        match self.tab {
            Tab::History if !self.filtered() => self.store.recent(rows),
            Tab::History => self.store.search(query, source, rows),
            Tab::Collection(id) => self.store.collection_clips(id, query, source, rows),
        }
    }

    /// Finds the icons and draws the previews of the clips shown, from the row `from`.
    fn look_up_shown(&mut self, from: usize, cx: &mut Context<Self>) {
        self.fetch_favicons(cx);
        self.show_previews();
        let looks: Vec<_> = self.shown[from..].iter().filter_map(Look::of).collect();
        self.draw_previews(looks, cx);
    }

    /// An image file's thumbnail, as PNG, once [`Clips::read_file_images`] read it.
    pub fn file_image(&self, path: &Path) -> Option<&Arc<[u8]>> {
        self.previews.get(&Look::File(path.to_owned()))
    }

    /// Reads the thumbnails of the image files among `paths` not read yet.
    pub fn read_file_images(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let images = paths
            .into_iter()
            .filter(|path| storage::is_image_file(path))
            .map(Look::File);
        self.draw_previews(images, cx);
    }

    /// Draws the previews not drawn yet, one after another, away from the UI thread.
    fn draw_previews(&mut self, looks: impl IntoIterator<Item = Look>, cx: &mut Context<Self>) {
        let looks: Vec<_> = looks
            .into_iter()
            .filter(|look| self.previews_tried.insert(look.clone()))
            .collect();
        if looks.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            for look in looks {
                let (look, png) = cx
                    .background_executor()
                    .spawn(async move {
                        let png = look.thumbnail();
                        (look, png)
                    })
                    .await;
                let updated = this.update(cx, |this, cx| {
                    match png {
                        Some(png) => this.previews.insert(look, png.into()),
                        None => this.previews.remove(&look),
                    };
                    this.show_previews();
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn show_previews(&mut self) {
        for clip in &mut self.shown {
            clip.preview = Look::of(clip).and_then(|look| self.previews.get(&look).cloned());
        }
    }

    /// `clip` with its preview, once it was drawn.
    pub fn with_preview(&self, clip: &Clip) -> Clip {
        Clip {
            preview: Look::of(clip).and_then(|look| self.previews.get(&look).cloned()),
            ..clip.clone()
        }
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
                    let Some(png) = png.map(Arc::<[u8]>::from) else {
                        return;
                    };
                    for clip in &mut this.shown {
                        if clip.kind == Kind::Link
                            && Kind::host(&clip.content).as_deref() == Some(&*host)
                        {
                            clip.favicon = Some(png.clone());
                        }
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Saves the icon of an app copied from, once since launch: it seldom changes.
    fn save_app_icon(&mut self, app: &SourceApp) {
        if !self.app_icons_saved.insert(app.name.clone()) {
            return;
        }
        if let Some(png) = app
            .icon(APP_ICON)
            .and_then(|rgba| storage::app_icon(APP_ICON, rgba))
        {
            self.log(self.store.set_app_icon(&app.name, &png));
        }
    }

    fn log(&self, result: Result<(), storage::Error>) {
        if let Err(error) = result {
            eprintln!("mimiq: the clips were not updated ({error})");
        }
    }
}

/// The files of a `Files` clip that were not moved nor deleted since.
fn files_there(clip: &Clip) -> Vec<PathBuf> {
    Kind::paths(&clip.content)
        .filter(|path| path.exists())
        .map(PathBuf::from)
        .collect()
}

/// What a clip's preview is drawn from.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Look {
    /// The first image among the files copied.
    File(PathBuf),
    /// SVG code.
    Svg(String),
}

impl Look {
    fn of(clip: &Clip) -> Option<Self> {
        match clip.kind {
            Kind::Files => Kind::paths(&clip.content)
                .find(|path| storage::is_image_file(path))
                .map(|path| Self::File(path.to_owned())),
            Kind::Code | Kind::Text => {
                storage::is_svg_code(&clip.content).then(|| Self::Svg(clip.content.clone()))
            }
            Kind::Link | Kind::Color | Kind::Image => None,
        }
    }

    fn thumbnail(&self) -> Option<Vec<u8>> {
        match self {
            Self::File(path) => storage::file_thumbnail(path),
            Self::Svg(code) => storage::svg_thumbnail(code),
        }
    }
}

fn put_image(png: Vec<u8>, cx: &App) {
    let bitmap = storage::pixels(&png);
    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
        ImageFormat::Png,
        png,
    )));
    if let Some((width, height, rgba)) = bitmap {
        platform::add_bitmap_to_clipboard(width, height, &rgba);
    }
}

/// Unix time, in milliseconds.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}
