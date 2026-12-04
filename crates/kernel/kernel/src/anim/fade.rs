//! Something that shows, holds a moment, then goes ([`Fade`]): a scrollbar left alone, a
//! caret resting, a hint after the pointer leaves. Touched again while it shows, it holds
//! again; touched while hidden, it fades in from nothing. Straight fades by default (as the
//! scrollbars have always faded); curves of its own with [`Fade::eased`].

use std::time::{Duration, Instant};

use super::ease::{Ease, progress};

/// The times of a fade: in, held, out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fade {
    fade_in: Duration,
    hold: Duration,
    fade_out: Duration,
    /// Its curves in and out.
    curves: (Ease, Ease),
    /// Since when it shows (its fade in began), and when it was last touched.
    shown: Option<(Instant, Instant)>,
}

impl Fade {
    /// Fading in over `fade_in`, holding `hold` after the last touch, fading out over
    /// `fade_out`.
    pub fn new(fade_in: Duration, hold: Duration, fade_out: Duration) -> Self {
        Self { fade_in, hold, fade_out, curves: (Ease::Linear, Ease::Linear), shown: None }
    }

    /// Fading in along `fade_in` and out along `fade_out`.
    #[must_use]
    pub fn eased(mut self, fade_in: Ease, fade_out: Ease) -> Self {
        self.curves = (fade_in, fade_out);
        self
    }

    /// Something happened at `now` (a scroll, the pointer): it shows (again).
    pub fn touch(&mut self, now: Instant) {
        let since = match self.shown {
            Some((since, _)) if self.value(now, false) > 0.0 => since,
            _ => now,
        };
        self.shown = Some((since, now));
    }

    /// How strongly it shows at `now` (0..=1); `held` (the pointer on it, a drag): it stays.
    pub fn value(&self, now: Instant, held: bool) -> f32 {
        let Some((since, touched)) = self.shown else { return 0.0 };
        let fade_in = self.curves.0.at(progress(since, self.times().0, now));
        let idle = now.saturating_duration_since(touched);
        if held || idle < self.hold {
            return fade_in;
        }
        let out = 1.0 - self.curves.1.at(progress(touched + self.hold, self.times().1, now));
        fade_in.min(out).max(0.0)
    }

    /// Its fades in and out, none while motion is off (`still`).
    fn times(&self) -> (Duration, Duration) {
        if super::still::still() {
            (Duration::ZERO, Duration::ZERO)
        } else {
            (self.fade_in, self.fade_out)
        }
    }

    /// Fading in at `now` (even at its first instant).
    pub fn fading_in(&self, now: Instant) -> bool {
        self.shown.is_some_and(|(since, _)| now.saturating_duration_since(since) < self.times().0)
    }

    /// It changes at `now`: fading in or out (frames wanted); holding, or gone: no frames.
    pub fn animating(&self, now: Instant, held: bool) -> bool {
        let Some((since, touched)) = self.shown else { return false };
        let fading_in = now.saturating_duration_since(since) < self.times().0;
        let fading_out = !held && {
            let idle = now.saturating_duration_since(touched);
            idle >= self.hold && idle < self.hold + self.times().1
        };
        fading_in || fading_out
    }

    /// When it next changes: now while it fades, the hold's end while it holds, `None` gone.
    pub fn next_frame(&self, now: Instant, held: bool) -> Option<Instant> {
        let (_, touched) = self.shown?;
        if self.animating(now, held) {
            return Some(now);
        }
        let out = touched + self.hold;
        (!held && now < out).then_some(out)
    }
}
