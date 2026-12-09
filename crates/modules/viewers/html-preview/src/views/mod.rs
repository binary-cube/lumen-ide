//! The page's view: the page over its area (the host's engine, as chosen), a word in its place
//! when it couldn't be made; its corner's buttons (the engine ▾, the scripts, "Open In ▾"),
//! their menus made from what the host told at their click (the engines here, the browsers
//! found). Its state is its model's ([`Preview`]).

mod capabilities;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use contracts::browsers::{InstalledBrowsers, OpenInBrowser};
use html_preview_domain::{Choices, EngineChoice};
use kernel::Rect;
use ui_components::ds::{self, Ctx, Pen};
use ui_components::sleep::{PageSleep, SleepCommand, SleepPlace, Taken};
use ui_components::{Viewer, ViewerAction, ViewerPaint, WithHost};

use crate::application::{Facts, PageState, Preview};
use crate::sleeping::{LastChange, NO_PAGE, PAGES};

/// What's chosen for each page, kept while the app runs (a page reopened as it was left).
// shared with workers: not by them — the module's provider and its views, all on the UI
// thread; a `Mutex` because the provider is a contribution (`Send + Sync`).
pub type Chosen = Arc<Mutex<HashMap<PathBuf, Choices>>>;

/// The host's answers the corner's menus read (told at their button's click).
// shared with workers: not by them — a view and the job it hands the host, both run on the
// UI thread.
type Told = Arc<Mutex<Facts>>;

/// The corner's buttons' ids, and their menus' rows' prefixes.
pub(crate) const ENGINE: &str = "html_preview.engine";
pub(crate) const SCRIPTS: &str = "html_preview.scripts";
pub(crate) const RELOAD: &str = "html_preview.reload";
pub(crate) const OPEN_IN: &str = "html_preview.open_in";
pub(crate) const ENGINE_OWN: &str = "html_preview.engine.own";
pub(crate) const ENGINE_SYSTEM: &str = "html_preview.engine.system";
/// A browser's row: its id after it (none: the default one).
pub(crate) const OPEN_WITH: &str = "html_preview.open_with:";

/// A page's preview (see the module's doc).
pub struct HtmlPreview {
    preview: Preview,
    area: Rect,
    told: Told,
    chosen: Chosen,
    action: Option<ViewerAction>,
    /// Its part of the sleeping (the shared one of a web page's view).
    sleep: PageSleep,
    /// When its page was last made or acted on.
    quiet: Arc<LastChange>,
    /// Refusals to tell (it can't sleep now).
    notifications: Vec<workbench_model::Notification>,
}

impl std::fmt::Debug for HtmlPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlPreview").field("state", &self.preview.state()).finish_non_exhaustive()
    }
}

impl HtmlPreview {
    pub fn new(path: &std::path::Path, chosen: Chosen) -> Self {
        let choices = kernel::sync::Locked::locked(&*chosen).get(path).copied().unwrap_or_default();
        let name = path.with_extension("").to_string_lossy().into_owned();
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(|e| html_preview_domain::PAGES.iter().find(|p| p.eq_ignore_ascii_case(e)))
            .copied()
            .unwrap_or(html_preview_domain::PAGES[0]);
        let key = format!("page-{:x}", kernel::id::new_uuid());
        Self {
            preview: Preview::new(path, choices),
            area: Rect::default(),
            told: Told::default(),
            chosen,
            action: None,
            sleep: PageSleep::new(&PAGES, (key, None), SleepPlace::Editor { name, extension }),
            quiet: Arc::default(),
            notifications: Vec::new(),
        }
    }

    /// Acted on by the user: its time left alone starts again.
    fn touch(&self) {
        self.sleep.touch();
        self.quiet.now();
    }

    /// The page made again (another id), as asked or once woken.
    fn remade(&mut self) {
        self.sleep.page_remade();
        self.quiet.now();
    }

    /// The sleeping told what keeps it awake: no page shown.
    fn tell_veto(&self) {
        let shown = self.preview.state() == PageState::Shown;
        self.sleep.part().set_veto((!shown).then_some(NO_PAGE));
    }

    /// What's chosen kept for the page (reopened as it's left).
    fn keep_choices(&self) {
        let mut chosen = kernel::sync::Locked::locked(&*self.chosen);
        chosen.insert(self.preview.path().to_path_buf(), self.preview.choices());
    }

    /// The host asked for the engines here and the browsers found, for the menus.
    fn ask_facts(&mut self) {
        let told = Arc::clone(&self.told);
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            let engines = host.web_engines();
            let browsers = host.ask(InstalledBrowsers).flatten();
            let mut facts = kernel::sync::Locked::locked(&*told);
            facts.engines = engines;
            // Not answered (being looked for): the last list kept.
            if browsers.is_some() {
                facts.browsers = browsers;
            }
        })));
    }

    /// The page opened in the browser known by `id` (`None`: the default one).
    fn open_in(&mut self, id: Option<String>) {
        let page = self.preview.path().to_path_buf();
        // Nobody finds the browsers: the system's default, by the app (it needs no partner).
        if !workbench_model::presence::request::<OpenInBrowser>() {
            self.action =
                Some(ViewerAction::Request(ui_components::AppRequest::OpenInBrowser(page)));
            return;
        }
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            host.ask(OpenInBrowser { page, browser: id });
        })));
    }

    /// The engine chosen, kept; its page made again if it's another.
    fn choose(&mut self, engine: EngineChoice) {
        if self.preview.choose_engine(engine) {
            self.remade();
        }
        self.keep_choices();
    }
}

impl Viewer for HtmlPreview {
    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.area = ctx.bounds;
        if let Some(waker) = &ctx.waker {
            self.sleep.part().give_waker(waker);
        }
        self.sleep.part().focus(ctx.focused);
        // Asleep, its picture's copy not made yet: a frame (the renderer makes it then).
        if self.sleep.copy_waits() {
            ctx.scene.want_frame(kernel::time::now(), "html-preview");
        }
        // Asleep or coming back: its picture and its card in its page's place.
        if self.sleep.paint(&mut ctx) {
            return;
        }
        if self.preview.state() != PageState::Failed {
            return;
        }
        // No engine could make it: said in its place, the corner's "Open In ▾" beside it.
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        let mut pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        let (title, detail) =
            (i18n::t("html_preview.failed"), i18n::t("html_preview.failed_detail"));
        ds::empty_state(&mut pen, ctx.bounds, (&title, Some(&detail)));
    }

    fn poll(&mut self) -> bool {
        // An engine chosen for its page elsewhere (the tab's "Open In ›"): followed.
        let wanted =
            kernel::sync::Locked::locked(&*self.chosen).get(self.preview.path()).map(|c| c.engine);
        if let Some(engine) = wanted
            && self.preview.choose_engine(engine)
        {
            self.remade();
        }
        let changed = match self.sleep.take_orders() {
            Taken::Nothing => false,
            Taken::Falling => true,
            Taken::Woken => {
                self.preview.reload();
                self.remade();
                true
            }
        };
        self.tell_veto();
        changed
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notifications)
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(done) = self.sleep.command(id) {
            return match done {
                SleepCommand::Woke(woke) => {
                    if woke {
                        self.preview.reload();
                        self.remade();
                    }
                    woke
                }
                SleepCommand::Sleeps(changed) => changed,
                // Never silently nothing: why it can't, told.
                SleepCommand::Refused(refusal) => {
                    self.notifications.push(refusal);
                    true
                }
            };
        }
        self.touch();
        match id {
            ENGINE | OPEN_IN => self.ask_facts(),
            SCRIPTS => {
                self.preview.toggle_scripts();
                self.keep_choices();
                self.remade();
            }
            RELOAD => {
                self.preview.reload();
                self.remade();
            }
            ENGINE_OWN => self.choose(EngineChoice::Own),
            ENGINE_SYSTEM => self.choose(EngineChoice::System),
            _ => {
                let Some(browser) = id.strip_prefix(OPEN_WITH) else { return false };
                self.open_in((!browser.is_empty()).then(|| browser.to_owned()));
            }
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    /// Opened in a project: its sleeping's (its states on that project's bus only), and its
    /// page served from it.
    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<ui_components::Restored>() else { return };
        self.sleep.part().set_project(data.id);
        self.preview.set_project(data.project.as_deref());
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn web(&self) -> Option<&dyn ui_components::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_components::WebView> {
        Some(self)
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
