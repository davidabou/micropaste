//! The eye shapes, each sampled once into a contour of the same number of points, clockwise
//! on screen from the top centre, so a weighted average of contours morphs between shapes.
//! Unit space: a circle has radius 1.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const POINTS: usize = 120;

pub type Contour = [[f32; 2]; POINTS];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EyeShape {
    Circle,
    /// Happy ^.
    Arch,
    /// Closed ‿.
    Closed,
    /// Only ever one, when both eyes merge into it.
    Star,
    /// Half closed.
    Sleepy,
}

static CONTOURS: LazyLock<[Contour; EyeShape::ALL.len()]> = LazyLock::new(|| {
    EyeShape::ALL.map(|shape| {
        let size = shape.size();
        resample(
            shape
                .outline()
                .into_iter()
                .map(|[x, y]| [x * size, y * size])
                .collect(),
        )
    })
});

impl EyeShape {
    pub const ALL: [Self; 5] = [
        Self::Circle,
        Self::Arch,
        Self::Closed,
        Self::Star,
        Self::Sleepy,
    ];

    pub fn contour(self) -> &'static Contour {
        &CONTOURS[self as usize]
    }

    /// Arch, closed and star outlines reach past the unit circle: brought back to an eye's size.
    fn size(self) -> f32 {
        match self {
            Self::Circle | Self::Sleepy => 1.,
            Self::Arch | Self::Star => 0.8,
            Self::Closed => 0.85,
        }
    }

    fn outline(self) -> Vec<[f32; 2]> {
        match self {
            Self::Circle => ring(480, |t| [t.cos(), t.sin()]),
            Self::Arch => band(-0.28, 1.2, 0.74, 0.5, false),
            Self::Closed => band(0.16, 1.05, 0.74, -0.22, true),
            Self::Star => star(),
            Self::Sleepy => ring(480, |t| [t.cos(), t.sin().max(-0.05) + 0.05]),
        }
    }
}

fn ring(count: usize, point: impl Fn(f32) -> [f32; 2]) -> Vec<[f32; 2]> {
    (0..count)
        .map(|i| point(i as f32 / count as f32 * TAU))
        .collect()
}

/// A thick arc with round ends, between radii `outer` and `inner`, opening by `open` radians
/// below the horizontal.
fn band(open: f32, outer: f32, inner: f32, shift: f32, flip: bool) -> Vec<[f32; 2]> {
    let mid = (outer + inner) / 2.;
    let half = (outer - inner) / 2.;
    let mut points = Vec::new();
    let mut arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32, count: usize| {
        for i in 0..count {
            let t = from + (to - from) * i as f32 / count as f32;
            points.push([cx + r * t.cos(), cy + r * t.sin()]);
        }
    };
    arc(0., 0., outer, PI - open, TAU + open, 260);
    arc(
        mid * open.cos(),
        mid * open.sin(),
        half,
        open,
        open + PI,
        60,
    );
    arc(0., 0., inner, TAU + open, PI - open, 200);
    let end = PI - open;
    arc(
        mid * end.cos(),
        mid * end.sin(),
        half,
        TAU - open,
        3. * PI - open,
        60,
    );
    points
        .into_iter()
        .map(|[x, y]| [x, (if flip { -y } else { y }) + shift])
        .collect()
}

/// Five branches with slightly rounded tips and notches.
fn star() -> Vec<[f32; 2]> {
    let vertices: Vec<[f32; 2]> = (0..10)
        .map(|i| {
            let t = -PI / 2. + i as f32 * PI / 5.;
            let r = if i % 2 == 1 { 0.6 } else { 1.32 };
            [r * t.cos(), r * t.sin() + 0.1]
        })
        .collect();
    let mut points = Vec::new();
    for (i, &corner) in vertices.iter().enumerate() {
        let previous = vertices[(i + 9) % 10];
        let next = vertices[(i + 1) % 10];
        let rounding = if i % 2 == 1 { 0.1 } else { 0.16 };
        let toward = |q: [f32; 2]| {
            let (dx, dy) = (q[0] - corner[0], q[1] - corner[1]);
            let length = dx.hypot(dy);
            [
                corner[0] + dx / length * rounding,
                corner[1] + dy / length * rounding,
            ]
        };
        let (a, b) = (toward(previous), toward(next));
        for k in 0..=10 {
            let t = k as f32 / 10.;
            let u = 1. - t;
            points.push([
                u * u * a[0] + 2. * u * t * corner[0] + t * t * b[0],
                u * u * a[1] + 2. * u * t * corner[1] + t * t * b[1],
            ]);
        }
    }
    points
}

/// Resamples a closed outline by arc length into `POINTS` points, clockwise on screen (y down),
/// from its top centre.
fn resample(mut points: Vec<[f32; 2]>) -> Contour {
    let count = points.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (p, q) = (points[i], points[(i + 1) % count]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum();
    if area < 0. {
        points.reverse();
    }
    let top_centre = |p: &[f32; 2]| p[1] + 2. * p[0].abs();
    let start = points
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| top_centre(a).total_cmp(&top_centre(b)))
        .map_or(0, |(i, _)| i);
    points.rotate_left(start);

    let mut lengths = vec![0.; count + 1];
    for i in 1..=count {
        let (p, q) = (points[i - 1], points[i % count]);
        lengths[i] = lengths[i - 1] + (q[0] - p[0]).hypot(q[1] - p[1]);
    }
    let total = lengths[count];
    let mut contour = [[0.; 2]; POINTS];
    let mut j = 0;
    for (k, slot) in contour.iter_mut().enumerate() {
        let distance = k as f32 / POINTS as f32 * total;
        while lengths[j + 1] < distance {
            j += 1;
        }
        let (p, q) = (points[j], points[(j + 1) % count]);
        let segment = lengths[j + 1] - lengths[j];
        let f = if segment > 0. {
            (distance - lengths[j]) / segment
        } else {
            0.
        };
        *slot = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
    }
    contour
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_area(contour: &Contour) -> f32 {
        (0..POINTS)
            .map(|i| {
                let (p, q) = (contour[i], contour[(i + 1) % POINTS]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum()
    }

    #[test]
    fn every_shape_is_clockwise_from_its_centre_line() {
        for shape in EyeShape::ALL {
            let contour = shape.contour();
            assert!(contour.iter().flatten().all(|v| v.is_finite()), "{shape:?}");
            assert!(signed_area(contour) > 0., "{shape:?} is not clockwise");
            assert!(contour[0][0].abs() < 0.2, "{shape:?} starts off centre");
        }
    }

    #[test]
    fn circle_is_the_unit_circle() {
        for [x, y] in EyeShape::Circle.contour() {
            assert!((x.hypot(*y) - 1.).abs() < 1e-3);
        }
    }
}
