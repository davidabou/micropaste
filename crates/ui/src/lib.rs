//! Design system: theme, metrics, the motion primitives every view shares, and the text input.

mod fonts;
mod icons;
mod spring;
mod text_input;
mod theme;

pub use icons::{Assets, IconName, icon};
pub use spring::Spring;
pub use text_input::{TextInput, TextInputEvent};
pub use theme::{ActiveTheme, Colors, Metrics, Theme};

pub fn init(cx: &mut gpui::App) {
    fonts::load(cx);
    text_input::bind_keys(cx);
    cx.set_global(Theme::dark());
}
