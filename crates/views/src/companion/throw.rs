//! Throwing the companion: let go while it is dragged fast, it flies off, falls, and bounces on
//! the edges of the work area until it settles above the taskbar. Pressed in the air, it is
//! caught.

use std::f32::consts::TAU;

use gpui::{Pixels, Point, point, px};
use sound::{Sound, play, play_pitched};

use super::eye_shapes::EyeShape;
use super::{Companion, LANDING_EYE_SQUASH, LANDING_SQUASH, lerp, motion};

/// Seconds over which the drag's speed is smoothed.
const PACE_OVER: f32 = 0.04;
/// Slower than this, in pixels per second, it is put down where it is.
const THROWN_FROM: f32 = 900.;
const MAX_SPEED: f32 = 5000.;
const SUBSTEP: f32 = 1. / 240.;
const GRAVITY: f32 = 3200.;
/// What is left of its speed after a bounce on a wall, and on the floor or the ceiling.
const BOUNCE: [f32; 2] = [0.62, 0.5];
/// What the floor leaves of its sideways speed at each bounce.
const FLOOR_GRIP: f32 = 0.8;
/// Landing slower than this, it no longer bounces: it slides to a stop.
const SETTLES_UNDER: f32 = 220.;
const FRICTION: f32 = 5.;
const STOPS_UNDER: f32 = 40.;
/// The speed at which the poses below are the strongest.
const FULL_SPEED: f32 = 3000.;
const FLIGHT_STRETCH: f32 = 0.12;
const FLIGHT_LEAN: f32 = 10.;
// A knock: a squash against what it hit, and eyes scrunched up when it hits hard.
const SOFTEST_KNOCK: f32 = 0.15;
const KNOCK_SQUASH: f32 = 1.6;
const KNOCK_PITCH: [f32; 2] = [1.3, 0.9];
const WINCES_FROM: f32 = 1800.;
const WINCE_FOR: f32 = 260.;
// After a few good knocks, its head spins a while.
const COUNTS_FROM: f32 = 900.;
const DIZZY_AFTER: usize = 4;
const DIZZY_TURNS: usize = 2;
const DIZZY_STEPS: usize = 8;
const DIZZY_STEP_MS: f32 = 95.;
const DIZZY_LOOK: f32 = 1.5;
const DIZZY_SWAY: f32 = 5.;

pub(super) struct Flight {
    velocity: [f32; 2],
    /// What the window, moved by whole device pixels, has yet to move.
    left_over: [f32; 2],
    /// On the floor for good.
    sliding: bool,
    knocks: usize,
}

#[derive(Clone, Copy, Debug)]
struct Knock {
    /// 0 for a wall, 1 for the floor or the ceiling.
    axis: usize,
    speed: f32,
}

impl Flight {
    fn new(velocity: [f32; 2]) -> Self {
        let slowed = (MAX_SPEED / velocity[0].hypot(velocity[1])).min(1.);
        Self {
            velocity: velocity.map(|v| v * slowed),
            left_over: [0., 0.],
            sliding: false,
            knocks: 0,
        }
    }

    /// Advances by `dt` seconds within `reach`, the least and most it can move on each axis.
    /// Returns how far it goes, and its hardest knock on the way.
    fn step(&mut self, reach: [[f32; 2]; 2], dt: f32) -> ([f32; 2], Option<Knock>) {
        let mut to = self.left_over;
        let mut hardest: Option<Knock> = None;
        let mut left = dt;
        while left > 0. {
            let h = left.min(SUBSTEP);
            left -= h;
            if self.sliding {
                self.velocity[0] *= (-FRICTION * h).exp();
            } else {
                self.velocity[1] += GRAVITY * h;
            }
            for axis in 0..2 {
                let [least, most] = reach[axis];
                let velocity = self.velocity[axis];
                let next = to[axis] + velocity * h;
                to[axis] = next.min(most).max(least);
                let hit = (next > most && velocity > 0.) || (next < least && velocity < 0.);
                if !hit {
                    continue;
                }
                let speed = velocity.abs();
                if axis == 1 && velocity > 0. {
                    self.velocity[0] *= FLOOR_GRIP;
                    if speed < SETTLES_UNDER {
                        self.velocity[1] = 0.;
                        self.sliding = true;
                        continue;
                    }
                }
                self.velocity[axis] = -velocity * BOUNCE[axis];
                if speed >= COUNTS_FROM {
                    self.knocks += 1;
                }
                if hardest.is_none_or(|knock| speed > knock.speed) {
                    hardest = Some(Knock { axis, speed });
                }
            }
        }
        (to, hardest)
    }

    fn over(&self) -> bool {
        self.sliding && self.velocity[0].abs() < STOPS_UNDER
    }
}

impl Companion {
    /// Keeps up with how fast the drag goes, the window having just moved by `moved`.
    pub(super) fn pace_drag(&mut self, moved: Point<Pixels>, dt: f32) {
        if dt <= 0. {
            return;
        }
        let share = 1. - (-dt / PACE_OVER).exp();
        for (pace, moved) in self.pace.iter_mut().zip([moved.x, moved.y]) {
            *pace += (f32::from(moved) / dt - *pace) * share;
        }
    }

    /// Lets go of the dragged companion: thrown if it was going fast, else put down.
    pub(super) fn let_go(&mut self) {
        if self.pace[0].hypot(self.pace[1]) < THROWN_FROM {
            self.put_down();
            return;
        }
        self.dragging = false;
        self.flight = Some(Flight::new(self.pace));
        play(Sound::Swipe);
    }

    /// Moves the window along its flight, until it settles.
    pub(super) fn fly(&mut self, scale: f32, dt: f32) {
        let Some(mut flight) = self.flight.take() else {
            return;
        };
        let Some(work) = self.work_area_here(scale) else {
            self.put_down();
            return;
        };
        let (to, knock) = flight.step(self.reach(work), dt);
        let moved = self.overlay.move_by(point(px(to[0]), px(to[1])), scale);
        flight.left_over = [to[0] - f32::from(moved.x), to[1] - f32::from(moved.y)];
        // The cursor stayed where it is on the screen: it did not move.
        self.cursor = self.cursor.map(|cursor| cursor - moved);
        if let Some(knock) = knock {
            self.knocked(knock);
        }
        if flight.over() {
            self.settle(flight.knocks);
            return;
        }

        let [vx, vy] = flight.velocity;
        let speed = vx.hypot(vy).max(1.);
        let [x, y] = [vx / speed, vy / speed];
        let stretch = FLIGHT_STRETCH * (speed / FULL_SPEED).min(1.) * (y * y - x * x);
        let lean = -(vx / FULL_SPEED).clamp(-1., 1.) * FLIGHT_LEAN;
        let body = &mut self.rig.body;
        body.scale_x.to_with(1. - stretch, motion::JELLY);
        body.scale_y.to_with(1. + stretch, motion::JELLY);
        body.rotation.to_with(lean, motion::BODY);
        self.rig.look_override = Some([x, y]);
        self.flight = Some(flight);
    }

    fn knocked(&mut self, knock: Knock) {
        let force = (knock.speed / FULL_SPEED).clamp(SOFTEST_KNOCK, 1.);
        play_pitched(Sound::Land, lerp(KNOCK_PITCH[0], KNOCK_PITCH[1], force));
        let [spread, squash] = LANDING_SQUASH.map(|kick| kick * KNOCK_SQUASH * force);
        let body = &mut self.rig.body;
        let [against, along] = if knock.axis == 0 {
            [&mut body.scale_x, &mut body.scale_y]
        } else {
            [&mut body.scale_y, &mut body.scale_x]
        };
        against.kick(squash);
        along.kick(spread);
        for eye in &mut self.rig.eyes {
            eye.scale_y.kick(LANDING_EYE_SQUASH * force);
        }
        if knock.speed < WINCES_FROM {
            return;
        }
        self.timeline.interrupt();
        let [left, right] = &mut self.rig.eyes;
        left.set_shape(EyeShape::AngleRight, motion::SPLAT);
        right.set_shape(EyeShape::AngleLeft, motion::SPLAT);
        self.timeline.cue(WINCE_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }

    fn settle(&mut self, knocks: usize) {
        self.timeline.interrupt();
        self.neutral();
        if knocks < DIZZY_AFTER {
            return;
        }
        let steps = DIZZY_TURNS * DIZZY_STEPS;
        for step in 0..steps {
            let (sin, cos) = (step as f32 / DIZZY_STEPS as f32 * TAU).sin_cos();
            self.timeline.cue(step as f32 * DIZZY_STEP_MS, move |rig| {
                rig.look_override = Some([cos * DIZZY_LOOK, sin * DIZZY_LOOK]);
                rig.body.rotation.to_with(cos * DIZZY_SWAY, motion::BODY);
            });
        }
        let ends_at = steps as f32 * DIZZY_STEP_MS;
        self.timeline.cue(ends_at, |rig| {
            rig.look_override = None;
            rig.body.rotation.to_with(0., motion::BODY);
        });
        for eye in 0..2 {
            self.blink(eye, ends_at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1. / 60.;

    /// Flies in a room 1000 pixels wide and 600 high, from its middle. Returns where it ends,
    /// and its knocks on each axis.
    fn fly(velocity: [f32; 2]) -> ([f32; 2], [usize; 2]) {
        let mut flight = Flight::new(velocity);
        let mut at = [500., 300.];
        let mut knocks = [0, 0];
        for _ in 0..600 {
            let reach = [[-at[0], 1000. - at[0]], [-at[1], 600. - at[1]]];
            let (to, knock) = flight.step(reach, FRAME);
            at = [at[0] + to[0], at[1] + to[1]];
            assert!((-0.01..=1000.01).contains(&at[0]), "{at:?}");
            assert!((-0.01..=600.01).contains(&at[1]), "{at:?}");
            if let Some(knock) = knock {
                knocks[knock.axis] += 1;
            }
            if flight.over() {
                return (at, knocks);
            }
        }
        panic!("still flying, {at:?}");
    }

    #[test]
    fn settles_on_the_floor() {
        for velocity in [[0., -1500.], [900., 0.], [-9000., -9000.], [0., 900.]] {
            let ([_, y], _) = fly(velocity);
            assert!((y - 600.).abs() < 0.01, "{velocity:?}: {y}");
        }
    }

    #[test]
    fn bounces_on_the_walls_only_when_thrown_at_them() {
        assert!(fly([4000., -500.]).1[0] > 0);
        assert_eq!(fly([200., -900.]).1[0], 0);
    }
}
