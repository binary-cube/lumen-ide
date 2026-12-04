//! The module's settings (Tools › Page Preview): whether a page preview left alone falls
//! asleep and after how long, as the shared sleeping settings block shows them.

use settings_model::Setting;
use ui_components::sleep::{DEFAULT_SLEEP_AFTER, SLEEP_AFTERS, SleepSettings, SleepSettingsTexts};
use workbench_model::{SettingsGroup, SettingsPage};

/// Tools › Page Preview: the module's page of the settings.
const PAGE: SettingsPage = SettingsPage {
    id: "html_preview",
    label: "settings.html_preview_section",
    icon: "eye",
    group: SettingsGroup::Tools,
    order: 31,
};

/// A page preview left alone falls asleep (off unless chosen).
pub const SLEEP_IDLE: Setting<bool> = Setting::new("html_preview", "sleep_idle", || false);
/// After how many minutes untouched.
pub const SLEEP_AFTER: Setting<i64> =
    Setting::new("html_preview", "sleep_after", || DEFAULT_SLEEP_AFTER)
        .valid(|n| SLEEP_AFTERS.contains(n));

/// The "Sleeping Pages" block: the shared sleeping settings, in the pages' words.
pub static SLEEP: SleepSettings = SleepSettings {
    id: "html-preview-sleep",
    page: PAGE,
    kind: &crate::sleeping::PAGES,
    idle: SLEEP_IDLE,
    after: SLEEP_AFTER,
    texts: &SleepSettingsTexts {
        title: "settings.html_preview_sleep",
        detail: "settings.html_preview_sleep_detail",
        idle: "settings.html_preview_sleep_idle",
        idle_detail: "settings.html_preview_sleep_idle_detail",
        after: "settings.html_preview_sleep_after",
        after_detail: "settings.html_preview_sleep_after_detail",
        minutes: "settings.html_preview_sleep_minutes",
        hours: "settings.html_preview_sleep_hours",
    },
};
