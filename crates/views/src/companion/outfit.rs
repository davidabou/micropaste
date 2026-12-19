//! What the companion wears on some days, made of what it is made of: its black body and its eyes.
//! On Halloween, eyes carved as a pumpkin's, lit from inside, and a stem. On the anniversary of
//! its first copy, a party hat. To nap in summer, sunglasses its eyes turn into.

use gpui::{Context, Hsla};
use jiff::Zoned;
use jiff::civil::Date;
use ui::Spring;

use super::celebrate::new_year;
use super::eye_shapes::{EyeShape, rounded};
use super::mimic::{self, ORANGE, YELLOW};
use super::rig::{DESIGN, Rig};
use super::{Companion, Mode, motion};

/// Seconds between two looks at the calendar: the new year is celebrated on time.
const CHECK_EVERY: f32 = 1.;
/// Past this, the body is too far into the panel to wear anything.
const COMPACT: f32 = 0.02;
/// The sunglasses are whole once the eyes have turned into their lenses.
const NAPS_FROM: f32 = 1.7;
const GONE: f32 = 0.01;

// Behind the head, in the 200-unit design, from the body's bottom-right corner. They come up from
// inside it.
const RISES_FROM: f32 = 100.;
const STEM: [[f32; 2]; 5] = [
    [-120., -180.],
    [-80., -180.],
    [-84., -222.],
    [-66., -238.],
    [-106., -240.],
];
const STEM_ROUND: f32 = 9.;
const HAT: [[f32; 2]; 3] = [[-147., -160.], [-48., -168.], [-84., -272.]];
const HAT_ROUND: f32 = 14.;
const POMPOM: [f32; 2] = [-85., -266.];
const POMPOM_RADIUS: f32 = 13.;
/// The black around the pompom, or it would be lost on a white page.
const POMPOM_RIM: f32 = 9.;

// On the lenses, their radius being 1.
const BRIDGE: [f32; 2] = [-0.42, -0.2];
/// The bridge goes this far into each lens.
const BRIDGE_FROM: f32 = 0.7;
const GLARES: [[[f32; 2]; 4]; 2] = [
    [[0.02, -0.3], [0.3, -0.3], [-0.12, 0.36], [-0.4, 0.36]],
    [[0.44, -0.3], [0.56, -0.3], [0.14, 0.36], [0.02, 0.36]],
];

/// How fast the light in the pumpkin flickers, in radians per second, and how much it yellows.
const FLICKER: [f32; 2] = [5.3, 8.9];
const FLICKER_DEPTH: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outfit {
    Pumpkin,
    PartyHat,
    /// Only worn asleep: the eyes turn into it.
    Sunglasses,
}

impl Outfit {
    fn of(today: Date, anniversary: bool) -> Option<Self> {
        match (today.month(), today.day()) {
            _ if anniversary => Some(Self::PartyHat),
            (10, 31) => Some(Self::Pumpkin),
            (6..=8, _) => Some(Self::Sunglasses),
            _ => None,
        }
    }

    /// How far it goes above the head.
    fn height(self) -> f32 {
        match self {
            Self::Pumpkin => 40.,
            Self::PartyHat => 88.,
            Self::Sunglasses => 0.,
        }
    }
}

/// What a part of an outfit is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stuff {
    /// The body's black, with its border.
    Body,
    Eyes,
}

pub struct Part {
    pub outline: Vec<[f32; 2]>,
    pub stuff: Stuff,
}

/// What is worn, coming on or off.
pub struct Wardrobe {
    outfit: Option<Outfit>,
    /// From 0 (off) to 1 (on).
    pub on: Spring,
    /// From 0 to 1 as the eyes light up as a pumpkin's.
    pub lit: Spring,
    clock: f32,
}

impl Wardrobe {
    pub fn new() -> Self {
        Self {
            outfit: None,
            on: Spring::new(0., motion::POP),
            lit: Spring::new(0., motion::SLOW),
            clock: 0.,
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.clock += dt;
    }

    /// Puts `outfit` on, once the one worn is off.
    fn wear(&mut self, outfit: Option<Outfit>) {
        if outfit != self.outfit && self.on.value() < GONE {
            self.outfit = outfit;
        }
        if outfit.is_some() && outfit == self.outfit {
            self.on.to_with(1., motion::POP);
        } else {
            self.on.to_with(0., motion::FAST);
        }
    }

    pub fn shown(&self) -> f32 {
        self.on.value().clamp(0., 1.)
    }

    /// How far it goes above a head `side` wide, in pixels.
    pub fn height(&self, side: f32) -> f32 {
        self.outfit.map_or(0., Outfit::height) * self.shown() * side / DESIGN
    }

    /// The eyes' color, from their own.
    pub fn eyes(&self, own: Hsla) -> Hsla {
        let flicker = FLICKER
            .map(|speed| (self.clock * speed).sin())
            .iter()
            .sum::<f32>()
            / 4.
            + 0.5;
        let light =
            mimic::color(ORANGE).blend(mimic::color(YELLOW).opacity(flicker * FLICKER_DEPTH));
        own.blend(light.opacity(self.lit.value().clamp(0., 1.)))
    }

    /// What goes behind a body `side` wide.
    pub fn behind(&self, side: f32) -> Vec<Part> {
        if self.shown() < GONE {
            return Vec::new();
        }
        let parts = match self.outfit {
            Some(Outfit::Pumpkin) => vec![(rounded(&STEM, |_| STEM_ROUND), Stuff::Body)],
            Some(Outfit::PartyHat) => vec![
                (rounded(&HAT, |_| HAT_ROUND), Stuff::Body),
                (
                    EyeShape::Circle.at(POMPOM, POMPOM_RADIUS + POMPOM_RIM),
                    Stuff::Body,
                ),
                (EyeShape::Circle.at(POMPOM, POMPOM_RADIUS), Stuff::Eyes),
            ],
            Some(Outfit::Sunglasses) | None => Vec::new(),
        };
        let unit = side / DESIGN;
        let sunk = (1. - self.on.value()) * RISES_FROM;
        parts
            .into_iter()
            .map(|(outline, stuff)| Part {
                outline: outline
                    .into_iter()
                    .map(|[x, y]| [x * unit, (y + sunk) * unit])
                    .collect(),
                stuff,
            })
            .collect()
    }

    /// What makes sunglasses of two lenses `radius` wide: a bridge, and the light on them.
    pub fn over(&self, [left, right]: [[f32; 2]; 2], radius: f32) -> Vec<Part> {
        if self.outfit != Some(Outfit::Sunglasses) || self.shown() < GONE {
            return Vec::new();
        }
        let [top, bottom] = BRIDGE.map(|y| y * radius);
        let (from, to) = (
            left[0] + BRIDGE_FROM * radius,
            right[0] - BRIDGE_FROM * radius,
        );
        let mut parts = vec![Part {
            outline: vec![
                [from, left[1] + top],
                [to, right[1] + top],
                [to, right[1] + bottom],
                [from, left[1] + bottom],
            ],
            stuff: Stuff::Eyes,
        }];
        for [x, y] in [left, right] {
            parts.extend(GLARES.map(|glare| {
                Part {
                    outline: glare
                        .map(|[dx, dy]| [x + dx * radius, y + dy * radius])
                        .into(),
                    stuff: Stuff::Body,
                }
            }));
        }
        parts
    }
}

/// A closed outline brought in by `by` pixels, for what is inside its border.
pub fn inset(outline: &[[f32; 2]], by: f32) -> Vec<[f32; 2]> {
    let count = outline.len();
    let at = |i: usize| outline[i % count];
    let area: f32 = (0..count)
        .map(|i| at(i)[0] * at(i + 1)[1] - at(i + 1)[0] * at(i)[1])
        .sum();
    (0..count)
        .map(|i| {
            let (before, here, after) = (at(i + count - 1), at(i), at(i + 1));
            let (dx, dy) = (after[0] - before[0], after[1] - before[1]);
            let by = by * area.signum() / dx.hypot(dy).max(f32::EPSILON);
            [here[0] - dy * by, here[1] + dx * by]
        })
        .collect()
}

impl Companion {
    /// Puts on what the day calls for, and takes it off to open. A pumpkin's eyes stay.
    pub(super) fn dress(&mut self, now: f32, cx: &Context<Self>) {
        if now - self.calendar_seen_at > CHECK_EVERY {
            self.calendar_seen_at = now;
            let today = Zoned::now().date();
            if self.dressed_for != Some(today) {
                if let Some(new_year) = self.dressed_for.and_then(|day| new_year(day, today)) {
                    self.milestone = Some(new_year);
                }
                self.dressed_for = Some(today);
                let anniversary = self.clips.read(cx).anniversary().is_some();
                self.outfit = Outfit::of(today, anniversary);
            }
        }
        let compact = self.mode == Mode::Idle && self.rig.panelness() < COMPACT;
        let naps = self.asleep_since.is_some_and(|at| now - at > NAPS_FROM);
        let worn = self
            .outfit
            .filter(|outfit| compact && (*outfit != Outfit::Sunglasses || naps));
        let carved = self.outfit == Some(Outfit::Pumpkin);
        let Rig { wardrobe, eyes, .. } = &mut self.rig;
        wardrobe.wear(worn);
        wardrobe.lit.to(f32::from(carved));
        for eye in eyes {
            eye.set_rest(if carved {
                EyeShape::Triangle
            } else {
                EyeShape::Circle
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn dresses_for_the_day() {
        let on = |month, day| Outfit::of(date(2026, month, day), false);
        assert_eq!(on(10, 31), Some(Outfit::Pumpkin));
        assert_eq!(on(10, 30), None);
        assert_eq!(on(7, 14), Some(Outfit::Sunglasses));
        assert_eq!(on(12, 18), None);
        assert_eq!(Outfit::of(date(2026, 10, 31), true), Some(Outfit::PartyHat));
    }

    #[test]
    fn insets_either_way_round() {
        let mut square = EyeShape::Circle.at([5., 5.], 10.);
        for _ in 0..2 {
            for [x, y] in inset(&square, 1.) {
                assert!(((x - 5.).hypot(y - 5.) - 9.).abs() < 0.02);
            }
            square.reverse();
        }
    }

    #[test]
    fn takes_one_off_before_putting_another_on() {
        let mut wardrobe = Wardrobe::new();
        let mut wear = |outfit| {
            wardrobe.wear(outfit);
            for _ in 0..120 {
                wardrobe.on.step(1. / 60.);
            }
            (wardrobe.outfit, wardrobe.on.value().round())
        };
        assert_eq!(wear(Some(Outfit::Pumpkin)), (Some(Outfit::Pumpkin), 1.));
        assert_eq!(wear(Some(Outfit::PartyHat)), (Some(Outfit::Pumpkin), 0.));
        assert_eq!(wear(Some(Outfit::PartyHat)), (Some(Outfit::PartyHat), 1.));
        assert_eq!(wear(None), (Some(Outfit::PartyHat), 0.));
    }
}
