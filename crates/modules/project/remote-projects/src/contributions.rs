//! What the module contributes at its activation: its views and services, its commands, its
//! menus and its window at the bottom.

use super::*;

/// Its pools' kinds, threads, views, services, settings and reporters.
pub(crate) fn contribute_views(ctx: &mut ModuleContext<'_>) {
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
    ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(views::properties_view::PropertiesProvider));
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
}

/// Its commands: opening a remote project, its windows, the transfers (the whole project's
/// in Tools › Remote › too), the connection, what's to upload, properties, bring, read again.
pub(crate) fn contribute_commands(ctx: &mut ModuleContext<'_>) {
    ctx.contribute(CommandContribution {
        spec: CommandSpec {
            id: OPEN,
            label: "Open Remote Project…",
            menu: Some(command_model::MenuAt::new(workbench_model::menus::sections::FILE_OPEN, 30)),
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
    contribute_transfers(ctx);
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
        spec: CommandSpec { id: PROPERTIES, label: "Properties…", menu: None, shortcuts: &[] },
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
}

/// Its menus: Tools › Remote › (the transfers, the connection), Remote › in the context menus
/// and behind its button, its window at the bottom.
pub(crate) fn contribute_menus(ctx: &mut ModuleContext<'_>) {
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
}

/// The transfers: a file's or a folder's pull, push, sync — and the whole project's, in Tools ›
/// Remote › too (greyed without a project).
fn contribute_transfers(ctx: &mut ModuleContext<'_>) {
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
}
