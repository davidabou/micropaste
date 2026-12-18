use gpui::{Bounds, Pixels, Point, Window, point, px};

pub struct Overlay;

impl Overlay {
    pub fn attach(_window: &Window) -> Self {
        Self
    }

    pub fn cursor(&self, _scale: f32) -> Option<Point<Pixels>> {
        None
    }

    pub fn work_area(&self, _at: Point<Pixels>, _scale: f32) -> Option<Bounds<Pixels>> {
        None
    }

    pub fn move_by(&self, _delta: Point<Pixels>, _scale: f32) -> Point<Pixels> {
        point(px(0.), px(0.))
    }

    pub fn set_click_through(&self, _through: bool) {}

    pub fn set_activatable(&self, _activatable: bool) {}

    pub fn activate(&self) -> bool {
        false
    }

    pub fn foreground_app(&self) -> Option<AppWindow> {
        None
    }

    pub fn full_screen_app_in_front(&self) -> bool {
        false
    }

    pub fn set_visible(&self, _visible: bool) {}
}

pub fn drag_out(_what: &crate::DragOut) -> bool {
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppWindow;

impl AppWindow {
    pub fn activate(self) -> bool {
        false
    }

    pub fn is_foreground(self) -> bool {
        false
    }

    pub fn source_app(self) -> Option<crate::SourceApp> {
        None
    }
}

pub fn add_bitmap_to_clipboard(_width: u32, _height: u32, _rgba: &[u8]) {}

pub fn write_files_to_clipboard<'a>(_paths: impl IntoIterator<Item = &'a std::path::Path>) {}

pub fn clipboard_sequence() -> u32 {
    0
}

pub fn clipboard_is_private() -> bool {
    false
}

pub fn clipboard_source() -> Option<crate::SourceApp> {
    None
}

pub(crate) fn app_icon(
    _executable: &std::path::Path,
    _app_id: Option<&str>,
    _size: u32,
) -> Option<Vec<u8>> {
    None
}

pub fn open(_target: &std::ffi::OsStr) -> bool {
    false
}

pub fn reveal(_paths: &[&std::path::Path]) -> bool {
    false
}

pub fn send_paste() -> bool {
    false
}

pub fn primary_button_down() -> bool {
    false
}

pub struct Tray;

impl Tray {
    pub fn new(
        _tooltip: &str,
        _pixels: impl FnOnce(u32) -> Vec<u8>,
        _items: Vec<crate::TrayItem>,
    ) -> Option<(
        Self,
        futures::channel::mpsc::UnboundedReceiver<crate::TrayEvent>,
    )> {
        None
    }
}

pub fn launches_at_startup() -> bool {
    false
}

pub fn set_launch_at_startup(_launch: bool) -> bool {
    false
}

pub fn set_window_icon(_window: &Window, _pixels: impl Fn(u32) -> Vec<u8>) {}

pub fn longest_readable_side() -> Option<u32> {
    None
}

pub fn read_text(_width: u32, _height: u32, _gray: &[u8]) -> Option<String> {
    None
}
