//! Spring presets of the companion, one per role (mass 1).

use gpui::SpringConfig;

const fn spring(stiffness: f32, damping: f32) -> SpringConfig {
    SpringConfig::new(stiffness, damping, 1.)
}

pub const BODY: SpringConfig = spring(380., 24.);
pub const JELLY: SpringConfig = spring(520., 14.);
pub const GULP: SpringConfig = spring(900., 40.);
pub const PANEL: SpringConfig = spring(240., 24.);
pub const LAND: SpringConfig = spring(300., 23.);
pub const TRAVEL: SpringConfig = spring(200., 21.);
pub const EYES: SpringConfig = spring(320., 22.);
pub const MORPH: SpringConfig = spring(360., 26.);
pub const BLINK: SpringConfig = spring(1400., 52.);
pub const LOOK: SpringConfig = spring(110., 17.);
pub const POP: SpringConfig = spring(600., 20.);
pub const LIST: SpringConfig = spring(420., 32.);
pub const FAST: SpringConfig = spring(700., 50.);
pub const SPIN: SpringConfig = spring(220., 19.);
