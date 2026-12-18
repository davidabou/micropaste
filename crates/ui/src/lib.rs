//! Design system: theme, metrics, the motion primitives every view shares, the text input and
//! the settings controls, the slider among them.

mod checkers;
mod controls;
mod fonts;
mod icons;
mod slider;
mod spring;
mod text_input;
mod theme;

pub use checkers::checkers;
pub use controls::{ButtonStyle, button, segmented, switch};
pub use fonts::OUTFIT;
pub use icons::{Assets, IconName, icon};
pub use slider::{Slider, SliderEvent};
pub use spring::Spring;
pub use text_input::{TextInput, TextInputEvent};
pub use theme::{ActiveTheme, Colors, Metrics, Theme};

pub fn init(cx: &mut gpui::App) {
    fonts::load(cx);
    text_input::bind_keys(cx);
    cx.set_global(Theme::dark());
}
