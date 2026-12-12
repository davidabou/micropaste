//! Design system: theme, metrics, and the motion primitives every view shares.

mod fonts;
mod icons;
mod spring;
mod theme;

pub use icons::{Assets, IconName, icon};
pub use spring::Spring;
pub use theme::{ActiveTheme, Colors, Metrics, Theme};

pub fn init(cx: &mut gpui::App) {
    fonts::load(cx);
    cx.set_global(Theme::dark());
}
