//! The modules included in the app and the distribution of their contributions.
//!
//! A new module is added here (and in Cargo.toml); the rest of the app doesn't change.
//! The selection comes from `~/.config/<app id>/settings.toml`:
//!
//! ```toml
//! [modules]
//! mode = "auto"            # "auto": all except `disabled`; "explicit": only `enabled`
//! disabled = ["lang.scss"]
//! ```

use std::sync::Arc;

#[cfg(test)]
use kernel::sync::RwLocked;

use code_intelligence::LanguageIntelligence;
use extensions::{ModuleRegistry, ModuleReport, ModuleSelection, ModuleState};
use languages::{
    ContentSniffer, FileIconRule, FolderColorRule, IconSvg, LanguageDescriptor, LanguageRegistry,
};
use syntax_ts::{Grammar, Grammars, InjectionProvider, SyntaxConfig};

/// Everything the modules contributed for languages.
#[derive(Debug)]
pub struct LanguageSupport {
    /// How many modules are active (the About window).
    pub module_count: usize,
    pub languages: LanguageRegistry,
    pub syntax: Arc<SyntaxConfig>,
    /// The SVG icons contributed by modules (besides the built-in set).
    pub icons: Vec<IconSvg>,
    /// The icon packs (other drawings for the interface), read only once chosen.
    pub icon_packs: Vec<Arc<dyn icons::IconPack>>,
    /// The file icon sets (colored icons for files and folders), read only once chosen.
    pub file_icon_sets: Vec<Arc<dyn icons::FileIconSet>>,
    /// The pictures modules find while the app runs, shown as icons (an application's own).
    pub icon_pictures: Vec<Arc<icons::Pictures>>,
    /// Language intelligence (symbols, completion, definitions).
    pub intelligence: Vec<Arc<dyn LanguageIntelligence>>,
    /// Tab expansions (e.g. Emmet in HTML), the first asked first.
    pub expanders: Vec<Arc<dyn code_intelligence::Expander>>,
    /// Suggestions the modules add to the completion list (a language's templates).
    pub completion_sources: Vec<Arc<dyn code_intelligence::CompletionSource>>,
    /// What the modules answer each other.
    pub answers: Arc<workbench_model::AnswerBook>,
    /// File viewers (images, Markdown preview…).
    pub viewers: Vec<Arc<dyn ui_workbench::ViewerProvider>>,
    /// The bars modules put above the editor of the files they know (a query console's).
    pub toolbars: Vec<Arc<dyn ui_workbench::editor_toolbar::EditorToolbarProvider>>,
    /// The tool windows (their buttons on the window's sides), by side, then order.
    pub tools: Vec<Arc<dyn ui_workbench::ToolWindowProvider>>,
    /// Colors in code (the swatch in the gutter and the color picker).
    pub colors: Vec<Arc<dyn code_intelligence::ColorProvider>>,
    /// The frameworks' detectors (their support is created per project, when used).
    pub frameworks: Vec<Arc<dyn code_intelligence::Framework>>,
    /// The modules' help with the documents they know (a query console's completion from
    /// its source's schema), asked before the frameworks.
    pub assists: Vec<Arc<dyn code_intelligence::DocumentAssist>>,
    /// What modules hide in the documents of their languages (a `.env` file's secrets).
    pub concealments: Vec<Arc<dyn workbench_model::Concealment>>,
    /// The modules' own names at the cursor (a `.env` key): what Rename and Find Usages act
    /// on, asked before the language servers and the built-in engine.
    pub cursor_symbols: Vec<Arc<dyn workbench_model::CursorSymbols>>,
    /// The language servers (the module running them), asked for the files of the
    /// languages whose engine is theirs.
    pub servers: Vec<Arc<dyn code_intelligence::servers::LanguageServers>>,
    /// Every module and whether it started (the settings list).
    pub modules: Vec<ModuleReport>,
    /// Version control systems (e.g. git), contributed by modules.
    pub vcs: Vec<Arc<dyn version_control::VcsProvider>>,
    /// What decorates the documents' lines (the git module: changed lines, blame).
    pub decorators: Vec<Arc<dyn workbench_model::LineDecorator>>,
    /// Commands contributed by modules (with their menus and handlers).
    pub commands: Vec<workbench_model::CommandContribution>,
    /// Where the languages come in the Languages page's chooser.
    pub language_ranks: Vec<languages::LanguageRank>,
    /// The commands the type hierarchy's list offers after the types.
    pub hierarchy_rows: Vec<workbench_model::HierarchyRow>,
    /// Menus contributed by modules (`Git ›`…).
    pub menus: Vec<workbench_model::MenuContribution>,
    /// The hints modules offer (shown when they ask).
    pub hints: Vec<workbench_model::HintContribution>,
    /// What a click on a gutter mark runs (the git module's change actions).
    pub gutter_actions: Vec<workbench_model::GutterAction>,
    /// The app's commands the modules implement (Search in Project: indexing).
    pub implementations: Vec<workbench_model::CommandImplementation>,
    /// Who takes over renaming / moving files as refactorings (the refactoring module).
    pub file_refactorings: Vec<Arc<dyn workbench_model::FileRefactoring>>,
    /// The context menus' rows: the modules' and the app's own.
    pub context_items: Vec<workbench_model::ContextMenuItem>,
    /// Rows modules list in a context menu from what's open (a tab's other tabs).
    pub listed_items: Vec<workbench_model::ListedMenuItems>,
    /// Buttons modules put in the editor's corner for the files they know (a page's
    /// Preview).
    pub file_corners: Vec<workbench_model::FileCornerContribution>,
    /// Modules' services following the open project (the local history…).
    pub project_services: Vec<Arc<dyn workbench_model::ProjectService>>,
    /// Who opens the project's index (the indexing module).
    pub index_providers: Vec<Arc<dyn workbench_model::IndexProvider>>,
    /// What modules know of an action's targets (a remote project's excluded paths…).
    pub context_providers: Vec<Arc<dyn workbench_model::ContextProvider>>,
    /// What the modules' parts cost, for the Task Manager.
    pub resource_reporters: Vec<Arc<dyn workbench_model::ResourceReporter>>,
    /// What no part of the app took of the load, by type (the Services panel's providers,
    /// the agents…), given to the panels, views and modules that list it.
    pub loaded: Arc<extensions::Loaded>,
    /// The threads each module's work runs on (module id → names), for the Task Manager.
    pub module_threads: Vec<(String, &'static [&'static str])>,
    /// What each module counts itself (disk, network), by module id.
    pub module_counters: Vec<(String, workbench_model::ModuleCounters)>,
    /// Whose each viewer is (provider id → module id): its views' memory counts there.
    pub viewer_modules: Vec<(&'static str, String)>,
    /// The pictures of the modules' settings cards (Relax mode's scenes).
    pub card_previews: Vec<Arc<dyn ui_workbench::CardPreview>>,
    /// What modules start after a while without input in the window (Relax mode).
    pub idle_actions: Vec<Arc<dyn workbench_model::IdleAction>>,
    /// The modules' signs in the status bar (the computer kept awake).
    pub status_indicators: Vec<Arc<dyn workbench_model::StatusIndicator>>,
    /// The modules' signs outside the windows (by the system's clock, on the app's icon).
    pub system_indicators: Vec<Arc<dyn workbench_model::SystemIndicator>>,
    /// What the modules say in the top bar of a window's project (its shortcut).
    pub top_bar_badges: Vec<Arc<dyn workbench_model::TopBarBadge>>,
    /// What a click on the top bar's branch runs (a module's list to switch it).
    pub top_bar_label_actions: Vec<workbench_model::TopBarLabelAction>,
    /// Who asks for the region being worked in to stand out (Focus mode).
    pub region_emphasis: Vec<Arc<dyn workbench_model::RegionEmphasis>>,
    /// The modules' blocks in the settings window (their own settings).
    pub settings: Vec<Arc<dyn workbench_model::SettingsContribution>>,
    /// A hand-edited `settings.toml` (read again in the background) reaches the blocks'
    /// domains too, as a change made in the settings window does.
    pub _settings_followed: kernel::Subscription,
    /// Models finding texts by meaning (the indexing module's), for the settings' search.
    pub embeddings: Vec<Arc<dyn workbench_model::EmbeddingSource>>,
    /// The formatters and checkers the languages' modules contribute.
    pub quality_tools: Vec<Arc<dyn code_quality::QualityTool>>,
    /// The formatters the languages' modules build in.
    pub text_formatters: Vec<Arc<dyn code_quality::TextFormatter>>,
    /// Where themes come from (the bundled ones, their format).
    pub themes: Vec<Arc<dyn theming::catalog::ThemeProvider>>,
    /// Who draws the themes' decorations (a garland, snow…), asked only for a theme that
    /// has some.
    pub decorations: Vec<Arc<dyn ui_workbench::decorations::DecorationsProvider>>,
    /// Whose each of them is (its module's id: what a window's decorations hold counts there).
    pub decorations_modules: Vec<String>,
    /// The languages' parameters, for "Change Signature" (PHP, JavaScript).
    pub signatures: Vec<Arc<dyn refactor::signature::SignatureSyntax + Send + Sync>>,
    /// The languages' namespaces (PHP), for moving classes.
    pub namespaces: Vec<Arc<dyn refactor::moving::NamespaceRules>>,
    /// Orchestrates the modules' data: read ahead, let go when unused, what's in memory.
    pub manager: Arc<crate::module_manager::ModuleManager>,
}

/// Module `module` registered under `group` (the folder of modules it lives in), the
/// target its log is written under (its crate's name, as `tracing` writes it) noted for the
/// log's settings (each module's own level).
pub(crate) fn add(
    registry: &mut ModuleRegistry,
    module: Box<dyn extensions::Module>,
    (target, group): (&'static str, &'static str),
) {
    let manifest = module.manifest();
    crate::logs::note_module((manifest.id.as_str(), manifest.name), (manifest.info.icon, target));
    registry.register_in(module, group);
}

/// Every module built into the app, registered (`modules.toml`'s list, written to
/// `builtin_modules.rs`).
pub fn builtin() -> ModuleRegistry {
    let mut registry = ModuleRegistry::default();
    registry.set_clock(std::time::Instant::now);
    crate::builtin_modules::register(&mut registry);
    registry
}

/// Tests only: a test using what the whole process shares (the MCP server, one for the
/// process while each test thread has its own settings) holds it whole; another test's
/// window, applying its own settings as it loads, waits meanwhile (never stopping a server
/// it didn't start).
#[cfg(test)]
// process-wide: tests only: one test at a time touches what the process shares.
pub(crate) static PROCESS_WIDE: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(test)]
thread_local! {
    /// This test thread holds [`PROCESS_WIDE`] whole (its own windows go on).
    pub(crate) static HOLDS_PROCESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tests only: this test holds the process whole until the guard goes (however the test
/// ends): no other test's window applies its own settings (each test thread has its own)
/// to what the process shares — the MCP server, the terminal's configuration — meanwhile.
/// Taken after this test's own windows are made (making one waits for it otherwise).
#[cfg(test)]
pub(crate) fn hold_process() -> ProcessHeld {
    let held = PROCESS_WIDE.write_locked();
    HOLDS_PROCESS.with(|h| h.set(true));
    ProcessHeld(held)
}

/// See [`hold_process`].
#[cfg(test)]
pub(crate) struct ProcessHeld(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>);

#[cfg(test)]
impl Drop for ProcessHeld {
    fn drop(&mut self) {
        HOLDS_PROCESS.with(|h| h.set(false));
    }
}

/// Tests only: `f` while no other test holds the process whole (a window's project
/// services polled: one would take the calls the shared MCP server queued for another).
#[cfg(test)]
pub(crate) fn shared<R>(f: impl FnOnce() -> R) -> R {
    if HOLDS_PROCESS.with(std::cell::Cell::get) {
        return f();
    }
    let _shared = PROCESS_WIDE.read_locked();
    f()
}

/// Activates the selected modules and distributes the contributions.
pub fn load(selection: &ModuleSelection) -> (LanguageSupport, Vec<ModuleReport>) {
    // The tests' folders before any module looks at its own.
    crate::config::isolate_tests();
    let registry = builtin();
    let (mut contributions, reports) = registry.activate(selection);
    crate::logs::set_active(
        reports.iter().filter(|r| r.state == ModuleState::Active).map(|r| r.id.as_str()),
    );
    for report in &reports {
        match &report.state {
            ModuleState::Active => tracing::debug!(module = %report.id, "module active"),
            ModuleState::Disabled => {
                tracing::info!(module = %report.id, "module disabled in the settings")
            }
            ModuleState::Failed(e) => {
                tracing::error!(module = %report.id, error = %e, "the module didn't start")
            }
        }
    }

    // The hidden modules run, but show nothing of their own: what has a button, a row or
    // a key goes here, decided once for every module (none decides it for itself).
    let hidden: Vec<extensions::ModuleId> =
        reports.iter().filter(|r| r.hidden).map(|r| r.id.clone()).collect();
    let is_hidden = |id: &extensions::ModuleId| hidden.contains(id);
    hide_contributions(&mut contributions, &is_hidden);

    let mut languages = LanguageRegistry::default();
    let mut module_languages = Vec::new();
    for (module, language) in contributions.take_by_module::<LanguageDescriptor>() {
        module_languages.push((module, language.id.clone()));
        languages.register(language);
    }
    let active =
        reports.iter().filter(|r| r.state == ModuleState::Active).map(|r| r.id.clone()).collect();
    let mut grammars = Grammars::default();
    for grammar in contributions.take::<Grammar>() {
        grammars.register(grammar);
    }
    let mut syntax = SyntaxConfig::new(grammars);
    for provider in contributions.take::<Arc<dyn InjectionProvider>>() {
        syntax.add_provider(provider);
    }
    for provider in contributions.take::<Arc<dyn syntax_ts::FoldProvider>>() {
        syntax.add_fold_provider(provider);
    }
    for reader in contributions.take::<Arc<dyn syntax_ts::DocComments>>() {
        syntax.add_doc_comments(reader);
    }
    for sniffer in contributions.take::<Arc<dyn ContentSniffer>>() {
        syntax.add_sniffer(Arc::clone(&sniffer));
        languages.register_sniffer(sniffer);
    }
    for rule in contributions.take::<FileIconRule>() {
        languages.register_icon_rule(rule);
    }
    for rule in contributions.take::<FolderColorRule>() {
        languages.register_folder_rule(rule);
    }
    let mut tools = contributions.take::<Arc<dyn ui_workbench::ToolWindowProvider>>();
    // The app's own windows, registered like the modules' (one layout for all): the
    // project panel, and the top bar's search and settings, then — a group of its own —
    // the window kept on top.
    for (id, icon, title_key, order, group, command) in [
        ("search", "search", "tooltip.search", 10, "", crate::commands::SEARCH_PROJECT.0),
        ("settings", "settings", "tooltip.settings", 20, "", crate::commands::OPEN_SETTINGS.0),
        ("keep-on-top", "pin", "tooltip.keep_on_top", 30, "window", crate::commands::KEEP_ON_TOP.0),
    ] {
        tools.push(Arc::new(ui_workbench::ToolWindow {
            id,
            icon,
            title_key,
            dock: ui_workbench::Dock::Top,
            order,
            strip_end: false,
            group,
            toggle: Some(command),
            content: ui_workbench::ToolContent::Command { command, tab: None },
        }));
    }
    tools.sort_by_key(|t| (t.dock(), t.strip_end(), t.order()));
    crate::commands::set_tool_windows(tools.clone());
    let commands = contributions.take::<workbench_model::CommandContribution>();
    let mut context_items = contributions.take::<workbench_model::ContextMenuItem>();
    context_items.extend_from_slice(crate::commands::CONTEXT_ITEMS);
    // A hidden module's blocks aren't shown, but its saved values still reach its domain.
    let mut settings: Vec<Arc<dyn workbench_model::SettingsContribution>> = Vec::new();
    let mut hidden_settings = Vec::new();
    for (module, block) in
        contributions.take_by_module::<Arc<dyn workbench_model::SettingsContribution>>()
    {
        if is_hidden(&module) { hidden_settings.push(block) } else { settings.push(block) }
    }
    // The app's own blocks among them: the caret and code insight (Editor), saving and the
    // final line break (Files), the notifications; each says its page and place.
    settings.push(Arc::new(crate::file_settings::AutosaveSettings));
    settings.push(Arc::new(crate::tab_settings::ProvisionalTabsSettings));
    settings.push(Arc::new(crate::gpu_settings::GpuSettings));
    settings.push(Arc::new(crate::file_settings::FinalNewlineSettings));
    settings.push(Arc::new(crate::file_settings::SessionSettings));
    settings.push(Arc::new(crate::caret::CaretSettings));
    settings.push(Arc::new(crate::motion_settings::MotionSettings));
    settings.push(Arc::new(crate::backdrop::BackdropSettings));
    settings.push(Arc::new(crate::floating::FloatingSettings));
    settings.push(Arc::new(crate::scrollbars::ScrollbarSettings));
    settings.push(Arc::new(crate::toasts::ToastSettings));
    settings.push(Arc::new(crate::logs::LogSettings));
    // Whether the window's bar has the menu drawer's button: a choice on macOS only (it
    // has its own menu bar); elsewhere it's the only menu.
    if cfg!(target_os = "macos") {
        settings.push(Arc::new(crate::window_menu::WindowMenuSettings));
    }
    settings.push(Arc::new(crate::insight::InsightSettings));
    settings.push(Arc::new(crate::text_options::TextSettings));
    // The theme in use's own settings: the first of Appearance's blocks (its place says so),
    // right under the themes (none shown for a theme without any).
    settings.push(Arc::new(crate::theme_options::ThemeOptionSettings));
    // Their saved values reach their domains (the local history's retention, the remote
    // transfers' limits) before anything uses them.
    {
        #[cfg(test)]
        let _shared = PROCESS_WIDE.read_locked();
        for contribution in settings.iter().chain(&hidden_settings) {
            contribution.apply(crate::config::settings());
        }
    }
    let applied: Vec<_> = settings.iter().chain(&hidden_settings).cloned().collect();
    let settings_followed = crate::config::settings().subscribe(move |changed| {
        // A whole section read again (or rewritten); a single key set is applied by whoever
        // set it.
        if changed.key == "*" {
            #[cfg(test)]
            let _shared = PROCESS_WIDE.read_locked();
            for contribution in &applied {
                contribution.apply(crate::config::settings());
            }
        }
    });
    let listed_items = contributions.take::<workbench_model::ListedMenuItems>();
    let file_corners = contributions.take::<workbench_model::FileCornerContribution>();
    crate::commands::set_listed(listed_items.iter().map(|l| (l.id, l.icon)).collect());
    let syntax = Arc::new(syntax);
    crate::commands::set_contributed(commands.iter().map(|c| (c.spec.clone(), c.icon)).collect());
    // The menu bar's menus, sections and submenus the modules bring (their own groups: Git's).
    crate::commands::set_contributed_menus(crate::commands::ContributedMenus {
        tops: contributions.take::<command_model::TopMenuSpec>(),
        sections: contributions.take::<command_model::MenuSectionSpec>(),
        submenus: contributions.take::<command_model::SubmenuSpec>(),
    });
    crate::keymaps::set_places(
        commands
            .iter()
            .map(|c| (c.spec.id, c.handler.when()))
            .filter(|(_, w)| *w != command_model::When::Everywhere)
            .collect(),
    );
    crate::keymaps::set_module_presets(
        contributions.take::<command_model::bindings::PresetShortcuts>(),
    );
    let mut module_threads: Vec<(String, &'static [&'static str])> = contributions
        .take_by_module::<workbench_model::ModuleThreads>()
        .into_iter()
        .map(|(module, threads)| (module.as_str().to_owned(), threads.0))
        .collect();
    // Each module's data read ahead on its own thread (`module_manager::preload_threads`).
    module_threads.extend(reports.iter().filter(|r| r.state == ModuleState::Active).map(|r| {
        (r.id.as_str().to_owned(), crate::module_manager::preload_threads(r.id.as_str()))
    }));
    let module_counters = contributions
        .take_by_module::<workbench_model::ModuleCounters>()
        .into_iter()
        .map(|(module, counters)| (module.as_str().to_owned(), counters))
        .collect();
    let viewers_by_module = contributions.take_by_module::<Arc<dyn ui_workbench::ViewerProvider>>();
    let decorations =
        contributions.take_by_module::<Arc<dyn ui_workbench::decorations::DecorationsProvider>>();
    let viewer_modules =
        viewers_by_module.iter().map(|(m, v)| (v.id(), m.as_str().to_owned())).collect();
    let viewers = order_viewers(viewers_by_module, &is_hidden);
    let intelligence: Vec<Arc<dyn code_intelligence::LanguageIntelligence>> = contributions.take();
    let mut resource_reporters: Vec<Arc<dyn workbench_model::ResourceReporter>> =
        contributions.take();
    // What an earlier run left running (the app's own: no module's).
    resource_reporters.push(Arc::new(left_behind::Reporter));
    // Whether work runs that quitting would stop (Keep awake's "while working"): what the
    // closing asks about, from the same reporters (thread-safe; quick).
    let reporters = resource_reporters.clone();
    workbench_model::app_wide::set_busy_probe(Arc::new(move || {
        let running = reporters.iter().flat_map(|r| r.running());
        !workbench_model::running::to_ask(running, &workbench_model::CloseScope::quit()).is_empty()
    }));
    let answers = workbench_model::AnswerBook::new(
        contributions.take(),
        std::time::Instant::now,
        |request, took| {
            tracing::warn!(request, ?took, "a slow answer on the UI thread");
        },
    );
    for request in answers.twice() {
        tracing::error!(request, "a request has two answers: the first stays");
    }
    let answers = Arc::new(answers);
    // Who answers what: a button with nobody behind it isn't shown.
    let shown_views = viewers.clone();
    workbench_model::presence::set(
        commands.iter().map(|c| c.spec.id),
        Arc::clone(&answers),
        move |extension| {
            let path = std::path::PathBuf::from(format!("view.{extension}"));
            shown_views.iter().any(|v| v.kind(&path).is_some())
        },
    );
    // Which viewer opens a file of each extension (a module offering "Open in …" beside
    // the default hides it while it is the default).
    let openers = viewers.clone();
    workbench_model::presence::set_opener(move |extension| {
        let path = std::path::PathBuf::from(format!("view.{extension}"));
        openers.iter().find(|v| v.kind(&path).is_some()).map(|v| v.id())
    });
    let mut support = LanguageSupport {
        module_count: reports.iter().filter(|r| r.state == ModuleState::Active).count(),
        languages,
        syntax: Arc::clone(&syntax),
        icons: contributions.take(),
        icon_packs: contributions.take(),
        file_icon_sets: contributions.take(),
        icon_pictures: contributions.take(),
        intelligence,
        answers,
        viewers,
        toolbars: contributions.take(),
        expanders: by_priority(contributions.take()),
        completion_sources: contributions.take(),
        tools,
        colors: contributions.take(),
        frameworks: contributions.take(),
        assists: contributions.take(),
        concealments: contributions.take(),
        cursor_symbols: contributions.take(),
        servers: contributions.take(),
        modules: reports.clone(),
        vcs: contributions.take(),
        decorators: contributions.take(),
        commands,
        hierarchy_rows: contributions.take(),
        language_ranks: contributions.take(),
        menus: contributions.take(),
        hints: contributions.take(),
        context_items,
        listed_items,
        file_corners,
        file_refactorings: contributions.take(),
        implementations: contributions.take(),
        gutter_actions: contributions.take(),
        project_services: contributions.take(),
        context_providers: contributions.take(),
        index_providers: contributions.take(),
        resource_reporters,
        loaded: Arc::default(),
        module_threads,
        module_counters,
        viewer_modules,
        idle_actions: contributions.take(),
        status_indicators: contributions.take(),
        system_indicators: contributions.take(),
        top_bar_badges: contributions.take(),
        top_bar_label_actions: contributions.take(),
        region_emphasis: contributions.take(),
        card_previews: contributions.take(),
        settings,
        _settings_followed: settings_followed,
        embeddings: contributions.take(),
        themes: contributions.take(),
        decorations: decorations.iter().map(|(_, d)| Arc::clone(d)).collect(),
        decorations_modules: decorations.iter().map(|(m, _)| m.as_str().to_owned()).collect(),
        quality_tools: contributions.take(),
        text_formatters: contributions.take(),
        signatures: contributions.take(),
        namespaces: contributions.take(),
        manager: Arc::new(crate::module_manager::ModuleManager::new(
            registry,
            (active, module_languages),
            Arc::clone(&syntax),
        )),
    };
    // What no part of the app took is the load's, listed by type for whoever reads it (the
    // app never names those kinds); its own mark on calm screens joins them as any
    // contribution. Every module contributed: the active ones are told it (their threads).
    let mut loaded = extensions::Loaded::from(contributions);
    loaded.add(crate::screen_mark::OWNER, crate::screen_mark::widget());
    // The decorations the app draws itself, there too for the views previewing them (the
    // studio), each under its module.
    for (module, provider) in support.decorations_modules.iter().zip(&support.decorations) {
        loaded.add(extensions::ModuleId::new(module.as_str()), Arc::clone(provider));
    }
    let loaded = Arc::new(loaded);
    support.manager.joined(&reports, &loaded);
    support.loaded = loaded;
    (support, reports)
}

/// A hidden module's contributions that show something of it, let go: every kind its type
/// declares so (`extensions::shows!`, beside the type: a tool window's button, a command,
/// a menu row, a sign…; the app names none). What it does for others stays: its answers,
/// services, languages, icons, its viewers (asked last: [`order_viewers`]).
pub(crate) fn hide_contributions(
    contributions: &mut extensions::Contributions,
    hidden: &dyn Fn(&extensions::ModuleId) -> bool,
) {
    contributions.drop_shown(hidden);
}

/// The viewers in the order they're asked: the shown modules' first (the fallbacks last
/// among them: the binary files' notice), each in the modules' order; then the hidden
/// modules' — never the default for a file another one opens, still there for what only
/// they open.
pub(crate) fn order_viewers(
    by_module: Vec<(extensions::ModuleId, Arc<dyn ui_workbench::ViewerProvider>)>,
    hidden: &dyn Fn(&extensions::ModuleId) -> bool,
) -> Vec<Arc<dyn ui_workbench::ViewerProvider>> {
    let mut viewers: Vec<_> = by_module.into_iter().map(|(m, v)| (hidden(&m), v)).collect();
    // Stable: the modules' order within each.
    viewers.sort_by_key(|(hidden, v)| (*hidden, v.priority()));
    viewers.into_iter().map(|(_, v)| v).collect()
}

/// The modules whose manifest says they start hidden until the user shows them (work put
/// aside for now, its code kept), read once from the registered modules.
fn hidden_by_default_ids() -> &'static [String] {
    // process-wide: the modules built in, the same for the run.
    static IDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        builtin()
            .manifests()
            .filter(|m| m.info.hidden_by_default)
            .map(|m| m.id.as_str().to_owned())
            .collect()
    })
}

/// Module `id` starts hidden until the user shows it (its manifest says so).
pub fn hidden_by_default(id: &str) -> bool {
    hidden_by_default_ids().iter().any(|h| h == id)
}

/// The module selection from the user settings, `[modules]` (default: all, those whose
/// manifest says so hidden).
pub fn selection_from_settings() -> ModuleSelection {
    use crate::settings::{MODULES_DISABLED, MODULES_ENABLED, MODULES_MODE};
    let settings = crate::config::settings();
    let mut hidden = settings.get(&crate::settings::MODULES_HIDDEN);
    for id in hidden_by_default_ids() {
        if crate::settings::module_hidden(settings, id) && !hidden.iter().any(|h| h == id) {
            hidden.push(id.clone());
        }
    }
    ModuleSelection {
        explicit: settings.get(&MODULES_MODE) == "explicit",
        enabled: settings.get(&MODULES_ENABLED),
        disabled: settings.get(&MODULES_DISABLED),
        hidden,
    }
}

#[cfg(test)]
#[path = "../tests/unit/modules.rs"]
mod tests;

/// The expanders, the first asked first (a higher priority; the load's order among equals).
fn by_priority(
    mut expanders: Vec<Arc<dyn code_intelligence::Expander>>,
) -> Vec<Arc<dyn code_intelligence::Expander>> {
    expanders.sort_by_key(|e| std::cmp::Reverse(e.priority()));
    expanders
}
