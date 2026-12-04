//! A window's appearance ([`Appear`]: a modal, a menu): from 0 to 1 over a short time once it
//! opens, 1 before it ever opened. Each window picks its own time (or `look::APPEAR`).

use std::time::Duration;

use super::tween::Tween;

#[derive(Debug, Clone, Copy, Default)]
pub struct Appear(Option<Tween>);

impl Appear {
    /// Starts appearing (opening): from 0 toward 1 over `length`.
    pub fn start(&mut self, length: Duration) {
        let mut tween = Tween::new(0.0, length);
        tween.retarget(1.0);
        self.0 = Some(tween);
    }

    /// How far it appeared (0..=1).
    pub fn value(&self) -> f32 {
        self.0.map_or(1.0, |t| t.value())
    }

    pub fn animating(&self) -> bool {
        self.0.is_some_and(|t| t.animating())
    }
}
