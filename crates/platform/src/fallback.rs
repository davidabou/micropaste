use gpui::{Pixels, Point, Window};

pub struct Overlay;

impl Overlay {
    pub fn attach(_window: &Window) -> Self {
        Self
    }

    pub fn cursor(&self, _scale: f32) -> Option<Point<Pixels>> {
        None
    }

    pub fn set_click_through(&self, _through: bool) {}

    pub fn set_activatable(&self, _activatable: bool) {}

    pub fn activate(&self) -> bool {
        false
    }

    pub fn foreground_app(&self) -> Option<AppWindow> {
        None
    }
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

    pub fn app_name(self) -> Option<String> {
        None
    }
}

pub fn clipboard_sequence() -> u32 {
    0
}

pub fn clipboard_is_private() -> bool {
    false
}

pub fn clipboard_source() -> Option<String> {
    None
}

pub fn send_paste() -> bool {
    false
}

pub fn primary_button_down() -> bool {
    false
}
