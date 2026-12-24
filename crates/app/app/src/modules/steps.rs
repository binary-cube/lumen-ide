//! The load's steps, in the order [`super::load`] takes them: what came of the modules told,
//! the languages and their syntax, the windows on the sides, the settings' blocks (their saved
//! values applied), who answers what.

use super::*;

/// What came of each module, in the log.
pub(super) fn tell_reports(reports: &[ModuleReport]) {
    crate::logs::set_active(
        reports.iter().filter(|r| r.state == ModuleState::Active).map(|r| r.id.as_str()),
    );
    for report in reports {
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
}

/// The languages (each with the module that brought it), their files' icons and folders'
/// colors, and their syntax: grammars, other names, injections, folds, doc comments, sniffers.
pub(super) fn languages(
    contributions: &mut extensions::Contributions,
) -> (LanguageRegistry, Vec<(extensions::ModuleId, languages::LanguageId)>, SyntaxConfig) {
    let mut languages = LanguageRegistry::default();
    let mut module_languages = Vec::new();
    for (module, language) in contributions.take_by_module::<LanguageDescriptor>() {
        module_languages.push((module, language.id.clone()));
        languages.register(language);
    }
    let mut grammars = Grammars::default();
    for grammar in contributions.take::<Grammar>() {
        grammars.register(grammar);
    }
    // The languages' other names (a heredoc's, a code block's), as their modules say.
    for language in languages.languages() {
        grammars.alias(&language.id, language.aliases);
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
    (languages, module_languages, syntax)
}

/// The windows on the sides: the modules' and the app's own (the top bar's search, settings
/// and keep-on-top), in their docks' order.
pub(super) fn tool_windows(
    contributions: &mut extensions::Contributions,
) -> Vec<Arc<dyn ui_workbench::ToolWindowProvider>> {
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
    tools
}

/// The settings' blocks shown (a hidden module's left out) with the app's own, every saved
/// value applied to its domain now and again when a whole section is read again.
pub(super) fn settings(
    contributions: &mut extensions::Contributions,
    is_hidden: &dyn Fn(&extensions::ModuleId) -> bool,
) -> (Vec<Arc<dyn workbench_model::SettingsContribution>>, kernel::Subscription) {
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
    (settings, settings_followed)
}

/// Who answers each request (one per kind, the first kept), and what's offered only while
/// someone is behind it: a command, a view for an extension, an opener.
pub(super) fn answers(
    contributions: &mut extensions::Contributions,
    (commands, viewers): (
        &[workbench_model::CommandContribution],
        &[Arc<dyn ui_workbench::ViewerProvider>],
    ),
) -> Arc<workbench_model::AnswerBook> {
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
    let shown_views = viewers.to_vec();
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
    let openers = viewers.to_vec();
    workbench_model::presence::set_opener(move |extension| {
        let path = std::path::PathBuf::from(format!("view.{extension}"));
        openers.iter().find(|v| v.kind(&path).is_some()).map(|v| v.id())
    });
    answers
}
