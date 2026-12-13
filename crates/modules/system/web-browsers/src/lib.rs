//! The web browsers installed on this computer (plan 112b): found by the system's own way
//! (`browsers-system`) on a worker at the first need, kept, looked for again at most once in
//! five minutes (and only read again when the system's places changed); offered on a page as
//! "Open In ›" (the tree's and the tab's menus: the default browser, then each one), and
//! answered to the modules that ask (`contracts::browsers`: the list, a page opened in one),
//! so a page's preview offers them without knowing who finds them. Nothing is looked for
//! before a menu or a module asks.

pub mod application;
mod icons;
mod menu;

use std::sync::{Arc, Mutex};

use contracts::browsers::{BrowserChoice, InstalledBrowsers, OpenInBrowser};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use workbench_model::{Answers, ListedMenuItems, MenuPlace, MenuSection};

use application::Known;

/// The worker pool the browsers are looked for and started on.
pub const POOL: &str = "web-browsers";

/// The files that are pages: offered "Open In ›".
pub const PAGES: [&str; 3] = ["html", "htm", "xhtml"];

/// The menu rows' id.
const LISTED: &str = "web_browsers.open_in";

/// The corner's command when it shows no browser of its own (never run: its rows are).
const OPEN_DEFAULT: command_model::CommandId =
    command_model::CommandId("web_browsers.open_default");

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("system.web-browsers"),
    name: "Web Browsers",
    description: "A page opened in any browser installed on this computer",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "globe", ..extensions::ModuleInfo::BUILT_IN },
};

/// The browsers known, shared by the module's menu and its answers (the UI thread's: the
/// worker's result is taken at a poll, never written by it).
// shared with workers: not by them — the menu and the answers are contributions (`Send +
// Sync`), all read on the UI thread; the look's result comes back by `Pending`.
pub type Shared = Arc<Mutex<Known>>;

#[derive(Debug, Default)]
pub struct WebBrowsersModule;

impl Module for WebBrowsersModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Their own icons, among the app's once they're found.
        let pictures = Arc::<::icons::Pictures>::default();
        ctx.contribute(Arc::clone(&pictures));
        let known: Shared = Arc::new(Mutex::new(Known::new(
            (Arc::from(browsers_system::finder()), Arc::from(browsers_system::launcher())),
            pictures,
        )));
        ctx.contribute(workbench_model::ModuleThreads(&[POOL]));
        for (name, svg) in icons::MARKS {
            ctx.contribute(languages::IconSvg { name, svg });
        }
        // In a page's corner: each browser, its mark, a click opening the page in it.
        ctx.contribute(workbench_model::FileCornerContribution {
            id: "web_browsers.corner",
            extensions: &PAGES,
            icon: "globe",
            tooltip_key: "web_browsers.default",
            command: OPEN_DEFAULT,
            menu: None,
            rows: Some(Arc::new(menu::OpenIn(Arc::clone(&known)))),
        });
        ctx.contribute(ListedMenuItems {
            id: LISTED,
            icon: Some("globe"),
            places: &[MenuPlace::TreeFile, MenuPlace::Tab, MenuPlace::Editor],
            section: MenuSection::OpenIn,
            list: Arc::new(menu::OpenIn(Arc::clone(&known))),
        });
        let listing = Arc::clone(&known);
        ctx.contribute(Answers::of::<InstalledBrowsers>(move |_, _| {
            let mut known = kernel::sync::Locked::locked(&*listing);
            known.listed().map(|list| {
                list.iter()
                    .map(|b| BrowserChoice {
                        id: b.browser.id.clone(),
                        name: b.browser.name.clone(),
                        default: b.browser.default,
                        icon: b.icon,
                    })
                    .collect()
            })
        }));
        let opening = Arc::clone(&known);
        ctx.contribute(Answers::of::<OpenInBrowser>(move |asked, _| {
            kernel::sync::Locked::locked(&*opening).open(asked.page, asked.browser);
            true
        }));
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;

i18n::module_texts!();
