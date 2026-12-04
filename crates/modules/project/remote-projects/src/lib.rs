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
        // Downloads and a folder's checksums or sizes on a server take as long as it does.
        kernel::work::kind("remote-download", kernel::work::Kind::Long);
        // The wizard's browsing session: held while it browses.
        kernel::work::kind("remote-browse", kernel::work::Kind::Long);
        kernel::work::kind("remote-checksum", kernel::work::Kind::Long);
        kernel::work::kind("remote-measure", kernel::work::Kind::Long);
        // Its threads: their CPU counts on its row in the Task Manager.
        ctx.contribute(workbench_model::ModuleThreads(&["remote-"]));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::connect_view::ConnectProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::log_view::LogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::pending_view::PendingProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::changed_view::ChangedProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::review_view::ReviewProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(
            views::properties_view::PropertiesProvider,
        ));
        ctx.contribute::<Arc<dyn ui_components::editor_toolbar::EditorToolbarProvider>>(Arc::new(
            views::upload_bar::UploadBarProvider,
        ));
        ctx.contribute::<Arc<dyn ProjectService>>(Arc::new(RemoteService));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::RemoteSettings,
        ));
        ctx.contribute::<Arc<dyn workbench_model::ContextProvider>>(Arc::new(Excluded));
        ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(
            session::RemoteResources,
        ));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: OPEN,
                label: "Open Remote Project…",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::FILE_OPEN,
                    30,
                )),
                shortcuts: &[],
            },
            icon: Some("server"),
            handler: Arc::new(OpenRemote),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec { id: SHOW_LOG, label: "Remote", menu: None, shortcuts: &[] },
            icon: Some("server"),
            handler: Arc::new(ShowLog),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec { id: SHOW_PENDING, label: "To Upload", menu: None, shortcuts: &[] },
            icon: Some("upload"),
            handler: Arc::new(ShowPending),
        });
        let transfers = [
            (PULL, "Pull from Server", "download", Direction::Pull, None),
            (PUSH, "Push to Server", "upload", Direction::Push, None),
            (SYNC, "Sync with Server", "refresh", Direction::Sync, None),
            (PULL_PROJECT, "Pull the Project from Server", "download", Direction::Pull, Some(10)),
            (PUSH_PROJECT, "Push the Project to Server", "upload", Direction::Push, Some(20)),
            (SYNC_PROJECT, "Sync the Project with Server", "refresh", Direction::Sync, Some(30)),
        ];
        for (id, label, icon, direction, order) in transfers {
            // The whole project's: in Tools › Remote › too (greyed without a project).
            let menu = order.map(|o| MenuAt::new(MENU_TRANSFERS, o));
            let handler = Arc::new(Transfer { direction, project: order.is_some(), bring: false });
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu, shortcuts: &[] },
                icon: Some(icon),
                handler: workbench_model::Requiring::new(&[Requires::Project], handler),
            });
        }
        // The open project's connection: Tools › Remote ›, the tool window's menu, the top
        // bar's projects list (the project's kind) — greyed for a local project.
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: CONNECTION,
                label: "Connection Settings…",
                menu: Some(MenuAt::new(MENU_CONNECTION, 10)),
                shortcuts: &[],
            },
            icon: Some(EDIT_ICON),
            handler: workbench_model::Requiring::new(&[Requires::Project], Arc::new(Connection)),
        });
        ctx.contribute(MenuSectionSpec::new(TOOLS_SECTION, workbench_model::menus::bar::TOOLS, 40));
        ctx.contribute(SubmenuSpec {
            id: REMOTE_MENU,
            at: MenuAt::new(TOOLS_SECTION, 10),
            label_key: "menu.remote",
            label: "Remote",
            icon: Some("server"),
        });
        ctx.contribute(MenuSectionSpec::new(MENU_TRANSFERS, REMOTE_MENU, 10));
        ctx.contribute(MenuSectionSpec::new(MENU_CONNECTION, REMOTE_MENU, 20));
        let pending = [
            (UPLOAD_HERE, "Upload", "upload", Pending::Upload),
            (COMPARE_HERE, "Compare with the Server", "compare", Pending::Compare),
            (DISCARD_HERE, "Discard the Changes…", "undo", Pending::Discard),
        ];
        for (id, label, icon, what) in pending {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts: &[] },
                icon: Some(icon),
                handler: Arc::new(what),
            });
        }
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: PROPERTIES, label: "Properties…", menu: None, shortcuts: &[]
            },
            icon: Some("info"),
            handler: Arc::new(ShowProperties),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec { id: BRING, label: "Bring Here", menu: None, shortcuts: &[] },
            icon: Some("folder-input"),
            handler: Arc::new(Transfer { direction: Direction::Pull, project: false, bring: true }),
        });
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: RELOAD,
                label: "Read Again from Server",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("refresh"),
            handler: Arc::new(Reload),
        });
        // Remote ›, only while a remote project is open (its rows enabled): in the context
        // menus on what was right-clicked, behind the tool strip's button on the project
        // (its first row, what's to upload, is what a click on the button does: what its
        // count counts).
        // Its window at the bottom: what's to upload, the transfers, the reviews (shown on a
        // remote project).
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(ToolWindow {
            id: TOOL,
            icon: "server",
            title_key: "tooltip.remote",
            dock: Dock::Bottom,
            order: 20,
            strip_end: false,
            group: "",
            toggle: None,
            content: ToolContent::Views { command: SHOW_PENDING.0, new: None },
        }));
        ctx.contribute(MenuContribution {
            id: TOOL,
            label_key: "menu.remote",
            icon: "server",
            places: EVERYWHERE,
            rows: vec![
                MenuRow::Command(SHOW_PENDING, STRIP),
                MenuRow::Command(SHOW_LOG, STRIP),
                MenuRow::Separator,
                MenuRow::Command(UPLOAD_HERE, HERE),
                MenuRow::Command(COMPARE_HERE, HERE),
                MenuRow::Command(DISCARD_HERE, HERE),
                MenuRow::Separator,
                MenuRow::Command(PULL, HERE),
                MenuRow::Command(PUSH, HERE),
                MenuRow::Command(SYNC, HERE),
                // The whole project's (plan 108): behind its button and on the project's root.
                MenuRow::Needs(PULL_PROJECT, WHOLE),
                MenuRow::Needs(PUSH_PROJECT, WHOLE),
                MenuRow::Needs(SYNC_PROJECT, WHOLE),
                MenuRow::Separator,
                MenuRow::Command(BRING, HERE),
                MenuRow::Command(RELOAD, HERE),
                MenuRow::Separator,
                MenuRow::Command(SHOW_LOG, HERE),
                MenuRow::Command(SHOW_PENDING, HERE),
                MenuRow::Separator,
                // The connection a right-click away too (from a file, a folder, the editor);
                // then what's here (settings first, properties after: the same everywhere).
                MenuRow::Command(CONNECTION, EVERYWHERE),
                MenuRow::Command(PROPERTIES, HERE),
            ],
        });
        Ok(())
    }
}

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
