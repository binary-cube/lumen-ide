//! A value moving toward a target that may change midway ([`Tween`]): a hover lighting up and
//! going out, a thumb following. Turned back halfway, it starts from where it is — never a
//! jump.

use std::time::Duration;

use super::ease::Ease;
use super::motion::Motion;

#[derive(Debug, Clone, Copy)]
pub struct Tween {
    motion: Motion,
    length: Duration,
    ease: Ease,
}

impl Tween {
    /// At `value`, each move toward a new target taking `length` (the usual curve).
    pub fn new(value: f32, length: Duration) -> Self {
        let ease = Ease::default();
        Self { motion: Motion::from(value).over(length).ease(ease), length, ease }
    }

    /// Its moves along `ease`.
    #[must_use]
    pub fn ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self.motion = self.motion.ease(ease);
        self
    }

    /// Where it is now.
    pub fn value(&self) -> f32 {
        self.motion.value(crate::time::now())
    }

    pub fn target(&self) -> f32 {
        self.motion.ends().1
    }

    /// Off toward `to` from where it is now (no jump, even mid-move). `true` if the target
    /// changed.
    pub fn retarget(&mut self, to: f32) -> bool {
        if (self.target() - to).abs() < f32::EPSILON {
            return false;
        }
        let now = crate::time::now();
        let from = self.motion.value(now);
        self.motion = Motion::from(from).to(to).over(self.length).ease(self.ease).start(now);
        true
    }

    /// Straight at `value` (no move).
    pub fn set(&mut self, value: f32) {
        self.motion = Motion::from(value).over(self.length).ease(self.ease);
    }

    /// It moves now (frames wanted).
    pub fn animating(&self) -> bool {
        self.motion.animating(crate::time::now())
    }
}
