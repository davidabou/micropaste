//! The companion: a small character above the taskbar that morphs into the clips panel,
//! in one transparent always-on-top window.

mod diagnostics;
mod eye;
mod eye_shapes;
mod idle;
mod motion;
mod panel;
mod pose;
mod rig;
mod shape;
mod timeline;

use std::time::{Duration, Instant};

use gpui::{
    ClipboardItem, Context, FocusHandle, KeyDownEvent, MouseButton, Pixels, Point, Window, canvas,
    div, linear_color_stop, linear_gradient, prelude::*,
};
use platform::{AppWindow, Overlay};
use ui::ActiveTheme;

use diagnostics::Diagnostics;
use eye_shapes::EyeShape;
use idle::Idle;
use panel::SAMPLE_CLIPS;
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
const OPEN_ROWS_AT: f32 = 205.;
const OPEN_ROW_STAGGER: f32 = 28.;
const ROW_RISE: f32 = 18.;
const GLANCE_AT_LIST_FOR: [f32; 2] = [160., 420.];
// Closing: the content fades first, then the body lands with a squash.
const CLOSE_BODY_AT: f32 = 70.;
const LANDED_WITHIN: f32 = 8.;
const LANDING_TIMEOUT: f32 = 600.;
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
// Debug: the shapes a right click cycles through (the star belongs to the favorite).
const DEBUG_SHAPES: [EyeShape; 4] = [
    EyeShape::Circle,
    EyeShape::Arch,
    EyeShape::Closed,
    EyeShape::Sleepy,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Idle,
    Open,
}

pub struct Companion {
    overlay: Overlay,
    focus: FocusHandle,
    mode: Mode,
    rig: Rig,
    timeline: Timeline,
    idle: Idle,
    hover: bool,
    pressed: bool,
    selected: usize,
    /// The app in use before the panel opened, where a paste goes.
    previous: Option<AppWindow>,
    cursor: Option<Point<Pixels>>,
    cursor_moved_at: f32,
    last_frame: Instant,
    debug_shape: usize,
    diagnostics: Option<Diagnostics>,
}

impl Companion {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |this, window, _| {
            if !window.is_window_active() && this.mode == Mode::Open {
                this.close();
            }
        })
        .detach();
        let geometry = Geometry::new(&cx.theme().metrics);
        Self {
            overlay: Overlay::attach(window),
            focus: cx.focus_handle(),
            mode: Mode::Idle,
            rig: Rig::compact(geometry, SAMPLE_CLIPS.len()),
            timeline: Timeline::default(),
            idle: Idle::new(),
            hover: false,
            pressed: false,
            selected: 0,
            previous: None,
            cursor: None,
            cursor_moved_at: f32::NEG_INFINITY,
            last_frame: Instant::now(),
            debug_shape: 0,
            diagnostics: Diagnostics::from_env(),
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
        self.timeline.interrupt();
        self.mode = Mode::Open;
        self.hover = false;
        self.selected = 0;
        self.overlay.set_activatable(true);
        let activated = self.overlay.activate();
        window.focus(&self.focus, cx);
        self.log(format!("open: activated {activated}"));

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
        for (i, row) in self.rig.rows.iter_mut().enumerate() {
            row.reset(ROW_RISE);
            self.timeline
                .cue(OPEN_ROWS_AT + i as f32 * OPEN_ROW_STAGGER, move |rig| {
                    rig.rows[i].show()
                });
        }
        let footer_at = OPEN_ROWS_AT + self.rig.rows.len() as f32 * OPEN_ROW_STAGGER;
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
        if self.mode != Mode::Open {
            return;
        }
        self.timeline.interrupt();
        self.mode = Mode::Idle;
        self.overlay.set_activatable(false);
        self.neutral();
        let rig = &mut self.rig;
        for reveal in [&mut rig.header, &mut rig.footer]
            .into_iter()
            .chain(rig.rows.iter_mut())
        {
            reveal.hide();
        }
        let geometry = rig.geometry;
        self.timeline.cue(CLOSE_BODY_AT, move |rig| {
            let body = &mut rig.body;
            body.width.to_with(geometry.companion, motion::LAND);
            body.height.to_with(geometry.companion, motion::LAND);
            body.radius.to_with(geometry.companion_radius, motion::LAND);
            for (eye, home) in rig.eyes.iter_mut().zip(geometry.eyes) {
                eye.go_to(home, motion::LAND);
                eye.radius.to_with(geometry.eye_radius, motion::EYES);
                eye.scale_y.kick(-2.5);
            }
        });
        self.timeline.when(
            CLOSE_BODY_AT + LANDING_TIMEOUT,
            move |rig| rig.body.height.value() < geometry.companion + LANDED_WITHIN,
            |rig, _| {
                rig.body.scale_y.kick(-3.2);
                rig.body.scale_x.kick(2.2);
                for eye in &mut rig.eyes {
                    eye.scale_y.kick(-3.5);
                }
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

    fn close_and_return(&mut self) {
        self.close();
        if let Some(previous) = self.previous {
            previous.activate();
        }
    }

    fn paste(&mut self, index: usize, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(
            SAMPLE_CLIPS[index].text.to_string(),
        ));
        self.close();
        let Some(target) = self.previous else {
            self.log("paste: no previous app".into());
            return;
        };
        let activated = target.activate();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PASTE_DELAY).await;
            let sent = platform::send_paste();
            let landed = target.is_foreground();
            this.update(cx, |this, _| {
                this.log(format!(
                    "paste into \"{}\": activated {activated}, sent {sent}, landed {landed}",
                    target.title()
                ));
            })
            .ok();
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
        let count = SAMPLE_CLIPS.len();
        match event.keystroke.key.as_str() {
            "down" => self.selected = (self.selected + 1) % count,
            "up" => self.selected = (self.selected + count - 1) % count,
            "enter" => self.paste(self.selected, cx),
            "escape" => self.close_and_return(),
            "f" => self.favorite(),
            _ => {}
        }
    }

    fn log(&mut self, line: String) {
        if let Some(diagnostics) = &mut self.diagnostics {
            diagnostics.log = line;
        }
    }
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        if let Some(diagnostics) = &mut self.diagnostics {
            diagnostics.frame();
        }
        let pose = self.pose();
        self.track(&pose, window, cx);
        self.timeline.advance(dt, &mut self.rig);
        self.rig.step(dt);
        // The companion breathes, blinks and follows the cursor: it never stops animating.
        window.request_animation_frame();

        let theme = *cx.theme();
        let colors = theme.colors;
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
                for contour in &contours {
                    if let Some(path) = pose.eye(contour) {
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
            .when(self.diagnostics.is_some(), |surface| {
                // Debug: cycles the eye shapes.
                surface
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, _, _| {
                            this.debug_shape = (this.debug_shape + 1) % DEBUG_SHAPES.len();
                            for eye in &mut this.rig.eyes {
                                eye.set_shape(DEBUG_SHAPES[this.debug_shape], motion::MORPH);
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, _| this.favorite()),
                    )
            })
            .when(showing_content, |surface| {
                surface.child(panel::render(&self.rig, self.selected, cx))
            });

        let diagnostics = self.diagnostics.as_ref().map(|diagnostics| {
            diagnostics.render(
                window.is_window_active(),
                self.hover,
                self.previous.map(AppWindow::title).unwrap_or_default(),
            )
        });

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .relative()
            .text_color(colors.text)
            .child(body)
            .child(surface)
            .child(eyes)
            .children(diagnostics)
    }
}
