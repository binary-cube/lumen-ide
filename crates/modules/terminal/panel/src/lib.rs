//! The terminal, as a module: its window at the bottom, registered like
//! any tool window, each shell a view there (a tab: "Local", "Local (2)"…, "+" for another);
//! the shells start in the project's directory (or the active file's, without a project)
//! and keep running while the window is hidden; reopened at the next start. Its window's
//! menu (its button's right click, its header's "⋮") switches how it behaves and opens its
//! settings.

pub mod colors;
pub mod config;
pub mod settings;
mod sleep;
mod view;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use command_model::{CommandId, CommandSpec};
use contracts::terminal::{RenameTerminal, RunInTerminal, TerminalPlace, TerminalRunning};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use settings_model::Setting;
use ui_components::{
    Dock, ToolContent, ToolWindow, ToolWindowProvider, Viewer, ViewerKind, ViewerProvider,
};
use workbench_model::{
    CommandContribution, CommandHandler, MenuContribution, MenuPlace, MenuRow, ToggleTool,
    WorkbenchHost,
};

pub use view::{TerminalLink, TerminalStart, TerminalView};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("terminal"),
    name: "Terminal",
    description: "The terminal at the bottom: shells as tabs, links to files, the theme's colors",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "terminal", ..extensions::ModuleInfo::BUILT_IN },
};

/// Its window at the bottom.
pub const TOOL: &str = "terminal";
/// A shell's view (its tab's virtual extension).
pub const EXTENSION: &str = "view-terminal";
/// Opens another shell (and shows the window).
pub const NEW: CommandId = CommandId("terminal.new");
/// Empties the history (and the screen above the prompt), whatever programs may do: ⌘K on
/// macOS, Ctrl+Shift+K elsewhere (Ctrl+K is the shell's: it cuts to the end of the line).
pub const CLEAR: CommandId = CommandId("terminal.clear");
/// Pastes the clipboard into the shell: its keys are the user's (Settings › Shortcuts), by
/// default ⌘V on macOS, and Ctrl+V, Ctrl+Shift+V and Shift+Insert elsewhere (Ctrl+V taken
/// back from the shell's "next key as is" by unbinding it).
pub const PASTE: CommandId = CommandId("terminal.paste");
/// The view's action for [`PASTE`] (its menu's Paste row too).
pub(crate) const PASTE_ACTION: &str = "paste";
/// The view's action for [`CLEAR`].
pub(crate) const CLEAR_ACTION: &str = "clear-history";
/// The view's action putting its session to sleep by hand (its tab's menu, the sleeping's
/// command).
pub(crate) const SLEEP_ACTION: &str = ui_components::sleep::SLEEP_ACTION;
/// The view's action waking its sleeping session.
pub(crate) const WAKE_ACTION: &str = ui_components::sleep::WAKE_ACTION;
/// The shells' viewer (their views' kind).
pub const VIEWER: &str = "terminal.shell";
/// Shows / hides its window (⌥F12, Ctrl+`).
pub const TOGGLE: CommandId = CommandId("view.toggle_terminal");
/// Its window's switches (its menu), each a setting turned the other way.
pub const COPY_ON_SELECT: CommandId = CommandId("terminal.copy_on_select");
pub const HIGHLIGHT_LINKS: CommandId = CommandId("terminal.highlight_links");
pub const MOUSE_REPORTING: CommandId = CommandId("terminal.mouse_reporting");
pub const CLOSE_ON_EXIT: CommandId = CommandId("terminal.close_on_exit");
/// Its page of the settings.
pub const SETTINGS: CommandId = CommandId("terminal.settings");
/// Turns on putting idle sessions to sleep (the hint's "Turn on").
pub const SLEEP_ON: CommandId = CommandId("terminal.sleep_on");
/// The hint telling that idle sessions can sleep (shown at the first session opened while
/// sleeping is off).
pub const SLEEP_HINT: &str = "terminal.sleep";

/// The number of the last shell opened in each project ("Local (n)"), from 1 again once
/// all of its shells are closed.
// process-wide: an entry per open project, from 1 again once its shells are closed.
static NUMBER: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<Option<kernel::ProjectId>, u32>>,
> = std::sync::LazyLock::new(Default::default);

#[derive(Debug, Default)]
pub struct TerminalModule;

impl Module for TerminalModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    /// Its measures and wakes leave the process's clock.
    fn deactivate(&self) {
        sleep::stop();
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(ToolWindow {
            id: TOOL,
            icon: "terminal",
            title_key: "tooltip.terminal",
            dock: Dock::Bottom,
            // Above Git, Remote and the local history (in the strip's corner), under the
            // services.
            order: 10,
            strip_end: false,
            group: "",
            toggle: Some(TOGGLE.0),
            content: ToolContent::Views { command: NEW.0, new: Some(NEW.0) },
        }));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Shells));
        // Its page in the settings: the shell, then how it looks.
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::ShellSettings,
        ));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::DisplaySettings,
        ));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::BehaviorSettings,
        ));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::SleepSettings,
        ));
        // Programs other modules run, followed: how each resumes, what each holds (when and
        // how often they sleep is the sleeping's, `ui_components::sleep`).
        ctx.contribute::<Arc<dyn workbench_model::ProjectService>>(Arc::new(sleep::Sleeper));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: TOGGLE,
                label: "Terminal",
                // In View › Tool Windows: its tool window's row.
                menu: None,
                shortcuts: &["Alt+F12", "Ctrl+`"],
            },
            icon: Some("terminal"),
            handler: Arc::new(ToggleTool(TOOL)),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: NEW,
                label: "New Terminal Tab",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::TOOLS_DATA,
                    20,
                )),
                shortcuts: &[],
            },
            icon: Some("terminal"),
            handler: Arc::new(NewShell),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: CLEAR,
                label: "Clear Terminal",
                menu: None,
                shortcuts: &["mac:CmdOrCtrl+K", "pc:CmdOrCtrl+Shift+K"],
            },
            icon: Some("terminal"),
            handler: Arc::new(workbench_model::ViewAction { view: VIEWER, action: CLEAR_ACTION }),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: PASTE,
                label: "Paste in Terminal",
                menu: None,
                shortcuts: &["mac:CmdOrCtrl+V", "pc:Ctrl+V", "pc:Ctrl+Shift+V", "pc:Shift+Insert"],
            },
            icon: Some("clipboard"),
            handler: Arc::new(workbench_model::ViewAction { view: VIEWER, action: PASTE_ACTION }),
        });
        ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(Shells));
        // A program another module runs in a terminal (an agent's session): a tab of its
        // own, in the editor or at the bottom; asked again, that tab comes to the front.
        // Such a terminal renamed by its key (its session renamed elsewhere).
        ctx.contribute(workbench_model::Answers::of(|rename: RenameTerminal, _host| {
            view::rename(&rename.key, &rename.title)
        }));
        ctx.contribute(workbench_model::Answers::of(|asked: TerminalRunning, _host| {
            view::running(&asked.key)
        }));
        ctx.contribute(workbench_model::Answers::of(|run: RunInTerminal, host| {
            let start = TerminalStart {
                cwd: run.launch.cwd.clone().or_else(|| host.project_root()),
                project: host.project_id(),
                launch: Some(run.launch),
                icon: run.icon,
                title: Some(run.title),
                key: Some(run.key.clone()),
                root: host.project_root(),
                in_editor: run.place == TerminalPlace::Editor,
            };
            // Known by its key (safe as a name), shown by its title.
            let key = contracts::terminal::tab_key(&run.key);
            match run.place {
                // A session beside the code, sleeping off: the sleeping tells it could (once).
                TerminalPlace::Editor => host.open_view(&key, EXTENSION, &start),
                TerminalPlace::Bottom => host.show_in_panel((TOOL, &key), (EXTENSION, &start)),
            }
        }));
        // Its window's switches and its settings: in its menu.
        let switches: [(CommandId, &str, &'static Setting<bool>, &'static str); 4] = [
            (COPY_ON_SELECT, "Copy to Clipboard on Selection", &settings::COPY_ON_SELECT, "copy"),
            (HIGHLIGHT_LINKS, "Highlight Links", &settings::HIGHLIGHT_LINKS, "link"),
            (MOUSE_REPORTING, "Mouse Reporting", &settings::MOUSE_REPORTING, "text-cursor"),
            (CLOSE_ON_EXIT, "Close the Session When It Ends", &settings::CLOSE_ON_EXIT, "log-out"),
        ];
        for (id, label, setting, icon) in switches {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts: &[] },
                icon: Some(icon),
                handler: Arc::new(Switch(setting)),
            });
        }
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SETTINGS,
                label: "Terminal Settings…",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("settings"),
            handler: Arc::new(OpenSettings),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SLEEP_ON,
                label: "Put Idle Sessions to Sleep",
                menu: None,
                shortcuts: &[],
            },
            icon: Some(view::ASLEEP_ICON),
            handler: Arc::new(SleepOn),
        });
        // Told once, at a session opened while sleeping is off: it can be turned on there.
        ctx.contribute(workbench_model::HintContribution {
            hint: workbench_model::Hint {
                id: SLEEP_HINT,
                steps: vec![workbench_model::HintStep {
                    icon: Some(view::ASLEEP_ICON),
                    eyebrow: None,
                    title: "terminal.sleep_hint_title",
                    body: "terminal.sleep_hint_body",
                    place: Some("terminal.sleep_hint_place"),
                    anchor: Some(workbench_model::hints::ANCHOR_ACTIVE_TAB),
                    actions: vec![
                        workbench_model::HintAction::secondary(
                            "terminal.sleep_hint_settings",
                            SETTINGS,
                        ),
                        workbench_model::HintAction::primary("terminal.sleep_hint_on", SLEEP_ON),
                    ],
                }],
            },
        });
        const MENU: &[MenuPlace] = &[MenuPlace::ToolStrip];
        ctx.contribute(MenuContribution {
            id: TOOL,
            label_key: "tooltip.terminal",
            icon: "terminal",
            places: MENU,
            rows: vec![
                MenuRow::Command(NEW, MENU),
                MenuRow::Command(CLEAR, MENU),
                MenuRow::Separator,
                MenuRow::Command(COPY_ON_SELECT, MENU),
                MenuRow::Command(HIGHLIGHT_LINKS, MENU),
                MenuRow::Command(MOUSE_REPORTING, MENU),
                MenuRow::Command(CLOSE_ON_EXIT, MENU),
                MenuRow::Separator,
                MenuRow::Command(SETTINGS, MENU),
            ],
        });
        // Its keys in the editors' keymaps (as they show their terminal).
        for (preset, shortcuts) in [
            ("jetbrains", &["Alt+F12"][..]),
            ("vscode", &["Ctrl+`"]),
            ("zed", &["Ctrl+`"]),
            ("sublime", &["Ctrl+`"]),
        ] {
            ctx.contribute(command_model::bindings::PresetShortcuts {
                preset,
                command: TOGGLE,
                shortcuts,
            });
        }
        Ok(())
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod shells;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use shells::*;
