//! How things move on screen, written once for the whole app: a value that goes from one
//! number to another over a time, along a curve. Everything here is pure (numbers and
//! instants: no drawing, no frames asked), so any part — a component, a module's scene, a
//! view — uses the same motion and the same timing.
//!
//! - [`Ease`] (`ease.rs`): the curves (smooth, overshooting, elastic, bouncing…), and the
//!   small helpers every animation needs: [`lerp`], [`smoothstep`], [`progress`].
//! - [`Motion`] (`motion.rs`): one movement, described fluently —
//!   `Motion::from(0.0).to(1.0).over(look::APPEAR.time).ease(Ease::OutBack).delay(…)` —
//!   then asked its value at an instant; repeated, back and forth, or forever.
//! - [`Tween`] (`tween.rs`): a value moving toward a target that may change midway (hover).
//! - [`Appear`] (`appear.rs`): a window's appearance, 0 to 1 once it opens.
//! - [`Fade`] (`fade.rs`): shows, holds, goes (a scrollbar left alone, a caret resting).
//! - [`Attention`] (`attention.rs`): draws the eye a moment (fades in, pulses, holds).
//! - [`Spring`] (`spring.rs`): follows a moving target smoothly, never past it.
//! - [`Stagger`] (`stagger.rs`): a new list's rows appearing one after another.
//! - [`still`] (`still.rs`): motion off for the whole app (the user's choice, or the
//!   system's): every movement at its end at once.
//! - [`look`] (`look.rs`): the app's motion tokens — durations and curves by name, so
//!   every hover, appearance and slide moves alike.
//!
//! An animation asks for frames only while it changes (`animating`): at rest, none
//! (`.claude/rules/performance.md`). **A time of zero is instant** everywhere (a `Motion`, a
//! `Tween`, an `Appear`, a `Fade`; `look::INSTANT`): at its end at once, no frame asked — a
//! zone that wants no animation says so with a zero, nothing else changes.

mod appear;
mod attention;
mod ease;
mod fade;
pub mod look;
mod motion;
mod spring;
mod stagger;
mod still;
mod tween;

pub use appear::Appear;
pub use attention::{Attention, AttentionLook};
pub use ease::{Ease, lerp, progress, smoothstep};
pub use fade::Fade;
pub use motion::{Motion, Repeat};
pub use spring::Spring;
pub use stagger::Stagger;
#[cfg(any(test, feature = "test-clock"))]
pub use still::still_on_this_thread;
pub use still::{set_still, still};
pub use tween::Tween;

#[cfg(test)]
#[path = "../../tests/unit/anim/mod.rs"]
mod tests;
