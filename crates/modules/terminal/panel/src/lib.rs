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
mod views;
use views::view;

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
        contributions::views(ctx);
        contributions::commands(ctx);
        contributions::answers(ctx);
        contributions::menu(ctx);
        Ok(())
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod contributions;
mod shells;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use shells::*;
