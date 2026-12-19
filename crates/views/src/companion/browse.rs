//! Browsing with the wheel: turned over the compact companion, it goes through the history in
//! the bubble, newest first, and a click pastes the clip shown. The companion takes on the
//! colors it goes by.

use gpui::{Context, ScrollEvent, px};
use sound::{Sound, play};
use state::Tab;

use super::mimic::{Mimic, Paint};
use super::{Companion, Mode, READ_AHEAD, motion, panel};

/// Pixels per wheel line.
const LINE: f32 = 20.;
/// A clip per notch of a wheel set to three lines.
const STEP: f32 = 3. * LINE;
/// Seconds the bubble stays after the wheel last turned.
const LINGER: f32 = 3.;
const LABEL_CHARS: usize = 28;
/// The eyes read the bubble.
const LOOK_AT_BUBBLE: [f32; 2] = [-0.3, -1.];
const FLICK: f32 = -3.;

pub(super) struct Browsing {
    /// The clip shown, as its row in the history.
    pub row: usize,
    /// How far the wheel turned towards older clips since the last one shown.
    travel: f32,
    turned_at: f32,
}

impl Companion {
    pub(super) fn browse(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        if self.mode != Mode::Idle || self.dragging || self.flight.is_some() {
            return;
        }
        let travel = -f32::from(event.delta.pixel_delta(px(LINE)).y);
        let now = self.timeline.now();
        let Some(browsing) = &mut self.browsing else {
            self.react();
            self.clips.update(cx, |clips, cx| {
                clips.set_query(String::new(), cx);
                clips.set_source(None, cx);
                clips.set_tab(Tab::History, cx);
            });
            if self.clips.read(cx).shown().is_empty() {
                return;
            }
            self.browsing = Some(Browsing {
                row: 0,
                travel: 0.,
                turned_at: now,
            });
            self.rig.look_override = Some(LOOK_AT_BUBBLE);
            self.show_browsed(cx);
            return;
        };
        browsing.turned_at = now;
        if browsing.travel * travel < 0. {
            browsing.travel = 0.;
        }
        browsing.travel += travel;
        let steps = (browsing.travel / STEP).trunc();
        browsing.travel -= steps * STEP;
        let row = (browsing.row as f32 + steps).max(0.) as usize;
        let last = self.clips.update(cx, |clips, cx| {
            clips.read_up_to(row + READ_AHEAD, cx);
            clips.shown().len().saturating_sub(1)
        });
        let row = row.min(last);
        if row != browsing.row {
            browsing.row = row;
            self.show_browsed(cx);
        }
    }

    pub(super) fn stop_browsing(&mut self) {
        if self.browsing.take().is_some() {
            self.rig.bubble.hide();
            self.rig.tint.fade(motion::FAST);
            self.rig.look_override = None;
        }
    }

    /// Stops once the cursor leaves the companion, or the wheel rests a while.
    pub(super) fn linger_browsing(&mut self, now: f32) {
        if self
            .browsing
            .as_ref()
            .is_some_and(|browsing| !self.hover || now - browsing.turned_at > LINGER)
        {
            self.stop_browsing();
        }
    }

    fn show_browsed(&mut self, cx: &Context<Self>) {
        let Some(browsing) = &self.browsing else {
            return;
        };
        let Some(clip) = self.clips.read(cx).shown().get(browsing.row) else {
            return;
        };
        let rig = &mut self.rig;
        match Mimic::of(clip.kind, &clip.content) {
            Mimic::Color(color) => rig.tint.show(Paint::Body(color), LINGER * 1000.),
            _ => rig.tint.fade(motion::FAST),
        }
        let label = label(browsing.row, &panel::name(clip));
        rig.bubble.flip_to(clip.clone(), label, LINGER * 1000.);
        play(Sound::Select);
        for eye in &mut self.rig.eyes {
            eye.scale_y.kick(FLICK);
        }
    }
}

/// The clip's place in the history and its name, cut short.
fn label(row: usize, name: &str) -> String {
    let mut chars = name.chars();
    let short: String = chars.by_ref().take(LABEL_CHARS).collect();
    let cut = if chars.next().is_some() { "…" } else { "" };
    format!("{} · {short}{cut}", row + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_count_from_one_and_cut_long_names() {
        assert_eq!(label(0, "npm install"), "1 · npm install");
        let long = "a".repeat(LABEL_CHARS + 5);
        let cut = label(2, &long);
        assert!(cut.starts_with("3 · ") && cut.ends_with('…'));
        assert_eq!(
            cut.chars().count(),
            "3 · ".chars().count() + LABEL_CHARS + 1
        );
        assert!(!label(0, &"a".repeat(LABEL_CHARS)).ends_with('…'));
    }
}
