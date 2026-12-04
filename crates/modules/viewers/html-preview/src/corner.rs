//! "Preview here" in a page's "Open In ›" (the tab's, the editor's menus): one row per engine
//! that can show it (the app's own, "downloaded first" while it isn't here; the system's), read
//! from the host's memory as the menu opens; a row shows the page beside its code by that
//! engine (kept as its choice).

use std::path::PathBuf;

use html_preview_domain::{EngineChoice, is_page};
use workbench_model::{ActionContext, ListedRow, MenuList, WebEngines, WorkbenchHost};

use crate::views::Chosen;

/// A row's argument: shown here by the system's engine.
const HERE_SYSTEM: &str = "here:system";
/// A row's argument: shown here by the app's own engine (downloaded first if it isn't here).
const HERE_OWN: &str = "here:own";

/// The rows (see the module's doc).
pub(crate) struct HowToShow {
    pub(crate) chosen: Chosen,
}

impl MenuList for HowToShow {
    fn rows(&self, host: &dyn WorkbenchHost, context: &ActionContext) -> Vec<ListedRow> {
        if !context.file().is_some_and(is_page) {
            return Vec::new();
        }
        rows(host.web_engines())
    }

    fn run(&self, host: &mut dyn WorkbenchHost, argument: &str) -> bool {
        let Some(page) = host.active_path().filter(|p| is_page(p)) else { return false };
        match argument {
            HERE_SYSTEM => self.show_with(host, (page, EngineChoice::System)),
            HERE_OWN => self.show_with(host, (page, EngineChoice::Own)),
            _ => false,
        }
    }
}

impl HowToShow {
    /// The page shown beside its code by `engine` (kept as its choice).
    fn show_with(
        &self,
        host: &mut dyn WorkbenchHost,
        (page, engine): (PathBuf, EngineChoice),
    ) -> bool {
        let mut chosen = kernel::sync::Locked::locked(&*self.chosen);
        chosen.entry(page).or_default().engine = engine;
        drop(chosen);
        host.show_preview(crate::PROVIDER)
    }
}

/// The rows for the engines here: the app's own (or "downloaded first"), the system's.
fn rows(engines: WebEngines) -> Vec<ListedRow> {
    let mut rows = Vec::new();
    if engines.own || engines.own_downloadable {
        let label =
            if engines.own { "html_preview.here_own" } else { "html_preview.here_own_download" };
        rows.push(ListedRow {
            label: i18n::t(label),
            argument: HERE_OWN.into(),
            icon: Some("cpu"),
        });
    }
    if engines.system {
        rows.push(ListedRow {
            label: i18n::t("html_preview.here_system"),
            argument: HERE_SYSTEM.into(),
            icon: Some("app-window"),
        });
    }
    rows
}

#[cfg(test)]
#[path = "../tests/unit/corner.rs"]
mod tests;
