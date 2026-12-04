//! A view's action prepared in the background (what reads a file or git never runs on the UI
//! thread): the view starts it, polls it, and gives the action to the app when it's ready. A new
//! start replaces the one waited for: the last click wins. A [`kernel::Pending`] of an action.

use kernel::Wake;
use kernel::work::Pending;

use crate::ViewerAction;

/// One action being prepared.
#[derive(Default)]
pub struct Deferred {
    waiting: Pending<Option<ViewerAction>>,
}

impl std::fmt::Debug for Deferred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deferred").field("busy", &self.is_busy()).finish_non_exhaustive()
    }
}

impl Deferred {
    /// How the app is woken when it's ready (the view's paint has it).
    pub fn set_waker(&mut self, waker: &Option<Wake>) {
        self.waiting.set_waker(waker);
    }

    /// `job` run on the worker pool named `thread`.
    pub fn start(
        &mut self,
        thread: &'static str,
        job: impl FnOnce() -> Option<ViewerAction> + Send + 'static,
    ) {
        self.waiting.start(thread, job);
    }

    pub fn is_busy(&self) -> bool {
        self.waiting.is_busy()
    }

    /// The action, once ready (nothing if the job ended without one: it panicked).
    pub fn poll(&mut self) -> Option<ViewerAction> {
        self.waiting.take().flatten()
    }
}

#[cfg(test)]
#[path = "../tests/unit/deferred.rs"]
mod tests;
