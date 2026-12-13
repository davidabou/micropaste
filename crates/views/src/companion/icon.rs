//! The compact companion drawn as the app's icon, for the tray.

use gpui::{App, Rgba};
use ui::ActiveTheme;

use super::rig::{CORNER, DESIGN, EYE_RADIUS, EYE_X, EYE_Y};

/// Samples per pixel on each axis, for smooth edges.
const SAMPLES: u32 = 4;
/// The border, in design units: about a pixel at the tray's size.
const BORDER: f32 = 12.;

/// The companion as RGBA pixels, `size` by `size`, row by row.
pub fn icon(size: u32, cx: &App) -> Vec<u8> {
    let colors = cx.theme().colors;
    let [body, eye, border_from, border_to] = [
        colors.body,
        colors.eye,
        colors.body_border_from,
        colors.body_border_to,
    ]
    .map(Rgba::from);
    let sample = |x: f32, y: f32| -> Option<Rgba> {
        let edge = rounded_square(x, y);
        if edge > 0. {
            return None;
        }
        let in_eye = EYE_X
            .iter()
            .any(|eye_x| (x - (DESIGN + eye_x)).hypot(y - (DESIGN + EYE_Y)) < EYE_RADIUS);
        Some(if in_eye {
            eye
        } else if edge > -BORDER {
            // From the top-left to the bottom-right, like the body's border.
            mix(border_from, border_to, (x + y) / (2. * DESIGN))
        } else {
            body
        })
    };

    let step = DESIGN / size as f32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for column in 0..size {
            // Premultiplied, so transparent samples don't darken the edges.
            let mut sum = [0.; 4];
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let offset = |i: u32| (i as f32 + 0.5) / SAMPLES as f32;
                    let x = (column as f32 + offset(sx)) * step;
                    let y = (row as f32 + offset(sy)) * step;
                    if let Some(color) = sample(x, y) {
                        sum[0] += color.r * color.a;
                        sum[1] += color.g * color.a;
                        sum[2] += color.b * color.a;
                        sum[3] += color.a;
                    }
                }
            }
            let alpha = sum[3] / (SAMPLES * SAMPLES) as f32;
            let channel = |value: f32| {
                let straight = if sum[3] > 0. { value / sum[3] } else { 0. };
                (straight * 255.).round() as u8
            };
            pixels.extend([
                channel(sum[0]),
                channel(sum[1]),
                channel(sum[2]),
                (alpha * 255.).round() as u8,
            ]);
        }
    }
    pixels
}

/// The signed distance to the compact body, negative inside.
fn rounded_square(x: f32, y: f32) -> f32 {
    let half = DESIGN / 2.;
    let q = [x, y].map(|v| (v - half).abs() - (half - CORNER));
    q[0].max(0.).hypot(q[1].max(0.)) + q[0].max(q[1]).min(0.) - CORNER
}

fn mix(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    Rgba {
        r: lerp(from.r, to.r),
        g: lerp(from.g, to.g),
        b: lerp(from.b, to.b),
        a: lerp(from.a, to.a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_inside_and_the_corners_outside() {
        assert!(rounded_square(DESIGN / 2., DESIGN / 2.) < 0.);
        assert!(rounded_square(1., 1.) > 0.);
        assert!(rounded_square(DESIGN / 2., 1.) < 0.);
    }
}
