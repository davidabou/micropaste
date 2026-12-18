//! Files dragged in from another app, such as the desktop: dropped on the compact companion,
//! they go into the Favorites; held over it a while, the panel opens for a collection's tab.
//! They stay out of the history until they are copied.

use std::f32::consts::TAU;

use gpui::{Context, ExternalPaths, Window};
use sound::{Sound, play};
use state::{CollectionId, Tab};

use super::{COPIED_BUBBLE, Companion, EyeShape, Mode, lerp, motion};

/// Seconds files are held over the compact companion before the panel opens for them.
const OPEN_FOR_FILES_AFTER: f32 = 0.6;
// Files coming: it opens wide to take them, wider and wider until the panel opens, its eyes
// parting and growing, quivering more and more.
const CATCH_WIDE: [f32; 2] = [1.12, 0.93];
const CATCH_EYES: f32 = 1.3;
const CATCH_SPREAD: f32 = 3.;
/// In degrees.
const CATCH_QUIVER: f32 = 3.;
const CATCH_QUIVER_HZ: f32 = 7.;
const NOTICE_EYE_KICK: f32 = 5.;
const NOTICE_STRETCH_KICK: [f32; 2] = [-1.5, 2.5];
// Taken away: it looks down after them, let down.
const LET_DOWN_LOOK: [f32; 2] = [0.4, 1.];
const LET_DOWN_SQUASH_KICK: f32 = -2.;
const LET_DOWN_FOR: f32 = 650.;

impl Companion {
    /// Opens the panel for files held over the companion, and closes it if they are taken
    /// away, or once a press lands outside it after they are dropped in.
    pub(super) fn hold_files(&mut self, over: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() {
            self.carrying_files = false;
        }
        let now = self.timeline.now();
        let holding = self.carrying_files && over && self.mode == Mode::Idle;
        match (self.files_held_since, holding) {
            (None, true) => {
                self.files_held_since = Some(now);
                self.notice_files();
            }
            (Some(since), true) => {
                let held = (now - since) / OPEN_FOR_FILES_AFTER;
                if held >= 1. {
                    self.files_held_since = None;
                    self.open(window, cx);
                } else {
                    self.reach_for_files(held, now);
                }
            }
            (Some(_), false) => {
                self.files_held_since = None;
                if self.mode == Mode::Idle {
                    self.let_down();
                }
            }
            (None, false) => {}
        }
        // Never focused, the panel is not told when another window is clicked.
        let Some(dropped) = self.opened_for_files else {
            return;
        };
        if self.mode == Mode::Open
            && !window.is_window_active()
            && !self.carrying_files
            && !over
            && (!dropped || platform::primary_button_down())
        {
            self.close();
        }
    }

    /// Keeps the files dropped `on` a collection's tab, else in the collection shown, else in
    /// the Favorites.
    pub(super) fn drop_files(
        &mut self,
        on: Option<CollectionId>,
        paths: &ExternalPaths,
        cx: &mut Context<Self>,
    ) {
        // A clip dragged out to the other apps, and back.
        if self.dragging_out {
            return;
        }
        self.files_held_since = None;
        let collection = on.unwrap_or_else(|| match (self.mode, self.clips.read(cx).tab()) {
            (Mode::Open, Tab::Collection(shown)) => shown,
            _ => CollectionId::FAVORITES,
        });
        if let Some(dropped) = &mut self.opened_for_files {
            *dropped = true;
        }
        let added = self.clips.update(cx, |clips, cx| {
            clips.keep_files(collection, paths.paths(), cx)
        });
        match (self.mode, added) {
            (Mode::Open, true) => self.added_to(collection),
            (Mode::Open, false) => {}
            (Mode::Idle, true) => self.favorite_files(),
            (Mode::Idle, false) => self.duplicate("Already in Favorites"),
        }
    }

    /// Files came over the compact companion: wide-eyed, it springs up.
    fn notice_files(&mut self) {
        self.react();
        play(Sound::Pop);
        let rig = &mut self.rig;
        rig.eye_scale.kick(NOTICE_EYE_KICK);
        rig.body.scale_x.kick(NOTICE_STRETCH_KICK[0]);
        rig.body.scale_y.kick(NOTICE_STRETCH_KICK[1]);
    }

    /// `held`, from 0 to 1, is how near the panel is to opening.
    fn reach_for_files(&mut self, held: f32, now: f32) {
        let eased = held * held * (3. - 2. * held);
        let rig = &mut self.rig;
        let homes = rig.geometry.eyes;
        let body = &mut rig.body;
        body.scale_x
            .to_with(lerp(1., CATCH_WIDE[0], eased), motion::JELLY);
        body.scale_y
            .to_with(lerp(1., CATCH_WIDE[1], eased), motion::JELLY);
        let quiver = (now * CATCH_QUIVER_HZ * TAU).sin() * CATCH_QUIVER * eased;
        body.rotation.to_with(quiver, motion::SHAKE);
        rig.eye_scale
            .to_with(lerp(1., CATCH_EYES, eased), motion::POP);
        for ((eye, home), side) in rig.eyes.iter_mut().zip(homes).zip([-1., 1.]) {
            eye.go_to(
                [home[0] + side * CATCH_SPREAD * eased, home[1]],
                motion::EYES,
            );
        }
    }

    /// Files dropped on the compact companion went into the Favorites.
    fn favorite_files(&mut self) {
        play(Sound::Drop);
        self.favorite();
        self.rig.bubble.show("Added to Favorites", COPIED_BUBBLE);
    }

    /// The files went away without being dropped.
    fn let_down(&mut self) {
        self.react();
        let rig = &mut self.rig;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Sleepy, motion::MORPH);
        }
        rig.look_override = Some(LET_DOWN_LOOK);
        rig.body.scale_y.kick(LET_DOWN_SQUASH_KICK);
        self.timeline.cue(LET_DOWN_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
            rig.look_override = None;
        });
    }
}
