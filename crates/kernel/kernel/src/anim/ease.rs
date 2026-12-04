//! The curves a movement follows ([`Ease`]): `t` from 0 (its start) to 1 (its end) mapped to
//! how far along it shows — smooth starts and ends, an overshoot that settles, a spring's
//! wobble, a bounce. And the small pieces every animation needs.

use std::time::{Duration, Instant};

/// How a movement goes from its start to its end (`t` in 0..=1 → how far it shows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ease {
    /// The same speed throughout.
    Linear,
    InQuad,
    OutQuad,
    InOutQuad,
    InCubic,
    /// Fast, then slowing to rest: the app's usual (a hover, an appearance).
    #[default]
    OutCubic,
    InOutCubic,
    OutQuart,
    InOutQuart,
    OutExpo,
    InOutSine,
    /// Past its end a little, then back: something arriving with a bit of life (a toast).
    OutBack,
    /// A spring's wobble around its end, settling.
    OutElastic,
    /// Bounces at its end, each lower (something dropped in place).
    OutBounce,
}

impl Ease {
    /// How far it shows at `t` (clamped to 0..=1; `OutBack` and `OutElastic` pass 1 a little
    /// on the way).
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::InQuad => t * t,
            Self::OutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOutQuad => in_out(t, |x| x * x),
            Self::InCubic => t * t * t,
            Self::OutCubic => 1.0 - (1.0 - t).powi(3),
            Self::InOutCubic => in_out(t, |x| x * x * x),
            Self::OutQuart => 1.0 - (1.0 - t).powi(4),
            Self::InOutQuart => in_out(t, |x| x.powi(4)),
            Self::OutExpo => {
                if t >= 1.0 {
                    1.0
                } else {
                    1.0 - 2f32.powf(-10.0 * t)
                }
            }
            Self::InOutSine => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
            Self::OutBack => {
                const OVER: f32 = 1.701_58;
                let u = t - 1.0;
                1.0 + (OVER + 1.0) * u * u * u + OVER * u * u
            }
            Self::OutElastic => {
                if t <= 0.0 || t >= 1.0 {
                    return t;
                }
                let period = std::f32::consts::TAU / 3.0;
                2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * period).sin() + 1.0
            }
            Self::OutBounce => bounce(t),
        }
    }
}

/// An "in" curve made symmetric: in for the first half, out for the second.
fn in_out(t: f32, curve: impl Fn(f32) -> f32) -> f32 {
    if t < 0.5 { curve(2.0 * t) / 2.0 } else { 1.0 - curve(2.0 * (1.0 - t)) / 2.0 }
}

/// The bounce's four arcs, each lower.
fn bounce(t: f32) -> f32 {
    const N: f32 = 7.5625;
    const D: f32 = 2.75;
    if t < 1.0 / D {
        N * t * t
    } else if t < 2.0 / D {
        let u = t - 1.5 / D;
        N * u * u + 0.75
    } else if t < 2.5 / D {
        let u = t - 2.25 / D;
        N * u * u + 0.9375
    } else {
        let u = t - 2.625 / D;
        N * u * u + 0.984_375
    }
}

/// The value `t` of the way from `a` to `b` (`t` not clamped: an overshoot passes `b`).
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 below `edge0`, 1 above `edge1`, a smooth S between (a soft edge, a fade over a range).
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a movement of `length` begun at `since` is at `now` (0..=1; a zero length is
/// done at once).
pub fn progress(since: Instant, length: Duration, now: Instant) -> f32 {
    if length.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(since).as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0)
}
