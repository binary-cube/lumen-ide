//! Remote projects (SFTP, FTP, FTPS) as a module: "Open Remote Project…" (a wizard: the
//! connection, the folder on the server, what comes down — downloaded in parallel into a
//! local copy, which opens), a session following a remote project while it's open (a save
//! goes up after checking the server's copy — changed there: compared, not overwritten),
//! Remote › Pull / Push / Sync on the project, a folder or a file (reviewed first: what
//! changed where, conflicts decided and compared), and the Remote tool window with the
//! transfers' log (its button and menus only for a remote project).
//!
//! A local project costs nothing: the service attaches no session (no thread, no
//! connection) unless the project has a saved connection.

mod application;
mod config;
mod contributions;
mod local_time;
mod outgoing;
pub mod pool;
mod session;
pub mod settings;
mod transfers;
mod views;
// The views and their parts, named as the crate's own (its files see them so).
use views::{changed_view, connect_view, log_view, pending_view, properties_view, review_view};

use std::sync::Arc;

use command_model::{CommandId, CommandSpec, MenuAt, MenuSectionSpec, Requires, SubmenuSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use remote::application::Direction;
use ui_components::{Dock, ToolContent, ToolWindow, ToolWindowProvider, ViewerProvider};
use workbench_model::{
    CommandContribution, CommandHandler, MenuContribution, MenuPlace, MenuRow, ProjectService,
    WorkbenchHost,
};

pub use session::RemoteService;
#[cfg(feature = "snapshot")]
pub use views::changed_view::snapshot as snapshot_changed;
pub use views::connect_view::ConnectView;
pub use views::log_view::{LogData, TransferLog};
#[cfg(feature = "snapshot")]
pub use views::properties_view::snapshot as snapshot_properties;
pub use views::review_view::{ReviewData, TransferReview};

/// The module's id (the settings show its global options while it's on).
pub const MODULE_ID: &str = "remote.projects";

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static(MODULE_ID),
    name: "Remote projects",
    description: "Projects on a server (SFTP, FTP, FTPS): a local copy kept in step, saves uploaded after checking the server, the transfers' log",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "server", ..extensions::ModuleInfo::BUILT_IN },
};

pub const OPEN: CommandId = workbench_model::OPEN_REMOTE_PROJECT;
pub const SHOW_LOG: CommandId = CommandId("remote.show");
/// The "To upload" tab: what the server hasn't as it is here.
pub const SHOW_PENDING: CommandId = CommandId("remote.pending");
/// On the right-clicked file / folder (or the active file).
pub const PULL: CommandId = CommandId("remote.pull");
pub const PUSH: CommandId = CommandId("remote.push");
pub const SYNC: CommandId = CommandId("remote.sync");
/// On the whole project (the tool strip's menu).
pub const PULL_PROJECT: CommandId = CommandId("remote.pull_project");
pub const PUSH_PROJECT: CommandId = CommandId("remote.push_project");
pub const SYNC_PROJECT: CommandId = CommandId("remote.sync_project");
/// On demand: everything under the folder brought here (reviewed first), and the folder
/// read from the server again.
pub const BRING: CommandId = CommandId("remote.bring");
pub const RELOAD: CommandId = CommandId("remote.reload");
/// On what's right-clicked (files, a selection, a folder): what of it is to upload, sent,
/// compared with the server (one file), or given up.
pub const UPLOAD_HERE: CommandId = CommandId("remote.upload_here");
pub const COMPARE_HERE: CommandId = CommandId("remote.compare_here");
pub const DISCARD_HERE: CommandId = CommandId("remote.discard_here");
/// The properties of what's right-clicked (or the active file) on the server: permissions,
/// owner, group, size.
pub const PROPERTIES: CommandId = CommandId("remote.properties");
/// The open project's connection, edited (its server, its sign-in, its folder, its options).
pub const CONNECTION: CommandId = CommandId("remote.connection");
/// The icon of the connection's settings.
pub const EDIT_ICON: &str = "gear";

/// Tools › Remote ›: the open remote project's whole-project transfers and its connection.
const TOOLS_SECTION: &str = "remote.tools";
const REMOTE_MENU: &str = "tools.remote";
const MENU_TRANSFERS: &str = "remote.menu.transfers";
const MENU_CONNECTION: &str = "remote.menu.connection";

/// The context menus' places (the editor, the tree's files and folders; tabs use the
/// editor's).
const HERE: &[MenuPlace] = &[MenuPlace::Editor, MenuPlace::TreeFile, MenuPlace::TreeFolder];
const STRIP: &[MenuPlace] = &[MenuPlace::ToolStrip];
/// What acts on the whole remote project: its domain's (plan 108).
const WHOLE: workbench_model::Needs = workbench_model::Needs::global(TOOL);
/// Every place the Remote submenu is in (the tool window's menu and the context menus).
const EVERYWHERE: &[MenuPlace] =
    &[MenuPlace::ToolStrip, MenuPlace::Editor, MenuPlace::TreeFile, MenuPlace::TreeFolder];
/// The tool window (at the bottom).
pub const TOOL: &str = "remote";

#[derive(Debug, Default)]
pub struct RemoteModule;

impl Module for RemoteModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        contributions::contribute_views(ctx);
        contributions::contribute_commands(ctx);
        contributions::contribute_menus(ctx);
        Ok(())
    }
}

/// The local disk, as the module asks it what a path is: its port, answered by the local
/// system.
pub(crate) const DISK_FOLDERS: &dyn remote_projects_domain::LocalFolders = &remote_local::LocalDisk;

/// The local folders on the local disk (the module's infrastructure).
pub(crate) fn local_folders() -> remote_projects_domain::Folders {
    remote_projects_domain::Folders(std::sync::Arc::new(remote_local::LocalDisk))
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod handlers;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use handlers::*;
