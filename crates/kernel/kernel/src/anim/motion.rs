//! One movement, described fluently ([`Motion`]): from where, to where, over how long, along
//! which curve, after what delay, how many times — then asked where it is at an instant. A
//! value with no clock of its own: the caller gives `now`, so a test asks any moment at once.
//!
//! ```text
//! let shown = Motion::from(0.0).to(1.0).over(look::APPEAR.time).ease(Ease::OutBack).start(now);
//! let glow = Motion::from(0.4).to(1.0).over(ms(650)).ease(Ease::InOutSine).yoyo().forever().start(now);
//! paint(shown.value(now)); if shown.animating(now) { ask_frame(shown.next_frame(now)) }
//! ```

use std::time::{Duration, Instant};

use super::ease::{Ease, lerp};

/// How many times a movement runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    /// Once, then it rests at its end.
    #[default]
    Once,
    /// This many times in all.
    Times(u32),
    /// Until it's let go (a loader, a breathing glow): it never rests.
    Forever,
}

/// A movement from one number to another over a time, along a curve.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use = "a motion is a description: ask its value"]
pub struct Motion {
    from: f32,
    to: f32,
    length: Duration,
    delay: Duration,
    ease: Ease,
    repeat: Repeat,
    /// Each run goes back where it came from (there and back) instead of starting over.
    yoyo: bool,
    started: Option<Instant>,
}

impl Motion {
    /// Starting at `value` (and staying there until told where to go).
    pub fn from(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            length: super::look::STANDARD.time,
            delay: Duration::ZERO,
            ease: super::look::STANDARD.ease,
            repeat: Repeat::Once,
            yoyo: false,
            started: None,
        }
    }

    /// Going to `value`.
    pub fn to(mut self, value: f32) -> Self {
        self.to = value;
        self
    }

    /// Taking `length` (one run).
    pub fn over(mut self, length: Duration) -> Self {
        self.length = length;
        self
    }

    /// Along `ease`.
    pub fn ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    /// As a named look moves (its time and its curve: `look::APPEAR`).
    pub fn like(self, look: super::look::Look) -> Self {
        self.over(look.time).ease(look.ease)
    }

    /// Beginning `delay` after it starts (a list's rows one after another).
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Run `times` times in all.
    pub fn repeat(mut self, times: u32) -> Self {
        self.repeat = Repeat::Times(times.max(1));
        self
    }

    /// Run until let go.
    pub fn forever(mut self) -> Self {
        self.repeat = Repeat::Forever;
        self
    }

    /// Each run there and back again (a pulse, a breath).
    pub fn yoyo(mut self) -> Self {
        self.yoyo = true;
        self
    }

    /// Started at `now`.
    pub fn start(mut self, now: Instant) -> Self {
        self.started = Some(now);
        self
    }

    /// Where it is at `now`: its start before it started (or during its delay), its end once
    /// done.
    pub fn value(&self, now: Instant) -> f32 {
        let (run, t) = self.place(now);
        let t = if self.yoyo && run % 2 == 1 { 1.0 - t } else { t };
        lerp(self.from, self.to, self.ease.at(t))
    }

    /// It changes at `now` (frames wanted): started, past its delay or waiting for it, not
    /// done. A movement from a value to itself never moves.
    pub fn animating(&self, now: Instant) -> bool {
        let Some(started) = self.started else { return false };
        if (self.from - self.to).abs() <= f32::EPSILON {
            return false;
        }
        match self.total() {
            None => true,
            Some(total) => now.saturating_duration_since(started) < total,
        }
    }

    /// Done at `now`: at its end, resting (never, if it runs forever).
    pub fn done(&self, now: Instant) -> bool {
        self.started.is_some() && !self.animating(now)
    }

    /// When it next needs a frame: now while it moves, its delay's end while it waits, `None`
    /// at rest.
    pub fn next_frame(&self, now: Instant) -> Option<Instant> {
        let started = self.started?;
        if !self.animating(now) {
            return None;
        }
        let begins = started + self.timing().1;
        Some(begins.max(now))
    }

    /// Its start's and end's values.
    pub fn ends(&self) -> (f32, f32) {
        (self.from, self.to)
    }

    /// Its time and its delay, zero while motion is off (`still`).
    fn timing(&self) -> (Duration, Duration) {
        if super::still::still() {
            (Duration::ZERO, Duration::ZERO)
        } else {
            (self.length, self.delay)
        }
    }

    /// Its whole time, delay included (`None`: forever).
    fn total(&self) -> Option<Duration> {
        let runs = match self.repeat {
            Repeat::Once => 1,
            Repeat::Times(n) => n,
            Repeat::Forever => return None,
        };
        Some(self.timing().1 + self.timing().0 * runs)
    }

    /// Which run it's in at `now`, and how far along it (0..=1).
    fn place(&self, now: Instant) -> (u32, f32) {
        let Some(started) = self.started else { return (0, 0.0) };
        let since = now.saturating_duration_since(started + self.timing().1);
        if now < started + self.timing().1 {
            return (0, 0.0);
        }
        if self.timing().0.is_zero() {
            return (0, 1.0);
        }
        let length = self.timing().0.as_secs_f32();
        let runs = since.as_secs_f32() / length;
        let last = match self.repeat {
            Repeat::Once => 0,
            Repeat::Times(n) => n - 1,
            Repeat::Forever => u32::MAX,
        };
        let run = (runs.floor() as u32).min(last);
        if runs >= (last as f32 + 1.0) {
            return (last, 1.0);
        }
        (run, (runs - run as f32).clamp(0.0, 1.0))
    }
}
