//! Keep awake as a module: a button on the right strip, just above Focus mode's, that keeps
//! the computer from going to sleep while it's on (lit then; also the `keep_awake.toggle`
//! command, its shortcut chosen in the keymap) — an AI working in a terminal, transfers, a
//! long indexing go on while nobody touches anything. Only the system's sleep is held off:
//! the screen may still turn off or lock. While it's kept awake and untouched for a while,
//! the window dims gently and a small mark drifts over it ([`screen`]: nothing stays hours
//! in one place); any input brings it back. Turned on, it's kept awake non-stop, for a while
//! (30 minutes to 4 hours) or between two hours of the day (once, or every day), as chosen —
//! then it turns itself off and the computer sleeps as its own settings say. Its parts:
//! [`keeper`] (the system's hold, one for the whole app), [`clock`] (the wall clock the time
//! is counted by), [`settings`] (`[keep_awake]`, its page), [`button`] (its button and its
//! menu), [`screen`] (the dimmed screen), [`watcher`] (while work runs, if the user chose so,
//! and while its time ends by itself). Off by default: nothing is held until the user turns
//! it on; while it holds, or waits for its hours, the status bar says so (a click turns it
//! off).

use power::Mode;

mod views;
pub use views::{button, screen};
pub mod clock;
mod handlers;
pub mod keeper;
pub mod settings;
pub mod tasks;
pub mod watcher;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use command_model::{CommandId, CommandSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use ui_components::{ToolWindowProvider, Viewer, ViewerKind, ViewerProvider};
use workbench_model::{
    CommandContribution, IdleAction, Indicator, MenuChoices, MenuContribution, MenuPlace, MenuRow,
    ModuleThreads, StatusIndicator, SystemIndicator, SystemSign,
};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("tools.keep_awake"),
    name: "Keep awake",
    description: "The computer doesn't go to sleep while it's on (work running in a terminal, transfers)",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "sun", ..extensions::ModuleInfo::BUILT_IN },
};

/// Turns it on or off.
pub const TOGGLE: CommandId = CommandId("keep_awake.toggle");
/// Dims the screen now (while kept awake): what a while without input does.
pub const DIM_NOW: CommandId = CommandId("keep_awake.dim");
/// Only while work runs, or always while on (switches between the two).
pub const WHILE_WORKING: CommandId = CommandId("keep_awake.while_working");
/// Its page in the settings.
pub const SETTINGS: CommandId = CommandId("keep_awake.settings");
/// The screen kept on too, or no longer.
pub const SCREEN: CommandId = CommandId("keep_awake.screen");
/// A calm scene over the whole screen instead of dimming it, or no longer.
pub const SCENE: CommandId = CommandId("keep_awake.scene");
/// Turned on for a length (non-stop, minutes, between the set hours): the commands, each with
/// its value of [`settings::LENGTH`], its name and its row's label key in the menu's
/// "Keep Awake For ›", in the order that shows them.
pub const LENGTHS: [(CommandId, i64, &str, &str); 6] = [
    (CommandId("keep_awake.non_stop"), 0, "Keep Awake Non-Stop", "keep_awake.for_non_stop"),
    (CommandId("keep_awake.for_30m"), 30, "Keep Awake for 30 Minutes", "keep_awake.for_30m"),
    (CommandId("keep_awake.for_1h"), 60, "Keep Awake for 1 Hour", "keep_awake.for_1h"),
    (CommandId("keep_awake.for_2h"), 120, "Keep Awake for 2 Hours", "keep_awake.for_2h"),
    (CommandId("keep_awake.for_4h"), 240, "Keep Awake for 4 Hours", "keep_awake.for_4h"),
    (
        CommandId("keep_awake.between"),
        settings::BETWEEN,
        "Keep Awake Between the Set Hours",
        "keep_awake.for_between",
    ),
];
/// The lengths as the button's menu shows them: one choice, its ✓ on the one chosen.
static LENGTH_CHOICES: MenuChoices = MenuChoices {
    label_key: "keep_awake.for",
    icon: "clock",
    places: &[MenuPlace::ToolStrip],
    rows: &[
        (LENGTHS[0].0, LENGTHS[0].3),
        (LENGTHS[1].0, LENGTHS[1].3),
        (LENGTHS[2].0, LENGTHS[2].3),
        (LENGTHS[3].0, LENGTHS[3].3),
        (LENGTHS[4].0, LENGTHS[4].3),
        (LENGTHS[5].0, LENGTHS[5].3),
    ],
};
/// The extension the dimmed screen's view is opened by.
pub const EXTENSION: &str = "view-keep-awake-screen";
/// Its button's icon (contributed: Lucide's `coffee`).
pub const ICON: &str = "coffee";
const ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2v2"/><path d="M14 2v2"/><path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"/><path d="M6 2v2"/></svg>"##;

#[derive(Debug, Default)]
pub struct KeepAwakeModule;

impl Module for KeepAwakeModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    /// Turned off (the modules applied): the system's hold let go and the watching thread
    /// ended, as the mode "off" does — the computer sleeps again as it would without it.
    fn deactivate(&self) {
        if let Err(e) = watcher::follow(Mode::Off) {
            tracing::warn!(error = %e, "can't let the system sleep again");
        }
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute(languages::IconSvg { name: ICON, svg: ICON_SVG });
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(views::button::KeepAwakeButton));
        ctx.contribute(CommandContribution {
            // No shortcut of its own: one is chosen in the keymap.
            spec: CommandSpec { id: TOGGLE, label: "Keep Awake", menu: None, shortcuts: &[] },
            icon: Some(ICON),
            handler: Arc::new(handlers::Toggle),
        });
        for (id, minutes, label, _) in LENGTHS {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts: &[] },
                icon: Some(if minutes == 0 { ICON } else { "clock" }),
                handler: Arc::new(handlers::For(minutes)),
            });
        }
        ctx.contribute(CommandContribution {
            spec: CommandSpec { id: DIM_NOW, label: "Dim the Screen", menu: None, shortcuts: &[] },
            icon: Some(ICON),
            handler: Arc::new(handlers::DimNow),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: WHILE_WORKING,
                label: "Keep Awake Only While Work Runs",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("activity"),
            handler: Arc::new(handlers::WhileWorking),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SCREEN,
                label: "Keep the Screen On Too",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("monitor"),
            handler: Arc::new(handlers::KeepScreen),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SCENE,
                label: "Full-Screen Scene Instead of Dimming",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("moon"),
            handler: Arc::new(handlers::ShowScene),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SETTINGS,
                label: "Keep Awake Settings…",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("settings"),
            handler: Arc::new(handlers::OpenSettings),
        });
        // Its button's right-click menu: the same commands.
        const STRIP: &[MenuPlace] = &[MenuPlace::ToolStrip];
        ctx.contribute(MenuContribution {
            id: views::button::TOOL,
            label_key: "keep_awake.title",
            icon: ICON,
            places: STRIP,
            rows: vec![
                MenuRow::Command(TOGGLE, STRIP),
                MenuRow::Choices(&LENGTH_CHOICES),
                MenuRow::Separator,
                MenuRow::Command(WHILE_WORKING, STRIP),
                MenuRow::Command(SCREEN, STRIP),
                MenuRow::Command(SCENE, STRIP),
                MenuRow::Separator,
                MenuRow::Command(DIM_NOW, STRIP),
                MenuRow::Separator,
                MenuRow::Command(SETTINGS, STRIP),
            ],
        });
        // While it holds: said in the status bar, in every window, and outside them (by the
        // system's clock, on the app's icon).
        ctx.contribute::<Arc<dyn StatusIndicator>>(Arc::new(Awake));
        ctx.contribute::<Arc<dyn SystemIndicator>>(Arc::new(Awake));
        ctx.contribute(ModuleThreads(&[watcher::THREAD]));
        // Its row in the Task Manager while it's on.
        ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(tasks::Reporter));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::KeepAwakeSettings,
        ));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(ScreenProvider));
        // The screen dims after the minutes without input its settings say, while kept awake.
        ctx.contribute::<Arc<dyn IdleAction>>(Arc::new(IdleDim));
        Ok(())
    }
}

/// Its sign in the status bar while the computer is kept awake: why (turned on, or work
/// running), and a click turns it off.
#[derive(Debug)]
struct Awake;

impl StatusIndicator for Awake {
    fn indicator(&self) -> Option<Indicator> {
        let config = settings::config();
        if !keeper::keeper().is_held() {
            // Waiting for its hours: on, though nothing is held yet.
            let start = config.hours.start.filter(|_| config.waiting())?.to_string();
            return Some(Indicator {
                icon: ICON,
                label: i18n::tr!("keep_awake.indicator_waits", start = start.as_str()),
                tooltip: i18n::tr!("keep_awake.indicator_waits_tip", start = start.as_str()),
                command: Some(TOGGLE),
            });
        }
        let tooltip = match (config.mode(), until(&config)) {
            (Mode::WhileWorking, Some(end)) => {
                i18n::tr!("keep_awake.indicator_working_until", end = end.as_str())
            }
            (Mode::WhileWorking, None) => i18n::t("keep_awake.indicator_working"),
            (_, Some(end)) => i18n::tr!("keep_awake.indicator_until", end = end.as_str()),
            _ => i18n::t("keep_awake.indicator_on"),
        };
        Some(Indicator {
            icon: ICON,
            label: i18n::t("keep_awake.indicator"),
            tooltip,
            command: Some(TOGGLE),
        })
    }
}

/// Its sign outside the windows while the computer is kept awake: seen with the app behind
/// others (its menu turns it off).
impl SystemIndicator for Awake {
    fn sign(&self) -> Option<SystemSign> {
        if !keeper::keeper().is_held() {
            return None;
        }
        let config = settings::config();
        let why = match (config.mode(), until(&config)) {
            (Mode::WhileWorking, Some(end)) => {
                i18n::tr!("keep_awake.system_working_until", end = end.as_str())
            }
            (Mode::WhileWorking, None) => i18n::t("keep_awake.system_working"),
            (_, Some(end)) => i18n::tr!("keep_awake.system_until", end = end.as_str()),
            _ => i18n::t("keep_awake.system_on"),
        };
        Some(SystemSign {
            icon: ICON,
            tooltip: kernel::brand::named(&why),
            action: Some((i18n::t("keep_awake.turn_off"), TOGGLE)),
        })
    }
}

/// The local hour it turns itself off at (`None`: non-stop), worked out when its span was.
fn until(config: &settings::Config) -> Option<String> {
    config.hours.end.map(|end| end.to_string())
}

/// The dimmed screen's view, opened bare over the window.
#[derive(Debug)]
struct ScreenProvider;

impl ViewerProvider for ScreenProvider {
    fn id(&self) -> &'static str {
        "keep-awake-screen"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(views::screen::ScreenView::new(settings::config().care)))
    }
}

/// Dims the screen after the minutes without input the settings say — while kept awake
/// only (asked at each frame: cheap).
#[derive(Debug)]
pub struct IdleDim;

impl IdleAction for IdleDim {
    fn after(&self) -> Option<Duration> {
        if !keeper::keeper().is_held() {
            return None;
        }
        settings::config().care.dim_after
    }

    fn command(&self) -> CommandId {
        DIM_NOW
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
