//! The eyes' liquid merge: once they get close, both outlines become one, the iso-line of a
//! smooth minimum of their signed distances, traced with marching squares.

use std::collections::HashMap;

/// How far the eyes reach for each other, times the smaller eye's half-width.
const BLEND: f32 = 0.35;
/// The sampling grid's step, in the contours' units.
const STEP: f32 = 0.75;

type Point = [f32; 2];

/// The merged outlines, or `None` when the eyes are too far apart to touch, or so overlapped
/// that drawing both is the same.
pub fn merge(a: &[Point], b: &[Point]) -> Option<Vec<Vec<Point>>> {
    let (box_a, box_b) = (Box2::of(a), Box2::of(b));
    let half_width = box_a.half_width().min(box_b.half_width());
    if half_width <= 0. {
        return None;
    }
    let apart = box_a.centre_distance(&box_b) / half_width;
    let reach = BLEND * half_width * apart.min(1.);
    if reach < STEP || box_a.gap(&box_b) >= reach {
        return None;
    }

    let margin = reach + STEP;
    let origin = [
        box_a.min[0].min(box_b.min[0]) - margin,
        box_a.min[1].min(box_b.min[1]) - margin,
    ];
    let end = [
        box_a.max[0].max(box_b.max[0]) + margin,
        box_a.max[1].max(box_b.max[1]) + margin,
    ];
    let columns = ((end[0] - origin[0]) / STEP).ceil() as usize + 1;
    let rows = ((end[1] - origin[1]) / STEP).ceil() as usize + 1;
    let at = |i: usize, j: usize| [origin[0] + i as f32 * STEP, origin[1] + j as f32 * STEP];
    let field: Vec<f32> = (0..rows)
        .flat_map(|j| (0..columns).map(move |i| (i, j)))
        .map(|(i, j)| {
            let p = at(i, j);
            smooth_min(signed_distance(p, a), signed_distance(p, b), reach)
        })
        .collect();
    let value = |(i, j): (usize, usize)| field[j * columns + i];

    let mut graph = Graph::default();
    for j in 0..rows - 1 {
        for i in 0..columns - 1 {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let inside = corners.map(|c| value(c) < 0.);
            if inside.iter().all(|&x| x) || inside.iter().all(|&x| !x) {
                continue;
            }
            // Top, right, bottom, left; corner k sits between edges k - 1 and k.
            let edges = [
                (corners[0], corners[1], (j * columns + i) * 2),
                (corners[1], corners[2], (j * columns + i + 1) * 2 + 1),
                (corners[3], corners[2], ((j + 1) * columns + i) * 2),
                (corners[0], corners[3], (j * columns + i) * 2 + 1),
            ];
            let crossing = |edge: usize| {
                let (from, to, id) = edges[edge];
                let (v0, v1) = (value(from), value(to));
                let t = v0 / (v0 - v1);
                let (p0, p1) = (at(from.0, from.1), at(to.0, to.1));
                (
                    id,
                    [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t],
                )
            };
            let crossed: Vec<usize> = (0..4)
                .filter(|&k| inside[k] != inside[(k + 1) % 4])
                .collect();
            if let [first, second] = crossed[..] {
                graph.link(crossing(first), crossing(second));
            } else {
                // A saddle: the centre decides which pair of corners stays joined.
                let centre = corners.iter().map(|&c| value(c)).sum::<f32>() < 0.;
                for k in (0..4).filter(|&k| inside[k] != centre) {
                    graph.link(crossing((k + 3) % 4), crossing(k));
                }
            }
        }
    }
    Some(graph.loops())
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.) / k;
    a.min(b) - h * h * k * 0.25
}

/// Negative inside the polygon.
fn signed_distance(p: Point, polygon: &[Point]) -> f32 {
    let mut nearest = f32::MAX;
    let mut inside = false;
    let mut previous = polygon[polygon.len() - 1];
    for &current in polygon {
        let edge = [current[0] - previous[0], current[1] - previous[1]];
        let to_p = [p[0] - previous[0], p[1] - previous[1]];
        let length = edge[0] * edge[0] + edge[1] * edge[1];
        let t = if length > 0. {
            ((to_p[0] * edge[0] + to_p[1] * edge[1]) / length).clamp(0., 1.)
        } else {
            0.
        };
        let (dx, dy) = (to_p[0] - edge[0] * t, to_p[1] - edge[1] * t);
        nearest = nearest.min(dx * dx + dy * dy);
        if (previous[1] > p[1]) != (current[1] > p[1])
            && p[0] < previous[0] + (p[1] - previous[1]) / edge[1] * edge[0]
        {
            inside = !inside;
        }
        previous = current;
    }
    if inside {
        -nearest.sqrt()
    } else {
        nearest.sqrt()
    }
}

struct Box2 {
    min: Point,
    max: Point,
}

impl Box2 {
    fn of(points: &[Point]) -> Self {
        points.iter().fold(
            Self {
                min: [f32::MAX; 2],
                max: [f32::MIN; 2],
            },
            |b, p| Self {
                min: [b.min[0].min(p[0]), b.min[1].min(p[1])],
                max: [b.max[0].max(p[0]), b.max[1].max(p[1])],
            },
        )
    }

    fn half_width(&self) -> f32 {
        (self.max[0] - self.min[0]) / 2.
    }

    fn centre_distance(&self, other: &Self) -> f32 {
        let centre = |b: &Self| [(b.min[0] + b.max[0]) / 2., (b.min[1] + b.max[1]) / 2.];
        let (a, b) = (centre(self), centre(other));
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    fn gap(&self, other: &Self) -> f32 {
        let dx = (other.min[0] - self.max[0]).max(self.min[0] - other.max[0]);
        let dy = (other.min[1] - self.max[1]).max(self.min[1] - other.max[1]);
        dx.max(dy)
    }
}

/// Crossing points keyed by the grid edge they sit on, each linked to its two neighbours.
#[derive(Default)]
struct Graph {
    nodes: HashMap<usize, (Point, Vec<usize>)>,
}

impl Graph {
    fn link(&mut self, (a, at_a): (usize, Point), (b, at_b): (usize, Point)) {
        for (from, point, to) in [(a, at_a, b), (b, at_b, a)] {
            self.nodes
                .entry(from)
                .or_insert((point, Vec::new()))
                .1
                .push(to);
        }
    }

    fn loops(mut self) -> Vec<Vec<Point>> {
        let mut loops = Vec::new();
        while let Some(&start) = self.nodes.keys().next() {
            let mut outline = Vec::new();
            let (mut previous, mut current) = (usize::MAX, start);
            while let Some((point, links)) = self.nodes.remove(&current) {
                outline.push(point);
                let Some(&next) = links.iter().find(|&&next| next != previous) else {
                    break;
                };
                (previous, current) = (current, next);
            }
            if outline.len() >= 3 {
                loops.push(outline);
            }
        }
        loops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(centre: Point, radius: f32) -> Vec<Point> {
        (0..120)
            .map(|i| {
                let t = i as f32 / 120. * std::f32::consts::TAU;
                [centre[0] + radius * t.sin(), centre[1] - radius * t.cos()]
            })
            .collect()
    }

    #[test]
    fn distant_eyes_stay_apart() {
        assert!(merge(&circle([0., 0.], 9.), &circle([30., 0.], 9.)).is_none());
    }

    #[test]
    fn close_eyes_become_one_outline() {
        let outlines = merge(&circle([0., 0.], 9.), &circle([19., 0.], 9.)).unwrap();
        assert_eq!(outlines.len(), 1);
        let bridge = outlines[0]
            .iter()
            .filter(|p| (p[0] - 9.5).abs() < 0.5)
            .map(|p| p[1].abs())
            .fold(0., f32::max);
        assert!(bridge > 0.5, "the gap is bridged, {bridge}");
    }

    #[test]
    fn stacked_eyes_are_drawn_as_they_are() {
        assert!(merge(&circle([0., 0.], 9.), &circle([0.5, 0.], 9.)).is_none());
    }

    #[test]
    fn the_signed_distance_is_negative_inside() {
        let c = circle([0., 0.], 9.);
        assert!((signed_distance([0., 0.], &c) + 9.).abs() < 0.1);
        assert!((signed_distance([12., 0.], &c) - 3.).abs() < 0.1);
    }
}
