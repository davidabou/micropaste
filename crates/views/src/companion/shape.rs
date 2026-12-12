use gpui::{Bounds, Pixels, Point};

/// The body's outline as the cursor sees it: a rounded rectangle, window-local.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub bounds: Bounds<Pixels>,
    pub radius: Pixels,
}

impl Shape {
    pub fn contains(&self, p: Point<Pixels>) -> bool {
        let (left, top) = (
            f32::from(self.bounds.origin.x),
            f32::from(self.bounds.origin.y),
        );
        let (width, height) = (
            f32::from(self.bounds.size.width),
            f32::from(self.bounds.size.height),
        );
        let (x, y) = (f32::from(p.x), f32::from(p.y));
        if x < left || y < top || x > left + width || y > top + height {
            return false;
        }
        let r = f32::from(self.radius).min(width / 2.).min(height / 2.);
        let nearest_x = x.clamp(left + r, left + width - r);
        let nearest_y = y.clamp(top + r, top + height - r);
        (x - nearest_x).powi(2) + (y - nearest_y).powi(2) <= r * r
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    #[test]
    fn rounded_corners_let_clicks_through() {
        let shape = Shape {
            bounds: Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.))),
            radius: px(20.),
        };
        assert!(shape.contains(point(px(50.), px(50.))));
        assert!(shape.contains(point(px(20.), px(1.))));
        assert!(!shape.contains(point(px(1.), px(1.))));
        assert!(!shape.contains(point(px(101.), px(50.))));
    }
}
