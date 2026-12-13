//! The user's settings: saved in the database, and applied by whoever observes them.

use gpui::{App, AppContext, Context, Entity, Global};
use storage::Store;

const VOLUME: &str = "volume";
const SLEEP_AFTER: &str = "sleep_after";
const KEEP_HISTORY_DAYS: &str = "keep_history_days";
const FOREVER: &str = "forever";
const NEVER: &str = "never";

pub struct Settings {
    store: Store,
    volume: f32,
    sleep_after: Option<u32>,
    keep_history_days: Option<u32>,
    launch_at_startup: bool,
}

struct GlobalSettings(Entity<Settings>);

impl Global for GlobalSettings {}

pub(crate) fn init(cx: &mut App) -> Entity<Settings> {
    let settings = cx.new(|_| Settings::load(crate::open_store()));
    cx.set_global(GlobalSettings(settings.clone()));
    settings
}

impl Settings {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalSettings>().0.clone()
    }

    fn load(store: Store) -> Self {
        let read = |key| store.setting(key).ok().flatten();
        let number = |key, default: f32| -> f32 {
            read(key)
                .and_then(|value| value.parse().ok())
                .unwrap_or(default)
        };
        let keep_history_days = match read(KEEP_HISTORY_DAYS) {
            Some(value) if value != FOREVER => value.parse().ok(),
            _ => None,
        };
        Self {
            volume: number(VOLUME, 1.).clamp(0., 1.),
            sleep_after: match read(SLEEP_AFTER) {
                Some(value) if value == NEVER => None,
                value => Some(value.and_then(|value| value.parse().ok()).unwrap_or(20)),
            },
            keep_history_days,
            launch_at_startup: platform::launches_at_startup(),
            store,
        }
    }

    /// From 0 (muted) to 1.
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Seconds without activity before the companion dozes off: never when `None`.
    pub fn sleep_after(&self) -> Option<u32> {
        self.sleep_after
    }

    /// How many days the history keeps a clip after its last copy, favorites aside: forever
    /// when `None`.
    pub fn keep_history_days(&self) -> Option<u32> {
        self.keep_history_days
    }

    /// Read from Windows, which keeps it.
    pub fn launch_at_startup(&self) -> bool {
        self.launch_at_startup
    }

    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.volume = volume.clamp(0., 1.);
        self.save(VOLUME, &self.volume.to_string(), cx);
    }

    pub fn set_sleep_after(&mut self, seconds: Option<u32>, cx: &mut Context<Self>) {
        self.sleep_after = seconds;
        let value = seconds.map_or_else(|| NEVER.to_owned(), |seconds| seconds.to_string());
        self.save(SLEEP_AFTER, &value, cx);
    }

    pub fn set_keep_history_days(&mut self, days: Option<u32>, cx: &mut Context<Self>) {
        self.keep_history_days = days;
        let value = days.map_or_else(|| FOREVER.to_owned(), |days| days.to_string());
        self.save(KEEP_HISTORY_DAYS, &value, cx);
    }

    pub fn set_launch_at_startup(&mut self, launch: bool, cx: &mut Context<Self>) {
        if !platform::set_launch_at_startup(launch) {
            eprintln!("micropaste: the launch at startup could not be changed");
        }
        self.launch_at_startup = platform::launches_at_startup();
        cx.notify();
    }

    fn save(&self, key: &str, value: &str, cx: &mut Context<Self>) {
        if let Err(error) = self.store.set_setting(key, value) {
            eprintln!("micropaste: the {key} setting was not saved ({error})");
        }
        cx.notify();
    }
}
