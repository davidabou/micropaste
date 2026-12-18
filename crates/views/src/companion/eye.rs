use gpui::SpringConfig;
use ui::Spring;

use super::eye_shapes::{Contour, EyeShape, POINTS};
use super::motion;

/// One eye. Positions are relative to the body's bottom-right corner; the shape is a weighted
/// average of `EyeShape` contours, one spring per weight.
pub struct Eye {
    pub x: Spring,
    pub y: Spring,
    pub radius: Spring,
    pub scale_x: Spring,
    pub scale_y: Spring,
    /// Degrees.
    pub rotation: Spring,
    /// 1 open, towards 0 closed.
    pub blink: Spring,
    weights: [Spring; EyeShape::ALL.len()],
    /// What a round eye looks like: some days, it is not round.
    rest: EyeShape,
}

impl Eye {
    pub fn new([x, y]: [f32; 2], radius: f32) -> Self {
        Self {
            x: Spring::new(x, motion::EYES),
            y: Spring::new(y, motion::EYES),
            radius: Spring::new(radius, motion::EYES),
            scale_x: Spring::new(1., motion::JELLY),
            scale_y: Spring::new(1., motion::JELLY),
            rotation: Spring::new(0., motion::MORPH),
            blink: Spring::new(1., motion::BLINK),
            weights: EyeShape::ALL
                .map(|shape| Spring::new(f32::from(shape == EyeShape::Circle), motion::MORPH)),
            rest: EyeShape::Circle,
        }
    }

    pub fn set_shape(&mut self, shape: EyeShape, config: SpringConfig) {
        let shape = self.or_rest(shape);
        for (candidate, weight) in EyeShape::ALL.into_iter().zip(&mut self.weights) {
            weight.to_with(f32::from(candidate == shape), config);
        }
    }

    /// Takes `rest` for its round shape from now on.
    pub fn set_rest(&mut self, rest: EyeShape) {
        if rest == self.rest {
            return;
        }
        let resting = self.weights[self.rest as usize].target() > 0.;
        self.rest = rest;
        if resting {
            self.set_shape(EyeShape::Circle, motion::MORPH);
        }
    }

    fn or_rest(&self, shape: EyeShape) -> EyeShape {
        if shape == EyeShape::Circle {
            self.rest
        } else {
            shape
        }
    }

    /// Takes the shape at once, without morphing.
    pub fn jump_shape(&mut self, shape: EyeShape) {
        let shape = self.or_rest(shape);
        for (candidate, weight) in EyeShape::ALL.into_iter().zip(&mut self.weights) {
            weight.jump(f32::from(candidate == shape));
        }
    }

    pub fn go_to(&mut self, [x, y]: [f32; 2], config: SpringConfig) {
        self.x.to_with(x, config);
        self.y.to_with(y, config);
    }

    pub fn for_each_spring(&mut self, f: &mut impl FnMut(&mut Spring)) {
        for spring in [
            &mut self.x,
            &mut self.y,
            &mut self.radius,
            &mut self.scale_x,
            &mut self.scale_y,
            &mut self.rotation,
            &mut self.blink,
        ] {
            f(spring);
        }
        self.weights.iter_mut().for_each(f);
    }

    /// The outline, offset by `look` and with its radius times `scale`.
    pub fn contour(&self, look: [f32; 2], scale: f32) -> Contour {
        let weights = self.weights.map(|weight| weight.value().max(0.));
        let total: f32 = weights.iter().sum();
        let total = if total > 0. { total } else { 1. };
        let radius = (self.radius.value() * scale).max(0.);
        let kx = self.scale_x.value() * radius;
        let ky = self.scale_y.value() * self.blink.value().max(0.02) * radius;
        let (sin, cos) = self.rotation.value().to_radians().sin_cos();
        let centre = [self.x.value() + look[0], self.y.value() + look[1]];
        let mut contour = [[0.; 2]; POINTS];
        for (i, slot) in contour.iter_mut().enumerate() {
            let (mut x, mut y) = (0., 0.);
            for (shape, weight) in EyeShape::ALL.into_iter().zip(weights) {
                if weight > 0. {
                    let [px, py] = shape.contour()[i];
                    x += px * weight;
                    y += py * weight;
                }
            }
            let (x, y) = (x / total * kx, y / total * ky);
            *slot = [centre[0] + x * cos - y * sin, centre[1] + x * sin + y * cos];
        }
        contour
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_round_eye_is_a_circle_of_its_radius() {
        let eye = Eye::new([-20., -10.], 8.);
        for [x, y] in eye.contour([0., 0.], 1.) {
            assert!(((x + 20.).hypot(y + 10.) - 8.).abs() < 1e-2);
        }
    }

    #[test]
    fn goes_back_to_its_shape_of_the_day() {
        let mut eye = Eye::new([0., 0.], 8.);
        let shape = |eye: &Eye| {
            EyeShape::ALL
                .into_iter()
                .zip(&eye.weights)
                .find(|(_, weight)| weight.target() > 0.)
                .map(|(shape, _)| shape)
        };
        eye.set_rest(EyeShape::Triangle);
        assert_eq!(shape(&eye), Some(EyeShape::Triangle));
        eye.set_shape(EyeShape::Arch, motion::MORPH);
        eye.set_rest(EyeShape::Circle);
        assert_eq!(shape(&eye), Some(EyeShape::Arch));
        eye.set_rest(EyeShape::Triangle);
        eye.set_shape(EyeShape::Circle, motion::MORPH);
        assert_eq!(shape(&eye), Some(EyeShape::Triangle));
    }

    #[test]
    fn blinking_flattens_the_eye() {
        let mut eye = Eye::new([0., 0.], 8.);
        eye.blink.jump(0.05);
        let height = eye
            .contour([0., 0.], 1.)
            .iter()
            .map(|p| p[1].abs())
            .fold(0., f32::max);
        assert!(height < 0.5);
    }
}
