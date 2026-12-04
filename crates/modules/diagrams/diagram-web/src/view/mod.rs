//! A `.drawio` file's draw.io tab. While draw.io isn't installed it offers the download
//! (its size, its version, the attribution; then its progress and Stop; offline or failed,
//! why, and Retry), as the language servers' bar does. Once it is, our page around draw.io
//! fills the tab ([`WebPage`]: the app shows it while the tab is seen, lets it go when it
//! closes) and the two talk ([`crate::protocol`]).
//!
//! The file, its conversation with the page and what touches the disk are its model's
//! ([`crate::application::diagram_doc`]); the project's events about the file reach the
//! model's inbox. The view holds what drawing and the page need.
//! The theme's colors are worked out once per palette; a theme changed while the tab is
//! open makes the page anew (nothing unsaved), or after the next write. Left alone, it may
//! sleep ([`asleep`]).

mod asleep;
mod offer;
mod tab;
mod web;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use ui_components::ds::{self, Ctx};
use ui_components::{
    AppRequest, Palette, PressMods, Tip, ViewMemory, Viewer, ViewerAction, ViewerCursor,
    ViewerPaint, WebEvent, WebPage, WebSource,
};
use ui_kit::{draw_icon, draw_text};
use workbench_model::Notification;

use crate::application::diagram_doc::{self, DiagramDoc, DocMessage, Out};
use crate::install::{self, Status};
use crate::protocol::{Effect, Session};
use crate::theme::{self, Theme};
use crate::{file, package, page};
use reactive::Store;

pub use asleep::DIAGRAMS;
use asleep::{LastChange, Slumber};

/// The extension its tabs are opened by.
pub const EXTENSION: &str = "view-diagram-web";

pub use diagram_doc::FILE_THREAD;
use diagram_doc::LOOK_EVERY;

/// What its tab is opened with: the file, and its project's events (its changes on disk).
#[derive(Debug, Clone)]
pub struct OpenData {
    pub path: PathBuf,
    pub events: Option<kernel::EventBus>,
    /// The window's project (its sleeping is told there; its "Put to Sleep" is that
    /// window's).
    pub project: Option<kernel::ProjectId>,
}

/// The offer's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Download,
    Stop,
    Retry,
}

/// The palette's colors the theme is made from (compared at each paint: a few numbers).
type ThemeKey = [Rgba; 8];

fn theme_key(p: &Palette) -> ThemeKey {
    [
        p.editor_background,
        p.panel_background,
        p.window_background,
        p.text,
        p.text_muted,
        p.accent,
        p.border,
        p.popup_background,
    ]
}

pub struct DiagramWebView {
    /// The file, its conversation with the page, what touches the disk (its model).
    doc: Store<DiagramDoc>,
    /// The project's events followed (while it lives).
    subscriptions: Vec<kernel::Subscription>,
    wake: kernel::WakeSlot,
    /// The install as last looked at (its generation, what it said).
    seen: Option<u64>,
    status: Status,
    /// The page's identity (another: the page made anew).
    page_id: u128,
    /// Where its page stands: opening (a loader turns under it), drawn, or never to be.
    page: PageState,
    entry: Arc<str>,
    area: Rect,
    theme: Option<(ThemeKey, Theme)>,
    /// The theme changed while something was unsaved: the page is made anew after the write.
    reload_after_save: bool,
    /// Its tab isn't seen (another tab, a window hidden): the file isn't looked at, no frame
    /// is asked for it.
    hidden: bool,
    sends: Vec<(u128, String)>,
    /// An export waiting for where it goes (the system's Save dialog).
    export: Option<Vec<u8>>,
    actions: Vec<ViewerAction>,
    notifications: Vec<Notification>,
    buttons: Vec<(Rect, Button)>,
    hovered: Option<Button>,
    /// Its part of the sleeping (a tab with a file: [`Self::in_tab`]).
    sleep: Option<ui_components::sleep::SleepPart>,
    /// When the diagram last changed: how long it's been quiet.
    quiet: Arc<LastChange>,
    /// Where its page stands as it sleeps.
    slumber: Slumber,
}

impl Default for DiagramWebView {
    fn default() -> Self {
        Self {
            doc: Store::default(),
            subscriptions: Vec::new(),
            wake: kernel::WakeSlot::default(),
            seen: None,
            status: Status::Looking,
            page_id: kernel::id::new_uuid(),
            page: PageState::Opening,
            entry: Arc::from(""),
            area: Rect::default(),
            theme: None,
            reload_after_save: false,
            hidden: false,
            sends: Vec::new(),
            export: None,
            actions: Vec::new(),
            notifications: Vec::new(),
            buttons: Vec::new(),
            hovered: None,
            sleep: None,
            quiet: Arc::default(),
            slumber: Slumber::Awake,
        }
    }
}

impl std::fmt::Debug for DiagramWebView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramWebView")
            .field("path", &self.path())
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl DiagramWebView {
    /// The file shown.
    fn path(&self) -> Option<&PathBuf> {
        self.doc.model().path.get().as_ref()
    }

    /// The page's conversation.
    fn session(&self) -> &Session {
        self.doc.model().session()
    }

    /// A view of `file` (`None`: given later, by the command's data).
    pub fn for_file(file: Option<PathBuf>) -> Self {
        let mut view = Self::default();
        if let Some(file) = file {
            view.open(file, None);
        }
        view
    }

    /// `message` applied to the model now, and what it asks of the view done.
    fn tell(&mut self, message: DocMessage) {
        self.doc.send(message);
        self.take_doc();
    }

    /// A change to the conversation, through the model.
    fn change(&mut self, change: impl FnOnce(&mut Session) -> Vec<Effect> + Send + 'static) {
        self.tell(DocMessage::Session(Box::new(change)));
    }

    /// The file `path` shown from now on: read anew, its events followed.
    fn open(&mut self, path: PathBuf, events: Option<&kernel::EventBus>) {
        let config = self.theme.as_ref().map(|(_, th)| theme::config(th)).unwrap_or_default();
        self.doc.set_waker(&Some(self.wake.waker()));
        self.tell(DocMessage::Open { path, config });
        self.new_page();
        if let Some(events) = events {
            self.follow(events);
        }
    }

    /// The project's events about files: what concerns this one comes to the model's inbox.
    fn follow(&mut self, events: &kernel::EventBus) {
        self.subscriptions.clear();
        let inbox = self.doc.inbox();
        self.subscriptions.push(events.subscribe(move |e: &workspace::events::FilesWritten| {
            for path in &e.paths {
                inbox.send(DocMessage::DiskChanged(path.clone()));
            }
        }));
        let inbox = self.doc.inbox();
        self.subscriptions.push(events.subscribe(move |e: &workspace::events::FileRenamed| {
            inbox.send(DocMessage::Renamed { from: e.from.clone(), to: e.to.clone() });
        }));
    }

    /// The file read again.
    fn read(&mut self) {
        self.tell(DocMessage::Read);
    }

    /// The page made anew (another id): it asks for its configuration and the file again.
    fn new_page(&mut self) {
        // Made anew while falling asleep (a theme changed): it stays awake (the picture asked
        // of the old page would never come).
        if matches!(self.slumber, Slumber::Freezing(_)) {
            self.slumber = Slumber::Awake;
        }
        self.page_id = kernel::id::new_uuid();
        self.page = PageState::Opening;
        self.change(|session| {
            session.new_page();
            Vec::new()
        });
        self.reload_after_save = false;
        if let Some((_, theme)) = &self.theme {
            self.entry = Arc::from(page::entry(&i18n::locale(), theme.look()));
        }
    }

    /// What the conversation asks of the page and the tab, done.
    fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Send(text) => self.sends.push((self.page_id, text)),
                // The model's (it never comes here).
                Effect::Write(_) => {}
                Effect::Touched => self.touch(),
                Effect::Close => self.actions.push(ViewerAction::Close),
                Effect::OpenLink(url) => self.actions.push(ViewerAction::OpenLink(url)),
                Effect::SaveAs { name, bytes } => {
                    // Where it goes: asked with the system's dialog, beside the diagram.
                    self.export = Some(bytes);
                    let start = self.path().and_then(|p| p.parent()).map(Path::to_path_buf);
                    self.actions
                        .push(ViewerAction::Request(AppRequest::PickSavePath { start, name }));
                }
            }
        }
    }

    /// The file looked at, at most every [`LOOK_EVERY`] while the tab is shown: a change on
    /// disk is read (a tab made again from a session hears no events; a changed stamp is the
    /// only sign).
    fn look_at_file(&mut self) {
        self.tell(DocMessage::Look(kernel::time::now()));
    }

    /// What the model did, taken: what it asks of the page and the tab done, its notices
    /// shown. `true` if anything came.
    fn take_doc(&mut self) -> bool {
        let drained = self.doc.drain();
        let outs = self.doc.model().take_out();
        let any = drained.changed || !outs.is_empty();
        for out in outs {
            match out {
                Out::Effect(effect) => self.apply(vec![effect]),
                Out::Changed => self.quiet.now(),
                Out::Notice(notice) => self.notifications.push(notice),
            }
        }
        if self.reload_after_save && !self.session().dirty() {
            self.new_page();
        }
        any
    }
}

/// Where a view's page stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageState {
    /// Being made, its content not drawn yet.
    Opening,
    /// Its content drawn.
    Shown,
    /// It can't be made here (no web engine).
    Failed,
}

/// `text` on at most `max` lines, as many words on each as `fits` allows (at least one).
fn wrap(text: &str, max: usize, mut fits: impl FnMut(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let tried = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if current.is_empty() || fits(&tried) || lines.len() + 1 >= max {
            current = tried;
        } else {
            lines.push(std::mem::replace(&mut current, word.to_owned()));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

impl Viewer for DiagramWebView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn web(&self) -> Option<&dyn ui_components::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_components::WebView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<OpenData>() else { return };
        // Its own file (known from the tab's path): the project's events followed now.
        if self.path() == Some(&data.path) {
            if let Some(sleep) = &self.sleep {
                sleep.set_project(data.project);
            }
            if self.subscriptions.is_empty()
                && let Some(events) = &data.events
            {
                self.follow(events);
            }
            return;
        }
        // Another file given: shown in its place, unless this one has unsaved changes (they're
        // written first; the user opens the other again).
        if self.path().is_some() && self.session().dirty() {
            return;
        }
        self.open(data.path.clone(), data.events.as_ref());
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn poll(&mut self) -> bool {
        let installed = self.follow_install();
        let changed = self.take_doc() | installed;
        let slept = self.take_sleep_orders();
        self.tell_veto();
        changed | slept | !self.sends.is_empty() | !self.actions.is_empty()
    }

    fn hover(&mut self, p: Point) -> bool {
        let on = self.button_at(p);
        std::mem::replace(&mut self.hovered, on) != on
    }

    /// The Save dialog's answer for an export: written there on the worker; "Put to Sleep",
    /// "kernel::Wake Up".
    fn command(&mut self, id: &str) -> bool {
        if let Some(done) = self.sleep_command(id) {
            return done;
        }
        let Some(path) = id.strip_prefix("picked-save:") else { return false };
        let Some(bytes) = self.export.take() else { return false };
        self.tell(DocMessage::Export { path: PathBuf::from(path), bytes });
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        (!self.actions.is_empty()).then(|| self.actions.remove(0))
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.notifications)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn placed(&self) -> Option<&dyn ui_components::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_components::Placed> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

/// The tab closing with a write waiting (the page's latest text, not on disk yet): written
/// on the worker, never lost (a write under way finishes on its own).
impl Drop for DiagramWebView {
    fn drop(&mut self) {
        // Its picture (kept on the GPU till it's let go), let go with it.
        if let Slumber::Asleep { picture: Some(picture) } | Slumber::Waking(Some(picture)) =
            &self.slumber
        {
            picture.release();
        }
        if !self.session().dirty() {
            return;
        }
        let (Some(path), Some(xml)) = (self.path().cloned(), self.session().unsaved()) else {
            return;
        };
        let expected = self.session().on_disk();
        kernel::work::run(FILE_THREAD, move || {
            if let Err(e) = file::write_over(&path, &xml, expected.as_deref()) {
                tracing::warn!(error = %e, "a closed draw.io tab's diagram wasn't written");
            }
        });
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/view.rs"]
mod tests;
