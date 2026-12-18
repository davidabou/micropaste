//! A clip dragged out of the panel goes on to the other apps: once the cursor leaves the panel,
//! the system's drag and drop takes over, and the clip drops as its text, files or image.

use gpui::{Context, Window};

use super::{Companion, Mode};

impl Companion {
    /// Hands a clip dragged past the panel's edge over to the system's drag and drop.
    pub(super) fn drag_out_if_left(
        &mut self,
        over_panel: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !cx.has_active_drag() {
            self.dragged = None;
            return;
        }
        if over_panel || self.mode != Mode::Open || self.dragging_out {
            return;
        }
        let Some(clip) = self.dragged else {
            return;
        };
        self.dragging_out = true;
        self.sorting = None;
        cx.spawn_in(window, async move |this, cx| {
            let what = this
                .update_in(cx, |this, window, cx| {
                    if cx.stop_active_drag(window) {
                        this.clips.read(cx).drag_out(clip)
                    } else {
                        None
                    }
                })
                .ok()
                .flatten();
            // Out of any update: the system runs the drag in a loop of its own until the drop.
            let dropped = what.as_ref().is_some_and(platform::drag_out);
            let _ = this.update_in(cx, |this, window, cx| {
                this.dragging_out = false;
                this.dragged = None;
                let back_on_panel = this
                    .overlay
                    .cursor(window.scale_factor())
                    .is_some_and(|cursor| this.pose().shape().contains(cursor));
                if dropped && !back_on_panel {
                    this.clips.update(cx, |clips, _| clips.count_paste(clip));
                    this.dropped_out();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Dropped in another app: the panel closes and the companion hops, as for a paste.
    fn dropped_out(&mut self) {
        if self.mode == Mode::Open {
            self.close_then(|timeline| Self::hop(timeline, "Dropped"));
        } else {
            self.react();
            Self::hop(&mut self.timeline, "Dropped");
        }
    }
}
