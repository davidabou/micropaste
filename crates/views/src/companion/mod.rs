//! The companion: a small character above the taskbar that morphs into the clips panel,
//! in one transparent always-on-top window.

mod drag;
mod eye;
mod eye_shapes;
mod goo;
mod icon;
mod idle;
mod layout;
mod menu;
mod mimic;
mod motion;
mod panel;
mod pose;
mod rig;
mod shape;
mod sleep;
mod timeline;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent,
    Pixels, Point, ScrollHandle, SharedString, Subscription, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px,
};
use platform::{AppWindow, Overlay};
use sound::{Sound, play};
use state::{ClipId, Clips, ClipsEvent, CollectionId, Settings, Tab};
use ui::{ActiveTheme, IconName, TextInput, TextInputEvent};

use eye_shapes::EyeShape;
pub use icon::icon;
use idle::Idle;
use layout::Layout;
use menu::{Action, Item, Menu, Target};
use mimic::Mimic;
use panel::{ANIMATED_ROWS, ROW_HEIGHT, ROW_PITCH};
use pose::Pose;
use rig::{ClosedTab, Geometry, Rig};
use timeline::Timeline;

// A long frame (a hitch, a breakpoint) is cut, so nothing leaps.
const MAX_FRAME: f32 = 0.05;
const BREATH_PERIOD: f32 = 3.2;
const SLEEP_BREATH_PERIOD: f32 = 4.4;
const BORDER_ANGLE: f32 = 135.;
// Lets the previous app take the foreground before it gets Ctrl+V.
const PASTE_DELAY: Duration = Duration::from_millis(40);
/// A collection's menu hangs this far below its tab.
const MENU_BELOW_TAB: f32 = 6.;
// The eyes follow the cursor for a while after it moves, then wander.
const FOLLOW_FOR: f32 = 2.5;
const FOLLOW_RANGE: f32 = 240.;
const HOVER_LIFT: f32 = -2.;
const HOVER_EYES: f32 = 1.08;
const BLINK_SHUT: f32 = 0.05;
const BLINK_HOLD_MS: f32 = 85.;
// Opening: the eyes leave one after the other, the header and search arrive in turn, then
// the clips arrive together the same way.
const OPEN_EYE_DELAYS: [f32; 2] = [75., 40.];
const OPEN_HEADER_AT: f32 = 165.;
const OPEN_SEARCH_AT: f32 = 205.;
const OPEN_ROWS_AT: f32 = 245.;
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
// Copy: the eyes rise and merge into a drop that falls, faster and faster, stretching, then
// splats and bursts into two eyes that take after the clip, on the sound's two clicks.
const DROP_RISE: f32 = 12.;
const DROP_GAP: f32 = 2.5;
const DROP_GATHER_AT: f32 = 150.;
const DROP_SCALE: f32 = 1.16;
const DROP_FALL_AT: f32 = 280.;
// A long text: the drop gathers bigger, the body strains and trembles under it a while, and it
// lands harder.
const HEAVY_DROP_SCALE: f32 = 1.42;
const HEAVY_STRAIN: [f32; 2] = [1.07, 0.94];
const HEAVY_TREMBLES: [(f32, f32); 2] = [(60., 70.), (170., -60.)];
const HEAVY_HOLD: f32 = 280.;
const HEAVY_SPLAT: f32 = 1.7;
// The drop aims past the eyes' line, so it still speeds up when it gets there.
const DROP_FALL_PAST: f32 = 24.;
const DROP_FALL_TIMEOUT: f32 = 400.;
const DROP_TAIL: f32 = 0.6;
const SPLAT_SINK: f32 = 3.;
const SPLAT_SPREAD: f32 = 3.;
const SPLAT_SQUASH: [f32; 2] = [1.4, -2.];
const BURST_AFTER: f32 = 60.;
const SMILE_FOR: f32 = 920.;
const SMILE_IN_PANEL_FOR: f32 = 700.;
/// Eyes that take after the clip stay longer than a smile, to be made out.
const MIMIC_FOR: f32 = 1500.;
const NEW_ROW_FROM: f32 = -0.55 * ROW_PITCH;
/// How far the list comes in from the side when another tab is shown.
const TAB_SLIDE: f32 = 36.;
// A clip dropped in a collection: the eyes pop.
const DROP_EYE_KICK: f32 = 3.;
// Delete: the eyes scrunch up with the crumpling paper, tilted, then follow it down. The
// rows below wait for the clip to crumple before closing the gap.
const CRUMPLE_SQUASH: [f32; 2] = [1.2, 0.4];
const CRUMPLE_TILT: f32 = 12.;
const CRUMPLE_DROP_AT: f32 = 150.;
const CRUMPLE_ENDS_AT: f32 = 560.;
const GAP_CLOSES_AT: f32 = 90.;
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
const PASTE_AFTER_LANDING: f32 = 30.;
const PASTE_HOP_AT: f32 = 110.;
const PASTE_ENDS_AT: f32 = 810.;
const PASTED_BUBBLE: f32 = 1100.;
/// Seconds the scrollbar stays once the list stops moving and the cursor leaves it.
const SCROLLBAR_LINGER: f32 = 0.8;
/// Clicking the tray icon first takes the focus from the panel, which closes it: the click that
/// follows must not open it again.
const REOPEN_AFTER_BLUR: f32 = 0.4;

/// A clip dragged through its collection's list.
#[derive(Clone, Copy, Debug)]
struct Sorting {
    clip: ClipId,
    from: usize,
    /// Where it goes if dropped now.
    to: usize,
}

impl Sorting {
    /// How far row `i` moves to make room.
    fn shift(sorting: Option<Self>, i: usize) -> f32 {
        let Some(Self { from, to, .. }) = sorting else {
            return 0.;
        };
        if i == from {
            (to as f32 - from as f32) * ROW_PITCH
        } else if from < i && i <= to {
            -ROW_PITCH
        } else if to <= i && i < from {
            ROW_PITCH
        } else {
            0.
        }
    }
}

/// A collection's name being typed: a new one's, or a new name for one.
struct Naming {
    input: Entity<TextInput>,
    renaming: Option<CollectionId>,
    _blur: Subscription,
}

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
    /// Where the companion was pressed, in the window: it is dragged from there.
    grab: Option<Point<Pixels>>,
    dragging: bool,
    /// How far the window has moved to make room for the panel, to go back once it closes.
    moved_for_room: [f32; 2],
    selected: usize,
    /// The scrollbar's thumb being dragged: the cursor's y and the scroll when it was grabbed.
    scroll_drag: Option<(f32, f32)>,
    /// When the scrollbar was last scrolled, dragged or hovered: it fades out a while after.
    scrollbar_used_at: f32,
    search: Entity<TextInput>,
    tabs_scroll: ScrollHandle,
    /// A collection's name, while it is typed.
    naming: Option<Naming>,
    /// The right click's menu, while it is open.
    menu: Option<Menu>,
    /// The menu closed last, on its way out.
    menu_leaving: Option<Menu>,
    sorting: Option<Sorting>,
    /// The app in use before the panel opened, where a paste goes.
    previous: Option<AppWindow>,
    cursor: Option<Point<Pixels>>,
    cursor_moved_at: f32,
    /// The breathing's phase, in radians: its period changes as it falls asleep.
    breath: f32,
    /// When it last had something to do: it dozes off a while after.
    active_at: f32,
    asleep_since: Option<f32>,
    /// Seconds without activity before it dozes off, from the settings: never when `None`.
    sleep_after: Option<f32>,
    /// When the panel last closed because another window took the focus.
    blurred_at: f32,
    last_frame: Instant,
}

impl Companion {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |this, window, _| {
            if !window.is_window_active() && this.mode == Mode::Open {
                this.blurred_at = this.timeline.now();
                this.close();
            }
        })
        .detach();
        let settings = Settings::global(cx);
        cx.observe(&settings, |this, settings, cx| {
            this.sleep_after = sleep_after(&settings, cx);
        })
        .detach();
        let clips = Clips::global(cx);
        cx.subscribe(&clips, |this, _, event, cx| this.on_clips(event, cx))
            .detach();
        let search = cx.new(|cx| TextInput::new("Search clips…", cx));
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
            grab: None,
            dragging: false,
            moved_for_room: [0., 0.],
            selected: 0,
            scroll_drag: None,
            scrollbar_used_at: f32::NEG_INFINITY,
            search,
            tabs_scroll: ScrollHandle::new(),
            naming: None,
            menu: None,
            menu_leaving: None,
            sorting: None,
            previous: None,
            cursor: None,
            cursor_moved_at: f32::NEG_INFINITY,
            breath: 0.,
            active_at: 0.,
            asleep_since: None,
            sleep_after: sleep_after(&settings, cx),
            blurred_at: f32::NEG_INFINITY,
            last_frame: Instant::now(),
        }
    }

    fn anchor(&self) -> [f32; 2] {
        let [x, y] = self.rig.geometry.anchor;
        [x + self.rig.shift[0].value(), y + self.rig.shift[1].value()]
    }

    fn pose(&self) -> Pose {
        Pose::new(&self.rig, self.anchor(), self.breath.sin())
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
        self.wake();
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.naming = None;
        self.rig.new_field.jump(0.);
        self.rig.tabs_offset.jump(0.);
        self.rig.hover.clear();
        self.menu = None;
        self.menu_leaving = None;
        self.clips.update(cx, |clips, cx| {
            clips.set_query(String::new(), cx);
            clips.set_tab(Tab::History, cx);
        });
        self.timeline.interrupt();
        self.mode = Mode::Open;
        self.make_room(window.scale_factor());
        play(Sound::Open);
        self.hover = false;
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.rig.held_header = None;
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
        self.timeline.cue(OPEN_ROWS_AT, |rig| {
            for row in &mut rig.rows {
                row.show();
            }
            rig.footer.show();
        });
        // A glance at the list, then back at you.
        let glance = OPEN_ROWS_AT + GLANCE_AT_LIST_FOR[0];
        self.timeline
            .cue(glance, |rig| rig.look_override = Some([0., 1.]));
        self.timeline.cue(glance + GLANCE_AT_LIST_FOR[1], |rig| {
            rig.look_override = None
        });
    }

    /// Opens the panel, from the tray icon's menu.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
    }

    /// Opens the panel, or closes it: from the tray icon.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Open => self.close(),
            Mode::Idle if self.timeline.now() - self.blurred_at < REOPEN_AFTER_BLUR => {}
            Mode::Idle => self.open(window, cx),
        }
    }

    fn close(&mut self) {
        self.close_then(|_| {});
    }

    /// Closes the panel, then runs `after` once the body has landed.
    fn close_then(&mut self, after: impl FnOnce(&mut Timeline) + 'static) {
        if self.mode != Mode::Open {
            return;
        }
        self.naming = None;
        self.menu = None;
        self.menu_leaving = None;
        self.timeline.interrupt();
        self.mode = Mode::Idle;
        play(Sound::Close);
        self.overlay.set_activatable(false);
        self.neutral();
        let home = self.home_shift();
        let rig = &mut self.rig;
        for (spring, home) in rig.shift.iter_mut().zip(home) {
            spring.to_with(home, motion::SHRINK);
        }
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
        self.wake();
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
            play(Sound::Merge);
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
                    play(Sound::Star);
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
                        play(Sound::Twinkle);
                        rig.eye_scale.kick(pulse);
                        for eye in &mut rig.eyes {
                            eye.rotation.kick(spin);
                        }
                    });
                }
                // The star splits back into two eyes.
                timeline.cue(BLOOM_AFTER + SPLIT_AT, move |rig| {
                    play(Sound::Split);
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
                let clips = self.clips.read(cx);
                let in_history = clips.query().is_empty() && clips.tab() == Tab::History;
                if *duplicate {
                    self.duplicate();
                } else {
                    if in_history {
                        self.slide_rows(was_at);
                    }
                    self.copied(
                        Mimic::of(clip.kind, &clip.content),
                        mimic::is_heavy(clip.kind, &clip.content),
                    );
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
        self.rig.held_header = None;
        let moved = was_at.unwrap_or(ANIMATED_ROWS - 1).min(ANIMATED_ROWS - 1);
        for row in &mut self.rig.rows[1..=moved] {
            row.offset.jump(row.offset.value() - ROW_PITCH);
            row.show();
        }
        let row = &mut self.rig.rows[0];
        row.reset(NEW_ROW_FROM);
        row.show();
    }

    fn layout(&self, cx: &App) -> Layout {
        layout(self.clips.read(cx), unix_millis())
    }

    /// Favorites, History, then the other collections, as the chips show them.
    fn tabs(&self, cx: &App) -> Vec<Tab> {
        let collections = self.clips.read(cx).collections();
        let (favorites, others): (Vec<_>, Vec<_>) = collections
            .iter()
            .map(|collection| collection.id)
            .partition(|id| *id == CollectionId::FAVORITES);
        favorites
            .into_iter()
            .map(Tab::Collection)
            .chain(std::iter::once(Tab::History))
            .chain(others.into_iter().map(Tab::Collection))
            .collect()
    }

    pub(super) fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let from = self.clips.read(cx).tab();
        if tab == from {
            return;
        }
        self.clips.update(cx, |clips, cx| clips.set_tab(tab, cx));
        play(Sound::Select);
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.slide_list(from, cx);
    }

    /// The list comes in from the side of the tab now shown, past the one before.
    fn slide_list(&mut self, from: Tab, cx: &App) {
        let tabs = self.tabs(cx);
        let to = self.clips.read(cx).tab();
        // A tab no longer there is a deleted collection: it was right of History.
        let at = |tab| tabs.iter().position(|t| *t == tab).unwrap_or(tabs.len());
        let side = if at(to) > at(from) { 1. } else { -1. };
        self.rig.held_header = None;
        self.rig.tab_slide.jump(side * TAB_SLIDE);
        self.rig.tab_slide.to(0.);
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
    }

    /// The tab after the shown one, or before it, round the ends.
    fn cycle_tab(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let tabs = self.tabs(cx);
        let shown = self.clips.read(cx).tab();
        let at = tabs.iter().position(|tab| *tab == shown).unwrap_or(0);
        let next = if backwards {
            (at + tabs.len() - 1) % tabs.len()
        } else {
            (at + 1) % tabs.len()
        };
        self.show_tab(tabs[next], cx);
    }

    pub(super) fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name(None, window, cx);
    }

    fn start_renaming(
        &mut self,
        collection: CollectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name(Some(collection), window, cx);
    }

    /// Opens the field for a collection's name. Clicking away keeps what was typed.
    fn name(
        &mut self,
        renaming: Option<CollectionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| TextInput::new("Name…", cx));
        if let Some(collection) = renaming
            && let Some(current) = self
                .clips
                .read(cx)
                .collections()
                .iter()
                .find(|c| c.id == collection)
                .map(|c| c.name.clone())
        {
            input.update(cx, |input, cx| input.set_text(&current, cx));
        }
        if renaming.is_none() {
            self.rig.new_field.to(1.);
            // The field narrows the tabs: they slide to their end, where the new one will be.
            let end = f32::from(self.tabs_scroll.max_offset().x) + panel::NAMING_GROWTH;
            self.rig.tabs_offset.to(end);
        }
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.finish_naming(true, window, cx)
        });
        self.naming = Some(Naming {
            input,
            renaming,
            _blur: blur,
        });
    }

    /// Makes the collection named, or renames it, unless the name is empty, and shows it.
    fn finish_naming(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        self.rig.new_field.to(0.);
        if keep {
            let name = naming.input.read(cx).text().to_owned();
            match naming.renaming {
                Some(collection) => {
                    let renamed = self.clips.update(cx, |clips, cx| {
                        clips.rename_collection(collection, &name, cx)
                    });
                    if !renamed && !name.trim().is_empty() {
                        play(Sound::No);
                    }
                }
                None => {
                    let from = self.clips.read(cx).tab();
                    self.clips
                        .update(cx, |clips, cx| clips.create_collection(&name, cx));
                    if self.clips.read(cx).tab() != from {
                        self.selected = 0;
                        self.rig.scroll.jump(0.);
                        self.slide_list(from, cx);
                    }
                }
            }
        }
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn delete_collection(&mut self, collection: CollectionId, cx: &mut Context<Self>) {
        let from = self.clips.read(cx).tab();
        // Its tab closes up in its place: the collection itself is gone at once.
        let closed = self
            .clips
            .read(cx)
            .collections()
            .iter()
            .filter(|c| c.id != CollectionId::FAVORITES)
            .enumerate()
            .find(|(_, c)| c.id == collection)
            .map(|(index, c)| (index, SharedString::from(c.name.clone())));
        if let Some((index, name)) = closed
            && let Some(tab) = self.tab_index(collection, cx)
            && let Some(bounds) = self.tabs_scroll.bounds_for_item(tab)
        {
            self.rig.closing.show(ClosedTab {
                name,
                index,
                width: f32::from(bounds.size.width),
                active: from == Tab::Collection(collection),
            });
        }
        self.clips
            .update(cx, |clips, cx| clips.delete_collection(collection, cx));
        self.crumple();
        if self.clips.read(cx).tab() != from {
            self.selected = 0;
            self.rig.scroll.jump(0.);
            self.slide_list(from, cx);
        }
    }

    /// Takes a clip out of the tab shown: the rows below move up into its place.
    fn remove_clip(&mut self, id: ClipId, cx: &mut Context<Self>) {
        let Some(at) = self.rows_shown.iter().position(|shown| *shown == id) else {
            return;
        };
        let clip = self.clips.read(cx).shown()[at].clone();
        let top = self.layout(cx).rows[at];
        self.clips.update(cx, |clips, cx| clips.remove(id, cx));
        self.crumple();
        self.rig.leaving.show(clip, top);
        let rows = self.clips.read(cx).shown().len();
        self.selected = self.selected.min(rows.saturating_sub(1));
        self.rig
            .scroll
            .to(self.rig.scroll.target().clamp(0., self.max_scroll(cx)));
        // Further down, the rows share one reveal: moving it would move rows above too.
        if at < ANIMATED_ROWS - 1 {
            for row in &mut self.rig.rows[at..] {
                row.offset.jump(row.offset.value() + ROW_PITCH);
            }
            self.rig.held_header = Some(at);
            self.timeline.cue(GAP_CLOSES_AT, move |rig| {
                for row in &mut rig.rows[at..] {
                    row.show();
                }
            });
        }
    }

    /// Follows a clip dragged over the list, `y` pixels down from its top: in a collection,
    /// unsearched, the rows part where it would go.
    pub(super) fn sort_over(&mut self, clip: ClipId, y: f32, over: bool, cx: &App) {
        let clips = self.clips.read(cx);
        let sortable = matches!(clips.tab(), Tab::Collection(_)) && clips.query().is_empty();
        let from = self.rows_shown.iter().position(|shown| *shown == clip);
        self.sorting = match from {
            Some(from) if sortable && over => {
                let last = self.rows_shown.len().saturating_sub(1);
                let at = ((y + self.rig.scroll.value()) / ROW_PITCH).max(0.) as usize;
                Some(Sorting {
                    clip,
                    from,
                    to: at.min(last),
                })
            }
            _ => None,
        };
    }

    /// Drops the sorted clip where the rows parted for it.
    pub(super) fn drop_sorted(&mut self, cx: &mut Context<Self>) {
        let Some(sorting) = self.sorting.take() else {
            return;
        };
        if sorting.to == sorting.from {
            return;
        }
        self.clips.update(cx, |clips, cx| {
            clips.move_in_collection(sorting.clip, sorting.to, cx)
        });
        // The new order puts each row where it had moved to.
        for spring in &mut self.rig.sort {
            spring.jump(0.);
        }
        self.selected = sorting.to;
        play(Sound::Swipe);
    }

    /// Opens a clip's menu where the panel was right clicked, a collection's under its tab.
    pub(super) fn open_menu(&mut self, target: Target, mut position: Point<Pixels>, cx: &App) {
        if let Target::Clip(id) = target
            && let Some(row) = self.rows_shown.iter().position(|shown| *shown == id)
        {
            self.selected = row;
        }
        if let Target::Collection(id) = target
            && let Some(tab) = self.tab_index(id, cx)
            && let Some(bounds) = self.tabs_scroll.bounds_for_item(tab)
        {
            let scrolled = bounds.bottom_left() + self.tabs_scroll.offset();
            position = scrolled + point(px(0.), px(MENU_BELOW_TAB));
        }
        let origin = self.pose().shape().bounds.origin;
        self.menu = Some(Menu {
            target,
            at: [
                f32::from(position.x - origin.x) - panel::BORDER,
                f32::from(position.y - origin.y) - panel::BORDER,
            ],
            confirming: false,
            items: Vec::new(),
            opened_at: Instant::now(),
            closed_at: None,
        });
    }

    /// Where a collection's tab is among the tabs: Favorites, History, then the others.
    fn tab_index(&self, id: CollectionId, cx: &App) -> Option<usize> {
        if id == CollectionId::FAVORITES {
            return Some(0);
        }
        let before = self.has_favorites(cx) as usize + 1;
        let closing = self.rig.closing.tab.as_ref().map(|closed| closed.index);
        self.clips
            .read(cx)
            .collections()
            .iter()
            .filter(|collection| collection.id != CollectionId::FAVORITES)
            .position(|collection| collection.id == id)
            // A deleted tab still closing up sits among them.
            .map(|at| before + at + closing.is_some_and(|closing| closing <= at) as usize)
    }

    fn has_favorites(&self, cx: &App) -> bool {
        self.clips
            .read(cx)
            .collections()
            .iter()
            .any(|collection| collection.id == CollectionId::FAVORITES)
    }

    pub(super) fn close_menu(&mut self) {
        if let Some(mut menu) = self.menu.take() {
            menu.closed_at = Some(Instant::now());
            self.menu_leaving = Some(menu);
        }
    }

    fn menu_items(&self, menu: &Menu, cx: &App) -> Vec<Item> {
        let clips = self.clips.read(cx);
        match menu.target {
            Target::Clip(id) => {
                let Some(clip) = clips.shown().iter().find(|clip| clip.id == id) else {
                    return Vec::new();
                };
                let mut items = vec![Item::new(
                    IconName::CopyArrowRight,
                    "Paste",
                    Action::Paste(id),
                )];
                let tab = clips.tab();
                if tab != Tab::Collection(CollectionId::FAVORITES) {
                    items.push(if clip.favorite {
                        Item::new(
                            IconName::StarFill,
                            "Remove from Favorites",
                            Action::Favorite(id, false),
                        )
                    } else {
                        Item::new(
                            IconName::Star,
                            "Add to Favorites",
                            Action::Favorite(id, true),
                        )
                    });
                }
                let from = match tab {
                    Tab::History => "History",
                    Tab::Collection(shown) => clips
                        .collections()
                        .iter()
                        .find(|collection| collection.id == shown)
                        .map_or("this collection", |collection| collection.name.as_str()),
                };
                items.push(Item::danger(
                    IconName::CircleMinus,
                    format!("Remove from {from}"),
                    Action::Remove(id),
                ));
                items
            }
            Target::Collection(id) => vec![
                Item::new(IconName::Pencil, "Rename", Action::Rename(id)),
                Item::danger(
                    IconName::TrashBin,
                    if menu.confirming {
                        "Click again to delete"
                    } else {
                        "Delete collection"
                    },
                    Action::Delete(id),
                ),
            ],
        }
    }

    /// Does what a menu item says. Deleting a collection takes a second click.
    pub(super) fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if let (Action::Delete(_), Some(menu)) = (action, &mut self.menu)
            && !menu.confirming
        {
            menu.confirming = true;
            return;
        }
        self.close_menu();
        match action {
            Action::Paste(id) => {
                if let Some(row) = self.rows_shown.iter().position(|shown| *shown == id) {
                    self.paste(row, cx);
                }
            }
            Action::Favorite(id, favorite) => self.set_favorite(id, favorite, cx),
            Action::Remove(id) => self.remove_clip(id, cx),
            Action::Rename(collection) => self.start_renaming(collection, window, cx),
            Action::Delete(collection) => self.delete_collection(collection, cx),
        }
    }

    pub(super) fn drop_clip(
        &mut self,
        collection: CollectionId,
        clip: ClipId,
        cx: &mut Context<Self>,
    ) {
        let added = self.clips.update(cx, |clips, cx| {
            clips.add_to_collection(collection, clip, cx)
        });
        if !added {
            return;
        }
        self.rig.plus_one.show(collection.number());
        self.rig.swell.show(collection.number());
        play(Sound::Drop);
        if collection == CollectionId::FAVORITES {
            self.favorite();
        } else {
            self.wake();
            self.rig.eye_scale.kick(DROP_EYE_KICK);
        }
    }

    /// Ctrl+D: the selected clip in or out of the favorites, with a star when it goes in.
    fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.clips.read(cx).shown().get(self.selected) else {
            return;
        };
        let (id, favorite) = (clip.id, !clip.favorite);
        self.set_favorite(id, favorite, cx);
    }

    fn set_favorite(&mut self, id: ClipId, favorite: bool, cx: &mut Context<Self>) {
        self.clips
            .update(cx, |clips, cx| clips.set_favorite(id, favorite, cx));
        let rows = self.clips.read(cx).shown().len();
        self.selected = self.selected.min(rows.saturating_sub(1));
        if favorite {
            self.rig.plus_one.show(CollectionId::FAVORITES.number());
            self.favorite();
        }
    }

    fn max_scroll(&self, cx: &App) -> f32 {
        panel::max_scroll(self.rig.geometry.panel[1], self.layout(cx).height())
    }

    fn scroll_tabs_by(&mut self, delta: f32) {
        // The menu hangs from what it was opened on.
        self.close_menu();
        let max = f32::from(self.tabs_scroll.max_offset().x);
        let target = self.rig.tabs_offset.target().min(max) + delta;
        self.rig.tabs_offset.to(target.clamp(0., max));
    }

    fn scroll_by(&mut self, delta: f32, cx: &App) {
        self.close_menu();
        let target = self.rig.scroll.target() + delta;
        self.rig.scroll.to(target.clamp(0., self.max_scroll(cx)));
    }

    /// Grabs the thumb under the cursor, or brings it there first when the track is clicked.
    fn grab_scrollbar(&mut self, y: f32, cx: &App) {
        let panel_height = self.rig.geometry.panel[1];
        let content = self.layout(cx).height();
        let list_top =
            f32::from(self.pose().shape().bounds.origin.y) + panel::BORDER + panel::LIST_TOP;
        let Some((top, length)) = panel::thumb(panel_height, content, self.rig.scroll.target())
        else {
            return;
        };
        let at = y - list_top;
        if !(top..top + length).contains(&at) {
            let per_pixel = panel::scroll_per_thumb_pixel(panel_height, content);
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
                let content = self.layout(cx).height();
                let per_pixel = panel::scroll_per_thumb_pixel(self.rig.geometry.panel[1], content);
                let target = from_scroll + (f32::from(cursor.y) - from_y) * per_pixel;
                self.rig.scroll.jump(target.clamp(0., self.max_scroll(cx)));
            }
            _ => self.scroll_drag = None,
        }
    }

    /// Scrolls just enough to show the selected row whole.
    fn scroll_to_selected(&mut self, cx: &App) {
        let layout = self.layout(cx);
        let Some(&top) = layout.rows.get(self.selected) else {
            return;
        };
        let height = panel::list_height(self.rig.geometry.panel[1]);
        let target = self
            .rig
            .scroll
            .target()
            .min(layout.reach(self.selected))
            .max(top + ROW_HEIGHT - height);
        self.rig.scroll.to(target.clamp(0., self.max_scroll(cx)));
    }

    /// Starts a reaction to the clipboard. In the panel it plays over the opening rather than
    /// cutting it short, since the opening's steps are what reveal the content.
    fn react(&mut self) {
        self.wake();
        if self.mode != Mode::Open {
            self.timeline.interrupt();
        }
        self.neutral();
        self.rig.tint.fade(motion::FAST);
    }

    /// A copy: the eyes become a drop that falls into the companion, and burst out of it
    /// taking after the clip, `heavy` when it is a long text.
    fn copied(&mut self, mimic: Mimic, heavy: bool) {
        self.react();
        if self.mode == Mode::Open {
            for (eye, shape) in self.rig.eyes.iter_mut().zip(mimic.eyes()) {
                eye.set_shape(shape, motion::MORPH);
            }
            mimic.paint(&mut self.rig.tint, SMILE_IN_PANEL_FOR);
            self.rig.eye_scale.kick(5.);
            play(Sound::Copy);
            self.timeline.cue(SMILE_IN_PANEL_FOR, |rig| {
                for eye in &mut rig.eyes {
                    eye.set_shape(EyeShape::Circle, motion::MORPH);
                }
            });
            return;
        }
        let rig = &mut self.rig;
        let geometry = rig.geometry;
        let floor = geometry.eyes[0][1];
        let middle = (geometry.eyes[0][0] + geometry.eyes[1][0]) / 2.;
        let radius = geometry.eye_radius;
        let (drop_scale, hold, splat) = if heavy {
            (HEAVY_DROP_SCALE, HEAVY_HOLD, HEAVY_SPLAT)
        } else {
            (DROP_SCALE, 0., 1.)
        };
        let fall_at = DROP_FALL_AT + hold;
        let smile_for = if mimic.smiles() { SMILE_FOR } else { MIMIC_FOR };
        rig.bubble.hide();
        rig.look_override = Some([0., 0.]);
        // The eyes rise and run together, stretched upwards.
        for (eye, side) in rig.eyes.iter_mut().zip([-1., 1.]) {
            eye.go_to([middle + side * DROP_GAP, floor - DROP_RISE], motion::EYES);
            eye.scale_x.to_with(0.9, motion::JELLY);
            eye.scale_y.to_with(1.12, motion::JELLY);
        }
        rig.eye_scale.to_with(1.12, motion::POP);
        rig.body.scale_y.to_with(1.05, motion::JELLY);
        rig.body.scale_x.to_with(0.97, motion::JELLY);
        // Up there, they gather into one drop.
        self.timeline.cue(DROP_GATHER_AT, move |rig| {
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1.12, motion::GULP);
                eye.scale_y.to_with(0.88, motion::GULP);
            }
            rig.eye_scale.to_with(drop_scale, motion::GULP);
            if heavy {
                rig.body.scale_x.to_with(HEAVY_STRAIN[0], motion::JELLY);
                rig.body.scale_y.to_with(HEAVY_STRAIN[1], motion::JELLY);
            }
        });
        if heavy {
            for (at, kick) in HEAVY_TREMBLES {
                self.timeline.cue(DROP_GATHER_AT + at, move |rig| {
                    rig.body.x.to_with(0., motion::SHAKE);
                    rig.body.x.kick(kick);
                });
            }
        }
        // It falls, stretching, the left eye shrunk into its tail.
        self.timeline.cue(fall_at, move |rig| {
            rig.body.x.to_with(0., motion::BODY);
            let [tail, head] = &mut rig.eyes;
            tail.x.to_with(middle, motion::GULP);
            tail.y.to_with(floor + DROP_FALL_PAST, motion::DRIP);
            tail.radius.to_with(radius * DROP_TAIL, motion::EYES);
            tail.scale_x.to_with(1., motion::EYES);
            tail.scale_y.to_with(1., motion::EYES);
            head.x.to_with(middle, motion::GULP);
            head.y.to_with(floor + DROP_FALL_PAST, motion::FALL);
            head.scale_x.to_with(0.85, motion::EYES);
            head.scale_y.to_with(1.22, motion::EYES);
            rig.eye_scale.to_with(1., motion::EYES);
            rig.body.scale_y.to_with(1., motion::JELLY);
            rig.body.scale_x.to_with(1., motion::JELLY);
        });
        // It splats on the eyes' line, on the sound's first click...
        self.timeline.when(
            fall_at + DROP_FALL_TIMEOUT,
            move |rig| {
                let y = &rig.eyes[1].y;
                y.target() > floor && y.value() >= floor
            },
            move |rig, timeline| {
                play(Sound::Copy);
                rig.body.scale_x.kick(SPLAT_SQUASH[0] * splat);
                rig.body.scale_y.kick(SPLAT_SQUASH[1] * splat);
                let [tail, head] = &mut rig.eyes;
                head.y.jump(head.y.value());
                for (eye, side) in [(tail, -1.), (head, 1.)] {
                    eye.go_to(
                        [middle + side * SPLAT_SPREAD, floor + SPLAT_SINK],
                        motion::SPLAT,
                    );
                    eye.radius.to_with(radius, motion::SPLAT);
                    eye.scale_x.to_with(1.3, motion::SPLAT);
                    eye.scale_y.to_with(0.62, motion::SPLAT);
                }
                // ...and bursts into two eyes that take after the clip on the second.
                timeline.cue(BURST_AFTER, move |rig| {
                    rig.body.scale_y.to_with(1., motion::JELLY);
                    rig.body.scale_y.kick(1.2);
                    rig.body.scale_x.to_with(1., motion::JELLY);
                    rig.body.scale_x.kick(-0.8);
                    let eyes = rig.eyes.iter_mut().zip(geometry.eyes);
                    for ((eye, home), shape) in eyes.zip(mimic.eyes()) {
                        eye.go_to(home, motion::POP);
                        eye.scale_x.to_with(1., motion::JELLY);
                        eye.scale_y.to_with(1., motion::JELLY);
                        eye.scale_y.kick(3.);
                        eye.set_shape(shape, motion::POP);
                    }
                    mimic.paint(&mut rig.tint, smile_for);
                    rig.look_override = None;
                    rig.bubble.show("Copied", COPIED_BUBBLE);
                });
                timeline.cue(BURST_AFTER + smile_for, |rig| {
                    for eye in &mut rig.eyes {
                        eye.set_shape(EyeShape::Circle, motion::MORPH);
                    }
                });
            },
        );
    }

    /// A clip or a collection thrown away: the eyes scrunch up as the paper crumples, then
    /// watch it drop.
    fn crumple(&mut self) {
        self.react();
        play(Sound::Delete);
        let rig = &mut self.rig;
        for (eye, tilt) in rig.eyes.iter_mut().zip([-CRUMPLE_TILT, CRUMPLE_TILT]) {
            eye.scale_x.to_with(CRUMPLE_SQUASH[0], motion::GULP);
            eye.scale_y.to_with(CRUMPLE_SQUASH[1], motion::GULP);
            eye.rotation.to_with(tilt, motion::GULP);
        }
        self.timeline.cue(CRUMPLE_DROP_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1., motion::JELLY);
                eye.scale_y.to_with(1., motion::JELLY);
                eye.scale_y.kick(2.5);
                eye.rotation.to_with(0., motion::JELLY);
            }
            rig.look_override = Some([0., 1.]);
        });
        self.timeline
            .cue(CRUMPLE_ENDS_AT, |rig| rig.look_override = None);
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
            play(Sound::No);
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
        play(Sound::Shh);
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
            play(Sound::Tink);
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
            play(Sound::Chime);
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

    fn press(&mut self, at: Point<Pixels>) {
        if self.mode != Mode::Idle {
            return;
        }
        self.wake();
        self.pressed = true;
        self.grab = Some(at);
        play(Sound::Press);
        let body = &mut self.rig.body;
        body.scale_x.to_with(1.07, motion::GULP);
        body.scale_y.to_with(0.9, motion::GULP);
        for eye in &mut self.rig.eyes {
            eye.scale_y.to_with(0.82, motion::GULP);
        }
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        self.grab = None;
        if self.dragging {
            self.put_down();
            return;
        }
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
        if !self.timeline.busy() && self.mode == Mode::Idle && !self.asleep() {
            if hover {
                play(Sound::Hover);
            }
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
        self.overlay.set_click_through(!hit && !self.dragging);
        self.set_hover(hit);
        let scale = window.scale_factor();
        if self.pressed {
            self.drag(cursor, scale);
        }
        self.settle_room(scale);
        if self.pressed && !platform::primary_button_down() {
            self.release(window, cx);
        }
        self.drag_scrollbar(cx);
        self.rig
            .drop_hint
            .to(if cx.has_active_drag() { 1. } else { 0. });
        if !cx.has_active_drag() {
            self.sorting = None;
        }
        let rows = self.rows_shown.len();
        self.rig
            .sort
            .resize_with(rows, || ui::Spring::new(0., motion::TAB));
        for (i, spring) in self.rig.sort.iter_mut().enumerate() {
            spring.to(Sorting::shift(self.sorting, i));
        }
        let over_scrollbar = self.mode == Mode::Open
            && cursor.is_some_and(|cursor| panel::over_scrollbar(pose.shape().bounds, cursor));
        if over_scrollbar || self.scroll_drag.is_some() || !self.rig.scroll.is_at_rest() {
            self.scrollbar_used_at = now;
        }
        let shown = now - self.scrollbar_used_at < SCROLLBAR_LINGER;
        self.rig.scrollbar.to(if shown { 1. } else { 0. });
        self.doze(now);

        if let Some(double) = self.idle.blink(now)
            && !self.timeline.busy()
            && !self.pressed
            && !self.asleep()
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

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Open {
            return;
        }
        if self.menu.is_some() {
            if event.keystroke.key == "escape" {
                self.menu = None;
                cx.stop_propagation();
            }
            return;
        }
        if self.naming.is_some() {
            match event.keystroke.key.as_str() {
                "enter" => self.finish_naming(true, window, cx),
                "escape" => self.finish_naming(false, window, cx),
                _ => return,
            }
            cx.stop_propagation();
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
            "d" if command => self.toggle_favorite(cx),
            "delete" if !searching => {
                if let Some(&id) = self.rows_shown.get(self.selected) {
                    self.remove_clip(id, cx);
                }
            }
            "tab" => self.cycle_tab(modifiers.shift, cx),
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

/// Periods head the history; a collection is in the order its clips were added.
fn layout(clips: &Clips, now: i64) -> Layout {
    match clips.tab() {
        Tab::History => Layout::new(clips.shown(), now),
        Tab::Collection(_) => Layout::plain(clips.shown().len()),
    }
}

fn sleep_after(settings: &Entity<Settings>, cx: &App) -> Option<f32> {
    settings
        .read(cx)
        .sleep_after()
        .map(|seconds| seconds as f32)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        let sleep = self.rig.sleep.value();
        let period = BREATH_PERIOD + (SLEEP_BREATH_PERIOD - BREATH_PERIOD) * sleep;
        self.breath = (self.breath + dt * std::f32::consts::TAU / period) % std::f32::consts::TAU;
        let pose = self.pose();
        self.track(&pose, window, cx);
        self.timeline.advance(dt, &mut self.rig);
        self.rig.step(dt);
        // The companion breathes, blinks and follows the cursor: it never stops animating.
        window.request_animation_frame();
        if let Some(menu) = &self.menu {
            let items = self.menu_items(menu, cx);
            if let Some(menu) = &mut self.menu {
                menu.items = items;
            }
        }
        if self
            .menu_leaving
            .as_ref()
            .and_then(|menu| menu.closed_at)
            .is_some_and(|closed_at| closed_at.elapsed() >= menu::CLOSE)
        {
            self.menu_leaving = None;
        }

        let theme = *cx.theme();
        let colors = theme.colors;
        let clips = self.clips.read(cx);
        let now = unix_millis();
        self.rows_shown = clips.shown().iter().map(|clip| clip.id).collect();
        let pose = self.pose();
        let shape = pose.shape();
        let look = [self.rig.look[0].value(), self.rig.look[1].value()];
        let eye_scale = self.rig.eye_scale.value();
        let contours = [
            self.rig.eyes[0].contour(look, eye_scale),
            self.rig.eyes[1].contour(look, eye_scale),
        ];
        let [body_color, eye_color] = self
            .rig
            .tint
            .colors([colors.body, colors.eye], self.rig.panelness());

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
                    window.paint_path(fill, body_color);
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
                        window.paint_path(path, eye_color);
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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| this.press(event.position)),
            )
            .when(showing_content, |surface| {
                surface.child(panel::render(
                    &self.rig,
                    panel::Content {
                        tab: clips.tab(),
                        collections: clips.collections(),
                        tabs_scroll: &self.tabs_scroll,
                        naming: self.naming.as_ref().map(|naming| panel::Naming {
                            input: &naming.input,
                            renaming: naming.renaming,
                        }),
                        menus: [self.menu_leaving.as_ref(), self.menu.as_ref()],
                        clips: clips.shown(),
                        layout: &layout(clips, now),
                        count: clips.count(),
                        selected: self.selected,
                        sorted: self.sorting.map(|sorting| sorting.from),
                        query: clips.query(),
                        search: &self.search,
                        now,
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
