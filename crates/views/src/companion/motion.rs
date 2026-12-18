//! Spring presets of the companion, one per role (mass 1).

use gpui::SpringConfig;

const fn spring(stiffness: f32, damping: f32) -> SpringConfig {
    SpringConfig::new(stiffness, damping, 1.)
}

pub const BODY: SpringConfig = spring(380., 24.);
pub const JELLY: SpringConfig = spring(520., 14.);
pub const GULP: SpringConfig = spring(900., 40.);
pub const PANEL: SpringConfig = spring(240., 24.);
// Critically damped: the body shrinks back without overshooting its compact size.
pub const SHRINK: SpringConfig = spring(650., 51.);
pub const TRAVEL: SpringConfig = spring(200., 21.);
pub const EYES: SpringConfig = spring(320., 22.);
pub const MORPH: SpringConfig = spring(360., 26.);
pub const BLINK: SpringConfig = spring(1400., 52.);
pub const LOOK: SpringConfig = spring(110., 17.);
pub const POP: SpringConfig = spring(600., 20.);
pub const LIST: SpringConfig = spring(420., 32.);
pub const FAST: SpringConfig = spring(700., 50.);
pub const SPIN: SpringConfig = spring(220., 19.);
pub const SHAKE: SpringConfig = spring(900., 14.);
/// Undamped and soft, aimed past where it lands: a fall that keeps speeding up.
pub const FALL: SpringConfig = spring(30., 0.);
/// Falls slower than `FALL`: a drop's tail, lagging behind it.
pub const DRIP: SpringConfig = spring(15., 0.);
/// Critically damped: a figure counting up, and its bars growing.
pub const COUNT: SpringConfig = spring(22., 9.4);
/// The instant flattening of an impact.
pub const SPLAT: SpringConfig = spring(2200., 60.);
/// Dozing off.
pub const SLOW: SpringConfig = spring(60., 14.);
/// Critically damped: the list glides to where the wheel sends it, without bouncing.
pub const SCROLL: SpringConfig = spring(260., 32.);
/// A clip's row growing into its details, and back.
pub const PAGE: SpringConfig = spring(320., 30.);
/// The list sliding in when another tab is shown.
pub const TAB: SpringConfig = spring(460., 38.);
/// Critically damped: the panel slides onto the screen without its edge going past it.
pub const SLIDE: SpringConfig = spring(240., 31.);
