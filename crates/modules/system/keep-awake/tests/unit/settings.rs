use super::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use settings_model::{Section, SettingsStore};

#[derive(Debug, Default)]
struct Memory {
    sections: Mutex<HashMap<String, Section>>,
}

impl SettingsStore for Memory {
    fn section(&self, name: &str) -> Option<Section> {
        self.sections.lock().unwrap().get(name).cloned()
    }
    fn update(&self, name: &str, change: &mut dyn FnMut(&mut Section)) -> std::io::Result<()> {
        change(self.sections.lock().unwrap().entry(name.to_owned()).or_default());
        Ok(())
    }
}

fn scope(settings: &SettingsService) -> SettingsScope<'_> {
    SettingsScope { settings, project: None, project_data: None, language: None, wake: None }
}

/// The page's switch saves the choice and the hold follows it; off by default.
#[test]
fn the_switch_keeps_awake_and_lets_go() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    let block = KeepAwakeSettings.block(scope(&settings));
    assert!(matches!(block.rows[0], SettingsRow::Toggle { key: "on", on: false, .. }));
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    assert!(settings.get(&ON) && config().on && crate::keeper::keeper().is_held());
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
    assert!(!settings.get(&ON) && !config().on && !crate::keeper::keeper().is_held());
}

/// The screen's choices are saved and read as its care: minutes (0: never), darkness,
/// the drifting mark.
#[test]
fn the_screens_choices_become_its_care() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    let _ = apply(&settings);
    assert_eq!(config().care, Config::DEFAULT.care);
    KeepAwakeSettings.choose(scope(&settings), "dim", 0);
    KeepAwakeSettings.choose(scope(&settings), "level", 85);
    KeepAwakeSettings.choose(scope(&settings), "drift", 0);
    let care = config().care;
    assert_eq!(care.dim_after, None, "never");
    assert!((care.level - 0.85).abs() < 1e-6 && !care.drift);
    KeepAwakeSettings.choose(scope(&settings), "dim", 15);
    assert_eq!(config().care.dim_after, Some(Duration::from_secs(15 * 60)));
    // A value not offered is refused.
    KeepAwakeSettings.choose(scope(&settings), "level", 3);
    assert!((config().care.level - 0.85).abs() < 1e-6);
}

/// Only while work runs is the user's choice: switched on the page, the button stays lit
/// (it's on) while nothing is held until work runs.
#[test]
fn while_working_is_chosen_and_nothing_is_held_until_work_runs() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    assert_eq!(Config::read(&settings).when, Mode::Always, "always while on, by default");
    KeepAwakeSettings.choose(scope(&settings), "when", 1);
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    assert_eq!(config().mode(), Mode::WhileWorking);
    assert!(config().on && !crate::keeper::keeper().is_held(), "nothing runs");
    crate::watcher::step(Mode::WhileWorking, true);
    assert!(crate::keeper::keeper().is_held());
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
    assert!(!crate::keeper::keeper().is_held() && config().mode() == Mode::Off);
}

/// Turned on for a while: until when is saved and said; at its end a look turns it off and
/// lets go of the hold, and what's saved reads as off (at the next start too); turned on
/// again, its time is counted from then.
#[test]
fn a_length_ends_by_itself() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    KeepAwakeSettings.choose(scope(&settings), "length", 30);
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    let now = crate::clock::now().unix;
    let ends = config().span.ends.expect("it ends by itself");
    assert!((ends - now - 30 * 60).abs() <= 2, "half an hour from now");
    assert!(crate::keeper::keeper().is_held() && span_text(&config()).is_some());
    crate::watcher::step_at(ends - 1, Mode::Always, false);
    assert!(crate::keeper::keeper().is_held(), "not yet");
    crate::watcher::step_at(ends, Mode::Always, false);
    assert!(!config().on && !crate::keeper::keeper().is_held(), "its time is up");
    save(&settings, &ENDS, now - 1);
    assert!(settings.get(&ON) && !Config::read(&settings).on, "read as off");
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    assert!(config().on && config().span.ends.is_some_and(|e| e > now));
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
    assert_eq!(config().span, Span::default(), "off: no time kept");
}

/// The menu's ✓ is on the length chosen, on or not: what turning it on does.
#[test]
fn the_length_chosen_is_checked_on_or_not() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    let checked = || crate::LENGTHS.map(|(_, minutes, ..)| crate::handlers::For(minutes).chosen());
    assert_eq!(checked(), [true, false, false, false, false, false], "non-stop by default");
    KeepAwakeSettings.choose(scope(&settings), "length", 60);
    assert_eq!(checked(), [false, false, true, false, false, false], "off: still the one chosen");
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    assert_eq!(checked(), [false, false, true, false, false, false]);
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
}

/// Between two hours: their fields show, an hour written is saved as read (`7:30` →
/// `07:30`), one that isn't is refused; non-stop never ends.
#[test]
fn between_hours_shows_its_fields_and_saves_hours() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    let texts = |settings: &SettingsService| {
        let block = KeepAwakeSettings.block(scope(settings));
        block.rows.iter().filter(|r| matches!(r, SettingsRow::Text { .. })).count()
    };
    assert_eq!(texts(&settings), 0, "non-stop by default: no hours");
    KeepAwakeSettings.choose(scope(&settings), "length", BETWEEN);
    assert_eq!(texts(&settings), 2);
    KeepAwakeSettings.set_text(scope(&settings), "from", "7:30");
    assert_eq!(settings.get(&FROM), "07:30");
    KeepAwakeSettings.set_text(scope(&settings), "to", "25:00");
    assert_eq!(settings.get(&TO), TO.default_value(), "not an hour: refused");
    let from = DayTime::parse("07:30").unwrap();
    let to = DayTime::parse(&TO.default_value()).unwrap();
    assert_eq!(length(&settings), Length::Between { from, to });
    KeepAwakeSettings.choose(scope(&settings), "length", 0);
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    assert!(!config().span.is_timed(), "non-stop");
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
}

/// A look that finds the time up after the user turned it on anew (another span) changes
/// nothing: the new one stays on.
#[test]
fn a_time_up_never_undoes_a_new_start() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    KeepAwakeSettings.choose(scope(&settings), "length", 30);
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    let old = config().span;
    let older = Span { starts: None, ends: old.ends.map(|e| e - 60) };
    assert_eq!(time_up(older), Ended::Moved);
    assert!(config().on && config().span == old, "the current one stays");
    assert_eq!(time_up(old), Ended::Off);
    assert!(!config().on);
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
}

/// Every day, between two hours: never off by itself — at their end the hours' next time
/// becomes the span (nothing held till then): 22:00 to 07:00, so it waits 15 hours.
#[test]
fn every_day_moves_to_the_hours_next_time() {
    let settings = SettingsService::new(Arc::new(Memory::default()));
    KeepAwakeSettings.choose(scope(&settings), "length", BETWEEN);
    KeepAwakeSettings.choose(scope(&settings), "daily", 1);
    KeepAwakeSettings.choose(scope(&settings), "on", 1);
    let first = config().span;
    assert!(config().daily && first.ends.is_some());
    crate::watcher::step_at(first.ends.unwrap(), Mode::Always, false);
    let next = config().span;
    assert!(config().on, "every day: still on");
    assert!(next.starts.is_some(), "it waits for the hours' next time");
    assert!(!crate::keeper::keeper().is_held() && config().waiting());
    assert_eq!(next.starts.map(|s| s - first.ends.unwrap()), Some(24 * 3600 - 9 * 3600));
    assert!(span_text(&config()).is_some_and(|t| !t.is_empty()));
    // The status bar says it waits (nothing held), and a click turns it off.
    use workbench_model::StatusIndicator;
    let shown = crate::Awake.indicator().expect("said while it waits");
    assert_eq!(shown.command, Some(crate::TOGGLE));
    assert!(shown.label.contains("22:00"), "{}", shown.label);
    KeepAwakeSettings.choose(scope(&settings), "on", 0);
    assert!(crate::Awake.indicator().is_none());
}
