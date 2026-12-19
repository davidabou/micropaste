//! Every animated value of the companion, each one its own spring. Actions change targets and
//! kick velocities, so any action can interrupt another without a jump.

use gpui::SharedString;
use state::{Clip, ClipId};
use ui::{Metrics, Spring};

use super::celebrate::Confetti;
use super::eye::Eye;
use super::mimic::Tint;
use super::motion;
use super::outfit::Wardrobe;
use super::snow::Snow;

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
/// Showing another clip, it swells a little.
const BUBBLE_FLIP_KICK: f32 = 1.5;
// The "+1" over a tab pops up from it, stays a moment, then drifts up as it fades.
const PLUS_ONE_RISE: f32 = -14.;
const PLUS_ONE_FROM: f32 = 0.5;
const PLUS_ONE_LEAVE: f32 = -8.;
const PLUS_ONE_FOR: f32 = 0.55;
/// A tab taking a clip swells by about a sixth: the velocity kick on its scale.
const SWELL_KICK: f32 = 6.;
/// How far a clip taken out drops as it crumples.
const LEAVE_DROP: f32 = 6.;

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

/// The tab a clip was just dropped on, swelling with it, then settling back.
pub struct Swell {
    pub tab: Option<usize>,
    /// How much bigger it is, as a share of its size.
    pub grow: Spring,
}

impl Swell {
    pub fn show(&mut self, tab: usize) {
        self.tab = Some(tab);
        self.grow.jump(0.);
        self.grow.kick(SWELL_KICK);
    }

    /// The tab's scale, 1 at rest.
    pub fn scale(&self, tab: usize) -> f32 {
        if self.tab == Some(tab) {
            1. + self.grow.value()
        } else {
            1.
        }
    }
}

/// The "+1" over the tab a clip was just dropped on.
pub struct PlusOne {
    /// The collection's number.
    pub tab: Option<usize>,
    /// Seconds before it leaves.
    left: f32,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
}

impl PlusOne {
    pub fn show(&mut self, tab: usize) {
        self.tab = Some(tab);
        self.left = PLUS_ONE_FOR;
        self.opacity.jump(1.);
        self.y.jump(0.);
        self.y.to_with(PLUS_ONE_RISE, motion::POP);
        self.scale.jump(PLUS_ONE_FROM);
        self.scale.to_with(1., motion::POP);
    }

    fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.opacity.to_with(0., motion::LIST);
                self.y.to_with(PLUS_ONE_RISE + PLUS_ONE_LEAVE, motion::LIST);
            }
        }
    }
}

/// A clip taken out of the list, crumpling up where it was as it fades.
pub struct Leaving {
    /// The clip, and its row's top in the list.
    pub clip: Option<(Clip, f32)>,
    /// From 0 to 1 as it crumples in from the sides.
    pub squeeze: Spring,
    pub drop: Spring,
    pub opacity: Spring,
}

impl Leaving {
    pub fn show(&mut self, clip: Clip, top: f32) {
        self.clip = Some((clip, top));
        self.squeeze.jump(0.);
        self.squeeze.to(1.);
        self.drop.jump(0.);
        self.drop.to(LEAVE_DROP);
        self.opacity.jump(1.);
        self.opacity.to(0.);
    }

    fn step(&mut self) {
        if self.clip.is_some() && self.opacity.value() < 0.01 {
            self.clip = None;
        }
    }
}

/// A deleted collection's tab, closing up in its place among the tabs.
pub struct Closing {
    pub tab: Option<ClosedTab>,
    /// From 1 (its full width) to 0.
    pub open: Spring,
}

pub struct ClosedTab {
    pub name: SharedString,
    /// Its place among the collections after History.
    pub index: usize,
    pub width: f32,
    pub active: bool,
}

impl Closing {
    pub fn show(&mut self, tab: ClosedTab) {
        self.tab = Some(tab);
        self.open.jump(1.);
        self.open.to(0.);
    }

    fn step(&mut self) {
        if self.tab.is_some() && self.open.value() < 0.01 {
            self.tab = None;
        }
    }
}

/// The trash of the row hovered coming in, and of the one left going out.
pub struct Hover {
    current: (Option<ClipId>, Spring),
    previous: (Option<ClipId>, Spring),
}

impl Hover {
    pub fn enter(&mut self, clip: ClipId) {
        if self.current.0 != Some(clip) {
            std::mem::swap(&mut self.current, &mut self.previous);
            self.previous.1.to(0.);
            self.current.0 = Some(clip);
            self.current.1.jump(0.);
        }
        self.current.1.to(1.);
    }

    pub fn leave(&mut self, clip: ClipId) {
        if self.current.0 == Some(clip) {
            self.current.1.to(0.);
        }
    }

    pub fn clear(&mut self) {
        for (clip, shown) in [&mut self.current, &mut self.previous] {
            *clip = None;
            shown.jump(0.);
        }
    }

    /// From 0 to 1 as the clip's trash comes in.
    pub fn shown(&self, clip: ClipId) -> f32 {
        [&self.current, &self.previous]
            .into_iter()
            .find(|(hovered, _)| *hovered == Some(clip))
            .map_or(0., |(_, shown)| shown.value().clamp(0., 1.))
    }
}

/// The word bubble above the compact companion.
pub struct Bubble {
    pub text: SharedString,
    /// The clip it tells of, pictured next to the text.
    pub clip: Option<Clip>,
    /// Seconds before it leaves.
    left: f32,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
}

impl Bubble {
    pub fn show(&mut self, text: impl Into<SharedString>, ms: f32) {
        self.text = text.into();
        self.clip = None;
        self.left = ms / 1000.;
        self.opacity.to_with(1., motion::FAST);
        self.y.jump(BUBBLE_RISE);
        self.y.to_with(0., motion::POP);
        self.scale.jump(BUBBLE_FROM);
        self.scale.to_with(1., motion::POP);
    }

    /// Shows `clip` and its name, instead of the clip it already shows.
    pub fn flip_to(&mut self, clip: Clip, name: impl Into<SharedString>, ms: f32) {
        if self.opacity.target() < 1. {
            self.show(name, ms);
        } else {
            self.text = name.into();
            self.left = ms / 1000.;
            self.scale.kick(BUBBLE_FLIP_KICK);
        }
        self.clip = Some(clip);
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
    /// From 0 to 1 as a bar comes out between the eyes, the two ends of a link.
    pub link_bar: Spring,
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
    /// How far the tabs are scrolled right, in pixels.
    pub tabs_offset: Spring,
    /// The list's sideways offset, in pixels, as it slides in from the side of the tab shown.
    pub tab_slide: Spring,
    pub tab_fade: Spring,
    /// From 0 (the clip list) to 1 (a clip's details): the clip's row grows into them.
    pub page: Spring,
    /// How far a clip's details are scrolled down, in pixels.
    pub details_scroll: Spring,
    /// How far the text of a clip's details is scrolled down in its box, in pixels.
    pub text_scroll: Spring,
    pub text_scrollbar: Spring,
    pub plus_one: PlusOne,
    pub swell: Swell,
    /// From 0 (the + button) to 1 (the field where a new collection's name is typed).
    pub new_field: Spring,
    pub closing: Closing,
    pub leaving: Leaving,
    pub hover: Hover,
    /// The section whose first row was taken out: its header stays while the rows below
    /// move up to it.
    pub held_header: Option<usize>,
    /// Each row's offset while a clip is dragged through a collection: they part where it
    /// would go.
    pub sort: Vec<Spring>,
    /// From 0 (awake) to 1 (asleep): deepens and slows the breathing.
    pub sleep: Spring,
    /// Moves the whole companion off its anchor, while the window moves to make room for the
    /// panel.
    pub shift: [Spring; 2],
    pub bubble: Bubble,
    pub tint: Tint,
    pub snow: Snow,
    pub wardrobe: Wardrobe,
    pub confetti: Confetti,
    /// From 0 (the clip list) to 1 (the year in review over it).
    pub wrapped: Spring,
    /// The pieces of the year in review's slide, coming in one after the other.
    pub pieces: [Reveal; 3],
    /// From 0 to 1 as that slide's figures count up.
    pub grow: Spring,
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
            link_bar: spring(0., motion::POP),
            look: [spring(0., motion::LOOK), spring(0., motion::LOOK)],
            look_override: None,
            header: Reveal::hidden(),
            search: Reveal::hidden(),
            rows: (0..rows).map(|_| Reveal::hidden()).collect(),
            footer: Reveal::hidden(),
            scroll: spring(0., motion::SCROLL),
            scrollbar: spring(0., motion::FAST),
            tabs_offset: spring(0., motion::SCROLL),
            tab_slide: spring(0., motion::TAB),
            tab_fade: spring(1., motion::TAB),
            page: spring(0., motion::PAGE),
            details_scroll: spring(0., motion::SCROLL),
            text_scroll: spring(0., motion::SCROLL),
            text_scrollbar: spring(0., motion::FAST),
            swell: Swell {
                tab: None,
                grow: spring(0., motion::POP),
            },
            plus_one: PlusOne {
                tab: None,
                left: 0.,
                y: spring(0., motion::POP),
                scale: spring(1., motion::POP),
                opacity: spring(0., motion::LIST),
            },
            new_field: spring(0., motion::MORPH),
            closing: Closing {
                tab: None,
                open: spring(0., motion::FAST),
            },
            hover: Hover {
                current: (None, spring(0., motion::FAST)),
                previous: (None, spring(0., motion::FAST)),
            },
            leaving: Leaving {
                clip: None,
                squeeze: spring(0., motion::GULP),
                drop: spring(0., motion::FAST),
                opacity: spring(0., motion::LIST),
            },
            held_header: None,
            sort: Vec::new(),
            sleep: spring(0., motion::SLOW),
            shift: [spring(0., motion::SLIDE), spring(0., motion::SLIDE)],
            bubble: Bubble {
                text: SharedString::default(),
                clip: None,
                left: 0.,
                y: spring(BUBBLE_RISE, motion::POP),
                scale: spring(BUBBLE_FROM, motion::POP),
                opacity: spring(0., motion::FAST),
            },
            tint: Tint::new(),
            snow: Snow::new(),
            wardrobe: Wardrobe::new(),
            confetti: Confetti::default(),
            wrapped: spring(0., motion::FAST),
            pieces: std::array::from_fn(|_| Reveal::hidden()),
            grow: spring(0., motion::COUNT),
        }
    }

    /// From 0 (compact) to 1 (panel), following the body's height.
    pub fn panelness(&self) -> f32 {
        let compact = self.geometry.companion;
        ((self.body.height.value() - compact) / (self.geometry.panel[1] - compact)).clamp(0., 1.)
    }

    pub fn step(&mut self, dt: f32) {
        self.bubble.step(dt);
        self.tint.step(dt);
        self.snow.step(dt);
        self.wardrobe.step(dt);
        self.confetti.step(dt);
        self.plus_one.step(dt);
        self.leaving.step();
        self.closing.step();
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
            &mut self.link_bar,
            &mut self.scroll,
            &mut self.scrollbar,
            &mut self.tabs_offset,
            &mut self.tab_slide,
            &mut self.tab_fade,
            &mut self.page,
            &mut self.details_scroll,
            &mut self.text_scroll,
            &mut self.text_scrollbar,
            &mut self.swell.grow,
            &mut self.plus_one.y,
            &mut self.plus_one.scale,
            &mut self.plus_one.opacity,
            &mut self.new_field,
            &mut self.closing.open,
            &mut self.hover.current.1,
            &mut self.hover.previous.1,
            &mut self.leaving.squeeze,
            &mut self.leaving.drop,
            &mut self.leaving.opacity,
            &mut self.sleep,
            &mut self.bubble.y,
            &mut self.bubble.scale,
            &mut self.bubble.opacity,
            &mut self.tint.amount,
            &mut self.snow.falling,
            &mut self.wardrobe.on,
            &mut self.wardrobe.lit,
            &mut self.wrapped,
            &mut self.grow,
        ] {
            f(spring);
        }
        self.look.iter_mut().for_each(&mut *f);
        self.sort.iter_mut().for_each(&mut *f);
        self.shift.iter_mut().for_each(&mut *f);
        for eye in &mut self.eyes {
            eye.for_each_spring(f);
        }
        let reveals = [&mut self.header, &mut self.search, &mut self.footer]
            .into_iter()
            .chain(self.rows.iter_mut())
            .chain(&mut self.pieces);
        for reveal in reveals {
            f(&mut reveal.opacity);
            f(&mut reveal.offset);
        }
    }
}
