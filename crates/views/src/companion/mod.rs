//! The companion: a small character above the taskbar that morphs into the clips panel,
//! in one transparent always-on-top window.

mod eye;
mod eye_shapes;
mod goo;
mod idle;
mod motion;
mod panel;
mod pose;
mod rig;
mod shape;
mod timeline;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, Pixels, Point, Window,
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use platform::{AppWindow, Overlay};
use state::{ClipId, Clips, ClipsEvent};
use ui::{ActiveTheme, TextInput, TextInputEvent};

use eye_shapes::EyeShape;
use idle::Idle;
use panel::{ANIMATED_ROWS, ROW_HEIGHT, ROW_PITCH};
use pose::Pose;
use rig::{Geometry, Rig};
use timeline::Timeline;

// A long frame (a hitch, a breakpoint) is cut, so nothing leaps.
const MAX_FRAME: f32 = 0.05;
const BREATH_PERIOD: f32 = 3.2;
const BORDER_ANGLE: f32 = 135.;
// Lets the previous app take the foreground before it gets Ctrl+V.
const PASTE_DELAY: Duration = Duration::from_millis(40);
// The eyes follow the cursor for a while after it moves, then wander.
const FOLLOW_FOR: f32 = 2.5;
const FOLLOW_RANGE: f32 = 240.;
const HOVER_LIFT: f32 = -2.;
const HOVER_EYES: f32 = 1.08;
const BLINK_SHUT: f32 = 0.05;
const BLINK_HOLD_MS: f32 = 85.;
// Opening: the eyes leave one after the other, then the panel's items arrive in turn.
const OPEN_EYE_DELAYS: [f32; 2] = [75., 40.];
const OPEN_HEADER_AT: f32 = 165.;
const OPEN_SEARCH_AT: f32 = 205.;
const OPEN_ROWS_AT: f32 = 245.;
const OPEN_ROW_STAGGER: f32 = 28.;
const ROW_RISE: f32 = 18.;
const GLANCE_AT_LIST_FOR: [f32; 2] = [160., 420.];
// Closing: the content fades first, then the body lands with a squash.
const CLOSE_BODY_AT: f32 = 70.;
const LANDED_WITHIN: f32 = 8.;
const LANDING_TIMEOUT: f32 = 600.;
// The landing squash, as velocity kicks on the body's scale (x, y) and the eyes' height.
const LANDING_SQUASH: [f32; 2] = [2.2, -3.2];
const LANDING_EYE_SQUASH: f32 = -3.5;
// Favorite: the eyes part a little, merge into one star that turns by a branch and twinkles,
// then split back.
const FAVORITE_SPREAD: [f32; 2] = [3., 2.];
const FAVORITE_MERGE_AT: f32 = 130.;
const MERGED_WITHIN: f32 = 1.5;
const MERGE_TIMEOUT: f32 = 400.;
const BLOOM_AFTER: f32 = 40.;
const STAR_TURN: f32 = 72.;
const STAR_SCALE: [f32; 2] = [1.15, 1.1];
const TWINKLES: [(f32, f32, f32); 2] = [(440., 4., -140.), (860., 3., 0.)];
const SPLIT_AT: f32 = 1380.;
const UNTURN_AT: f32 = 1920.;
// Copy: the companion senses it coming, gulps with its eyes merged, then smiles.
const GULP_AT: f32 = 240.;
const GULP_HOLD: f32 = 150.;
const GULP_EYE_GAP: f32 = 2.5;
const GULP_EYE_DROP: f32 = 2.;
const SMILE_FOR: f32 = 920.;
const SMILE_IN_PANEL_FOR: f32 = 700.;
const NEW_ROW_FROM: f32 = -0.55 * ROW_PITCH;
// Duplicate: a sleepy look and a "no" shake.
const DUPLICATE_SHAKE_AT: f32 = 130.;
const DUPLICATE_SHAKE: [f32; 2] = [150., 90.];
const DUPLICATE_LOOKS: [(f32, [f32; 2]); 2] = [(360., [-0.9, 0.25]), (610., [0., 0.15])];
const DUPLICATE_ENDS_AT: f32 = 1260.;
// Sensitive: eyes shut, head turned away, then one eye peeks open before the other.
const SECRET_TURN: f32 = -6.;
const SECRET_PEEK_AT: f32 = 1300.;
const SECRET_OPEN_AT: f32 = 1540.;
// The bubble above the compact companion.
const BUBBLE_ABOVE: f32 = 10.;
const BUBBLE_PADDING: [f32; 2] = [10., 5.];
const BUBBLE_TEXT_SIZE: f32 = 11.5;
const COPIED_BUBBLE: f32 = 1100.;
const DUPLICATE_BUBBLE: f32 = 1300.;
const SECRET_BUBBLE: f32 = 1500.;
// Paste: once landed, it crouches, then hops towards the app with a wink.
const PASTE_AFTER_LANDING: f32 = 260.;
const PASTE_HOP_AT: f32 = 110.;
const PASTE_ENDS_AT: f32 = 810.;
const PASTED_BUBBLE: f32 = 1100.;
/// Seconds the scrollbar stays once the list stops moving and the cursor leaves it.
const SCROLLBAR_LINGER: f32 = 0.8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Idle,
    Open,
}

pub struct Companion {
    clips: Entity<Clips>,
    /// The clips in the panel's rows at the last frame, to slide them when the list changes.
    rows_shown: Vec<ClipId>,
    overlay: Overlay,
    focus: FocusHandle,
    mode: Mode,
    rig: Rig,
    timeline: Timeline,
    idle: Idle,
    hover: bool,
    pressed: bool,
    selected: usize,
    /// The scrollbar's thumb being dragged: the cursor's y and the scroll when it was grabbed.
    scroll_drag: Option<(f32, f32)>,
    /// When the scrollbar was last scrolled, dragged or hovered: it fades out a while after.
    scrollbar_used_at: f32,
    search: Entity<TextInput>,
    /// The app in use before the panel opened, where a paste goes.
    previous: Option<AppWindow>,
    cursor: Option<Point<Pixels>>,
    cursor_moved_at: f32,
    last_frame: Instant,
}

impl Companion {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |this, window, _| {
            if !window.is_window_active() && this.mode == Mode::Open {
                this.close();
            }
        })
        .detach();
        let clips = Clips::global(cx);
        cx.subscribe(&clips, |this, _, event, cx| this.on_clips(event, cx))
            .detach();
        let search = cx.new(|cx| TextInput::new("Search history…", cx));
        cx.subscribe(&search, |this, _, _: &TextInputEvent, cx| {
            this.on_search(cx)
        })
        .detach();
        let geometry = Geometry::new(&cx.theme().metrics);
        Self {
            clips,
            rows_shown: Vec::new(),
            overlay: Overlay::attach(window),
            focus: cx.focus_handle(),
            mode: Mode::Idle,
            rig: Rig::compact(geometry, ANIMATED_ROWS),
            timeline: Timeline::default(),
            idle: Idle::new(),
            hover: false,
            pressed: false,
            selected: 0,
            scroll_drag: None,
            scrollbar_used_at: f32::NEG_INFINITY,
            search,
            previous: None,
            cursor: None,
            cursor_moved_at: f32::NEG_INFINITY,
            last_frame: Instant::now(),
        }
    }

    fn anchor(&self) -> [f32; 2] {
        self.rig.geometry.anchor
    }

    fn pose(&self) -> Pose {
        let phase = (self.timeline.now() * std::f32::consts::TAU / BREATH_PERIOD).sin();
        Pose::new(&self.rig, self.anchor(), phase)
    }

    /// Back to the resting pose of the current mode.
    fn neutral(&mut self) {
        let lifted = self.hover && self.mode == Mode::Idle;
        let rig = &mut self.rig;
        let geometry = rig.geometry;
        let (homes, radius) = match self.mode {
            Mode::Open => (geometry.panel_eyes, geometry.panel_eye_radius),
            Mode::Idle => (geometry.eyes, geometry.eye_radius),
        };
        for (eye, home) in rig.eyes.iter_mut().zip(homes) {
            eye.set_shape(EyeShape::Circle, motion::MORPH);
            eye.scale_x.to_with(1., motion::JELLY);
            eye.scale_y.to_with(1., motion::JELLY);
            eye.rotation.to_with(0., motion::MORPH);
            eye.blink.to_with(1., motion::BLINK);
            eye.go_to(home, motion::EYES);
            eye.radius.to_with(radius, motion::EYES);
        }
        rig.look_override = None;
        let body = &mut rig.body;
        body.rotation.to_with(0., motion::BODY);
        body.x.to_with(0., motion::BODY);
        body.y
            .to_with(if lifted { HOVER_LIFT } else { 0. }, motion::BODY);
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_y.to_with(1., motion::JELLY);
        rig.eye_scale
            .to_with(if lifted { HOVER_EYES } else { 1. }, motion::POP);
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Open {
            return;
        }
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.clips
            .update(cx, |clips, cx| clips.set_query(String::new(), cx));
        self.timeline.interrupt();
        self.mode = Mode::Open;
        self.hover = false;
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.overlay.set_activatable(true);
        self.overlay.activate();
        window.focus(&self.search.focus_handle(cx), cx);

        let rig = &mut self.rig;
        let geometry = rig.geometry;
        rig.look_override = None;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Circle, motion::MORPH);
            eye.scale_x.to_with(1., motion::JELLY);
            eye.scale_y.to_with(1., motion::JELLY);
            eye.scale_y.kick(4.);
            eye.blink.to(1.);
        }
        let body = &mut rig.body;
        body.rotation.to_with(0., motion::BODY);
        body.x.to_with(0., motion::BODY);
        body.y.to_with(0., motion::BODY);
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_x.kick(-1.);
        body.scale_y.to_with(1., motion::JELLY);
        body.scale_y.kick(2.5);
        body.width.to_with(geometry.panel[0], motion::PANEL);
        body.height.to_with(geometry.panel[1], motion::PANEL);
        body.radius.to_with(geometry.panel_radius, motion::PANEL);
        rig.eye_scale.to_with(1., motion::POP);

        // The right eye leads, the left one follows.
        for (i, delay) in OPEN_EYE_DELAYS.into_iter().enumerate() {
            self.timeline.cue(delay, move |rig| {
                let eye = &mut rig.eyes[i];
                eye.go_to(geometry.panel_eyes[i], motion::TRAVEL);
                eye.radius.to_with(geometry.panel_eye_radius, motion::EYES);
            });
        }
        self.timeline.cue(OPEN_HEADER_AT, |rig| rig.header.show());
        self.timeline.cue(OPEN_SEARCH_AT, |rig| rig.search.show());
        self.rig.bubble.hide();
        let shown = self.clips.read(cx).shown().len().min(ANIMATED_ROWS);
        for (i, row) in self.rig.rows.iter_mut().enumerate().take(shown) {
            row.reset(ROW_RISE);
            self.timeline
                .cue(OPEN_ROWS_AT + i as f32 * OPEN_ROW_STAGGER, move |rig| {
                    rig.rows[i].show()
                });
        }
        let footer_at = OPEN_ROWS_AT + shown as f32 * OPEN_ROW_STAGGER;
        self.timeline.cue(footer_at, |rig| rig.footer.show());
        // A glance at the list, then back at you.
        let glance = footer_at + GLANCE_AT_LIST_FOR[0];
        self.timeline
            .cue(glance, |rig| rig.look_override = Some([0., 1.]));
        self.timeline.cue(glance + GLANCE_AT_LIST_FOR[1], |rig| {
            rig.look_override = None
        });
    }

    fn close(&mut self) {
        self.close_then(|_| {});
    }

    /// Closes the panel, then runs `after` once the body has landed.
    fn close_then(&mut self, after: impl FnOnce(&mut Timeline) + 'static) {
        if self.mode != Mode::Open {
            return;
        }
        self.timeline.interrupt();
        self.mode = Mode::Idle;
        self.overlay.set_activatable(false);
        self.neutral();
        let rig = &mut self.rig;
        for reveal in [&mut rig.header, &mut rig.search, &mut rig.footer]
            .into_iter()
            .chain(rig.rows.iter_mut())
        {
            reveal.hide();
        }
        let geometry = rig.geometry;
        self.timeline.cue(CLOSE_BODY_AT, move |rig| {
            let body = &mut rig.body;
            body.width.to_with(geometry.companion, motion::SHRINK);
            body.height.to_with(geometry.companion, motion::SHRINK);
            body.radius
                .to_with(geometry.companion_radius, motion::SHRINK);
            for (eye, home) in rig.eyes.iter_mut().zip(geometry.eyes) {
                eye.go_to(home, motion::SHRINK);
                eye.radius.to_with(geometry.eye_radius, motion::EYES);
                eye.scale_y.kick(-2.5);
            }
        });
        self.timeline.when(
            CLOSE_BODY_AT + LANDING_TIMEOUT,
            move |rig| rig.body.height.value() < geometry.companion + LANDED_WITHIN,
            move |rig, timeline| {
                rig.body.scale_y.kick(LANDING_SQUASH[1]);
                rig.body.scale_x.kick(LANDING_SQUASH[0]);
                for eye in &mut rig.eyes {
                    eye.scale_y.kick(LANDING_EYE_SQUASH);
                }
                after(timeline);
            },
        );
    }

    fn favorite(&mut self) {
        self.timeline.interrupt();
        self.neutral();
        let open = self.mode == Mode::Open;
        let rig = &mut self.rig;
        let geometry = rig.geometry;
        let (home, radius) = if open {
            (geometry.panel_eyes, geometry.panel_eye_radius)
        } else {
            (geometry.eyes, geometry.eye_radius)
        };
        let centre = [
            (home[0][0] + home[1][0]) / 2.,
            if open {
                home[0][1]
            } else {
                -geometry.companion / 2. + 1.
            },
        ];
        let spread = FAVORITE_SPREAD[usize::from(open)];
        let star_scale = STAR_SCALE[usize::from(open)];

        // Anticipation: the eyes part a little and crouch.
        rig.eyes[0].x.to_with(home[0][0] - spread, motion::EYES);
        rig.eyes[1].x.to_with(home[1][0] + spread, motion::EYES);
        for eye in &mut rig.eyes {
            eye.scale_y.to_with(0.86, motion::JELLY);
        }
        if !open {
            rig.body.scale_y.to_with(0.95, motion::JELLY);
            rig.body.scale_x.to_with(1.03, motion::JELLY);
        }
        // They meet in the middle...
        self.timeline.cue(FAVORITE_MERGE_AT, move |rig| {
            for eye in &mut rig.eyes {
                eye.go_to(centre, motion::GULP);
                eye.scale_x.to_with(1.15, motion::GULP);
                eye.scale_y.to_with(0.9, motion::GULP);
            }
        });
        // ...and once merged, bloom into one star that turns by a branch.
        self.timeline.when(
            FAVORITE_MERGE_AT + MERGE_TIMEOUT,
            |rig| (rig.eyes[0].x.value() - rig.eyes[1].x.value()).abs() < MERGED_WITHIN,
            move |_, timeline| {
                timeline.cue(BLOOM_AFTER, move |rig| {
                    for eye in &mut rig.eyes {
                        eye.set_shape(EyeShape::Star, motion::POP);
                        eye.scale_x.to_with(1., motion::JELLY);
                        eye.scale_y.to_with(1., motion::JELLY);
                        eye.rotation.to_with(STAR_TURN, motion::SPIN);
                    }
                    rig.eye_scale.to_with(star_scale, motion::POP);
                    rig.eye_scale.kick(3.5);
                    if !open {
                        let body = &mut rig.body;
                        body.scale_y.to_with(1., motion::JELLY);
                        body.scale_y.kick(2.2);
                        body.scale_x.to_with(1., motion::JELLY);
                        body.scale_x.kick(-1.2);
                        body.y.kick(-120.);
                    }
                });
                for (at, pulse, spin) in TWINKLES {
                    timeline.cue(BLOOM_AFTER + at, move |rig| {
                        rig.eye_scale.kick(pulse);
                        for eye in &mut rig.eyes {
                            eye.rotation.kick(spin);
                        }
                    });
                }
                // The star splits back into two eyes.
                timeline.cue(BLOOM_AFTER + SPLIT_AT, move |rig| {
                    rig.eye_scale.to_with(1., motion::POP);
                    for (eye, home) in rig.eyes.iter_mut().zip(home) {
                        eye.set_shape(EyeShape::Circle, motion::MORPH);
                        eye.go_to(home, motion::POP);
                        eye.radius.to_with(radius, motion::EYES);
                    }
                    if !open {
                        rig.body.scale_y.kick(1.5);
                    }
                });
                // Unseen: the eyes are round again.
                timeline.cue(BLOOM_AFTER + UNTURN_AT, |rig| {
                    for eye in &mut rig.eyes {
                        eye.rotation.jump(0.);
                    }
                });
            },
        );
    }

    fn on_clips(&mut self, event: &ClipsEvent, cx: &App) {
        match event {
            ClipsEvent::Copied { clip, duplicate } => {
                let was_at = self.rows_shown.iter().position(|id| *id == clip.id);
                let searching = !self.clips.read(cx).query().is_empty();
                if *duplicate {
                    self.duplicate();
                } else {
                    if !searching {
                        self.slide_rows(was_at);
                    }
                    self.copied();
                }
            }
            ClipsEvent::Ignored => self.secret(),
        }
    }

    /// A clip came on top: the rows above where it was move down a place, and it drops in.
    fn slide_rows(&mut self, was_at: Option<usize>) {
        self.selected = 0;
        if self.mode != Mode::Open {
            return;
        }
        self.rig.scroll.to(0.);
        let moved = was_at.unwrap_or(ANIMATED_ROWS - 1).min(ANIMATED_ROWS - 1);
        for row in &mut self.rig.rows[1..=moved] {
            row.offset.jump(row.offset.value() - ROW_PITCH);
            row.show();
        }
        let row = &mut self.rig.rows[0];
        row.reset(NEW_ROW_FROM);
        row.show();
    }

    fn max_scroll(&self, cx: &App) -> f32 {
        panel::max_scroll(
            self.rig.geometry.panel[1],
            self.clips.read(cx).shown().len(),
        )
    }

    fn scroll_by(&mut self, delta: f32, cx: &App) {
        let target = self.rig.scroll.target() + delta;
        self.rig.scroll.to(target.clamp(0., self.max_scroll(cx)));
    }

    /// Grabs the thumb under the cursor, or brings it there first when the track is clicked.
    fn grab_scrollbar(&mut self, y: f32, cx: &App) {
        let panel_height = self.rig.geometry.panel[1];
        let rows = self.clips.read(cx).shown().len();
        let list_top =
            f32::from(self.pose().shape().bounds.origin.y) + panel::BORDER + panel::LIST_TOP;
        let Some((top, length)) = panel::thumb(panel_height, rows, self.rig.scroll.target()) else {
            return;
        };
        let at = y - list_top;
        if !(top..top + length).contains(&at) {
            let per_pixel = panel::scroll_per_thumb_pixel(panel_height, rows);
            self.scroll_by((at - (top + length / 2.)) * per_pixel, cx);
        }
        // The drag follows the polled cursor, so it starts from there too.
        let from_y = self.cursor.map_or(y, |cursor| f32::from(cursor.y));
        self.scroll_drag = Some((from_y, self.rig.scroll.target()));
    }

    fn drag_scrollbar(&mut self, cx: &App) {
        let Some((from_y, from_scroll)) = self.scroll_drag else {
            return;
        };
        match self.cursor {
            Some(cursor) if platform::primary_button_down() => {
                let rows = self.clips.read(cx).shown().len();
                let per_pixel = panel::scroll_per_thumb_pixel(self.rig.geometry.panel[1], rows);
                let target = from_scroll + (f32::from(cursor.y) - from_y) * per_pixel;
                self.rig.scroll.jump(target.clamp(0., self.max_scroll(cx)));
            }
            _ => self.scroll_drag = None,
        }
    }

    /// Scrolls just enough to show the selected row whole.
    fn scroll_to_selected(&mut self, cx: &App) {
        let top = self.selected as f32 * ROW_PITCH;
        let height = panel::list_height(self.rig.geometry.panel[1]);
        let target = self
            .rig
            .scroll
            .target()
            .min(top)
            .max(top + ROW_HEIGHT - height);
        self.rig.scroll.to(target.clamp(0., self.max_scroll(cx)));
    }

    /// Starts a reaction to the clipboard. In the panel it plays over the opening rather than
    /// cutting it short, since the opening's steps are what reveal the content.
    fn react(&mut self) {
        if self.mode != Mode::Open {
            self.timeline.interrupt();
        }
        self.neutral();
    }

    fn copied(&mut self) {
        self.react();
        if self.mode == Mode::Open {
            for eye in &mut self.rig.eyes {
                eye.set_shape(EyeShape::Arch, motion::MORPH);
            }
            self.rig.eye_scale.kick(5.);
            self.timeline.cue(SMILE_IN_PANEL_FOR, |rig| {
                for eye in &mut rig.eyes {
                    eye.set_shape(EyeShape::Circle, motion::MORPH);
                }
            });
            return;
        }
        let rig = &mut self.rig;
        let geometry = rig.geometry;
        rig.bubble.hide();
        // It looks up at what is coming.
        rig.look_override = Some([0., -1.]);
        rig.eye_scale.to_with(1.12, motion::POP);
        rig.body.scale_y.to_with(1.05, motion::JELLY);
        rig.body.scale_x.to_with(0.97, motion::JELLY);
        // The gulp: the body squashes and the eyes run together.
        self.timeline.cue(GULP_AT, move |rig| {
            let middle = (geometry.eyes[0][0] + geometry.eyes[1][0]) / 2.;
            for (eye, (side, home)) in rig
                .eyes
                .iter_mut()
                .zip([-1., 1.].into_iter().zip(geometry.eyes))
            {
                eye.go_to(
                    [middle + side * GULP_EYE_GAP, home[1] + GULP_EYE_DROP],
                    motion::GULP,
                );
                eye.scale_y.to_with(0.8, motion::GULP);
                eye.scale_x.to_with(1.1, motion::GULP);
            }
            rig.body.scale_y.to_with(0.82, motion::GULP);
            rig.body.scale_x.to_with(1.14, motion::GULP);
            rig.eye_scale.to_with(1.16, motion::GULP);
            rig.look_override = Some([0., 0.4]);
        });
        // The release: a stretch, and the eyes part smiling.
        self.timeline.cue(GULP_AT + GULP_HOLD, move |rig| {
            rig.body.scale_y.to_with(1., motion::JELLY);
            rig.body.scale_y.kick(1.2);
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_x.kick(-0.8);
            for (eye, home) in rig.eyes.iter_mut().zip(geometry.eyes) {
                eye.go_to(home, motion::POP);
                eye.scale_x.to_with(1., motion::JELLY);
                eye.scale_y.to_with(1., motion::JELLY);
                eye.scale_y.kick(3.);
                eye.set_shape(EyeShape::Arch, motion::MORPH);
            }
            rig.eye_scale.to_with(1., motion::POP);
            rig.look_override = None;
            rig.bubble.show("Copied", COPIED_BUBBLE);
        });
        self.timeline.cue(GULP_AT + GULP_HOLD + SMILE_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }

    fn duplicate(&mut self) {
        self.react();
        let open = self.mode == Mode::Open;
        let rig = &mut self.rig;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Sleepy, motion::MORPH);
        }
        rig.look_override = Some([0.9, 0.25]);
        if !open {
            rig.bubble.show("Already in your history", DUPLICATE_BUBBLE);
        }
        self.timeline.cue(DUPLICATE_SHAKE_AT, move |rig| {
            rig.body.x.to_with(0., motion::SHAKE);
            rig.body.x.kick(DUPLICATE_SHAKE[usize::from(open)]);
        });
        for (at, look) in DUPLICATE_LOOKS {
            self.timeline
                .cue(at, move |rig| rig.look_override = Some(look));
        }
        self.timeline.cue(DUPLICATE_ENDS_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
            rig.look_override = None;
            rig.body.x.to_with(0., motion::BODY);
        });
    }

    /// "I saw nothing": eyes shut and head turned while a password goes by.
    fn secret(&mut self) {
        self.react();
        let open = self.mode == Mode::Open;
        let rig = &mut self.rig;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Closed, motion::GULP);
            eye.scale_x.to_with(1.08, motion::MORPH);
        }
        rig.look_override = Some([-1., 0.2]);
        if !open {
            rig.body.rotation.to_with(SECRET_TURN, motion::BODY);
            rig.body.x.to_with(-2., motion::BODY);
            rig.body.scale_y.kick(-2.);
            rig.bubble.show("Ignored · sensitive data", SECRET_BUBBLE);
        }
        self.timeline.cue(SECRET_PEEK_AT, |rig| {
            rig.body.rotation.to_with(0., motion::BODY);
            rig.body.x.to_with(0., motion::BODY);
            rig.eyes[1].set_shape(EyeShape::Circle, motion::MORPH);
            rig.look_override = Some([-0.4, 0.]);
        });
        self.timeline.cue(SECRET_OPEN_AT, |rig| {
            rig.eyes[0].set_shape(EyeShape::Circle, motion::MORPH);
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1., motion::MORPH);
            }
            rig.eye_scale.kick(3.);
            rig.look_override = None;
        });
    }

    /// The paste: a crouch, then a hop towards the app, with a wink.
    fn hop(timeline: &mut Timeline) {
        timeline.cue(PASTE_AFTER_LANDING, |rig| {
            rig.body.scale_y.to_with(0.9, motion::GULP);
            rig.body.scale_x.to_with(1.07, motion::GULP);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(0.75, motion::GULP);
            }
        });
        timeline.cue(PASTE_AFTER_LANDING + PASTE_HOP_AT, |rig| {
            let body = &mut rig.body;
            body.scale_y.to_with(1., motion::JELLY);
            body.scale_y.kick(2.);
            body.scale_x.to_with(1., motion::JELLY);
            body.scale_x.kick(-1.5);
            body.y.to_with(0., motion::BODY);
            body.y.kick(-170.);
            body.rotation.to_with(0., motion::BODY);
            body.rotation.kick(-60.);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(1., motion::JELLY);
            }
            rig.eyes[0].set_shape(EyeShape::Arch, motion::MORPH);
            rig.look_override = Some([-0.8, -0.8]);
            rig.bubble.show("Pasted", PASTED_BUBBLE);
        });
        timeline.cue(PASTE_AFTER_LANDING + PASTE_HOP_AT + PASTE_ENDS_AT, |rig| {
            rig.eyes[0].set_shape(EyeShape::Circle, motion::MORPH);
            rig.look_override = None;
        });
    }

    fn close_and_return(&mut self) {
        self.close();
        if let Some(previous) = self.previous {
            previous.activate();
        }
    }

    fn paste(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.rows_shown.get(index).copied() else {
            return;
        };
        self.clips
            .update(cx, |clips, cx| clips.write_to_clipboard(id, cx));
        self.close_then(Self::hop);
        let Some(target) = self.previous else {
            return;
        };
        target.activate();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(PASTE_DELAY).await;
            platform::send_paste();
        })
        .detach();
    }

    fn press(&mut self) {
        if self.mode != Mode::Idle {
            return;
        }
        self.pressed = true;
        let body = &mut self.rig.body;
        body.scale_x.to_with(1.07, motion::GULP);
        body.scale_y.to_with(0.9, motion::GULP);
        for eye in &mut self.rig.eyes {
            eye.scale_y.to_with(0.82, motion::GULP);
        }
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        if self.hover {
            self.open(window, cx);
            return;
        }
        let body = &mut self.rig.body;
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_y.to_with(1., motion::JELLY);
        for eye in &mut self.rig.eyes {
            eye.scale_y.to_with(1., motion::JELLY);
        }
    }

    fn set_hover(&mut self, hover: bool) {
        if hover == self.hover || (hover && self.mode != Mode::Idle) {
            return;
        }
        self.hover = hover;
        if !self.timeline.busy() && self.mode == Mode::Idle {
            let rig = &mut self.rig;
            rig.body
                .y
                .to_with(if hover { HOVER_LIFT } else { 0. }, motion::BODY);
            rig.eye_scale
                .to_with(if hover { HOVER_EYES } else { 1. }, motion::POP);
        }
    }

    fn blink(&mut self, eye: usize, delay: f32) {
        self.timeline.after(delay, move |rig| {
            rig.eyes[eye].blink.to_with(BLINK_SHUT, motion::BLINK)
        });
        self.timeline.after(delay + BLINK_HOLD_MS, move |rig| {
            rig.eyes[eye].blink.to_with(1., motion::BLINK)
        });
    }

    /// Cursor, hover, press, blinks and gaze: what changes without an action.
    fn track(&mut self, pose: &Pose, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.timeline.now();
        if let Some(app) = self.overlay.foreground_app() {
            self.previous = Some(app);
        }
        let cursor = self.overlay.cursor(window.scale_factor());
        if cursor != self.cursor {
            self.cursor = cursor;
            self.cursor_moved_at = now;
        }
        let hit = cursor.is_some_and(|cursor| pose.shape().contains(cursor));
        self.overlay.set_click_through(!hit);
        self.set_hover(hit);
        if self.pressed && !platform::primary_button_down() {
            self.release(window, cx);
        }
        self.drag_scrollbar(cx);
        let over_scrollbar = self.mode == Mode::Open
            && cursor.is_some_and(|cursor| panel::over_scrollbar(pose.shape().bounds, cursor));
        if over_scrollbar || self.scroll_drag.is_some() || !self.rig.scroll.is_at_rest() {
            self.scrollbar_used_at = now;
        }
        let shown = now - self.scrollbar_used_at < SCROLLBAR_LINGER;
        self.rig.scrollbar.to(if shown { 1. } else { 0. });

        if let Some(double) = self.idle.blink(now)
            && !self.timeline.busy()
            && !self.pressed
        {
            self.blink(0, 0.);
            self.blink(1, 10.);
            if double {
                self.blink(0, 240.);
                self.blink(1, 250.);
            }
        }

        let rig = &self.rig;
        let [lx, ly] = if let Some(look) = rig.look_override {
            look
        } else if let Some(cursor) = cursor.filter(|_| now - self.cursor_moved_at < FOLLOW_FOR) {
            let [ax, ay] = self.anchor();
            let centre = [
                ax + (rig.eyes[0].x.value() + rig.eyes[1].x.value()) / 2.,
                ay + (rig.eyes[0].y.value() + rig.eyes[1].y.value()) / 2.,
            ];
            let (dx, dy) = (
                f32::from(cursor.x) - centre[0],
                f32::from(cursor.y) - centre[1],
            );
            let distance = dx.hypot(dy).max(1.);
            let reach = (distance / FOLLOW_RANGE).min(1.);
            [dx / distance * reach, dy / distance * reach]
        } else {
            self.idle.saccade(now)
        };
        let panelness = self.rig.panelness();
        let compact = self.rig.geometry.companion;
        self.rig.look[0].to(lx * lerp(0.075 * compact, 2.4, panelness));
        self.rig.look[1].to(ly * lerp(0.07 * compact, 2.2, panelness));
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Open {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        // AltGr is Ctrl+Alt on Windows, and it types.
        let command = (modifiers.control && !modifiers.alt) || modifiers.platform;
        let searching = !self.clips.read(cx).query().is_empty();
        let count = self.rows_shown.len().max(1);
        match event.keystroke.key.as_str() {
            "down" => {
                self.selected = (self.selected + 1) % count;
                self.scroll_to_selected(cx);
            }
            "up" => {
                self.selected = (self.selected + count - 1) % count;
                self.scroll_to_selected(cx);
            }
            "enter" => self.paste(self.selected, cx),
            "escape" if searching => self.search.update(cx, |search, cx| search.set_text("", cx)),
            "escape" => self.close_and_return(),
            "d" if command => self.favorite(),
            _ => return,
        }
        // Handled here: the search field doesn't get it as a character.
        cx.stop_propagation();
    }

    /// Shows only the clips containing what the search field holds, from the top.
    fn on_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_owned();
        self.clips
            .update(cx, |clips, cx| clips.set_query(query, cx));
        self.selected = 0;
        self.rig.scroll.jump(0.);
    }
}

fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        let pose = self.pose();
        self.track(&pose, window, cx);
        self.timeline.advance(dt, &mut self.rig);
        self.rig.step(dt);
        // The companion breathes, blinks and follows the cursor: it never stops animating.
        window.request_animation_frame();

        let theme = *cx.theme();
        let colors = theme.colors;
        let clips = self.clips.read(cx);
        self.rows_shown = clips.shown().iter().map(|clip| clip.id).collect();
        let pose = self.pose();
        let shape = pose.shape();
        let look = [self.rig.look[0].value(), self.rig.look[1].value()];
        let eye_scale = self.rig.eye_scale.value();
        let contours = [
            self.rig.eyes[0].contour(look, eye_scale),
            self.rig.eyes[1].contour(look, eye_scale),
        ];

        let body = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let border = linear_gradient(
                    BORDER_ANGLE,
                    linear_color_stop(colors.body_border_from, 0.),
                    linear_color_stop(colors.body_border_to, 1.),
                );
                if let Some(outline) = pose.body(0.) {
                    window.paint_path(outline, border);
                }
                if let Some(fill) = pose.body(panel::BORDER) {
                    window.paint_path(fill, colors.body);
                }
            },
        )
        .absolute()
        .size_full();

        let eyes = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let merged = goo::merge(&contours[0], &contours[1]);
                let outlines: Vec<&[[f32; 2]]> = match &merged {
                    Some(outlines) => outlines.iter().map(Vec::as_slice).collect(),
                    None => contours.iter().map(|c| c.as_slice()).collect(),
                };
                for outline in outlines {
                    if let Some(path) = pose.eye(outline) {
                        window.paint_path(path, colors.eye);
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let showing_content = self.mode == Mode::Open || self.rig.header.opacity.value() > 0.01;
        let surface = div()
            .id("companion")
            .absolute()
            .left(shape.bounds.origin.x)
            .top(shape.bounds.origin.y)
            .w(shape.bounds.size.width)
            .h(shape.bounds.size.height)
            .rounded(shape.radius)
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.press()))
            .when(showing_content, |surface| {
                surface.child(panel::render(
                    &self.rig,
                    panel::Content {
                        clips: clips.shown(),
                        count: clips.count(),
                        selected: self.selected,
                        query: clips.query(),
                        search: &self.search,
                        now: unix_millis(),
                    },
                    cx,
                ))
            });

        // From the body's bottom-right corner to the window's.
        let viewport = window.viewport_size();
        let margin = [
            f32::from(viewport.width) - self.anchor()[0],
            f32::from(viewport.height) - self.anchor()[1],
        ];
        let bubble = &self.rig.bubble;
        let bubble_opacity = bubble.opacity.value().clamp(0., 1.) * (1. - self.rig.panelness());
        let bubble = (bubble_opacity > 0.01).then(|| {
            let scale = bubble.scale.value().max(0.);
            let [padding_x, padding_y] = BUBBLE_PADDING.map(|side| side * scale);
            div()
                .absolute()
                .right(px(margin[0]))
                .bottom(px(margin[1] + self.rig.geometry.companion + BUBBLE_ABOVE
                    - bubble.y.value()
                    - self.rig.body.y.value()))
                .opacity(bubble_opacity)
                .px(px(padding_x))
                .py(px(padding_y))
                .rounded_full()
                .bg(colors.bubble)
                .border_1()
                .border_color(colors.bubble_border)
                .text_size(px(BUBBLE_TEXT_SIZE * scale))
                .font_weight(gpui::FontWeight::MEDIUM)
                .whitespace_nowrap()
                .child(bubble.text.clone())
        });

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .relative()
            .font_family(theme.font_family)
            .text_color(colors.text)
            .child(body)
            .child(surface)
            .child(eyes)
            .children(bubble)
    }
}
