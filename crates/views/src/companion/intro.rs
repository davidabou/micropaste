//! The entrance at launch: the companion sprouts from the taskbar, eyes shut, stretches, opens
//! one eye then the other, looks around and smiles at you.

use sound::{Sound, play};

use super::eye_shapes::EyeShape;
use super::{BLINK_HOLD_MS, BLINK_SHUT, Companion, motion};

/// Its width as it starts, flat on the taskbar.
const SPROUT_WIDTH: f32 = 0.5;
const SPROUT_AT: f32 = 250.;
const STRETCH_AT: f32 = 700.;
const STRETCH: [f32; 2] = [0.9, 1.16];
const STRETCH_EYES: f32 = 0.75;
const SETTLE_AT: f32 = 1250.;
/// The right eye opens first.
const EYES_OPEN_AT: [f32; 2] = [1500., 1420.];
const BLINKS_AT: [f32; 2] = [1680., 1880.];
const LOOKS: [(f32, [f32; 2]); 2] = [(2050., [-0.9, -0.1]), (2500., [0.9, -0.1])];
const GREET_AT: f32 = 2950.;
const GREET_HOP: f32 = -100.;
const GREET_FOR: f32 = 750.;

impl Companion {
    pub(super) fn enter(&mut self) {
        let rig = &mut self.rig;
        rig.body.scale_x.jump(SPROUT_WIDTH);
        rig.body.scale_y.jump(0.);
        for eye in &mut rig.eyes {
            eye.jump_shape(EyeShape::Closed);
        }
        rig.look_override = Some([0., 0.]);
        let timeline = &mut self.timeline;
        timeline.cue(SPROUT_AT, |rig| {
            play(Sound::Pop);
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_y.to_with(1., motion::JELLY);
        });
        timeline.cue(STRETCH_AT, |rig| {
            rig.body.scale_x.to_with(STRETCH[0], motion::SLOW);
            rig.body.scale_y.to_with(STRETCH[1], motion::SLOW);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(STRETCH_EYES, motion::SLOW);
            }
        });
        timeline.cue(SETTLE_AT, |rig| {
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_y.to_with(1., motion::JELLY);
            rig.body.scale_y.kick(-1.5);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(1., motion::JELLY);
            }
        });
        for (i, at) in EYES_OPEN_AT.into_iter().enumerate() {
            timeline.cue(at, move |rig| {
                if i == 1 {
                    play(Sound::Wake);
                }
                rig.eyes[i].set_shape(EyeShape::Circle, motion::POP);
                rig.eyes[i].scale_y.kick(3.);
            });
        }
        for at in BLINKS_AT {
            for (i, stagger) in [0., 10.].into_iter().enumerate() {
                timeline.cue(at + stagger, move |rig| {
                    rig.eyes[i].blink.to_with(BLINK_SHUT, motion::BLINK);
                });
                timeline.cue(at + stagger + BLINK_HOLD_MS, move |rig| {
                    rig.eyes[i].blink.to_with(1., motion::BLINK);
                });
            }
        }
        for (at, look) in LOOKS {
            timeline.cue(at, move |rig| rig.look_override = Some(look));
        }
        timeline.cue(GREET_AT, |rig| {
            play(Sound::Chime);
            rig.look_override = None;
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Arch, motion::POP);
            }
            rig.eye_scale.kick(4.);
            rig.body.y.to_with(0., motion::BODY);
            rig.body.y.kick(GREET_HOP);
            rig.body.scale_y.kick(2.);
        });
        timeline.cue(GREET_AT + GREET_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }
}
