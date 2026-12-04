//! A kind of view's sleeping as a settings block ([`SleepSettings`], the same for every kind
//! that can sleep: a diagram's page, a page's preview): whether a tab of it left alone falls
//! asleep (off unless chosen: nothing is stopped unasked) and after how long, shown on its
//! module's page, told to the sleeping ([`super::configure`]) at start and at each change.

use std::time::Duration;

use settings_model::{Setting, SettingsService};
use workbench_model::{
    SettingsBlock, SettingsContribution, SettingsPage, SettingsRow, SettingsScope,
};

use super::SleepKind;

/// The idle times offered (minutes).
pub const SLEEP_AFTERS: [i64; 5] = [15, 30, 60, 120, 240];

/// The idle time a kind starts at (minutes): an hour.
pub const DEFAULT_SLEEP_AFTER: i64 = 60;

/// The block's words (text keys of its module's).
#[derive(Debug)]
pub struct SleepSettingsTexts {
    pub title: &'static str,
    pub detail: &'static str,
    pub idle: &'static str,
    pub idle_detail: &'static str,
    pub after: &'static str,
    pub after_detail: &'static str,
    /// An idle time in minutes (`{n}`) and in hours (`{n}`).
    pub minutes: &'static str,
    pub hours: &'static str,
}

/// A kind of view's sleeping settings (see the module's doc).
#[derive(Debug)]
pub struct SleepSettings {
    /// The block's id (ours, static).
    pub id: &'static str,
    /// The page it's on (its module's).
    pub page: SettingsPage,
    pub kind: &'static SleepKind,
    /// A tab left alone falls asleep.
    pub idle: Setting<bool>,
    /// After how many minutes (one of [`SLEEP_AFTERS`]).
    pub after: Setting<i64>,
    pub texts: &'static SleepSettingsTexts,
}

impl SleepSettings {
    /// Its idle time as the settings say now (`None`: its sleeping is off).
    pub fn idle_time(&self, settings: &SettingsService) -> Option<Duration> {
        let minutes = settings.get(&self.after).max(SLEEP_AFTERS[0]);
        settings.get(&self.idle).then(|| Duration::from_secs(minutes.unsigned_abs() * 60))
    }

    /// Its sleeping turned on (a hint's "Turn on") and told at once.
    pub fn enable(&self, settings: &SettingsService) {
        save(settings, &self.idle, true);
        self.told(settings);
    }

    /// The sleeping told what the settings say now.
    fn told(&self, settings: &SettingsService) {
        super::configure(self.kind, self.idle_time(settings));
    }

    /// An idle time offered, as shown: `15 min`, `1 h`.
    fn label(&self, minutes: i64) -> String {
        if minutes % 60 == 0 {
            i18n::tr!(self.texts.hours, n = minutes / 60)
        } else {
            i18n::tr!(self.texts.minutes, n = minutes)
        }
    }
}

fn save<T: settings_model::SettingType>(
    settings: &SettingsService,
    setting: &Setting<T>,
    value: T,
) {
    if let Err(e) = settings.set(setting, value) {
        tracing::warn!(error = %e, "a sleeping setting wasn't saved");
    }
}

/// Contributed as a `&'static` (its module keeps it in a `static`: what reads its idle time
/// reads the same one).
impl SettingsContribution for &'static SleepSettings {
    fn id(&self) -> &'static str {
        self.id
    }

    fn page(&self) -> &'static str {
        self.page.id
    }

    fn page_info(&self) -> Option<SettingsPage> {
        Some(self.page)
    }

    fn apply(&self, settings: &SettingsService) {
        self.told(settings);
    }

    fn block(&self, scope: SettingsScope<'_>) -> SettingsBlock {
        let settings = scope.settings;
        let on = settings.get(&self.idle);
        let mut rows = vec![SettingsRow::Toggle {
            key: "sleep_idle",
            detail: i18n::t(self.texts.idle_detail),
            default: Some(self.idle.default_value()),
            label: i18n::t(self.texts.idle),
            on,
        }];
        if on {
            rows.push(SettingsRow::Dropdown {
                key: "sleep_after",
                label: i18n::t(self.texts.after),
                detail: i18n::t(self.texts.after_detail),
                icon: None,
                choices: SLEEP_AFTERS.iter().map(|&m| (m, self.label(m))).collect(),
                current: settings.get(&self.after),
                default: Some(self.after.default_value()),
            });
        }
        SettingsBlock { title: i18n::t(self.texts.title), detail: i18n::t(self.texts.detail), rows }
    }

    fn choose(&self, scope: SettingsScope<'_>, key: &'static str, value: i64) {
        let settings = scope.settings;
        // Told to the sleeping by `apply`, as every change is.
        match key {
            "sleep_idle" => save(settings, &self.idle, value != 0),
            "sleep_after" if SLEEP_AFTERS.contains(&value) => save(settings, &self.after, value),
            _ => {}
        }
    }
}
