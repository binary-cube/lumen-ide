//! Keep awake's settings (`[keep_awake]`): `on` (kept as chosen, at the next start too),
//! `when` (`always` while on — the default —, or `working`: only while work runs, the
//! user's choice); `length` (for how long once turned on: non-stop — the default —, minutes,
//! or between the hours `from` and `to`, then `daily`: again every day), and the moments it
//! makes, kept so that a restart keeps them (`starts`, `ends`: past its end, it reads as
//! off; every day, they're those of the hours' next time);
//! `screen` (the screen kept on too: it doesn't turn off nor lock; off by default);
//! what the screen does while kept awake and untouched — `dim` (after how many minutes,
//! 0: never), `level` (how dark, percent), `drift` (a mark drifting over it, so nothing
//! burns in).
//! Declared here, handed to the keeper by [`apply`] at startup and after every change
//! ([`config`]), shown on their own page under Interface ([`KeepAwakeSettings`]).

use std::sync::RwLock;

use i18n::t;
use std::time::Duration;

use power::{DayTime, Length, Mode, Phase, PowerError, ScreenCare, Span};
use settings_model::{Setting, SettingsService};
use workbench_model::{
    SettingsBlock, SettingsContribution, SettingsGroup, SettingsPage, SettingsRow, SettingsScope,
};

/// `[keep_awake] on`: the computer is kept awake.
pub const ON: Setting<bool> = Setting::new("keep_awake", "on", || false);
/// The `when` values, in the order offered: always while on, or only while work runs.
pub const WHENS: [Mode; 2] = [Mode::Always, Mode::WhileWorking];
/// `[keep_awake] when`: `always` or `working`.
pub const WHEN: Setting<String> = Setting::new("keep_awake", "when", || "always".to_owned())
    .valid(|w| Mode::parse(w).is_some_and(|m| m != Mode::Off));
/// [`LENGTH`]'s value for between two hours of the day ([`FROM`], [`TO`]).
pub const BETWEEN: i64 = -1;
/// The lengths offered, in the order offered: non-stop (0), minutes, between two hours.
pub const LENGTHS: [i64; 6] = [0, 30, 60, 120, 240, BETWEEN];
/// `[keep_awake] length`: for how long once turned on (minutes; 0: non-stop; [`BETWEEN`]).
pub const LENGTH: Setting<i64> =
    Setting::new("keep_awake", "length", || 0).valid(|m| LENGTHS.contains(m));
/// `[keep_awake] from`: the hour it starts, between two hours (`22:00`).
pub const FROM: Setting<String> = Setting::new("keep_awake", "from", || "22:00".to_owned())
    .valid(|t| DayTime::parse(t).is_some());
/// `[keep_awake] to`: the hour it ends, between two hours (`07:00`).
pub const TO: Setting<String> =
    Setting::new("keep_awake", "to", || "07:00".to_owned()).valid(|t| DayTime::parse(t).is_some());
/// `[keep_awake] daily`: between two hours, again every day (it never turns itself off).
pub const DAILY: Setting<bool> = Setting::new("keep_awake", "daily", || false);
/// `[keep_awake] starts`: when the time it was turned on for starts (UNIX seconds; 0: when
/// turned on).
pub const STARTS: Setting<i64> = Setting::new("keep_awake", "starts", || 0);
/// `[keep_awake] ends`: when it turns itself off (UNIX seconds; 0: never).
pub const ENDS: Setting<i64> = Setting::new("keep_awake", "ends", || 0);
/// The minutes offered before the screen dims (0: never).
pub const DIM_MINUTES: [i64; 5] = [0, 5, 10, 15, 30];
/// `[keep_awake] dim`: minutes without input before the screen dims.
pub const DIM: Setting<i64> =
    Setting::new("keep_awake", "dim", || 10).valid(|m| DIM_MINUTES.contains(m));
/// The darkness offered (percent).
pub const LEVELS: [i64; 3] = [50, 70, 85];
/// `[keep_awake] level`: how dark it gets (percent).
pub const LEVEL: Setting<i64> =
    Setting::new("keep_awake", "level", || 70).valid(|p| LEVELS.contains(p));
/// `[keep_awake] drift`: a mark drifts over the dimmed screen.
pub const DRIFT: Setting<bool> = Setting::new("keep_awake", "drift", || true);
/// `[keep_awake] screen`: the screen kept on too (it doesn't turn off nor lock).
pub const SCREEN: Setting<bool> = Setting::new("keep_awake", "screen", || false);

/// `[keep_awake] scene`: instead of dimming, a calm scene over the whole screen (when a
/// module offers one).
pub const SCENE: Setting<bool> = Setting::new("keep_awake", "scene", || false);

/// What the settings say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    /// Turned on, and its time not up.
    pub on: bool,
    /// For how long once turned on.
    pub length: Length,
    /// Between two hours, again every day.
    pub daily: bool,
    /// The time it was turned on for.
    pub span: Span,
    /// Its start and its end as local hours (worked out once, when the span is made).
    pub hours: Hours,
    /// While on: always, or only while work runs.
    pub when: Mode,
    /// The screen kept on too.
    pub screen: bool,
    /// A calm scene over the whole screen instead of dimming it.
    pub scene: bool,
    pub care: ScreenCare,
}

impl Config {
    pub const DEFAULT: Self = Self {
        on: false,
        length: Length::NonStop,
        daily: false,
        span: Span { starts: None, ends: None },
        hours: Hours { start: None, end: None },
        when: Mode::Always,
        screen: false,
        scene: false,
        care: ScreenCare { dim_after: Some(Duration::from_secs(600)), level: 0.7, drift: true },
    };

    pub fn read(settings: &SettingsService) -> Self {
        let minutes = settings.get(&DIM);
        let moment = |at: i64| (at > 0).then_some(at);
        let length = length(settings);
        let daily = settings.get(&DAILY) && matches!(length, Length::Between { .. });
        let saved =
            Span { starts: moment(settings.get(&STARTS)), ends: moment(settings.get(&ENDS)) };
        let now = crate::clock::now();
        // Every day: the hours' time now or next, whatever was saved.
        let span = if daily { crate::clock::span(length, now) } else { saved };
        Self {
            on: settings.get(&ON) && span.phase(now.unix) != Phase::Over,
            length,
            daily,
            span,
            hours: Hours::of(span),
            when: Mode::parse(&settings.get(&WHEN)).unwrap_or(Mode::Always),
            screen: settings.get(&SCREEN),
            scene: settings.get(&SCENE),
            care: ScreenCare {
                dim_after: (minutes > 0).then(|| Duration::from_secs(minutes as u64 * 60)),
                level: settings.get(&LEVEL) as f32 / 100.0,
                drift: settings.get(&DRIFT),
            },
        }
    }
}

/// A span's start and end as local hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hours {
    pub start: Option<DayTime>,
    pub end: Option<DayTime>,
}

impl Hours {
    /// `span`'s, read once from the system's time zone.
    pub fn of(span: Span) -> Self {
        Self {
            start: span.starts.and_then(crate::clock::hour_of),
            end: span.ends.and_then(crate::clock::hour_of),
        }
    }
}

impl Config {
    /// Its time not begun yet (between two hours, before the first).
    pub fn waiting(&self) -> bool {
        self.on && self.span.phase(crate::clock::unix_now()) == Phase::Waiting
    }

    /// When the computer is kept awake now: never while off.
    pub fn mode(&self) -> Mode {
        if self.on { self.when } else { Mode::Off }
    }

    /// What a hold keeps awake.
    pub fn keep(&self) -> power::Keep {
        power::Keep { screen: self.screen }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(not(test))]
// process-wide: the user's settings, the same for every project.
static CONFIG: RwLock<Config> = RwLock::new(Config::DEFAULT);

#[cfg(test)]
thread_local! {
    // Each test thread its own (they run side by side).
    static CONFIG: RwLock<Config> = const { RwLock::new(Config::DEFAULT) };
}

fn with_config<R>(f: impl FnOnce(&RwLock<Config>) -> R) -> R {
    #[cfg(not(test))]
    return f(&CONFIG);
    #[cfg(test)]
    CONFIG.with(f)
}

/// What the settings say now.
pub fn config() -> Config {
    with_config(|c| c.read().map_or_else(|_| Config::default(), |c| *c))
}

/// The settings' values handed to the keeper: the hold taken or let go as they say. `Err`:
/// the system wouldn't keep awake (nothing held).
pub fn apply(settings: &SettingsService) -> Result<(), PowerError> {
    let read = Config::read(settings);
    with_config(|c| {
        if let Ok(mut current) = c.write() {
            *current = read;
        }
    });
    crate::watcher::follow(read.mode())
}

/// For how long once turned on, as saved.
pub fn length(settings: &SettingsService) -> Length {
    match settings.get(&LENGTH) {
        0 => Length::NonStop,
        BETWEEN => {
            let hour = |setting: &Setting<String>| {
                DayTime::parse(&settings.get(setting))
                    .or_else(|| DayTime::parse(&setting.default_value()))
            };
            match (hour(&FROM), hour(&TO)) {
                (Some(from), Some(to)) => Length::Between { from, to },
                _ => Length::NonStop,
            }
        }
        minutes => Length::Minutes(u32::try_from(minutes).unwrap_or(0)),
    }
}

/// `on` saved (said in the log when it can't be), with the time it's turned on for: the
/// span its length makes from now, or none once off.
pub fn save_on(settings: &SettingsService, on: bool) {
    save(settings, &ON, on);
    let span = if on {
        crate::clock::span(length(settings), crate::clock::now())
    } else {
        Span::default()
    };
    save(settings, &STARTS, span.starts.unwrap_or(0));
    save(settings, &ENDS, span.ends.unwrap_or(0));
}

/// `length` saved (minutes, 0: non-stop, [`BETWEEN`]); while on, its time counted again
/// from now.
pub fn save_length(settings: &SettingsService, minutes: i64) {
    save(settings, &LENGTH, minutes);
    restart(settings);
}

/// While on, its time counted again from now (its length or its hours changed).
fn restart(settings: &SettingsService) {
    if Config::read(settings).on {
        save_on(settings, true);
    }
}

/// What became of a span whose time is up ([`time_up`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Turned off until turned on again.
    Off,
    /// Every day: the hours' next time is the span now.
    NextDay,
    /// Turned on anew meanwhile (another span): nothing changed.
    Moved,
}

/// The time `seen` is up: off until turned on again (what's saved reads as off already: its
/// end is past) — or, every day, the hours' next time.
pub fn time_up(seen: Span) -> Ended {
    with_config(|c| {
        let Ok(mut current) = c.write() else { return Ended::Moved };
        if current.span != seen || !current.on {
            return Ended::Moved;
        }
        if current.daily {
            // The hours' next time after this one's end (not after now: a look late by a
            // moment never finds the same hours again).
            let from = seen.ends.and_then(crate::clock::at).unwrap_or_else(crate::clock::now);
            current.span = crate::clock::span(current.length, from);
            current.hours = Hours::of(current.span);
            Ended::NextDay
        } else {
            current.on = false;
            Ended::Off
        }
    })
}

/// What the time it's turned on for says to the user, now: until when, or from when, and
/// whether only while work runs (`None`: non-stop, or off).
pub fn span_text(config: &Config) -> Option<String> {
    if !config.on {
        return None;
    }
    let end = config.hours.end?.to_string();
    let working = config.when == Mode::WhileWorking;
    match config.hours.start.filter(|_| config.waiting()) {
        Some(start) => {
            let key = if working { "keep_awake.working_waits" } else { "keep_awake.waits" };
            Some(i18n::tr!(key, start = start.to_string().as_str(), end = end.as_str()))
        }
        None => {
            let key = if working { "keep_awake.working_until" } else { "keep_awake.until" };
            Some(i18n::tr!(key, end = end.as_str()))
        }
    }
}

/// `screen` saved: the screen kept on too.
pub fn save_screen(settings: &SettingsService, screen: bool) {
    save(settings, &SCREEN, screen);
}

/// `scene` saved: a calm scene instead of dimming.
pub fn save_scene(settings: &SettingsService, scene: bool) {
    save(settings, &SCENE, scene);
}

/// `when` saved: only while work runs (`true`), or always while on.
pub fn save_while_working(settings: &SettingsService, working: bool) {
    let mode = if working { Mode::WhileWorking } else { Mode::Always };
    save(settings, &WHEN, mode.id().to_owned());
}

/// `value` saved (said in the log when it can't be).
fn save<T: settings_model::SettingType>(
    settings: &SettingsService,
    setting: &Setting<T>,
    value: T,
) {
    if !setting.accepts(&value) {
        return;
    }
    if let Err(e) = settings.set(setting, value) {
        tracing::warn!(error = %e, "can't save a Keep awake setting");
    }
}

/// The "Keep awake" page (Interface).
#[derive(Debug, Default)]
pub struct KeepAwakeSettings;

impl SettingsContribution for KeepAwakeSettings {
    fn id(&self) -> &'static str {
        "keep_awake"
    }

    fn page(&self) -> &'static str {
        "keep_awake"
    }

    fn page_info(&self) -> Option<SettingsPage> {
        Some(SettingsPage {
            id: "keep_awake",
            label: "keep_awake.settings_title",
            icon: crate::ICON,
            group: SettingsGroup::Interface,
            // Right before Focus mode's (75).
            order: 72,
        })
    }

    fn apply(&self, settings: &SettingsService) {
        if let Err(why) = apply(settings) {
            tracing::warn!(error = %why, "the computer can't be kept awake");
        }
    }

    fn block(&self, scope: SettingsScope<'_>) -> SettingsBlock {
        let s = scope.settings;
        let minutes = DIM_MINUTES
            .into_iter()
            .map(|m| {
                let label = if m == 0 {
                    t("keep_awake.dim_never")
                } else {
                    i18n::tr!("keep_awake.minutes", count = m)
                };
                (m, label)
            })
            .collect();
        let levels = LEVELS.into_iter().map(|p| (p, format!("{p} %"))).collect();
        let config = Config::read(s);
        let mut rows = vec![
            SettingsRow::Toggle {
                key: "on",
                label: t("keep_awake.on"),
                detail: t("keep_awake.on_detail"),
                on: config.on,
                default: Some(ON.default_value()),
            },
            SettingsRow::Choices {
                key: "length",
                label: t("keep_awake.length"),
                detail: t("keep_awake.length_detail"),
                choices: LENGTHS.into_iter().map(|m| (m, length_label(m))).collect(),
                current: s.get(&LENGTH),
                default: Some(LENGTH.default_value()),
            },
            SettingsRow::Segmented {
                key: "when",
                label: t("keep_awake.when"),
                detail: t("keep_awake.when_detail"),
                choices: vec![(0, t("keep_awake.when_always")), (1, t("keep_awake.when_working"))],
                current: i64::from(Mode::parse(&s.get(&WHEN)) == Some(Mode::WhileWorking)),
                default: Some(0),
            },
            SettingsRow::Toggle {
                key: "screen",
                label: t("keep_awake.screen"),
                detail: t("keep_awake.screen_detail"),
                on: s.get(&SCREEN),
                default: Some(SCREEN.default_value()),
            },
            SettingsRow::Segmented {
                key: "dim",
                label: t("keep_awake.dim"),
                detail: t("keep_awake.dim_detail"),
                choices: minutes,
                current: s.get(&DIM),
                default: Some(DIM.default_value()),
            },
            SettingsRow::Segmented {
                key: "level",
                label: t("keep_awake.level"),
                detail: t("keep_awake.level_detail"),
                choices: levels,
                current: s.get(&LEVEL),
                default: Some(LEVEL.default_value()),
            },
            SettingsRow::Toggle {
                key: "drift",
                label: t("keep_awake.drift"),
                detail: t("keep_awake.drift_detail"),
                on: s.get(&DRIFT),
                default: Some(DRIFT.default_value()),
            },
            SettingsRow::Notes(vec![t("keep_awake.notes_screen"), t("keep_awake.notes_shortcut")]),
        ];
        // Its hours, only when it's kept awake between them; until when, while on.
        let mut at = 2;
        if s.get(&LENGTH) == BETWEEN {
            for (key, setting) in [("from", &FROM), ("to", &TO)] {
                rows.insert(
                    at,
                    SettingsRow::Text {
                        key,
                        label: t(if key == "from" { "keep_awake.from" } else { "keep_awake.to" }),
                        detail: t(if key == "from" {
                            "keep_awake.from_detail"
                        } else {
                            "keep_awake.to_detail"
                        }),
                        value: s.get(setting),
                        placeholder: setting.default_value(),
                    },
                );
                at += 1;
            }
            rows.insert(
                at,
                SettingsRow::Toggle {
                    key: "daily",
                    label: t("keep_awake.daily"),
                    detail: t("keep_awake.daily_detail"),
                    on: s.get(&DAILY),
                    default: Some(DAILY.default_value()),
                },
            );
            at += 1;
        }
        if let Some(text) = span_text(&config) {
            rows.insert(at, SettingsRow::Status { text, button: None });
        }
        // Only while someone has a scene to show.
        if workbench_model::presence::request::<contracts::scenes::ShowCalmScene>() {
            let at = rows.len() - 1;
            rows.insert(
                at,
                SettingsRow::Toggle {
                    key: "scene",
                    label: t("keep_awake.scene"),
                    detail: t("keep_awake.scene_detail"),
                    on: s.get(&SCENE),
                    default: Some(SCENE.default_value()),
                },
            );
        }
        SettingsBlock {
            title: t("keep_awake.settings_title"),
            detail: t("keep_awake.settings_detail"),
            rows,
        }
    }

    fn choose(&self, scope: SettingsScope<'_>, key: &'static str, value: i64) {
        let s = scope.settings;
        match key {
            "when" => {
                let mode = if value == 1 { Mode::WhileWorking } else { Mode::Always };
                save(s, &WHEN, mode.id().to_owned());
            }
            "length" => save_length(s, value),
            "dim" => save(s, &DIM, value),
            "level" => save(s, &LEVEL, value),
            "drift" => save(s, &DRIFT, value != 0),
            "screen" => save(s, &SCREEN, value != 0),
            "scene" => save(s, &SCENE, value != 0),
            "daily" => {
                save(s, &DAILY, value != 0);
                restart(s);
            }
            _ => {}
        }
        if matches!(
            key,
            "when" | "length" | "daily" | "dim" | "level" | "drift" | "screen" | "scene"
        ) {
            let _ = apply(s);
            return;
        }
        if key == "on" {
            save_on(scope.settings, value != 0);
            // The system refusing: the switch goes back off (it shows what is).
            if let Err(why) = apply(scope.settings) {
                tracing::warn!(error = %why, "the computer can't be kept awake");
                save_on(scope.settings, false);
                let _ = apply(scope.settings);
            }
        }
    }

    fn set_text(&self, scope: SettingsScope<'_>, key: &'static str, value: &str) {
        let s = scope.settings;
        let setting = match key {
            "from" => &FROM,
            "to" => &TO,
            _ => return,
        };
        // Written as `7:30`: saved as `07:30`; not an hour: the field goes back.
        let Some(hour) = DayTime::parse(value) else { return };
        save(s, setting, hour.to_string());
        restart(s);
        let _ = apply(s);
    }
}

/// A length's label, as offered (`30 minutes`, `2 hours`, `Non-stop`).
pub fn length_label(minutes: i64) -> String {
    match minutes {
        0 => t("keep_awake.length_non_stop"),
        BETWEEN => t("keep_awake.length_between"),
        m if m % 60 == 0 => i18n::tr!("keep_awake.hours", count = m / 60),
        m => i18n::tr!("keep_awake.minutes", count = m),
    }
}

#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
