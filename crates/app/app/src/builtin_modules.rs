//! The modules built into the app, registered in `modules.toml`'s order: written by
//! `cargo xtask modules` from that list (change it there, never here). Each is a
//! feature of the app, all on by default: a build without one leaves it out.

use extensions::ModuleRegistry;

use crate::modules::add;

/// Every module built, registered.
pub(crate) fn register(registry: &mut ModuleRegistry) {
    // Used even in a build with no module.
    let _ = (&registry, add);
    #[cfg(feature = "lang-html")]
    add(registry, Box::new(lang_html::HtmlModule), ("lang_html", "languages"));
    #[cfg(feature = "lang-javascript")]
    add(registry, Box::new(lang_javascript::JavaScriptModule), ("lang_javascript", "languages"));
    #[cfg(feature = "lang-javascript")]
    std::hint::black_box(lang_javascript::module_texts());
    #[cfg(feature = "lang-css")]
    add(registry, Box::new(lang_css::CssModule), ("lang_css", "languages"));
    #[cfg(feature = "lang-css")]
    std::hint::black_box(lang_css::module_texts());
    #[cfg(feature = "lang-scss")]
    add(registry, Box::new(lang_scss::ScssModule), ("lang_scss", "languages"));
    #[cfg(feature = "lang-json")]
    add(registry, Box::new(lang_json::JsonModule), ("lang_json", "languages"));
    #[cfg(feature = "lang-yaml")]
    add(registry, Box::new(lang_yaml::YamlModule), ("lang_yaml", "languages"));
    #[cfg(feature = "lang-sql")]
    add(registry, Box::new(lang_sql::SqlModule), ("lang_sql", "languages"));
    #[cfg(feature = "lang-sql")]
    std::hint::black_box(lang_sql::module_texts());
    #[cfg(feature = "lang-cpp")]
    add(registry, Box::new(lang_cpp::CppModule), ("lang_cpp", "languages"));
    #[cfg(feature = "lang-lua")]
    add(registry, Box::new(lang_lua::LuaModule), ("lang_lua", "languages"));
    #[cfg(feature = "lang-zig")]
    add(registry, Box::new(lang_zig::ZigModule), ("lang_zig", "languages"));
    #[cfg(feature = "lang-rust")]
    add(registry, Box::new(lang_rust::RustModule), ("lang_rust", "languages"));
    #[cfg(feature = "lang-bash")]
    add(registry, Box::new(lang_bash::BashModule), ("lang_bash", "languages"));
    #[cfg(feature = "lang-toml")]
    add(registry, Box::new(lang_toml::TomlModule), ("lang_toml", "languages"));
    #[cfg(feature = "lang-markdown")]
    add(registry, Box::new(lang_markdown::MarkdownModule), ("lang_markdown", "languages"));
    #[cfg(feature = "lang-dockerfile")]
    add(registry, Box::new(lang_dockerfile::DockerfileModule), ("lang_dockerfile", "languages"));
    #[cfg(feature = "lang-dotenv")]
    add(registry, Box::new(lang_dotenv::DotenvModule::default()), ("lang_dotenv", "languages"));
    #[cfg(feature = "lang-dotenv")]
    std::hint::black_box(lang_dotenv::module_texts());
    #[cfg(feature = "lang-http")]
    add(registry, Box::new(lang_http::HttpModule), ("lang_http", "languages"));
    #[cfg(feature = "lang-http")]
    std::hint::black_box(lang_http::module_texts());
    #[cfg(feature = "http-client")]
    add(registry, Box::new(http_client::HttpClientModule), ("http_client", "http"));
    #[cfg(feature = "http-client")]
    std::hint::black_box(http_client::module_texts());
    #[cfg(feature = "lang-php")]
    add(registry, Box::new(lang_php::PhpModule::default()), ("lang_php", "languages"));
    #[cfg(feature = "lang-php")]
    std::hint::black_box(lang_php::module_texts());
    #[cfg(feature = "lang-twig")]
    add(registry, Box::new(lang_twig::TwigModule), ("lang_twig", "languages"));
    #[cfg(feature = "lang-blade")]
    add(registry, Box::new(lang_blade::BladeModule), ("lang_blade", "languages"));
    #[cfg(feature = "file-icons")]
    add(registry, Box::new(file_icons::FileIconsModule), ("file_icons", "appearance"));
    #[cfg(feature = "icon-packs")]
    for module in icon_packs::modules() {
        add(registry, Box::new(module), ("icon_packs", "appearance"));
    }
    #[cfg(feature = "icon-packs")]
    for module in icon_packs::file_set_modules() {
        add(registry, Box::new(module), ("icon_packs", "appearance"));
    }
    #[cfg(feature = "themes-builtin")]
    add(registry, Box::new(themes_builtin::ThemesModule), ("themes_builtin", "appearance"));
    #[cfg(feature = "theme-decorations")]
    add(registry, Box::new(theme_decorations::DecorationsModule), ("theme_decorations", "appearance"));
    #[cfg(feature = "theme-decorations")]
    std::hint::black_box(theme_decorations::module_texts());
    // Before the code quality's: its blocks lead their shared settings page.
    #[cfg(feature = "language-servers")]
    add(registry, Box::new(language_servers::LanguageServersModule), ("language_servers", "editing"));
    #[cfg(feature = "language-servers")]
    std::hint::black_box(language_servers::module_texts());
    #[cfg(feature = "quality")]
    add(registry, Box::new(quality::QualityModule), ("quality", "editing"));
    #[cfg(feature = "quality")]
    std::hint::black_box(quality::module_texts());
    #[cfg(feature = "viewer-image")]
    add(registry, Box::new(viewer_image::ImageViewerModule), ("viewer_image", "viewers"));
    #[cfg(feature = "viewer-image")]
    std::hint::black_box(viewer_image::module_texts());
    #[cfg(feature = "html-preview")]
    add(registry, Box::new(html_preview::HtmlPreviewModule), ("html_preview", "viewers"));
    #[cfg(feature = "html-preview")]
    std::hint::black_box(html_preview::module_texts());
    #[cfg(feature = "viewer-charts")]
    add(registry, Box::new(viewer_charts::ChartsModule), ("viewer_charts", "viewers"));
    #[cfg(feature = "viewer-charts")]
    std::hint::black_box(viewer_charts::module_texts());
    #[cfg(feature = "viewer-markdown")]
    add(registry, Box::new(viewer_markdown::MarkdownViewerModule), ("viewer_markdown", "viewers"));
    #[cfg(feature = "viewer-markdown")]
    std::hint::black_box(viewer_markdown::module_texts());
    #[cfg(feature = "emmet")]
    add(registry, Box::new(emmet::EmmetModule), ("emmet", "editing"));
    #[cfg(feature = "structure")]
    add(registry, Box::new(structure::StructureModule), ("structure", "insight"));
    #[cfg(feature = "structure")]
    std::hint::black_box(structure::module_texts());
    #[cfg(feature = "colors")]
    add(registry, Box::new(colors::ColorsModule), ("colors", "editing"));
    #[cfg(feature = "language-levels")]
    add(registry, Box::new(language_levels::LanguageLevelsModule), ("language_levels", "editing"));
    #[cfg(feature = "canvas")]
    add(registry, Box::new(canvas::CanvasModule), ("canvas", "insight"));
    #[cfg(feature = "canvas")]
    std::hint::black_box(canvas::module_texts());
    #[cfg(feature = "diagrams")]
    add(registry, Box::new(diagrams::DiagramsModule), ("diagrams", "diagrams"));
    #[cfg(feature = "diagrams")]
    std::hint::black_box(diagrams::module_texts());
    #[cfg(feature = "compare")]
    add(registry, Box::new(compare::CompareModule), ("compare", "editing"));
    #[cfg(feature = "compare")]
    std::hint::black_box(compare::module_texts());
    #[cfg(feature = "vcs-git")]
    add(registry, Box::new(vcs_git::GitModule), ("vcs_git", "vcs"));
    #[cfg(feature = "vcs-git")]
    std::hint::black_box(vcs_git::module_texts());
    #[cfg(feature = "local-history")]
    add(registry, Box::new(local_history::LocalHistoryModule), ("local_history", "project"));
    #[cfg(feature = "local-history")]
    std::hint::black_box(local_history::module_texts());
    #[cfg(feature = "folder-sizes")]
    add(registry, Box::new(folder_sizes::FolderSizesModule), ("folder_sizes", "project"));
    #[cfg(feature = "folder-sizes")]
    std::hint::black_box(folder_sizes::module_texts());
    #[cfg(feature = "remote-projects")]
    add(registry, Box::new(remote_projects::RemoteModule), ("remote_projects", "project"));
    #[cfg(feature = "remote-projects")]
    std::hint::black_box(remote_projects::module_texts());
    #[cfg(feature = "database-explorer")]
    add(registry, Box::new(database_explorer::DatabaseExplorerModule::default()), ("database_explorer", "database"));
    #[cfg(feature = "database-explorer")]
    std::hint::black_box(database_explorer::module_texts());
    #[cfg(feature = "database-console")]
    add(registry, Box::new(database_console::DatabaseConsoleModule), ("database_console", "database"));
    #[cfg(feature = "database-console")]
    std::hint::black_box(database_console::module_texts());
    #[cfg(feature = "data-extractors")]
    add(registry, Box::new(data_extractors::DataExtractorsModule), ("data_extractors", "database"));
    #[cfg(feature = "data-extractors")]
    std::hint::black_box(data_extractors::module_texts());
    #[cfg(feature = "database-sqlite")]
    add(registry, Box::new(database_sqlite::DatabaseSqliteModule), ("database_sqlite", "database"));
    #[cfg(feature = "database-csv")]
    add(registry, Box::new(database_csv::DatabaseCsvModule), ("database_csv", "database"));
    #[cfg(feature = "database-postgres")]
    add(registry, Box::new(database_postgres::DatabasePostgresModule), ("database_postgres", "database"));
    #[cfg(feature = "database-mysql")]
    add(registry, Box::new(database_mysql::DatabaseMySqlModule), ("database_mysql", "database"));
    #[cfg(feature = "database-external")]
    add(registry, Box::new(database_external::DatabaseExternalModule), ("database_external", "database"));
    #[cfg(feature = "database-diagram")]
    add(registry, Box::new(database_diagram::DatabaseDiagramModule), ("database_diagram", "database"));
    #[cfg(feature = "database-diagram")]
    std::hint::black_box(database_diagram::module_texts());
    #[cfg(feature = "diagram-editor")]
    add(registry, Box::new(diagram_editor::DiagramEditorModule), ("diagram_editor", "diagrams"));
    #[cfg(feature = "diagram-editor")]
    std::hint::black_box(diagram_editor::module_texts());
    #[cfg(feature = "diagram-files")]
    add(registry, Box::new(diagram_files::DiagramFilesModule), ("diagram_files", "diagrams"));
    #[cfg(feature = "diagram-files")]
    std::hint::black_box(diagram_files::module_texts());
    #[cfg(feature = "diagram-web")]
    add(registry, Box::new(diagram_web::DiagramWebModule), ("diagram_web", "diagrams"));
    #[cfg(feature = "diagram-web")]
    std::hint::black_box(diagram_web::module_texts());
    #[cfg(feature = "task-manager")]
    add(registry, Box::new(task_manager::TaskManagerModule), ("task_manager", "system"));
    #[cfg(feature = "task-manager")]
    std::hint::black_box(task_manager::module_texts());
    #[cfg(feature = "relax")]
    add(registry, Box::new(relax::RelaxModule), ("relax", "system"));
    #[cfg(feature = "relax")]
    std::hint::black_box(relax::module_texts());
    #[cfg(feature = "path-marks")]
    add(registry, Box::new(path_marks::PathMarksModule), ("path_marks", "project"));
    #[cfg(feature = "path-marks")]
    std::hint::black_box(path_marks::module_texts());
    #[cfg(feature = "keep-awake")]
    add(registry, Box::new(keep_awake::KeepAwakeModule), ("keep_awake", "system"));
    #[cfg(feature = "keep-awake")]
    std::hint::black_box(keep_awake::module_texts());
    #[cfg(feature = "web-browsers")]
    add(registry, Box::new(web_browsers::WebBrowsersModule), ("web_browsers", "system"));
    #[cfg(feature = "web-browsers")]
    std::hint::black_box(web_browsers::module_texts());
    #[cfg(feature = "profiler")]
    add(registry, Box::new(profiler::ProfilerModule), ("profiler", "system"));
    #[cfg(feature = "profiler")]
    std::hint::black_box(profiler::module_texts());
    #[cfg(feature = "updates")]
    add(registry, Box::new(updates::UpdatesModule), ("updates", "system"));
    #[cfg(feature = "updates")]
    std::hint::black_box(updates::module_texts());
    #[cfg(feature = "web-engine-install")]
    add(registry, Box::new(web_engine_install::WebEngineModule), ("web_engine_install", "web"));
    #[cfg(feature = "web-engine-install")]
    std::hint::black_box(web_engine_install::module_texts());
    #[cfg(feature = "log-viewer")]
    add(registry, Box::new(log_viewer::LogViewerModule), ("log_viewer", "system"));
    #[cfg(feature = "log-viewer")]
    std::hint::black_box(log_viewer::module_texts());
    #[cfg(feature = "project-switcher")]
    add(registry, Box::new(project_switcher::SwitcherModule), ("project_switcher", "project"));
    #[cfg(feature = "project-switcher")]
    std::hint::black_box(project_switcher::module_texts());
    #[cfg(feature = "focus-mode")]
    add(registry, Box::new(focus_mode::FocusModule::default()), ("focus_mode", "system"));
    #[cfg(feature = "focus-mode")]
    std::hint::black_box(focus_mode::module_texts());
    #[cfg(feature = "running-work")]
    add(registry, Box::new(running_work::RunningWorkModule), ("running_work", "system"));
    #[cfg(feature = "running-work")]
    std::hint::black_box(running_work::module_texts());
    #[cfg(feature = "sleep-timer")]
    add(registry, Box::new(sleep_timer::SleepModule), ("sleep_timer", "system"));
    #[cfg(feature = "sleep-timer")]
    std::hint::black_box(sleep_timer::module_texts());
    #[cfg(feature = "terminal-panel")]
    add(registry, Box::new(terminal_panel::TerminalModule), ("terminal_panel", "terminal"));
    #[cfg(feature = "terminal-panel")]
    std::hint::black_box(terminal_panel::module_texts());
    #[cfg(feature = "agent-claude")]
    add(registry, Box::new(agent_claude::ClaudeModule), ("agent_claude", "ai"));
    #[cfg(feature = "agent-cline")]
    add(registry, Box::new(agent_cline::ClineModule), ("agent_cline", "ai"));
    #[cfg(feature = "agent-planned")]
    add(registry, Box::new(agent_planned::PlannedModule), ("agent_planned", "ai"));
    #[cfg(feature = "agent-sessions")]
    add(registry, Box::new(agent_sessions::SessionsModule::default()), ("agent_sessions", "ai"));
    #[cfg(feature = "agent-sessions")]
    std::hint::black_box(agent_sessions::module_texts());
    #[cfg(feature = "mcp-server")]
    add(registry, Box::new(mcp_server::McpModule::default()), ("mcp_server", "ai"));
    #[cfg(feature = "mcp-server")]
    std::hint::black_box(mcp_server::module_texts());
    #[cfg(feature = "services-panel")]
    add(registry, Box::new(services_panel::ServicesModule), ("services_panel", "system"));
    #[cfg(feature = "services-panel")]
    std::hint::black_box(services_panel::module_texts());
    #[cfg(feature = "project-tree")]
    add(registry, Box::new(project_tree::ProjectTreeModule), ("project_tree", "project"));
    #[cfg(feature = "project-tree")]
    std::hint::black_box(project_tree::module_texts());
    #[cfg(feature = "indexing")]
    add(registry, Box::new(indexing::IndexingModule), ("indexing", "project"));
    #[cfg(feature = "indexing")]
    std::hint::black_box(indexing::module_texts());
    #[cfg(feature = "refactoring")]
    add(registry, Box::new(refactoring::RefactoringModule), ("refactoring", "editing"));
    #[cfg(feature = "refactoring")]
    std::hint::black_box(refactoring::module_texts());
    #[cfg(feature = "theme-studio")]
    add(registry, Box::new(theme_studio::ThemeStudioModule), ("theme_studio", "appearance"));
    #[cfg(feature = "theme-studio")]
    std::hint::black_box(theme_studio::module_texts());
    // Asked last: only files no other viewer shows (and only their start is read).
    #[cfg(feature = "binary-files")]
    add(registry, Box::new(binary_files::BinaryFilesModule), ("binary_files", "viewers"));
    #[cfg(feature = "binary-files")]
    std::hint::black_box(binary_files::module_texts());
    // Frameworks: only detectors here; their help is created per project, when used.
    #[cfg(feature = "fw-symfony")]
    add(registry, Box::new(fw_symfony::SymfonyModule), ("fw_symfony", "frameworks"));
    #[cfg(feature = "fw-symfony")]
    std::hint::black_box(fw_symfony::module_texts());
    #[cfg(feature = "fw-laravel")]
    add(registry, Box::new(fw_laravel::LaravelModule), ("fw_laravel", "frameworks"));
    #[cfg(feature = "fw-yii")]
    add(registry, Box::new(fw_yii::YiiModule), ("fw_yii", "frameworks"));
    #[cfg(feature = "fw-htmx")]
    add(registry, Box::new(fw_htmx::HtmxModule), ("fw_htmx", "frameworks"));
    #[cfg(feature = "fw-react")]
    add(registry, Box::new(fw_react::ReactModule), ("fw_react", "frameworks"));
    #[cfg(feature = "fw-vue")]
    add(registry, Box::new(fw_vue::VueModule), ("fw_vue", "frameworks"));
    #[cfg(feature = "notes")]
    add(registry, Box::new(notes::NotesModule), ("notes", "project"));
    #[cfg(feature = "notes")]
    std::hint::black_box(notes::module_texts());
    #[cfg(feature = "code-templates")]
    add(registry, Box::new(code_templates::CodeTemplatesModule::default()), ("code_templates", "editing"));
    #[cfg(feature = "code-templates")]
    std::hint::black_box(code_templates::module_texts());
    #[cfg(feature = "project-groups")]
    add(registry, Box::new(project_groups::ProjectGroupsModule), ("project_groups", "project"));
    #[cfg(feature = "project-groups")]
    std::hint::black_box(project_groups::module_texts());
}
