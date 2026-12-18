//! Narrowing the panel to the clips copied from one app: a click on a clip's source, in its row
//! or its details. The app shows in the search field until the filter is taken off.

use gpui::Context;
use sound::{Sound, play};

use super::Companion;

impl Companion {
    pub(super) fn filter_by_source(&mut self, app: String, cx: &mut Context<Self>) {
        self.close_details();
        self.set_source(Some(app), cx);
    }

    pub(super) fn clear_source(&mut self, cx: &mut Context<Self>) {
        self.set_source(None, cx);
    }

    fn set_source(&mut self, source: Option<String>, cx: &mut Context<Self>) {
        if source.as_deref() == self.clips.read(cx).source() {
            return;
        }
        self.clips
            .update(cx, |clips, cx| clips.set_source(source, cx));
        play(Sound::Select);
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.rig.held_header = None;
        // The list fades in anew, as for another tab.
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
        if self.clips.read(cx).shown().is_empty() {
            self.puzzled(0.);
        }
    }
}
