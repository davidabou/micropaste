//! Every animated value of the companion, each one its own spring. Actions change targets and
//! kick velocities, so any action can interrupt another without a jump.

use gpui::SharedString;
use ui::{Metrics, Spring};

use super::eye::Eye;
use super::motion;

// The eyes in the 200-unit design of the compact companion.
pub(super) const DESIGN: f32 = 200.;
pub(super) const CORNER: f32 = 52.;
pub(super) const EYE_X: [f32; 2] = [-138., -62.];
pub(super) const EYE_Y: f32 = -58.;
pub(super) const EYE_RADIUS: f32 = 32.;
// In the panel, the eyes sit at the right of the header.
const PANEL_EYE_X: [f32; 2] = [-47., -25.];
const PANEL_EYE_TOP: f32 = 26.;
const PANEL_EYE_RADIUS: f32 = 6.5;
// Where panel items come from, below their place.
const REVEAL_FROM: f32 = 8.;
// The bubble pops up from below, a little small, and leaves upwards.
const BUBBLE_RISE: f32 = 8.;
const BUBBLE_FROM: f32 = 0.88;
const BUBBLE_LEAVE: f32 = -4.;

/// Sizes and eye positions of both poses, relative to the body's bottom-right corner.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub companion: f32,
    pub companion_radius: f32,
    pub panel: [f32; 2],
    /// The body's bottom-right corner in the window, which also holds room for overshoot.
    pub anchor: [f32; 2],
    pub panel_radius: f32,
    pub eyes: [[f32; 2]; 2],
    pub eye_radius: f32,
    pub panel_eyes: [[f32; 2]; 2],
    pub panel_eye_radius: f32,
}

impl Geometry {
    pub fn new(metrics: &Metrics) -> Self {
        let companion = f32::from(metrics.companion);
        let unit = companion / DESIGN;
        let panel = [
            f32::from(metrics.panel.width),
            f32::from(metrics.panel.height),
        ];
        Self {
            companion,
            companion_radius: CORNER * unit,
            panel,
            anchor: panel.map(|side| side + f32::from(metrics.overshoot)),
            panel_radius: f32::from(metrics.panel_radius),
            eyes: EYE_X.map(|x| [x * unit, EYE_Y * unit]),
            eye_radius: EYE_RADIUS * unit,
            panel_eyes: PANEL_EYE_X.map(|x| [x, -(panel[1] - PANEL_EYE_TOP)]),
            panel_eye_radius: PANEL_EYE_RADIUS,
        }
    }
}

pub struct Body {
    pub width: Spring,
    pub height: Spring,
    pub radius: Spring,
    pub x: Spring,
    pub y: Spring,
    /// Degrees, around the bottom centre.
    pub rotation: Spring,
    /// Squash and stretch, around the bottom centre.
    pub scale_x: Spring,
    pub scale_y: Spring,
}

/// A panel item that fades in while rising to its place.
pub struct Reveal {
    pub opacity: Spring,
    pub offset: Spring,
}

impl Reveal {
    fn hidden() -> Self {
        Self {
            opacity: Spring::new(0., motion::LIST),
            offset: Spring::new(REVEAL_FROM, motion::LIST),
        }
    }

    pub fn show(&mut self) {
        self.opacity.to_with(1., motion::LIST);
        self.offset.to_with(0., motion::LIST);
    }

    pub fn hide(&mut self) {
        self.opacity.to_with(0., motion::FAST);
        self.offset
            .to_with(self.offset.target() + REVEAL_FROM, motion::LIST);
    }

    /// Starts again from below, hidden.
    pub fn reset(&mut self, from: f32) {
        self.opacity.jump(0.);
        self.offset.jump(from);
    }
}

/// The word bubble above the compact companion.
pub struct Bubble {
    pub text: SharedString,
    /// Seconds before it leaves.
    left: f32,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
}

impl Bubble {
    pub fn show(&mut self, text: impl Into<SharedString>, ms: f32) {
        self.text = text.into();
        self.left = ms / 1000.;
        self.opacity.to_with(1., motion::FAST);
        self.y.jump(BUBBLE_RISE);
        self.y.to_with(0., motion::POP);
        self.scale.jump(BUBBLE_FROM);
        self.scale.to_with(1., motion::POP);
    }

    pub fn hide(&mut self) {
        self.left = 0.;
        self.opacity.to_with(0., motion::FAST);
        self.y.to_with(BUBBLE_LEAVE, motion::POP);
    }

    fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.hide();
            }
        }
    }
}

pub struct Rig {
    pub geometry: Geometry,
    pub body: Body,
    pub eyes: [Eye; 2],
    pub eye_scale: Spring,
    pub look: [Spring; 2],
    /// Where the eyes look while an action directs them, from -1 to 1 on each axis.
    pub look_override: Option<[f32; 2]>,
    pub header: Reveal,
    pub search: Reveal,
    pub rows: Vec<Reveal>,
    pub footer: Reveal,
    /// How far the clip list is scrolled down, in pixels.
    pub scroll: Spring,
    pub scrollbar: Spring,
    /// From 0 (awake) to 1 (asleep): deepens and slows the breathing.
    pub sleep: Spring,
    /// Moves the whole companion off its anchor, while the window moves to make room for the
    /// panel.
    pub shift: [Spring; 2],
    pub bubble: Bubble,
}

impl Rig {
    pub fn compact(geometry: Geometry, rows: usize) -> Self {
        let spring = |value, config| Spring::new(value, config);
        Self {
            geometry,
            body: Body {
                width: spring(geometry.companion, motion::PANEL),
                height: spring(geometry.companion, motion::PANEL),
                radius: spring(geometry.companion_radius, motion::PANEL),
                x: spring(0., motion::BODY),
                y: spring(0., motion::BODY),
                rotation: spring(0., motion::BODY),
                scale_x: spring(1., motion::JELLY),
                scale_y: spring(1., motion::JELLY),
            },
            eyes: geometry
                .eyes
                .map(|centre| Eye::new(centre, geometry.eye_radius)),
            eye_scale: spring(1., motion::POP),
            look: [spring(0., motion::LOOK), spring(0., motion::LOOK)],
            look_override: None,
            header: Reveal::hidden(),
            search: Reveal::hidden(),
            rows: (0..rows).map(|_| Reveal::hidden()).collect(),
            footer: Reveal::hidden(),
            scroll: spring(0., motion::SCROLL),
            scrollbar: spring(0., motion::FAST),
            sleep: spring(0., motion::SLOW),
            shift: [spring(0., motion::SLIDE), spring(0., motion::SLIDE)],
            bubble: Bubble {
                text: SharedString::default(),
                left: 0.,
                y: spring(BUBBLE_RISE, motion::POP),
                scale: spring(BUBBLE_FROM, motion::POP),
                opacity: spring(0., motion::FAST),
            },
        }
    }

    /// From 0 (compact) to 1 (panel), following the body's height.
    pub fn panelness(&self) -> f32 {
        let compact = self.geometry.companion;
        ((self.body.height.value() - compact) / (self.geometry.panel[1] - compact)).clamp(0., 1.)
    }

    pub fn step(&mut self, dt: f32) {
        self.bubble.step(dt);
        self.for_each_spring(&mut |spring| {
            spring.step(dt);
        });
    }

    fn for_each_spring(&mut self, f: &mut impl FnMut(&mut Spring)) {
        let body = &mut self.body;
        for spring in [
            &mut body.width,
            &mut body.height,
            &mut body.radius,
            &mut body.x,
            &mut body.y,
            &mut body.rotation,
            &mut body.scale_x,
            &mut body.scale_y,
            &mut self.eye_scale,
            &mut self.scroll,
            &mut self.scrollbar,
            &mut self.sleep,
            &mut self.bubble.y,
            &mut self.bubble.scale,
            &mut self.bubble.opacity,
        ] {
            f(spring);
        }
        self.look.iter_mut().for_each(&mut *f);
        self.shift.iter_mut().for_each(&mut *f);
        for eye in &mut self.eyes {
            eye.for_each_spring(f);
        }
        let reveals = [&mut self.header, &mut self.search, &mut self.footer]
            .into_iter()
            .chain(self.rows.iter_mut());
        for reveal in reveals {
            f(&mut reveal.opacity);
            f(&mut reveal.offset);
        }
    }
}
