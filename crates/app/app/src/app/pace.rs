//! Frames paced to the display where presenting doesn't wait for it (DX12 through the
//! system's compositor: [`render_api::Renderer::paced_by_app`]). A frame is
//! handed over at once there, the compositor showing the newest at its refresh, so nothing
//! else would hold a drag's frames (a mouse tells its moves up to a thousand times a second)
//! or an animation's: a frame asked sooner than a display's refresh after the last one shown
//! waits until then, and is drawn with what came meanwhile. The first after a pause is drawn
//! at once: input shows without waiting.

use std::time::{Duration, Instant};

/// How often the display's refresh is asked again (the window may move to another display).
pub(super) const READ_EVERY: Duration = Duration::from_secs(1);

/// The refresh taken when the display doesn't say (a display's frame at 120 Hz).
pub(super) const UNKNOWN_REFRESH: Duration = super::ANIMATION_FLOOR;

/// The quickest and slowest refreshes believed (240+ Hz displays, 30 Hz ones): a value
/// past them is a wrong report, never a reason to hold frames back longer.
pub(super) const REFRESHES: (Duration, Duration) =
    (Duration::from_micros(2_000), Duration::from_micros(33_334));

/// How much sooner than a whole refresh the next frame may come: a timer waking a little
/// late must not miss a refresh (a frame shown twice reads as a stutter); a frame too many
/// is only replaced by the next before it's shown.
pub(super) const SLACK: Duration = Duration::from_micros(1_000);

/// The last frame shown and the display's refresh.
#[derive(Debug, Default)]
pub(super) struct FramePace {
    /// When the last frame shown began.
    shown: Option<Instant>,
    /// The display's refresh, and when it was read.
    refresh: Option<(Duration, Instant)>,
}

impl FramePace {
    /// A frame asked for at `now`: `Some(at)` when it comes sooner than a refresh after the
    /// last one shown (it waits until `at`); `read` tells the display's refresh, asked at
    /// most once every [`READ_EVERY`].
    pub(super) fn hold(
        &mut self,
        now: Instant,
        read: impl FnOnce() -> Option<Duration>,
    ) -> Option<Instant> {
        let shown = self.shown?;
        let at = shown + self.refresh(now, read).saturating_sub(SLACK);
        (now < at).then_some(at)
    }

    /// A frame that began at `at` reached the screen.
    pub(super) fn shown(&mut self, at: Instant) {
        self.shown = Some(at);
    }

    fn refresh(&mut self, now: Instant, read: impl FnOnce() -> Option<Duration>) -> Duration {
        match self.refresh {
            Some((refresh, read_at)) if now < read_at + READ_EVERY => refresh,
            _ => {
                let (fastest, slowest) = REFRESHES;
                let refresh = read().unwrap_or(UNKNOWN_REFRESH).clamp(fastest, slowest);
                self.refresh = Some((refresh, now));
                refresh
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/pace.rs"]
mod tests;
