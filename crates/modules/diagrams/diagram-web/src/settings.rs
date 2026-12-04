//! The diagrams' own settings (Tools › Diagrams): whether a draw.io tab left alone falls asleep
//! (off by default: nothing is stopped unasked) and after how long. Told to the sleeping
//! (`ui_components::sleep::configure`) at startup and at each change.

use settings_model::{Setting, SettingsService};
use ui_components::sleep::{DEFAULT_SLEEP_AFTER, SLEEP_AFTERS, SleepSettings, SleepSettingsTexts};
use workbench_model::{SettingsGroup, SettingsPage};

/// Tools › Diagrams: the diagrams' page of the settings.
const PAGE: SettingsPage = SettingsPage {
    id: "diagrams",
    label: "settings.diagrams_section",
    icon: "file-pen",
    group: SettingsGroup::Tools,
    order: 30,
};

/// A draw.io tab left alone falls asleep: its page let go, its picture kept, brought back as
/// it was once woken.
pub const SLEEP_IDLE: Setting<bool> = Setting::new("diagram_web", "sleep_idle", || false);
/// After how many minutes untouched and quiet.
pub const SLEEP_AFTER: Setting<i64> =
    Setting::new("diagram_web", "sleep_after", || DEFAULT_SLEEP_AFTER)
        .valid(|n| SLEEP_AFTERS.contains(n));

/// The "Sleeping diagrams" block: the shared sleeping settings, in the diagrams' words.
pub(crate) static SLEEP: SleepSettings = SleepSettings {
    id: "diagram-web-sleep",
    page: PAGE,
    kind: &crate::view::DIAGRAMS,
    idle: SLEEP_IDLE,
    after: SLEEP_AFTER,
    texts: &SleepSettingsTexts {
        title: "settings.diagrams_sleep",
        detail: "settings.diagrams_sleep_detail",
        idle: "settings.diagrams_sleep_idle",
        idle_detail: "settings.diagrams_sleep_idle_detail",
        after: "settings.diagrams_sleep_after",
        after_detail: "settings.diagrams_sleep_after_detail",
        minutes: "settings.diagrams_sleep_minutes",
        hours: "settings.diagrams_sleep_hours",
    },
};

/// Its idle time as the settings say now (`None`: its sleeping is off).
pub fn idle(settings: &SettingsService) -> Option<std::time::Duration> {
    SLEEP.idle_time(settings)
}

/// Its sleeping turned on (the hint's "Turn on") and told at once.
pub fn enable_sleep(settings: &SettingsService) {
    SLEEP.enable(settings);
}

#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
