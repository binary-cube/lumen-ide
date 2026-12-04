//! A page's preview asleep: its kind for the shared sleeping (`ui_components::sleep`), its
//! words, its settings block (the shared one, on the module's page), how quiet it's been,
//! and what keeps it awake. What falls asleep and wakes is the shared `PageSleep`'s; the view
//! makes its page again when woken.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use ui_components::sleep::{Quiet, SleepKind, SleepTexts, Veto};

/// Page previews, as a kind of view that can sleep.
pub static PAGES: SleepKind =
    SleepKind { id: "page-preview", viewer: crate::PROVIDER, hint: None, texts: &TEXTS };

static TEXTS: SleepTexts = SleepTexts {
    asleep_title: "html_preview.asleep_title",
    resuming: "html_preview.resuming",
    by_hand: "html_preview.asleep_by_hand",
    idle: "html_preview.asleep_idle",
    freed: "html_preview.asleep_freed",
    wake_up: "html_preview.wake_up",
    how: "html_preview.asleep_how",
    sleep_now: "html_preview.sleep_now",
    going_to_sleep: "html_preview.going_to_sleep",
    waking_up: "html_preview.waking_up",
    cant: "html_preview.cant_sleep",
    cant_sleeping: "html_preview.cant_sleep_sleeping",
    cant_waking: "html_preview.cant_sleep_waking",
};

/// No page to put to sleep (it couldn't be shown, or isn't drawn yet).
pub(crate) const NO_PAGE: Veto = Veto {
    id: "no page",
    menu: "html_preview.sleep_now",
    refusal: "html_preview.cant_sleep",
    by_hand: true,
    never: true,
};

/// When the page was last made or acted on: how long it's been quiet.
#[derive(Debug)]
pub(crate) struct LastChange(Mutex<Instant>);

impl Default for LastChange {
    fn default() -> Self {
        Self(Mutex::new(kernel::time::now()))
    }
}

impl LastChange {
    /// It changed now.
    pub(crate) fn now(&self) {
        *kernel::sync::Locked::locked(&self.0) = kernel::time::now();
    }
}

impl Quiet for LastChange {
    fn quiet_for(&self) -> Option<Duration> {
        Some(kernel::time::since(*kernel::sync::Locked::locked(&self.0)))
    }
}
