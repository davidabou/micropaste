mod app_window;
mod clipboard;
mod drag;
mod icon;
mod mouse;
mod ocr;
mod overlay;
mod paste;
mod shell;
mod startup;
mod tray;

pub use app_window::AppWindow;
pub use clipboard::{
    add_bitmap_to_clipboard, clipboard_is_private, clipboard_sequence, clipboard_source,
    write_files_to_clipboard,
};
pub use drag::drag_out;
pub(crate) use icon::app_icon;
pub use icon::set_window_icon;
pub use mouse::primary_button_down;
pub use ocr::{longest_readable_side, read_text};
pub use overlay::Overlay;
pub use paste::send_paste;
pub use shell::{open, reveal};
pub use startup::{launches_at_startup, set_launch_at_startup};
pub use tray::Tray;
