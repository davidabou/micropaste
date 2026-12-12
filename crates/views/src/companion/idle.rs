//! When the companion blinks and where it glances while nothing happens.

use std::time::{SystemTime, UNIX_EPOCH};

const BLINK_EVERY: (f32, f32) = (2., 4.);
const DOUBLE_BLINK: f32 = 0.22;
const SACCADE_EVERY: (f32, f32) = (1.1, 2.2);
const SACCADE_AHEAD: f32 = 0.35;
const SACCADE_REACH: [f32; 2] = [0.9, 0.6];

pub struct Idle {
    seed: u64,
    blink_at: f32,
    saccade_at: f32,
    saccade: [f32; 2],
}

impl Idle {
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        Self {
            seed: u64::from(nanos) | 1,
            blink_at: BLINK_EVERY.0,
            saccade_at: 0.,
            saccade: [0., 0.],
        }
    }

    /// When a blink is due, schedules the next one and says whether this one is double.
    pub fn blink(&mut self, now: f32) -> Option<bool> {
        if now < self.blink_at {
            return None;
        }
        self.blink_at = now + BLINK_EVERY.0 + self.random() * BLINK_EVERY.1;
        Some(self.random() < DOUBLE_BLINK)
    }

    /// Where to glance, from -1 to 1 on each axis.
    pub fn saccade(&mut self, now: f32) -> [f32; 2] {
        if now > self.saccade_at {
            self.saccade = if self.random() < SACCADE_AHEAD {
                [0., 0.]
            } else {
                [
                    (self.random() * 2. - 1.) * SACCADE_REACH[0],
                    (self.random() * 2. - 1.) * SACCADE_REACH[1],
                ]
            };
            self.saccade_at = now + SACCADE_EVERY.0 + self.random() * SACCADE_EVERY.1;
        }
        self.saccade
    }

    /// Xorshift, in [0, 1).
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
}
