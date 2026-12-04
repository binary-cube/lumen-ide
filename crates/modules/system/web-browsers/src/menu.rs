//! "Open In ›" on a page (the tree's, the tab's, the editor's menu): each browser found, the
//! default first and marked (the list read from memory; the first menu starts the look, and
//! shows "Default Browser" until they're known). A row's argument is the browser's id and
//! the page, apart.

use std::path::{Path, PathBuf};

use workbench_model::{ActionContext, ListedRow, MenuList, WorkbenchHost};

use crate::{PAGES, Shared};

/// What parts a row's argument: the browser's id (empty: the default), then the page.
const APART: char = '\u{1f}';

/// The menu's rows (see the module's doc).
pub(crate) struct OpenIn(pub(crate) Shared);

impl MenuList for OpenIn {
    fn rows(&self, _host: &dyn WorkbenchHost, context: &ActionContext) -> Vec<ListedRow> {
        // A path that isn't text (not UTF-8) couldn't come back whole from its row: none.
        let Some(page) = context.file().filter(|p| is_page(p)).and_then(Path::to_str) else {
            return Vec::new();
        };
        let mut known = kernel::sync::Locked::locked(&*self.0);
        rows_for(known.listed().unwrap_or_default(), page)
    }

    fn run(&self, _host: &mut dyn WorkbenchHost, argument: &str) -> bool {
        let Some((id, page)) = argument.split_once(APART) else { return false };
        let id = (!id.is_empty()).then(|| id.to_owned());
        kernel::sync::Locked::locked(&*self.0).open(PathBuf::from(page), id);
        false
    }
}

/// The rows for `page` given the browsers `listed`: each one, the default marked; and the
/// system's default by its own way first while it isn't among them (not known yet).
fn rows_for(listed: &[browsers::Browser], page: &str) -> Vec<ListedRow> {
    let mut rows = Vec::new();
    if !listed.iter().any(|b| b.default) {
        rows.push(ListedRow {
            label: i18n::t("web_browsers.default"),
            argument: format!("{APART}{page}"),
            icon: None,
        });
    }
    for browser in listed {
        let label = if browser.default {
            i18n::tr!("web_browsers.is_default", name = browser.name.as_str())
        } else {
            browser.name.clone()
        };
        let icon = browsers::icons::icon_for(&browser.id, &browser.name);
        rows.push(ListedRow { label, argument: format!("{}{APART}{page}", browser.id), icon });
    }
    rows
}

/// `path` is a page (by its extension).
fn is_page(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PAGES.iter().any(|p| p.eq_ignore_ascii_case(e)))
}

#[cfg(test)]
#[path = "../tests/unit/menu.rs"]
mod tests;
