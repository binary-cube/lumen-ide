//! The module's components and their parts: what they draw from their models.

pub mod bar;
pub mod confirm;
pub(crate) mod field;
pub mod file_bar;
pub mod history_view;
pub mod jump;
pub mod lent_rows;
pub mod listing;
pub mod params;
pub mod profile;
pub mod rename;
pub mod result_panes;
pub mod result_source;
pub mod result_view;
pub mod results_tab;
pub(crate) mod source_line;

/// Its views: the confirmation and the parameters (modals of its own), a statement's results,
/// the history, the consoles' popover and their renaming, a profile in an editor tab of its
/// own (`view-profile`).
pub(crate) fn contribute(ctx: &mut extensions::ModuleContext<'_>) {
    // Its confirmation and its parameters (modals of its own).
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        confirm::ConfirmProvider,
    ));
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        results_tab::ResultsProvider,
    ));
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        params::ParamsProvider,
    ));
    // Its history, its consoles' popover and their renaming (views of its own).
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        history_view::HistoryProvider,
    ));
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        jump::JumpProvider { files: std::sync::Arc::new(database_console_infra::LocalFiles) },
    ));
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        rename::RenameProvider,
    ));
    // A profile in an editor tab of its own (`view-profile`), and its actions.
    ctx.contribute::<std::sync::Arc<dyn ui_components::ViewerProvider>>(std::sync::Arc::new(
        crate::profile::ProfileViewProvider,
    ));
}
