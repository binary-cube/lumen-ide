//! Something drawing the eye for a moment ([`Attention`]: a tab a hint is about): it fades in,
//! pulses a few times, then holds still; let go, it fades out.

use std::time::{Duration, Instant};

use super::ease::Ease;

/// How an [`Attention`] draws the eye: its fade in and out, its pulses (how many, how long
/// each) and how low a pulse dips (0..=1 of the whole).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttentionLook {
    pub fade: Duration,
    pub pulses: u32,
    pub period: Duration,
    pub low: f32,
}

impl Default for AttentionLook {
    /// A quick fade, two gentle pulses (a little over a second), then still.
    fn default() -> Self {
        Self {
            fade: Duration::from_millis(220),
            pulses: 2,
            period: Duration::from_millis(650),
            low: 0.4,
        }
    }
}

/// Something drawing the eye for a moment (a tab a hint is about): it fades in, pulses a few
/// times, then holds still — no more frames while it stays; let go, it fades out and is
/// gone. Its value (0..=1) is how strongly it shows; times are given, so it's tested
/// without waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attention {
    look: AttentionLook,
    started: Instant,
    /// Let go: when, and how strongly it showed then (it fades from there).
    released: Option<(Instant, f32)>,
}

impl Attention {
    /// Starting now.
    pub fn new(look: AttentionLook, now: Instant) -> Self {
        Self { look, started: now, released: None }
    }

    /// How strongly it shows at `now` (0..=1; motion off: whole, gone once let go).
    pub fn value(&self, now: Instant) -> f32 {
        if super::still::still() {
            return if self.released.is_some() { 0.0 } else { 1.0 };
        }
        let fade = self.look.fade.as_secs_f32().max(1e-3);
        if let Some((at, from)) = self.released {
            let t = (now.saturating_duration_since(at).as_secs_f32() / fade).clamp(0.0, 1.0);
            return from * (1.0 - Ease::OutCubic.at(t));
        }
        let t = now.saturating_duration_since(self.started).as_secs_f32();
        if t < fade {
            return Ease::OutCubic.at(t / fade);
        }
        let period = self.look.period.as_secs_f32().max(1e-3);
        let pulsing = t - fade;
        if pulsing >= period * self.look.pulses as f32 {
            return 1.0;
        }
        // Each pulse dips to `low` halfway and comes back, smoothly (a cosine).
        let phase = (pulsing / period).fract();
        let dip = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
        1.0 - (1.0 - self.look.low.clamp(0.0, 1.0)) * dip
    }

    /// Let go at `now`: it fades out from where it is (once; later calls change nothing).
    pub fn release(&mut self, now: Instant) {
        if self.released.is_none() {
            self.released = Some((now, self.value(now)));
        }
    }

    pub fn released(&self) -> bool {
        self.released.is_some()
    }

    /// Faded out after it was let go: nothing left to draw.
    pub fn gone(&self, now: Instant) -> bool {
        self.released.is_some_and(|(at, _)| now.saturating_duration_since(at) >= self.look.fade)
    }

    /// It changes at `now` (frames wanted): fading in, pulsing or fading out — never while it
    /// holds still.
    pub fn animating(&self, now: Instant) -> bool {
        if super::still::still() {
            return false;
        }
        match self.released {
            Some(_) => !self.gone(now),
            None => {
                let moving = self.look.fade + self.look.period * self.look.pulses;
                now.saturating_duration_since(self.started) < moving
            }
        }
    }
}
