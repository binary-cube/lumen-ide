//! What its commands do: turned on or off (for how long), only while work runs, the screen
//! kept on too, a scene instead of dimming, its settings, the screen dimmed now.

use contracts::scenes::ShowCalmScene;
use power::Mode;
use workbench_model::{CommandHandler, Notification, WorkbenchHost};

use crate::{EXTENSION, keeper, settings};

/// [`crate::TOGGLE`]: on, or off — saved (it stays as chosen at the next start), the hold
/// taken or let go at once. The system refusing: said, and it stays off.
pub(crate) struct Toggle;

impl CommandHandler for Toggle {
    fn switched(&self, _host: &dyn WorkbenchHost) -> Option<bool> {
        Some(settings::config().on)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        turn_on(host, user, !settings::config().on);
        true
    }
}

/// On (for its length, counted from now) or off — saved, the hold taken or let go at once; on
/// for a while, until when said. The system refusing: said, and it stays off.
fn turn_on(host: &mut dyn WorkbenchHost, user: &settings_model::SettingsService, on: bool) {
    settings::save_on(user, on);
    if let Err(why) = settings::apply(user) {
        settings::save_on(user, false);
        let _ = settings::apply(user);
        let text = i18n::tr!("keep_awake.failed", why = why.to_string().as_str());
        host.notify(Notification::warning(text));
        return;
    }
    if let Some(span) = settings::span_text(&settings::config()) {
        host.notify(Notification::info(span));
    }
}

/// [`crate::LENGTHS`]: on for that length (minutes; 0: non-stop; [`settings::BETWEEN`]), counted
/// from now — the length saved, the next click on the button turns it on for as long.
pub(crate) struct For(pub(crate) i64);

impl For {
    /// Its length is the one chosen (on or not).
    pub(crate) fn chosen(&self) -> bool {
        length_value(settings::config().length) == self.0
    }
}

impl CommandHandler for For {
    /// The length chosen, on or not: its ✓ in the menu's "Keep Awake For ›" says what
    /// turning it on does.
    fn switched(&self, _host: &dyn WorkbenchHost) -> Option<bool> {
        Some(self.chosen())
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        settings::save_length(user, self.0);
        turn_on(host, user, true);
        true
    }
}

/// A length as its [`settings::LENGTH`] value.
fn length_value(length: power::Length) -> i64 {
    match length {
        power::Length::NonStop => 0,
        power::Length::Minutes(m) => i64::from(m),
        power::Length::Between { .. } => settings::BETWEEN,
    }
}

/// [`crate::WHILE_WORKING`]: only while work runs, or always while on — saved, followed at once.
pub(crate) struct WhileWorking;

impl CommandHandler for WhileWorking {
    fn switched(&self, _host: &dyn WorkbenchHost) -> Option<bool> {
        Some(settings::config().when == Mode::WhileWorking)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        let working = settings::config().when != Mode::WhileWorking;
        settings::save_while_working(user, working);
        if let Err(why) = settings::apply(user) {
            let text = i18n::tr!("keep_awake.failed", why = why.to_string().as_str());
            host.notify(Notification::warning(text));
        }
        let key = if working { "keep_awake.now_working" } else { "keep_awake.now_always" };
        host.notify(Notification::info(i18n::t(key)));
        true
    }
}

/// [`crate::SCREEN`]: the screen kept on too, or no longer — saved, held again at once if held.
pub(crate) struct KeepScreen;

impl CommandHandler for KeepScreen {
    fn switched(&self, _host: &dyn WorkbenchHost) -> Option<bool> {
        Some(settings::config().screen)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        let screen = !settings::config().screen;
        settings::save_screen(user, screen);
        if let Err(why) = settings::apply(user) {
            let text = i18n::tr!("keep_awake.failed", why = why.to_string().as_str());
            host.notify(Notification::warning(text));
        }
        let key = if screen { "keep_awake.now_screen" } else { "keep_awake.now_no_screen" };
        host.notify(Notification::info(i18n::t(key)));
        true
    }
}

/// [`crate::SCENE`]: a calm scene instead of dimming, or no longer. Offered only while some module
/// answers [`ShowCalmScene`] (which one, it doesn't know).
pub(crate) struct ShowScene;

impl CommandHandler for ShowScene {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        workbench_model::presence::request::<ShowCalmScene>()
    }

    fn switched(&self, _host: &dyn WorkbenchHost) -> Option<bool> {
        Some(settings::config().scene)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        settings::save_scene(user, !settings::config().scene);
        settings::apply(user).is_ok()
    }
}

/// [`crate::SETTINGS`]: the settings, at its page.
pub(crate) struct OpenSettings;

impl CommandHandler for OpenSettings {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        host.open_settings_page("keep_awake")
    }
}

/// [`crate::DIM_NOW`]: the dimmed screen over every window, as a modal (nothing behind it
/// gets anything; any input, in any window, closes it everywhere) — or, if the user chose so
/// and a module answers, a calm scene asked for instead. Only while kept awake: otherwise
/// the system's own screen saver is the one to do it.
pub(crate) struct DimNow;

impl CommandHandler for DimNow {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        keeper::keeper().is_held()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        if !keeper::keeper().is_held() {
            return false;
        }
        // Nobody answers, or it didn't open: the screen dims as usual.
        if settings::config().scene && host.ask(ShowCalmScene) == Some(true) {
            return true;
        }
        host.open_overlay_everywhere(EXTENSION, &())
    }
}
