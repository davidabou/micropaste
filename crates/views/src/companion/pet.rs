//! Petting the companion: the cursor going back and forth over it makes it purr, eyes smiling,
//! then turning to hearts if it lasts.

use std::f32::consts::TAU;

use gpui::{Pixels, Point, px};
use sound::{Sound, play};

use super::eye_shapes::EyeShape;
use super::{Companion, Mode, motion};

/// How far the cursor goes one way to make a stroke.
const STROKE: f32 = 16.;
/// Strokes run past the body's sides: they still count this far from it.
const AROUND: f32 = 18.;
/// Seconds without a stroke before it is over.
const PATIENCE: f32 = 0.6;
const PURRS_FROM: usize = 4;
const LOVES_FROM: usize = 14;
/// A little less than the purr's length, so it goes on without a gap.
const PURR_EVERY: f32 = 0.8;
const STROKE_SQUASH: [f32; 2] = [0.9, -1.4];
/// It leans into the hand, in degrees.
const STROKE_LEAN: f32 = 4.;
const QUIVER: f32 = 0.4;
const QUIVER_HZ: f32 = 12.;
const LOVE_EYE_KICK: f32 = 4.;

#[derive(Default)]
pub(super) struct Petting {
    x: Option<f32>,
    /// -1 to the left, 1 to the right.
    way: f32,
    /// How far the cursor has gone this way.
    travel: f32,
    strokes: usize,
    stroked_at: f32,
    purred_at: Option<f32>,
}

impl Petting {
    /// Follows the cursor to `x`. Returns whether that makes a stroke.
    fn follow(&mut self, x: f32, now: f32) -> bool {
        let Some(from) = self.x.replace(x) else {
            return false;
        };
        let moved = x - from;
        if moved == 0. {
            return false;
        }
        if moved.signum() != self.way {
            self.way = moved.signum();
            self.travel = 0.;
        }
        let before = self.travel;
        self.travel += moved.abs();
        let stroke = before < STROKE && self.travel >= STROKE;
        if stroke {
            self.strokes += 1;
            self.stroked_at = now;
        }
        stroke
    }
}

impl Companion {
    pub(super) fn petted(&self) -> bool {
        self.petting.strokes >= PURRS_FROM
    }

    pub(super) fn pet(&mut self, cursor: Option<Point<Pixels>>, now: f32) {
        let free = self.mode == Mode::Idle
            && !self.pressed
            && self.flight.is_none()
            && self.browsing.is_none()
            && !self.carrying_files
            && !self.asleep();
        let given_up = self.petting.strokes > 0 && now - self.petting.stroked_at > PATIENCE;
        if !free || given_up {
            self.stop_petting();
        }
        if !free {
            return;
        }
        let bounds = self.pose().shape().bounds.dilate(px(AROUND));
        match cursor.filter(|cursor| bounds.contains(cursor)) {
            Some(cursor) => {
                if self.petting.follow(f32::from(cursor.x), now) {
                    self.stroked();
                }
            }
            None => self.petting.x = None,
        }
        if self.petted() {
            let quiver = (now * QUIVER_HZ * TAU).sin() * QUIVER;
            self.rig.body.x.to_with(quiver, motion::SHAKE);
            if self
                .petting
                .purred_at
                .is_none_or(|at| now - at >= PURR_EVERY)
            {
                self.petting.purred_at = Some(now);
                play(Sound::Purr);
            }
        }
    }

    fn stroked(&mut self) {
        // It finishes what it is doing first.
        if self.timeline.busy() {
            self.petting.strokes = self.petting.strokes.min(PURRS_FROM - 1);
            return;
        }
        if !self.petted() {
            return;
        }
        let strokes = self.petting.strokes;
        let rig = &mut self.rig;
        rig.body.scale_x.kick(STROKE_SQUASH[0]);
        rig.body.scale_y.kick(STROKE_SQUASH[1]);
        rig.body
            .rotation
            .to_with(self.petting.way * STROKE_LEAN, motion::BODY);
        if strokes == PURRS_FROM {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Arch, motion::MORPH);
            }
        } else if strokes == LOVES_FROM {
            play(Sound::Twinkle);
            rig.eye_scale.kick(LOVE_EYE_KICK);
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Heart, motion::POP);
            }
        }
    }

    pub(super) fn stop_petting(&mut self) {
        let petted = self.petted();
        self.petting = Petting::default();
        if petted && !self.timeline.busy() {
            self.neutral();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strokes(xs: impl IntoIterator<Item = f32>) -> usize {
        let mut petting = Petting::default();
        for x in xs {
            petting.follow(x, 0.);
        }
        petting.strokes
    }

    #[test]
    fn only_back_and_forth_is_petting() {
        assert_eq!(strokes((0..100).map(|i| i as f32 * 4.)), 1);
        assert_eq!(strokes([0., 30., 0., 30., 0.]), 4);
    }

    #[test]
    fn a_trembling_hand_is_not() {
        assert_eq!(strokes((0..100).map(|i| (i % 2) as f32 * 5.)), 0);
    }
}
