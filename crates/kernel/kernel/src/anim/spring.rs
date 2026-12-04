//! A value following a target that keeps moving ([`Spring`]: a thumb after the pointer, a
//! panel after its size): it closes the distance smoothly, never past the target (critically
//! damped), and keeps its speed when the target moves again — no restart, no jump.

use std::time::Instant;

/// How close counts as there (and how slow as still).
const SETTLED: f32 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    /// How briskly it follows (per second): higher is quicker.
    stiffness: f32,
    at: Option<Instant>,
}

impl Spring {
    /// Resting at `value`.
    pub fn new(value: f32) -> Self {
        Self { value, velocity: 0.0, target: value, stiffness: 18.0, at: None }
    }

    /// Following more briskly (higher) or more softly (lower); 18 by default.
    #[must_use]
    pub fn stiffness(mut self, per_second: f32) -> Self {
        self.stiffness = per_second.max(0.1);
        self
    }

    /// Following `target` from `now` on (from where and how fast it is).
    pub fn to(&mut self, target: f32, now: Instant) {
        self.advance(now);
        self.target = target;
    }

    /// Straight at `value`, still.
    pub fn set(&mut self, value: f32) {
        (self.value, self.velocity, self.target, self.at) = (value, 0.0, value, None);
    }

    /// Where it is at `now` (moved on to then).
    pub fn value(&mut self, now: Instant) -> f32 {
        self.advance(now);
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    /// Still moving (frames wanted).
    pub fn animating(&self) -> bool {
        !super::still::still()
            && ((self.value - self.target).abs() > SETTLED || self.velocity.abs() > SETTLED)
    }

    /// Moved on to `now`, exactly (the critically damped spring's solution, whatever the
    /// frames' pace).
    fn advance(&mut self, now: Instant) {
        if super::still::still() {
            (self.value, self.velocity, self.at) = (self.target, 0.0, Some(now));
            return;
        }
        let Some(at) = self.at.replace(now) else { return };
        let t = now.saturating_duration_since(at).as_secs_f32();
        if t <= 0.0 {
            return;
        }
        let w = self.stiffness;
        let d = self.value - self.target;
        let k = self.velocity + w * d;
        let decay = (-w * t).exp();
        self.value = self.target + (d + k * t) * decay;
        self.velocity = (self.velocity - w * k * t) * decay;
        if !self.animating() {
            (self.value, self.velocity) = (self.target, 0.0);
        }
    }
}
