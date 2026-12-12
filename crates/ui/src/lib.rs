//! Design system: theme, metrics, and the motion primitives every view shares.

mod spring;
mod theme;

pub use spring::Spring;
pub use theme::{ActiveTheme, Colors, Metrics, Theme};

pub fn init(cx: &mut gpui::App) {
    cx.set_global(Theme::dark());
}
