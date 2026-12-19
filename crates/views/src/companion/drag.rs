//! Moving the companion around the screen: held and dragged, its window follows the cursor.
//! Where the panel would not fit on the screen, the window moves to make room while it opens,
//! and back once it has closed.

use gpui::{Bounds, Pixels, Point, point, px};
use sound::{Sound, play};

use super::{Companion, LANDING_EYE_SQUASH, LANDING_SQUASH, Mode, motion};

/// How far the cursor moves, held, before a press becomes a drag.
const DRAG_THRESHOLD: f32 = 4.;
/// Kept between the companion, or its panel, and the edges of the work area.
const SCREEN_MARGIN: f32 = 8.;
// Carried, it stretches a little, eyes wide, and leans against the way it goes.
const CARRIED_SCALE: [f32; 2] = [0.94, 1.08];
const CARRIED_EYES: f32 = 1.1;
const LEAN_PER_PIXEL: f32 = 0.8;
const MAX_LEAN: f32 = 12.;

impl Companion {
    /// Follows the held cursor once it has moved far enough, keeping the companion on the
    /// work area of the display under the cursor.
    pub(super) fn drag(&mut self, cursor: Option<Point<Pixels>>, scale: f32, dt: f32) {
        let (Some(grab), Some(cursor)) = (self.grab, cursor) else {
            return;
        };
        let delta = [f32::from(cursor.x - grab.x), f32::from(cursor.y - grab.y)];
        if !self.dragging {
            if delta[0].hypot(delta[1]) < DRAG_THRESHOLD {
                return;
            }
            self.pick_up(scale);
        }
        let Some(work) = self.overlay.work_area(cursor, scale) else {
            return;
        };
        let [x, y] = self.reach(work);
        let delta = point(
            px(delta[0].min(x[1]).max(x[0])),
            px(delta[1].min(y[1]).max(y[0])),
        );
        let moved = self.overlay.move_by(delta, scale);
        self.cursor = Some(cursor - moved);
        self.pace_drag(moved, dt);
        let lean = (-f32::from(moved.x) * LEAN_PER_PIXEL).clamp(-MAX_LEAN, MAX_LEAN);
        self.rig.body.rotation.to_with(lean, motion::BODY);
    }

    /// The least and most the companion can move on each axis and stay on the work area.
    pub(super) fn reach(&self, work: Bounds<Pixels>) -> [[f32; 2]; 2] {
        let [right, bottom] = self.anchor();
        let size = self.rig.geometry.companion;
        let reach = |low: Pixels, high: Pixels, end: f32| {
            [
                f32::from(low) + SCREEN_MARGIN - (end - size),
                f32::from(high) - SCREEN_MARGIN - end,
            ]
        };
        [
            reach(work.left(), work.right(), right),
            reach(work.top(), work.bottom(), bottom),
        ]
    }

    /// The work area of the display the companion is on.
    pub(super) fn work_area_here(&self, scale: f32) -> Option<Bounds<Pixels>> {
        let [right, bottom] = self.anchor();
        let half = self.rig.geometry.companion / 2.;
        self.overlay
            .work_area(point(px(right - half), px(bottom - half)), scale)
    }

    fn pick_up(&mut self, scale: f32) {
        self.timeline.interrupt();
        self.neutral();
        self.return_from_room(scale);
        self.carry();
    }

    /// Pressed while it flies: it is held from there.
    pub(super) fn catch(&mut self) {
        self.timeline.interrupt();
        self.neutral();
        self.carry();
    }

    fn carry(&mut self) {
        self.dragging = true;
        self.pace = [0., 0.];
        play(Sound::Pop);
        let rig = &mut self.rig;
        rig.body.scale_x.to_with(CARRIED_SCALE[0], motion::JELLY);
        rig.body.scale_y.to_with(CARRIED_SCALE[1], motion::JELLY);
        for eye in &mut rig.eyes {
            eye.scale_y.to_with(1., motion::JELLY);
        }
        rig.eye_scale.to_with(CARRIED_EYES, motion::POP);
    }

    /// Sets it down where it was carried, with a little squash.
    pub(super) fn put_down(&mut self) {
        self.dragging = false;
        self.neutral();
        play(Sound::Land);
        let body = &mut self.rig.body;
        body.scale_y.kick(LANDING_SQUASH[1]);
        body.scale_x.kick(LANDING_SQUASH[0]);
        for eye in &mut self.rig.eyes {
            eye.scale_y.kick(LANDING_EYE_SQUASH);
        }
    }

    /// Moves the window so the panel about to open fits on the work area, while the companion
    /// stays put on the screen, then slides with the panel growing.
    pub(super) fn make_room(&mut self, scale: f32) {
        let geometry = self.rig.geometry;
        let [right, bottom] = self.anchor();
        let Some(work) = self.work_area_here(scale) else {
            return;
        };
        let room = |end: f32, side: f32, low: Pixels, high: Pixels| {
            let short = f32::from(low) + SCREEN_MARGIN - (end - side);
            let over = end - (f32::from(high) - SCREEN_MARGIN);
            short.max(0.) - over.max(0.)
        };
        let shift = [self.rig.shift[0].value(), self.rig.shift[1].value()];
        let room = [
            room(right, geometry.panel[0], work.left(), work.right()),
            room(bottom, geometry.panel[1], work.top(), work.bottom()),
        ];
        // The window takes the companion's place, plus the room: the shift then goes to zero.
        let moved = self
            .overlay
            .move_by(point(px(shift[0] + room[0]), px(shift[1] + room[1])), scale);
        self.follow_window(moved);
        for spring in &mut self.rig.shift {
            spring.to_with(0., motion::SLIDE);
        }
    }

    /// Where the companion goes back to while the panel closes, in the window.
    pub(super) fn home_shift(&self) -> [f32; 2] {
        self.moved_for_room.map(|moved| -moved)
    }

    /// Once the companion is back home, the window follows.
    pub(super) fn settle_room(&mut self, scale: f32) {
        let home = self.home_shift();
        let back = self.mode == Mode::Idle
            && home != [0., 0.]
            && self
                .rig
                .shift
                .iter()
                .zip(home)
                .all(|(spring, home)| spring.target() == home && spring.is_at_rest());
        if back {
            self.return_from_room(scale);
        }
    }

    /// Puts the window back where the companion lives, from wherever the shift has got to.
    fn return_from_room(&mut self, scale: f32) {
        let home = self.home_shift();
        if home == [0., 0.] {
            return;
        }
        let moved = self.overlay.move_by(point(px(home[0]), px(home[1])), scale);
        if moved == point(px(0.), px(0.)) {
            return;
        }
        self.follow_window(moved);
        // Whole device pixels there and back: only float noise can be left.
        self.moved_for_room = [0., 0.];
        for spring in &mut self.rig.shift {
            spring.to_with(0., motion::SHRINK);
        }
    }

    /// Keeps the companion still on the screen while its window moves by `moved`.
    fn follow_window(&mut self, moved: Point<Pixels>) {
        let moved = [f32::from(moved.x), f32::from(moved.y)];
        for ((spring, moved), total) in self
            .rig
            .shift
            .iter_mut()
            .zip(moved)
            .zip(&mut self.moved_for_room)
        {
            spring.jump(spring.value() - moved);
            *total += moved;
        }
    }
}
