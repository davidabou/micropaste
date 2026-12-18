//! Copying from the panel without pasting: a clip back on the clipboard, or a color in another
//! notation.

use std::time::Instant;

use gpui::Context;
use state::{ClipId, Tab};

use super::mimic::{self, Mimic};
use super::{Companion, Mode, NOT_FOUND};

impl Companion {
    /// Puts a clip on the clipboard, moved back on top, and leaves the panel open.
    pub(super) fn copy_clip(&mut self, id: ClipId, cx: &mut Context<Self>) {
        let clips = self.clips.read(cx);
        let Some(at) = clips.shown().iter().position(|clip| clip.id == id) else {
            return;
        };
        let clip = clips.shown()[at].clone();
        let in_history = clips.tab() == Tab::History && !clips.filtered();
        if !self
            .clips
            .update(cx, |clips, cx| clips.write_to_clipboard(id, cx))
        {
            self.refuse(NOT_FOUND);
            return;
        }
        if in_history && at > 0 && self.mode == Mode::Open {
            self.slide_rows(Some(at));
        }
        self.copied(Mimic::of(clip.kind, &clip.content), mimic::weight(&clip));
    }

    /// Copies a color clip in one of its notations: a copy of its own, made in Mimiq, unless it
    /// is written just as the clip.
    pub(super) fn copy_notation(
        &mut self,
        id: ClipId,
        i: usize,
        notation: String,
        cx: &mut Context<Self>,
    ) {
        let as_written = self
            .clips
            .read(cx)
            .shown()
            .iter()
            .any(|clip| clip.id == id && clip.content.trim() == notation);
        if as_written {
            self.copy_clip(id, cx);
        } else {
            self.clips
                .update(cx, |clips, cx| clips.copy_text(notation, cx));
        }
        if let Some(details) = self
            .details
            .as_mut()
            .filter(|details| details.clip.id == id)
        {
            details.copied = Some((i, Instant::now()));
        }
    }
}
