//! The companion's pose for one frame: the body's size plus a transform (offset, rotation,
//! squash and stretch around its bottom centre) that the eyes share, turned into paths.

use std::f32::consts::{FRAC_PI_2, PI};

use gpui::{Bounds, Path, PathBuilder, Pixels, Point, point, px, size};

use super::rig::Rig;
use super::shape::Shape;

const CORNER_SEGMENTS: usize = 10;
const MIN_SIZE: f32 = 6.;
const MIN_RADIUS: f32 = 2.;
// Breathing, a slow stretch of the compact body that fades out as it opens, deeper asleep.
const BREATH_DEPTH: f32 = 0.014;
const SLEEP_BREATH_DEPTH: f32 = 0.035;

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// The body's bottom-right corner before the transform, window-local.
    anchor: [f32; 2],
    width: f32,
    height: f32,
    radius: f32,
    offset: [f32; 2],
    scale: [f32; 2],
    sin_cos: (f32, f32),
}

impl Pose {
    /// `breath` is the breathing phase, from -1 to 1.
    pub fn new(rig: &Rig, anchor: [f32; 2], breath: f32) -> Self {
        let body = &rig.body;
        let width = body.width.value().max(MIN_SIZE);
        let height = body.height.value().max(MIN_SIZE);
        let sleep = rig.sleep.value();
        let depth =
            (BREATH_DEPTH + (SLEEP_BREATH_DEPTH - BREATH_DEPTH) * sleep) * (1. - rig.panelness());
        Self {
            anchor,
            width,
            height,
            radius: body
                .radius
                .value()
                .min(width / 2.)
                .min(height / 2.)
                .max(MIN_RADIUS),
            offset: [body.x.value(), body.y.value()],
            scale: [
                body.scale_x.value() * (1. - depth * 0.5 * breath),
                body.scale_y.value() * (1. + depth * breath),
            ],
            sin_cos: body.rotation.value().to_radians().sin_cos(),
        }
    }

    fn origin(&self) -> [f32; 2] {
        [self.anchor[0] - self.width / 2., self.anchor[1]]
    }

    fn apply(&self, [x, y]: [f32; 2]) -> Point<Pixels> {
        let [ox, oy] = self.origin();
        let (dx, dy) = ((x - ox) * self.scale[0], (y - oy) * self.scale[1]);
        let (sin, cos) = self.sin_cos;
        point(
            px(ox + self.offset[0] + dx * cos - dy * sin),
            px(oy + self.offset[1] + dx * sin + dy * cos),
        )
    }

    /// The transformed body without its rotation, for hit testing and the panel's content.
    pub fn shape(&self) -> Shape {
        let [ox, oy] = self.origin();
        let left = ox + self.offset[0] - self.width / 2. * self.scale[0];
        let top = oy + self.offset[1] - self.height * self.scale[1];
        Shape {
            bounds: Bounds::new(
                point(px(left), px(top)),
                size(
                    px(self.width * self.scale[0]),
                    px(self.height * self.scale[1]),
                ),
            ),
            radius: px(self.radius * self.scale[0].min(self.scale[1])),
        }
    }

    /// The body's outline, `inset` inside its edge.
    pub fn body(&self, inset: f32) -> Option<Path> {
        let left = self.anchor[0] - self.width + inset;
        let top = self.anchor[1] - self.height + inset;
        let right = self.anchor[0] - inset;
        let bottom = self.anchor[1] - inset;
        let r = (self.radius - inset).max(0.);
        let corners = [
            ([left + r, top + r], PI),
            ([right - r, top + r], -FRAC_PI_2),
            ([right - r, bottom - r], 0.),
            ([left + r, bottom - r], FRAC_PI_2),
        ];
        let points: Vec<_> = corners
            .into_iter()
            .flat_map(|([cx, cy], from)| {
                (0..=CORNER_SEGMENTS).map(move |i| {
                    let t = from + FRAC_PI_2 * i as f32 / CORNER_SEGMENTS as f32;
                    [cx + r * t.cos(), cy + r * t.sin()]
                })
            })
            .map(|p| self.apply(p))
            .collect();
        polygon(&points)
    }

    /// The outline of something on the body, an eye or snow, given relative to the body's
    /// bottom-right corner.
    pub fn outline(&self, contour: &[[f32; 2]]) -> Option<Path> {
        let points: Vec<_> = contour
            .iter()
            .map(|[x, y]| self.apply([self.anchor[0] + x, self.anchor[1] + y]))
            .collect();
        polygon(&points)
    }
}

pub fn polygon(points: &[Point<Pixels>]) -> Option<Path> {
    let mut builder = PathBuilder::fill();
    builder.add_polygon(points, true);
    builder.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::rig::Geometry;

    #[test]
    fn compact_body_hugs_the_anchor() {
        let metrics = ui::Theme::dark().metrics;
        let rig = Rig::compact(Geometry::new(&metrics), 0);
        let shape = Pose::new(&rig, [328., 440.], 0.).shape();
        assert_eq!(shape.bounds.bottom_right(), point(px(328.), px(440.)));
        assert_eq!(
            shape.bounds.size,
            size(metrics.companion, metrics.companion)
        );
    }

    #[test]
    fn squash_keeps_the_bottom_centre() {
        let metrics = ui::Theme::dark().metrics;
        let mut rig = Rig::compact(Geometry::new(&metrics), 0);
        rig.body.scale_x.jump(1.2);
        rig.body.scale_y.jump(0.5);
        let bounds = Pose::new(&rig, [328., 440.], 0.).shape().bounds;
        assert_eq!(bounds.bottom(), px(440.));
        assert_eq!(bounds.center().x, px(328.) - metrics.companion / 2.);
    }
}
