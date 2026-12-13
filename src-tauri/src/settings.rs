use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::db::{self, Db};
use crate::{background, win_shortcut};

const SHORTCUT_KEY: &str = "shortcut";
const CLICK_ACTION_KEY: &str = "click_action";
const RETENTION_KEY: &str = "retention_days";
const LAYOUT_KEY: &str = "layout";
const LAUNCH_AT_STARTUP_KEY: &str = "launch_at_startup";
const HIDE_ON_BLUR_KEY: &str = "hide_on_blur";
const WINDOW_SIZE_KEY: &str = "window_size";
const WINDOW_POSITION_KEY: &str = "window_position";
const POSITION_MODE_KEY: &str = "position_mode";
const LAYOUTS: [&str; 2] = ["grid", "list"];
const CLICK_ACTIONS: [&str; 2] = ["copy", "paste"];
const POSITION_MODES: [&str; 2] = ["last", "mouse"];
const DEFAULT_SHORTCUT: &str = "Super+V";
const DEFAULT_RETENTION_DAYS: u32 = 30;
const KEEP_FOREVER: &str = "forever";

/// While the settings record a new shortcut, pressing the current one must not hide the window.
pub static RECORDING_SHORTCUT: AtomicBool = AtomicBool::new(false);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    shortcut: String,
    click_action: String,
    retention_days: Option<u32>,
    launch_at_startup: bool,
    hide_on_blur: bool,
    position_mode: String,
    /// `None` until chosen once.
    layout: Option<String>,
}

pub fn get(app: &AppHandle) -> Settings {
    Settings {
        shortcut: shortcut(app),
        click_action: click_action(app),
        retention_days: retention_days(app),
        launch_at_startup: app.autolaunch().is_enabled().unwrap_or(false),
        hide_on_blur: hide_on_blur(app),
        position_mode: position_mode(app),
        layout: read(app, LAYOUT_KEY).filter(|layout| LAYOUTS.contains(&layout.as_str())),
    }
}

fn read(app: &AppHandle, key: &str) -> Option<String> {
    let db = app.state::<Db>();
    let conn = db.conn();
    db::setting(&conn, key).ok().flatten()
}

fn write(app: &AppHandle, key: &str, value: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let conn = db.conn();
    db::set_setting(&conn, key, value).map_err(|e| e.to_string())
}

pub fn shortcut(app: &AppHandle) -> String {
    read(app, SHORTCUT_KEY).unwrap_or_else(|| DEFAULT_SHORTCUT.to_string())
}

/// What a click on a clip does: `copy` or `paste` into the app used last.
pub fn click_action(app: &AppHandle) -> String {
    read(app, CLICK_ACTION_KEY)
        .filter(|action| CLICK_ACTIONS.contains(&action.as_str()))
        .unwrap_or_else(|| "copy".to_string())
}

pub fn set_click_action(app: &AppHandle, action: &str) -> Result<(), String> {
    if !CLICK_ACTIONS.contains(&action) {
        return Err("Unknown click action".into());
    }
    write(app, CLICK_ACTION_KEY, action)
}

/// On by default: a popup clicked away should not stay above other apps.
pub fn hide_on_blur(app: &AppHandle) -> bool {
    read(app, HIDE_ON_BLUR_KEY).is_none_or(|value| value != "false")
}

pub fn set_hide_on_blur(app: &AppHandle, enabled: bool) -> Result<(), String> {
    write(app, HIDE_ON_BLUR_KEY, &enabled.to_string())
}

/// The last window size, in logical pixels.
pub fn window_size(app: &AppHandle) -> Option<(u32, u32)> {
    let value = read(app, WINDOW_SIZE_KEY)?;
    let (width, height) = value.split_once('x')?;
    let width: u32 = width.parse().ok()?;
    let height: u32 = height.parse().ok()?;
    if !(600..=10000).contains(&width) || !(300..=10000).contains(&height) {
        return None;
    }
    Some((width, height))
}

pub fn set_window_size(app: &AppHandle, width: u32, height: u32) -> Result<(), String> {
    if !(600..=10000).contains(&width) || !(300..=10000).contains(&height) {
        return Err("Window size out of range".into());
    }
    write(app, WINDOW_SIZE_KEY, &format!("{width}x{height}"))
}

pub fn window_position(app: &AppHandle) -> Option<(i32, i32)> {
    let value = read(app, WINDOW_POSITION_KEY)?;
    let (x, y) = value.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

pub fn set_window_position(app: &AppHandle, x: i32, y: i32) -> Result<(), String> {
    write(app, WINDOW_POSITION_KEY, &format!("{x},{y}"))
}

/// `last` reopens where the window was, `mouse` shows it next to the pointer.
pub fn position_mode(app: &AppHandle) -> String {
    match read(app, POSITION_MODE_KEY).as_deref() {
        Some("mouse" | "caret") => "mouse".to_string(),
        _ => "last".to_string(),
    }
}

pub fn set_position_mode(app: &AppHandle, mode: &str) -> Result<(), String> {
    let mode = if mode == "caret" { "mouse" } else { mode };
    if !POSITION_MODES.contains(&mode) {
        return Err("Unknown position mode".into());
    }
    write(app, POSITION_MODE_KEY, mode)
}

/// `None` keeps the history forever.
pub fn retention_days(app: &AppHandle) -> Option<u32> {
    match read(app, RETENTION_KEY) {
        None => Some(DEFAULT_RETENTION_DAYS),
        Some(value) => value.parse().ok(),
    }
}

pub fn set_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    let new = Shortcut::from_str(shortcut).map_err(|_| "This shortcut isn’t supported".to_string())?;
    if new.mods.is_empty() {
        return Err("Add Ctrl, Alt, Shift or Win".into());
    }
    let current = self::shortcut(app);
    if Shortcut::from_str(&current).is_ok_and(|current| current == new) {
        return Ok(());
    }
    release_shortcut(app, &current);
    if let Err(e) = register_shortcut(app, shortcut) {
        let _ = register_shortcut(app, &current);
        return Err(e);
    }
    write(app, SHORTCUT_KEY, shortcut)?;
    background::show_shortcut_in_tray(app, shortcut);
    Ok(())
}

/// Shortcuts with Win go through a keyboard hook: Explorer keeps most of them for itself.
pub fn register_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    if win_shortcut::uses_win(shortcut) {
        return win_shortcut::set_target(Some(shortcut));
    }
    app.global_shortcut().register(shortcut).map_err(|_| "Another app already uses this shortcut".into())
}

fn release_shortcut(app: &AppHandle, shortcut: &str) {
    if win_shortcut::uses_win(shortcut) {
        let _ = win_shortcut::set_target(None);
    } else {
        let _ = app.global_shortcut().unregister(shortcut);
    }
}

pub fn set_retention_days(app: &AppHandle, days: Option<u32>) -> Result<(), String> {
    let value = days.map_or_else(|| KEEP_FOREVER.to_string(), |days| days.to_string());
    write(app, RETENTION_KEY, &value)
}

pub fn set_layout(app: &AppHandle, layout: &str) -> Result<(), String> {
    if !LAYOUTS.contains(&layout) {
        return Err("Unknown layout".into());
    }
    write(app, LAYOUT_KEY, layout)
}

pub fn set_launch_at_startup(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    if enabled { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())?;
    let enabled = launcher.is_enabled().unwrap_or(enabled);
    let _ = write(app, LAUNCH_AT_STARTUP_KEY, &enabled.to_string());
    background::show_launch_at_startup_in_tray(app, enabled);
    Ok(enabled)
}

/// On by default. The uninstaller, which an upgrade also runs, deletes the startup entry:
/// bring it back unless turned off in the app. Installed builds only: a dev build would
/// register its temporary executable.
pub fn restore_launch_at_startup(app: &AppHandle) {
    if cfg!(debug_assertions)
        || read(app, LAUNCH_AT_STARTUP_KEY).is_some_and(|value| value == "false")
        || has_startup_entry(app)
    {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        let _ = write(app, LAUNCH_AT_STARTUP_KEY, "true");
    }
}

/// Only the `Run` value: turned off in the Task Manager, the entry stays there and must stay off.
#[cfg(windows)]
fn has_startup_entry(app: &AppHandle) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_ANY, RegGetValueW};
    use windows::core::{HSTRING, w};

    let name = HSTRING::from(app.package_info().name.as_str());
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            &name,
            RRF_RT_ANY,
            None,
            None,
            None,
        )
    };
    result.is_ok()
}

#[cfg(not(windows))]
fn has_startup_entry(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

pub fn set_recording_shortcut(recording: bool) {
    RECORDING_SHORTCUT.store(recording, Ordering::Relaxed);
}
