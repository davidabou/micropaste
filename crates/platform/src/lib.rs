//! OS integration: the companion's overlay window, the foreground app, the clipboard, sending
//! a paste, dragging a clip out to another app, opening links and files.
//! Windows only for now; on other systems every call does nothing.

#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use fallback::{
    AppWindow, Overlay, Tray, add_bitmap_to_clipboard, clipboard_is_private, clipboard_sequence,
    clipboard_source, drag_out, launches_at_startup, longest_readable_side, open,
    primary_button_down, read_text, reveal, send_paste, set_launch_at_startup, set_window_icon,
    write_files_to_clipboard,
};

#[cfg(windows)]
use crate::windows::app_icon;
#[cfg(windows)]
pub use crate::windows::{
    AppWindow, Overlay, Tray, add_bitmap_to_clipboard, clipboard_is_private, clipboard_sequence,
    clipboard_source, drag_out, launches_at_startup, longest_readable_side, open,
    primary_button_down, read_text, reveal, send_paste, set_launch_at_startup, set_window_icon,
    write_files_to_clipboard,
};
#[cfg(not(windows))]
use fallback::app_icon;

/// What a clip dragged out to another app gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DragOut {
    Text(String),
    /// Files where they are: dropped, they are copied, never moved.
    Files(Vec<std::path::PathBuf>),
}

/// The app a copy came from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceApp {
    /// Its display name ("Notepad", "Microsoft Edge"), else its executable's name.
    pub name: String,
    executable: std::path::PathBuf,
    /// A packaged app's ID, such as a Store app's: its icon is in its package, not its
    /// executable.
    app_id: Option<String>,
}

impl SourceApp {
    /// Its icon, `size` pixels square, as RGBA rows.
    pub fn icon(&self, size: u32) -> Option<Vec<u8>> {
        app_icon(&self.executable, self.app_id.as_deref(), size)
    }
}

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
