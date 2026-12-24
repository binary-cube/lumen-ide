//! What the terminal module contributes as it activates: its window and views, its
//! commands, its answers to the others' requests, its menu.

use super::*;

/// Its window at the bottom, its views, its settings' pages, the programs it follows and
/// what they hold.
pub(super) fn views(ctx: &mut ModuleContext<'_>) {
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
    ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(Shells));
}

/// Its commands: showing it, a new tab, clearing, pasting.
pub(super) fn commands(ctx: &mut ModuleContext<'_>) {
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
}

/// A program another module runs in a terminal (an agent's session): a tab of its own, in
/// the editor or at the bottom; asked again, that tab comes to the front. Such a terminal
/// renamed by its key (its session renamed elsewhere).
pub(super) fn answers(ctx: &mut ModuleContext<'_>) {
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
}

/// Its window's switches and its settings in its menu, the hint about sleeping, its keys
/// in the editors' keymaps.
pub(super) fn menu(ctx: &mut ModuleContext<'_>) {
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
            id: SETTINGS, label: "Terminal Settings…", menu: None, shortcuts: &[]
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
    sleep_hint(ctx);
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
}

/// Told once, at a session opened while sleeping is off: it can be turned on there.
fn sleep_hint(ctx: &mut ModuleContext<'_>) {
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
}
