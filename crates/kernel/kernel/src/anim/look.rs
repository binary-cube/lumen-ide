//! The app's motion tokens: how long and along which curve each kind of movement goes, named
//! once (as the colors and spaces of `ds`), so every hover, appearance and slide in the app
//! moves alike and a change of feel is one line here.

use std::time::Duration;

use super::ease::Ease;

/// A kind of movement: its time and its curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub time: Duration,
    pub ease: Ease,
}

/// No movement: there at once (a zone that wants none, a user who asked for less motion).
/// Every time here may be zero: zero is always instant, never a frame asked for.
pub const INSTANT: Look = Look { time: Duration::ZERO, ease: Ease::Linear };

/// What follows the pointer at once (a hover's highlight, a row lit).
pub const HOVER: Look = Look { time: Duration::from_millis(90), ease: Ease::OutCubic };

/// The usual change of a state (a toggle, a tab's tint).
pub const STANDARD: Look = Look { time: Duration::from_millis(160), ease: Ease::OutCubic };

/// What appears beside the pointer (a context menu, a tooltip, a hover's card, a popover).
pub const POPOVER: Look = Look { time: Duration::from_millis(100), ease: Ease::OutCubic };

/// A window appearing (a dialog, a modal, a picker).
pub const APPEAR: Look = Look { time: Duration::from_millis(140), ease: Ease::OutCubic };

/// Something arriving with a bit of life (a notification).
pub const ARRIVE: Look = Look { time: Duration::from_millis(260), ease: Ease::OutBack };

/// A panel or a drawer sliding in or out.
pub const SLIDE: Look = Look { time: Duration::from_millis(130), ease: Ease::OutCubic };

/// A layout changing (a split's sides moving, a panel resized by a command).
pub const LAYOUT: Look = Look { time: Duration::from_millis(220), ease: Ease::InOutCubic };

/// Something fading out of the way.
pub const FADE: Look = Look { time: Duration::from_millis(150), ease: Ease::OutQuad };
