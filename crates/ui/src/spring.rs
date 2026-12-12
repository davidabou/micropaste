use gpui::SpringConfig;

/// A damped spring driven frame by frame, for motion painted in a `canvas`, where
/// `with_spring` can't reach. Retargeting or kicking it mid-flight keeps its value and velocity,
/// so any action can interrupt another without a jump.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    config: SpringConfig,
}

impl Spring {
    const SUBSTEP: f32 = 1. / 240.;
    // A frame longer than this (a hitch, a breakpoint) is cut, so the spring doesn't leap.
    const MAX_FRAME: f32 = 0.1;
    const REST: f32 = 1e-4;

    pub fn new(value: f32, config: SpringConfig) -> Self {
        Self {
            value,
            velocity: 0.,
            target: value,
            config,
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn to(&mut self, target: f32) {
        self.target = target;
    }

    pub fn to_with(&mut self, target: f32, config: SpringConfig) {
        self.target = target;
        self.config = config;
    }

    /// Sets the value at once, at rest.
    pub fn jump(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.;
    }

    pub fn kick(&mut self, velocity: f32) {
        self.velocity += velocity;
    }

    pub fn is_at_rest(&self) -> bool {
        self.velocity.abs() < Self::REST && (self.value - self.target).abs() < Self::REST
    }

    /// Advances by `dt` seconds, with semi-implicit Euler substeps. Returns whether it still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.is_at_rest() {
            self.value = self.target;
            self.velocity = 0.;
            return false;
        }
        let SpringConfig {
            stiffness,
            damping,
            mass,
        } = self.config;
        let mut left = dt.clamp(0., Self::MAX_FRAME);
        while left > 0. {
            let h = left.min(Self::SUBSTEP);
            let force = -stiffness * (self.value - self.target) - damping * self.velocity;
            self.velocity += force / mass * h;
            self.value += self.velocity * h;
            left -= h;
        }
        !self.is_at_rest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(spring: &mut Spring, seconds: f32) {
        for _ in 0..(seconds * 60.) as usize {
            spring.step(1. / 60.);
        }
    }

    #[test]
    fn settles_on_its_target() {
        let mut spring = Spring::new(0., SpringConfig::new(240., 24., 1.));
        spring.to(1.);
        settle(&mut spring, 3.);
        assert!(spring.is_at_rest());
        assert_eq!(spring.value(), 1.);
    }

    #[test]
    fn stiff_springs_stay_finite_through_long_frames() {
        let mut spring = Spring::new(0., SpringConfig::new(1400., 52., 1.));
        spring.to(1.);
        for _ in 0..100 {
            spring.step(0.5);
            assert!(spring.value().is_finite());
        }
        assert!(spring.is_at_rest());
    }

    #[test]
    fn retargeting_keeps_value_and_velocity() {
        let mut spring = Spring::new(0., SpringConfig::new(240., 24., 1.));
        spring.to(1.);
        settle(&mut spring, 0.1);
        let (value, velocity) = (spring.value, spring.velocity);
        spring.to(0.);
        assert_eq!((spring.value, spring.velocity), (value, velocity));
    }
}
