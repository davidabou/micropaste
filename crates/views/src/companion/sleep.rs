//! Sleep: after a while with nothing to do the companion dozes off, and it wakes when the
//! cursor comes near or something happens.

use sound::{Sound, play};

use super::eye_shapes::EyeShape;
use super::outfit::Outfit;
use super::{Companion, Mode, motion, snow};

/// The cursor wakes it when it moves this close to the eyes, once it has slept a while.
const WAKE_WITHIN: f32 = 130.;
const WAKE_AFTER: f32 = 1.5;
const WAKE_ON_MOVE_WITHIN: f32 = 0.25;
const SLEEP_LOOK: [f32; 2] = [0., 0.6];
const DROWSY_EYES: f32 = 0.95;
// Dozing off: heavy lids, a last look, then the eyes shut and the body slumps.
const HEAVY_LIDS_AT: f32 = 800.;
const HEAVY_LIDS: f32 = 0.35;
const LIDS_UP_AT: f32 = 1300.;
const EYES_SHUT_AT: f32 = 1550.;
const SLUMP: f32 = 1.5;
/// The eyes turning into sunglasses widen.
const LENS_WIDENS: f32 = 1.1;
// Waking under the snow: it shakes itself like a wet dog.
const SHAKES_FROM: f32 = 1.;
const SNOW_SHAKE: f32 = 190.;
const SNOW_SHAKEN_AT: f32 = 450.;
const WAKE_BLINKS_AT: [f32; 2] = [220., 420.];

impl Companion {
    pub(super) fn asleep(&self) -> bool {
        self.asleep_since.is_some()
    }

    /// Dozes off after a while without activity, and wakes when the cursor comes near.
    pub(super) fn doze(&mut self, now: f32) {
        let active = self.hover || self.pressed || self.mode != Mode::Idle || self.timeline.busy();
        match self.asleep_since {
            None if active => self.active_at = now,
            None if self
                .sleep_after
                .is_some_and(|after| now - self.active_at > after) =>
            {
                self.fall_asleep(now)
            }
            Some(_) if self.sleep_after.is_none() => self.wake_up(),
            Some(since)
                if !self.timeline.busy() && now - since > WAKE_AFTER && self.cursor_near(now) =>
            {
                self.wake_up();
            }
            _ => {}
        }
    }

    fn cursor_near(&self, now: f32) -> bool {
        let Some(cursor) = self
            .cursor
            .filter(|_| now - self.cursor_moved_at < WAKE_ON_MOVE_WITHIN)
        else {
            return false;
        };
        let [ax, ay] = self.anchor();
        let eyes = &self.rig.eyes;
        let centre = [
            ax + (eyes[0].x.value() + eyes[1].x.value()) / 2.,
            ay + (eyes[0].y.value() + eyes[1].y.value()) / 2.,
        ];
        (f32::from(cursor.x) - centre[0]).hypot(f32::from(cursor.y) - centre[1]) < WAKE_WITHIN
    }

    pub(super) fn fall_asleep(&mut self, now: f32) {
        self.neutral();
        self.asleep_since = Some(now);
        let rig = &mut self.rig;
        rig.bubble.hide();
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Sleepy, motion::SLOW);
        }
        rig.look_override = Some(SLEEP_LOOK);
        rig.eye_scale.to_with(DROWSY_EYES, motion::SLOW);
        rig.sleep.to(1.);
        self.timeline.cue(HEAVY_LIDS_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.blink.to_with(HEAVY_LIDS, motion::SLOW);
            }
        });
        self.timeline.cue(LIDS_UP_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.blink.to_with(1., motion::SLOW);
            }
        });
        let sunny = self.outfit == Some(Outfit::Sunglasses);
        self.timeline.cue(EYES_SHUT_AT, move |rig| {
            for eye in &mut rig.eyes {
                if sunny {
                    eye.set_shape(EyeShape::Lens, motion::MORPH);
                    eye.scale_x.to_with(LENS_WIDENS, motion::JELLY);
                } else {
                    eye.set_shape(EyeShape::Closed, motion::SLOW);
                }
            }
            rig.body.y.to_with(SLUMP, motion::SLOW);
        });
        if snow::in_season() {
            self.timeline.cue(EYES_SHUT_AT, |rig| rig.snow.start());
        }
    }

    /// Wakes without a fuss, for an action that starts right away.
    pub(super) fn wake(&mut self) {
        if self.asleep_since.take().is_some() {
            // Whatever is left of dozing off.
            self.timeline.interrupt();
            self.rig.sleep.to(0.);
            let geometry = self.rig.geometry;
            self.rig
                .snow
                .shake_off(geometry.companion, geometry.companion_radius);
            self.active_at = self.timeline.now();
            self.neutral();
        }
    }

    /// Wakes with a start and a couple of blinks.
    fn wake_up(&mut self) {
        let snowy = self.rig.snow.depth() > SHAKES_FROM;
        self.wake();
        play(Sound::Wake);
        let rig = &mut self.rig;
        rig.body.y.to_with(0., motion::BODY);
        rig.body.scale_y.kick(2.5);
        rig.eye_scale.to_with(1., motion::POP);
        rig.eye_scale.kick(5.);
        if snowy {
            rig.body.x.to_with(0., motion::SHAKE);
            rig.body.x.kick(SNOW_SHAKE);
            self.timeline
                .after(SNOW_SHAKEN_AT, |rig| rig.body.x.to_with(0., motion::BODY));
        }
        for at in WAKE_BLINKS_AT {
            self.blink(0, at);
            self.blink(1, at + 10.);
        }
    }
}
