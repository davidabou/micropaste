//! Milestones: at a round number of copies, on the anniversary of the first one, or at midnight
//! on New Year's Eve, the companion jumps for joy under its own confetti.

use std::f32::consts::TAU;

use gpui::Hsla;
use jiff::civil::Date;
use sound::{Sound, play};
use state::Milestone;

use super::eye_shapes::EyeShape;
use super::mimic::{self, BLUE, GREEN, ORANGE, PINK, PURPLE, RED, YELLOW};
use super::snow::noise;
use super::wrapped::grouped;
use super::{Companion, Mode, lerp, motion};

// It crouches, then hops twice, a burst of confetti on each hop.
const CROUCH: [f32; 2] = [1.12, 0.82];
const HOPS: [(f32, f32, Sound); 2] = [(170., -480., Sound::Chime), (640., -320., Sound::Twinkle)];
const HOP_STRETCH: f32 = 3.;
const JOY_FOR: f32 = 2800.;
const BUBBLE_FOR: f32 = 3200.;

const COLORS: [u32; 7] = [RED, PINK, ORANGE, YELLOW, GREEN, BLUE, PURPLE];
const BURST: usize = 26;
const PIECE: [f32; 2] = [4., 2.4];
/// Sideways, in pixels per second: mostly left, the window ends just right of the body.
const ASIDE: [f32; 2] = [-170., 50.];
const UPWARDS: [f32; 2] = [150., 330.];
const GRAVITY: f32 = 330.;
/// The share of its speed a piece loses in a second, as paper does.
const DRAG: f32 = 1.5;
/// In radians per second.
const SPIN: f32 = 7.;
const FLUTTER: f32 = 13.;
/// The thinnest a piece looks as it flutters, seen from its edge.
const THINNEST: f32 = 0.2;
const LASTS: [f32; 2] = [1.3, 2.1];
const FADES_FOR: f32 = 0.35;

struct Piece {
    at: [f32; 2],
    velocity: [f32; 2],
    color: u32,
    angle: f32,
    spin: f32,
    flutter: f32,
    /// Seconds before it is gone.
    left: f32,
}

/// Positions are relative to the body's bottom-right corner.
#[derive(Default)]
pub struct Confetti {
    pieces: Vec<Piece>,
    /// How many were ever thrown, for no two bursts to look the same.
    thrown: usize,
}

impl Confetti {
    /// Throws some up from the head of a body `side` wide.
    fn burst(&mut self, side: f32) {
        let from = self.thrown;
        self.thrown += BURST;
        self.pieces.extend((from..from + BURST).map(|i| Piece {
            at: [lerp(-side * 0.7, -side * 0.3, noise(i, 1)), -side],
            velocity: [
                lerp(ASIDE[0], ASIDE[1], noise(i, 2)),
                -lerp(UPWARDS[0], UPWARDS[1], noise(i, 3)),
            ],
            color: COLORS[i % COLORS.len()],
            angle: noise(i, 4) * TAU,
            spin: lerp(-SPIN, SPIN, noise(i, 5)),
            flutter: noise(i, 6) * TAU,
            left: lerp(LASTS[0], LASTS[1], noise(i, 7)),
        }));
    }

    pub fn step(&mut self, dt: f32) {
        for piece in &mut self.pieces {
            piece.left -= dt;
            piece.velocity[1] += GRAVITY * dt;
            for (at, velocity) in piece.at.iter_mut().zip(&mut piece.velocity) {
                *velocity *= (-DRAG * dt).exp();
                *at += *velocity * dt;
            }
            piece.angle += piece.spin * dt;
            piece.flutter += FLUTTER * dt;
        }
        self.pieces.retain(|piece| piece.left > 0.);
    }

    /// The outline and the color of each piece.
    pub fn pieces(&self) -> Vec<([[f32; 2]; 4], Hsla)> {
        self.pieces
            .iter()
            .map(|piece| {
                let (sin, cos) = piece.angle.sin_cos();
                let half = [
                    PIECE[0] / 2.,
                    PIECE[1] / 2. * piece.flutter.cos().abs().max(THINNEST),
                ];
                let corners = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[x, y]| {
                    let (x, y) = (x * half[0], y * half[1]);
                    [
                        piece.at[0] + x * cos - y * sin,
                        piece.at[1] + x * sin + y * cos,
                    ]
                });
                let opacity = (piece.left / FADES_FOR).min(1.);
                (corners, mimic::color(piece.color).opacity(opacity))
            })
            .collect()
    }
}

impl Companion {
    /// Celebrates the milestone passed, once nothing else goes on: after the copy itself, the
    /// panel, a drag or a full screen app.
    pub(super) fn celebrate_when_free(&mut self) {
        let free = self.mode == Mode::Idle
            && !self.away()
            && !self.timeline.busy()
            && !self.pressed
            && !self.dragging
            && !self.carrying_files
            && !self.petted()
            && self.flight.is_none()
            && self.browsing.is_none();
        if free && let Some(milestone) = self.milestone.take() {
            self.celebrate(milestone);
        }
    }

    fn celebrate(&mut self, milestone: Milestone) {
        self.react();
        let rig = &mut self.rig;
        rig.body.scale_x.to_with(CROUCH[0], motion::GULP);
        rig.body.scale_y.to_with(CROUCH[1], motion::GULP);
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Arch, motion::MORPH);
        }
        let side = rig.geometry.companion;
        for (at, kick, sound) in HOPS {
            self.timeline.cue(at, move |rig| {
                play(sound);
                rig.body.scale_x.to_with(1., motion::JELLY);
                rig.body.scale_y.to_with(1., motion::JELLY);
                rig.body.scale_y.kick(HOP_STRETCH);
                rig.body.y.kick(kick);
                rig.confetti.burst(side);
            });
        }
        let text = said(milestone);
        self.timeline
            .cue(HOPS[0].0, move |rig| rig.bubble.show(text, BUBBLE_FOR));
        self.timeline.cue(JOY_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }
}

/// The new year, if it came between the day `before` and `today`. Found out later than its first
/// day, it is old news.
pub(super) fn new_year(before: Date, today: Date) -> Option<Milestone> {
    (before.year() < today.year() && today.day_of_year() == 1)
        .then(|| Milestone::NewYear(today.year()))
}

fn said(milestone: Milestone) -> String {
    match milestone {
        Milestone::Copies(count) => format!("{} copies!", grouped(count)),
        Milestone::Years(1) => "1 year together!".to_owned(),
        Milestone::Years(years) => format!("{years} years together!"),
        Milestone::NewYear(year) => format!("Happy {year}!"),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn says_what_is_celebrated() {
        assert_eq!(said(Milestone::Copies(100)), "100 copies!");
        assert_eq!(said(Milestone::Copies(10_000)), "10,000 copies!");
        assert_eq!(said(Milestone::Years(1)), "1 year together!");
        assert_eq!(said(Milestone::Years(2)), "2 years together!");
        assert_eq!(said(Milestone::NewYear(2027)), "Happy 2027!");
    }

    #[test]
    fn the_new_year_is_celebrated_on_its_first_day_only() {
        let (eve, day) = (date(2026, 12, 31), date(2027, 1, 1));
        assert_eq!(new_year(eve, day), Some(Milestone::NewYear(2027)));
        assert_eq!(new_year(date(2026, 12, 30), eve), None);
        assert_eq!(new_year(day, date(2027, 1, 2)), None);
        // The computer slept through it.
        assert_eq!(new_year(eve, date(2027, 1, 2)), None);
    }

    #[test]
    fn confetti_goes_up_then_is_gone() {
        let mut confetti = Confetti::default();
        confetti.burst(48.);
        for _ in 0..15 {
            confetti.step(1. / 60.);
        }
        assert!(confetti.pieces.iter().all(|piece| piece.at[1] < -48.));
        for _ in 0..120 {
            confetti.step(1. / 60.);
        }
        assert!(confetti.pieces().is_empty());
    }
}
