//! OS integration: the companion's overlay window, the foreground app, sending a paste.
//! Windows only for now; on other systems every call does nothing.

#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use fallback::{AppWindow, Overlay, primary_button_down, send_paste};

#[cfg(windows)]
pub use crate::windows::{AppWindow, Overlay, primary_button_down, send_paste};
