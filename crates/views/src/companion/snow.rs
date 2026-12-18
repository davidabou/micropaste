//! In winter it snows on the sleeping companion: the snow piles up on its head, and flies off
//! when it wakes. Positions are relative to the body's bottom-right corner.

use std::f32::consts::TAU;

use jiff::Zoned;
use ui::Spring;

use super::{lerp, motion};

const FLAKES: usize = 10;
/// Seconds a flake takes to fall: from, and how much longer some take.
const FLAKE_FALLS_FOR: [f32; 2] = [3.2, 1.8];
/// How far above the head flakes appear, and how far past the sides they fall.
const SKY: f32 = 46.;
const ASIDE: f32 = 12.;
const SWAY: f32 = 3.;
const FLAKE_RADIUS: [f32; 2] = [0.8, 1.7];
/// The share of its fall a flake takes to fade in, or out on the ground.
const FADE: f32 = 0.2;
const DEEPEST: f32 = 7.;
/// Seconds to pile up two thirds of the deepest.
const PILES_OVER: f32 = 50.;
const CAP_POINTS: usize = 28;
/// The snow stops short of the body's sides, which are too steep there.
const CAP_INSET: f32 = 2.5;
/// How much of its depth hangs over the edge, in drips.
const CAP_HANGS: f32 = 0.35;
const CAP_BUMPS: f32 = 0.14;
const SHAKEN_FROM: f32 = 0.4;
const CLUMPS: f32 = 16.;
const CLUMP_RADIUS: [f32; 2] = [1., 2.6];
/// Sideways, then upwards, in pixels per second.
const CLUMP_SPEED: [f32; 2] = [130., 190.];
const CLUMP_GRAVITY: f32 = 620.;
const CLUMP_FOR: f32 = 0.8;
const CLUMP_FADES_FOR: f32 = 0.3;

struct Clump {
    at: [f32; 2],
    velocity: [f32; 2],
    radius: f32,
    /// Seconds before it is gone.
    left: f32,
}

/// A flake or a clump to draw.
pub struct Dot {
    pub at: [f32; 2],
    pub radius: f32,
    pub opacity: f32,
}

pub struct Snow {
    /// From 0 (clear) to 1 (snowing).
    pub falling: Spring,
    clock: f32,
    /// Seconds it has snowed on the head.
    piled_for: f32,
    clumps: Vec<Clump>,
}

/// December to February.
pub fn in_season() -> bool {
    matches!(Zoned::now().month(), 12 | 1 | 2)
}

impl Snow {
    pub fn new() -> Self {
        Self {
            falling: Spring::new(0., motion::SLOW),
            clock: 0.,
            piled_for: 0.,
            clumps: Vec::new(),
        }
    }

    pub fn start(&mut self) {
        self.clock = 0.;
        self.falling.to(1.);
    }

    pub fn depth(&self) -> f32 {
        DEEPEST * (1. - (-self.piled_for / PILES_OVER).exp())
    }

    /// The snow on the head of a body `side` wide flies off, and no more falls.
    pub fn shake_off(&mut self, side: f32, corner: f32) {
        let depth = self.depth();
        self.falling.to(0.);
        self.piled_for = 0.;
        if depth < SHAKEN_FROM {
            return;
        }
        let count = (depth / DEEPEST * CLUMPS).ceil() as usize;
        self.clumps.extend((0..count).map(|i| {
            let across = (i as f32 + 0.5) / count as f32;
            let x = lerp(CAP_INSET - side, -CAP_INSET, across);
            Clump {
                at: [x, head(x, side, corner) - depth / 2.],
                velocity: [
                    (across * 2. - 1. + noise(i, 1) - 0.5) * CLUMP_SPEED[0],
                    -CLUMP_SPEED[1] * lerp(0.4, 1., noise(i, 2)),
                ],
                radius: lerp(CLUMP_RADIUS[0], CLUMP_RADIUS[1], noise(i, 3)),
                left: CLUMP_FOR,
            }
        }));
    }

    pub fn step(&mut self, dt: f32) {
        self.clock += dt;
        if self.falling.target() > 0. {
            self.piled_for += dt;
        }
        for clump in &mut self.clumps {
            clump.left -= dt;
            clump.velocity[1] += CLUMP_GRAVITY * dt;
            for (at, velocity) in clump.at.iter_mut().zip(clump.velocity) {
                *at += velocity * dt;
            }
        }
        self.clumps.retain(|clump| clump.left > 0.);
    }

    /// The flakes falling on a body `side` wide, and the clumps flying off it.
    pub fn dots(&self, side: f32, corner: f32) -> Vec<Dot> {
        let falling = self.falling.value().clamp(0., 1.);
        let flakes = (0..FLAKES)
            .filter(|_| falling > 0.01)
            .filter_map(|i| self.flake(i, side, corner))
            .map(|flake| Dot {
                opacity: flake.opacity * falling,
                ..flake
            });
        let clumps = self.clumps.iter().map(|clump| Dot {
            at: clump.at,
            radius: clump.radius,
            opacity: (clump.left / CLUMP_FADES_FOR).min(1.),
        });
        flakes.chain(clumps).collect()
    }

    /// Flake `i`, unless it is on the ground. Each falls again and again, elsewhere every time.
    fn flake(&self, i: usize, side: f32, corner: f32) -> Option<Dot> {
        let falls =
            self.clock / (FLAKE_FALLS_FOR[0] + FLAKE_FALLS_FOR[1] * noise(i, 4)) + noise(i, 5) - 1.;
        // The first ones come one by one.
        if falls < 0. {
            return None;
        }
        let (fall, fallen) = (falls as usize, falls.fract());
        let x = lerp(-side - ASIDE, ASIDE, noise(i, 6 + fall))
            + (self.clock * 1.3 + i as f32).sin() * SWAY;
        let y = lerp(-side - SKY, 0., fallen);
        let on_head = (-side..=0.).contains(&x) && y > head(x, side, corner) - self.depth();
        (!on_head).then(|| Dot {
            at: [x, y],
            radius: lerp(FLAKE_RADIUS[0], FLAKE_RADIUS[1], noise(i, 7)),
            opacity: (fallen / FADE).min((1. - fallen) / FADE).min(1.),
        })
    }

    /// The outline of the snow on the head, if there is any: a bumpy dome, dripping over the
    /// edge.
    pub fn cap(&self, side: f32, corner: f32) -> Option<Vec<[f32; 2]>> {
        let depth = self.depth();
        if depth <= 0. {
            return None;
        }
        let at = |i: usize| {
            let across = i as f32 / (CAP_POINTS - 1) as f32;
            let x = lerp(CAP_INSET - side, -CAP_INSET, across);
            let dome = 1. - (across * 2. - 1.).powi(4);
            (across, x, dome * depth)
        };
        let top = (0..CAP_POINTS).map(|i| {
            let (across, x, depth) = at(i);
            let bumps = 1. + CAP_BUMPS * (across * TAU * 1.5 + 0.8).sin();
            [x, head(x, side, corner) - depth * bumps]
        });
        let bottom = (0..CAP_POINTS).rev().map(|i| {
            let (across, x, depth) = at(i);
            let drips = 0.6 + 0.4 * (across * TAU * 2.5).sin();
            [x, head(x, side, corner) + depth * CAP_HANGS * drips]
        });
        Some(top.chain(bottom).collect())
    }
}

/// The top of the body at `x`, round its corners.
fn head(x: f32, side: f32, corner: f32) -> f32 {
    let into_corner = (corner - side - x).max(x + corner).clamp(0., corner);
    -side + corner - (corner * corner - into_corner * into_corner).sqrt()
}

/// A number from 0 to 1 that looks random, always the same for `i` and `salt`.
pub fn noise(i: usize, salt: usize) -> f32 {
    ((i as f32 * 12.9898 + salt as f32 * 78.233).sin() * 43_758.547)
        .fract()
        .abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: [f32; 2] = [48., 12.5];

    fn snowed(seconds: usize) -> Snow {
        let mut snow = Snow::new();
        snow.start();
        for _ in 0..seconds * 60 {
            snow.falling.step(1. / 60.);
            snow.step(1. / 60.);
        }
        snow
    }

    #[test]
    fn the_head_follows_the_corners() {
        let [side, corner] = BODY;
        assert_eq!(head(-side / 2., side, corner), -side);
        assert!((head(0., side, corner) - (corner - side)).abs() < 1e-3);
        assert!((head(-side, side, corner) - (corner - side)).abs() < 1e-3);
    }

    #[test]
    fn piles_up_then_flies_off() {
        let [side, corner] = BODY;
        let mut snow = snowed(600);
        assert!(snow.depth() > DEEPEST * 0.9 && snow.depth() <= DEEPEST);
        assert!(snow.cap(side, corner).is_some());
        snow.shake_off(side, corner);
        assert!(snow.cap(side, corner).is_none());
        assert!(!snow.clumps.is_empty());
        for _ in 0..180 {
            snow.falling.step(1. / 60.);
            snow.step(1. / 60.);
        }
        assert!(snow.dots(side, corner).is_empty());
    }

    #[test]
    fn flakes_stay_out_of_the_body() {
        let [side, corner] = BODY;
        for seconds in 0..60 {
            for Dot { at: [x, y], .. } in snowed(seconds).dots(side, corner) {
                let over = (-side..=0.).contains(&x);
                assert!(!over || y <= head(x, side, corner), "{x}, {y}");
            }
        }
    }
}
