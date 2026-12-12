//! OS integration: the companion's overlay window, the foreground app, the clipboard, sending
//! a paste.
//! Windows only for now; on other systems every call does nothing.

#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use fallback::{
    AppWindow, Overlay, clipboard_is_private, clipboard_sequence, clipboard_source,
    primary_button_down, send_paste,
};

#[cfg(windows)]
pub use crate::windows::{
    AppWindow, Overlay, clipboard_is_private, clipboard_sequence, clipboard_source,
    primary_button_down, send_paste,
};
