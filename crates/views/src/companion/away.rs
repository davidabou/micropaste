//! Out of the way: while another app fills the screen, a game or a video, the companion ducks
//! into the taskbar and its window hides. It pops back up once that app leaves full screen.

use std::time::Duration;

use gpui::Context;

use super::eye_shapes::EyeShape;
use super::{Companion, Mode, motion};

const CHECK_EVERY: f32 = 0.5;
/// While it is hidden, nothing is drawn: a timer looks for the screen to clear.
pub(super) const RETURN_CHECK: Duration = Duration::from_millis(500);
/// Brief full screens, such as a window flashing by, are let be.
const FULL_SCREEN_FOR: f32 = 1.;
const CROUCH: [f32; 2] = [1.08, 0.86];
const SINK_AT: f32 = 140.;
/// Its scale once sunk, flat into the taskbar.
const SUNK: [f32; 2] = [1.3, 0.];
const GONE_BELOW: f32 = 0.02;
const RETURN_BLINKS_AT: f32 = 260.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Away {
    Here,
    Leaving,
    /// Sunk, its window hidden.
    Gone,
}

impl Companion {
    pub(super) fn away(&self) -> bool {
        self.away != Away::Here
    }

    /// Ducks once another app has filled the screen a while, if it is not busy with you.
    pub(super) fn watch_full_screen(&mut self, now: f32) {
        if now - self.full_screen_checked_at < CHECK_EVERY {
            return;
        }
        self.full_screen_checked_at = now;
        let free = self.away == Away::Here
            && self.mode == Mode::Idle
            && !self.pressed
            && !self.dragging
            && self.flight.is_none();
        if !free || !self.overlay.full_screen_app_in_front() {
            self.full_screen_since = None;
            return;
        }
        let since = *self.full_screen_since.get_or_insert(now);
        if now - since >= FULL_SCREEN_FOR {
            self.leave();
        }
    }

    fn leave(&mut self) {
        self.wake();
        self.timeline.interrupt();
        self.stop_browsing();
        self.neutral();
        self.away = Away::Leaving;
        self.full_screen_since = None;
        self.hover = false;
        let rig = &mut self.rig;
        rig.bubble.hide();
        rig.look_override = Some([0., 1.]);
        rig.body.scale_x.to_with(CROUCH[0], motion::GULP);
        rig.body.scale_y.to_with(CROUCH[1], motion::GULP);
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Closed, motion::GULP);
        }
        self.timeline.cue(SINK_AT, |rig| {
            rig.body.scale_x.to_with(SUNK[0], motion::SHRINK);
            rig.body.scale_y.to_with(SUNK[1], motion::SHRINK);
        });
    }

    /// Hides the window once the body has sunk.
    pub(super) fn settle_away(&mut self) {
        let scale_y = &self.rig.body.scale_y;
        if self.away == Away::Leaving
            && scale_y.target() < GONE_BELOW
            && scale_y.value() < GONE_BELOW
        {
            self.away = Away::Gone;
            self.overlay.set_visible(false);
        }
    }

    /// While hidden, comes back once no app fills the screen any more.
    pub(super) fn return_if_clear(&mut self, cx: &mut Context<Self>) {
        if self.away == Away::Gone && !self.overlay.full_screen_app_in_front() {
            self.come_back();
            cx.notify();
        }
    }

    /// Pops back up from the taskbar.
    pub(super) fn come_back(&mut self) {
        if self.away == Away::Gone {
            self.overlay.set_visible(true);
        }
        self.away = Away::Here;
        self.full_screen_since = None;
        self.timeline.interrupt();
        self.neutral();
        self.rig.body.scale_y.kick(2.);
        self.blink(0, RETURN_BLINKS_AT);
        self.blink(1, RETURN_BLINKS_AT + 10.);
        self.active_at = self.timeline.now();
    }
}
