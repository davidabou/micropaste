//! OS integration: the companion's overlay window, the foreground app, the clipboard, sending
//! a paste.
//! Windows only for now; on other systems every call does nothing.

#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use fallback::{
    AppWindow, Overlay, Tray, add_bitmap_to_clipboard, clipboard_is_private, clipboard_sequence,
    clipboard_source, launches_at_startup, primary_button_down, send_paste, set_launch_at_startup,
    set_window_icon,
};

#[cfg(windows)]
pub use crate::windows::{
    AppWindow, Overlay, Tray, add_bitmap_to_clipboard, clipboard_is_private, clipboard_sequence,
    clipboard_source, launches_at_startup, primary_button_down, send_paste, set_launch_at_startup,
    set_window_icon,
};

/// An entry of the tray icon's menu.
#[derive(Clone, Copy, Debug)]
pub enum TrayItem {
    Action(&'static str),
    Separator,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayEvent {
    /// The icon was clicked, or chosen with the keyboard.
    Click,
    /// The menu's item at this index was chosen.
    Menu(usize),
}
