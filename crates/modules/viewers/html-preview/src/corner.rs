//! The eye in a page's corner: its menu, prepared by asking the host what can show the page
//! (the engines here, the browsers found), offers it — shown here by an engine there is, or
//! opened in a browser. Nothing is shown before a row is chosen.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use contracts::browsers::{InstalledBrowsers, OpenInBrowser};
use html_preview_domain::{EngineChoice, is_page};
use workbench_model::{ActionContext, ListedRow, MenuList, WorkbenchHost};

use crate::application::Facts;
use crate::views::Chosen;

/// What the host told at the eye's click, for its menu.
// shared with workers: not by them — the command and the menu, both run on the UI thread.
pub(crate) type Told = Arc<Mutex<Facts>>;

/// A row's argument: shown here by the system's engine.
const HERE_SYSTEM: &str = "here:system";
/// A row's argument: shown here by the app's own engine (downloaded first if it isn't here).
const HERE_OWN: &str = "here:own";
/// A row's argument: opened in the browser whose id follows (none: the default one).
const BROWSER: &str = "browser:";

/// The engines here and the browsers found, asked of `host` and kept in `told`.
pub(crate) fn ask_facts(host: &mut dyn WorkbenchHost, told: &Told) {
    let engines = host.web_engines();
    let browsers = host.ask(InstalledBrowsers).flatten();
    let mut facts = kernel::sync::Locked::locked(&**told);
    facts.engines = engines;
    if browsers.is_some() {
        facts.browsers = browsers;
    }
}

/// The eye's menu (see the module's doc).
pub(crate) struct HowToShow {
    pub(crate) chosen: Chosen,
    pub(crate) told: Told,
}

impl MenuList for HowToShow {
    /// What its rows show, asked of the host (the engines here, the browsers found).
    fn prepare(&self, host: &mut dyn WorkbenchHost) {
        ask_facts(host, &self.told);
    }

    fn rows(&self, _host: &dyn WorkbenchHost, context: &ActionContext) -> Vec<ListedRow> {
        if !context.file().is_some_and(is_page) {
            return Vec::new();
        }
        rows(&kernel::sync::Locked::locked(&*self.told))
    }

    fn run(&self, host: &mut dyn WorkbenchHost, argument: &str) -> bool {
        let Some(page) = host.active_path().filter(|p| is_page(p)) else { return false };
        if argument == HERE_SYSTEM {
            self.show_with(host, (page, EngineChoice::System))
        } else if argument == HERE_OWN {
            self.show_with(host, (page, EngineChoice::Own))
        } else if let Some(id) = argument.strip_prefix(BROWSER) {
            let browser = (!id.is_empty()).then(|| id.to_owned());
            host.ask(OpenInBrowser { page, browser }).unwrap_or(false);
            false
        } else {
            false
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

/// The eye's rows from what the host told: shown here by the system's engine (where there's
/// one), then each browser (the default first and marked; the system's default while none is
/// known).
fn rows(facts: &Facts) -> Vec<ListedRow> {
    let mut rows = Vec::new();
    if facts.engines.own || facts.engines.own_downloadable {
        let label = if facts.engines.own {
            "html_preview.here_own"
        } else {
            "html_preview.here_own_download"
        };
        rows.push(ListedRow {
            label: i18n::t(label),
            argument: HERE_OWN.into(),
            icon: Some("cpu"),
        });
    }
    if facts.engines.system {
        rows.push(ListedRow {
            label: i18n::t("html_preview.here_system"),
            argument: HERE_SYSTEM.into(),
            icon: Some("app-window"),
        });
    }
    // The browsers only while someone opens a page in one.
    if !workbench_model::presence::request::<OpenInBrowser>() {
        return rows;
    }
    let found = facts.browsers.as_deref().unwrap_or_default();
    if !found.iter().any(|b| b.default) {
        rows.push(ListedRow {
            label: i18n::t("html_preview.in_default_browser"),
            argument: BROWSER.into(),
            icon: Some("globe"),
        });
    }
    for browser in found {
        let name = if browser.default {
            i18n::tr!("html_preview.is_default", name = browser.name.as_str())
        } else {
            browser.name.clone()
        };
        rows.push(ListedRow {
            label: i18n::tr!("html_preview.in_browser", name = name.as_str()),
            argument: format!("{BROWSER}{}", browser.id),
            icon: Some(browser.icon.unwrap_or("globe")),
        });
    }
    rows
}

#[cfg(test)]
#[path = "../tests/unit/corner.rs"]
mod tests;
