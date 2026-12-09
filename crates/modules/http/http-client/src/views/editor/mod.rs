//! The visual editor of a request (plan 77l): its method, its URL
//! and Send on top; Params, Body, Auth, Headers, Scripts and Docs in tabs under them; its
//! latest response on the right. What it holds is the request's block of its `.http` file
//! ([`http_requests::draft`]): read on a worker when it opens, written back on a worker a
//! moment after each change (and before a Send) — the file stays a plain `.http` file.

mod form;
mod input;
mod layout;
mod paint;
mod parts;
mod run;
mod suggest;
mod web;

use std::sync::Arc;

use kernel::{Point, Rect};
use ui_components::control::{self, Controls, NOWHERE};
use ui_components::picker::{Picker, PickerItem};
use ui_components::tools::panel::KeyReach;
use ui_components::{
    MultilineField, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::TextInput;

pub use crate::application::request_file::{EditorData, POOL as THREAD};
use crate::application::request_file::{RequestFile, RequestMessage};
use crate::runs::RunId;
use crate::views::response_view::{Part, ResponseView};
pub use form::{AuthKind, BodyKind, Form, Table};
use reactive::{Seen, Store};

/// The extension its tab is opened by.
pub const EXTENSION: &str = "view-http-request";

/// Its tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Params,
    Body,
    Auth,
    Headers,
    Scripts,
    Docs,
    Settings,
}

impl Tab {
    pub const ALL: [Self; 7] = [
        Self::Params,
        Self::Body,
        Self::Auth,
        Self::Headers,
        Self::Scripts,
        Self::Docs,
        Self::Settings,
    ];

    fn label_key(self) -> &'static str {
        match self {
            Self::Params => "http.tab_params",
            Self::Body => "http.tab_body",
            Self::Auth => "http.tab_auth",
            Self::Headers => "http.tab_headers",
            Self::Scripts => "http.tab_scripts",
            Self::Docs => "http.tab_docs",
            Self::Settings => "http.tab_settings",
        }
    }
}

/// Its texts of many lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Body,
    Variables,
    Pre,
    Post,
    Docs,
    Bulk,
}

/// What has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Title,
    Url,
    /// A table's row, its name or (`true`) its value.
    Cell(Table, usize, bool),
    Auth(usize),
    File,
    Timeout,
    ConnectTimeout,
    Area(Area),
}

/// A request's settings, on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Redirects,
    Cookies,
    History,
    Encoding,
}

/// What a press lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Field(Focus),
    Method,
    Send,
    /// Stop its run going.
    Cancel,
    /// A field emptied (its ×).
    Clear(Focus),
    Toggle(Setting),
    Tab(Tab),
    Check(Table, usize),
    Remove(Table, usize),
    FileToggle(usize),
    Add(Table),
    DeleteAll(Table),
    BodyKind,
    AuthKind,
    KeyPlace,
    Bulk,
    CopyUrl,
    Part(Part),
    DocsMode(bool),
}

/// Which list is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Method,
    Body,
    Auth,
    /// What a `{{` typed in a field offers: put in at `start`.
    Suggest(Focus, usize),
}

#[derive(Default)]
pub struct RequestEditor {
    /// The request's share of the width (0: the default), the line between it and the
    /// response, where they were last drawn.
    share: f32,
    splitter: Option<ui_components::Splitter>,
    split_area: Rect,
    /// Where the held separator's line was dragged to (physical pixels across).
    split_at: Option<f32>,
    /// Its parts' state of use (see [`RequestEditor::with_controls`]).
    controls: Controls,
    /// Where the mouse was last: the wheel goes to the part there (a list opened under a
    /// mouse that hasn't moved since is the wheel's).
    mouse: Option<Point>,
    data: Option<EditorData>,
    form: Option<Form>,
    /// Its file: the text, where the request is, the draft read, the environments, why a
    /// write didn't go ([`RequestFile`]); the draft, the place and the sends last taken.
    file: Store<RequestFile>,
    seen: (Seen, Seen, Seen),
    /// What the file's text offers after `{{`, read from it at the first `{{` typed (let go
    /// when the text changes).
    file_names: Option<std::sync::Arc<suggest::FileNames>>,
    tab: Option<Tab>,
    focus: Option<Focus>,
    /// The URL's text to choose once the form is read (focused before it was there).
    choose_url: bool,
    picker: Picker,
    picking: Option<Pick>,
    hits: Vec<(Rect, Hit)>,
    /// The buttons drawn by their icons alone (too narrow for their labels): their labels.
    tips: Vec<(Rect, String)>,
    /// The field the open list hangs from.
    anchor: Rect,
    hover: Option<Hit>,
    /// The parameters as text (`name=value` lines), while edited so.
    bulk: Option<MultilineField>,
    docs_preview: bool,
    part: Option<Part>,
    /// Its latest run's response, shown on the right.
    response: Option<(RunId, Part, ResponseView)>,
    generation: u64,
    /// The field pressed (what a drag selects in).
    dragging: Option<Focus>,
    action: Option<ViewerAction>,
    /// Its runs follow it (its paint's waker given them).
    pub(crate) waker_known: bool,
    /// What the list of suggestions shows.
    suggestions: Vec<suggest::Suggestion>,
}

impl std::fmt::Debug for RequestEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestEditor")
            .field("file", &self.data.as_ref().map(|d| &d.file))
            .field("index", &self.file.model().place.get().index)
            .finish_non_exhaustive()
    }
}

/// The open list, first among its parts (see [`RequestEditor::with_controls`]).
const LIST: usize = 0;
/// The form with the response beside it, last among them.
const FORM: usize = 2;

impl RequestEditor {
    /// Its parts, the topmost first, with their state of use: an open list over everything,
    /// the separator between the request and its response (once drawn), the form with the
    /// response beside it ([`parts`]). The keys are the first's that takes them: an open
    /// list's (not the suggestions': they leave them to the field typed in), else the form's.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn control::Control]) -> R,
    ) -> R {
        let mut controls = std::mem::take(&mut self.controls);
        let shared = std::cell::RefCell::new(self);
        let answer = {
            let mut list = parts::ListPart(&shared);
            let mut split = parts::SplitPart(&shared);
            let mut form = parts::FormPart(&shared);
            let mut parts: [&mut dyn control::Control; 3] = [&mut list, &mut split, &mut form];
            crate::views::parts::keys_to_first(&mut controls, &mut parts);
            let answer = f(&mut controls, &mut parts);
            crate::views::parts::keys_to_first(&mut controls, &mut parts);
            answer
        };
        shared.into_inner().controls = controls;
        answer
    }

    fn tab(&self) -> Tab {
        self.tab.unwrap_or(Tab::Params)
    }

    fn part(&self) -> Part {
        self.part.unwrap_or(Part::Body)
    }

    /// The response's parts shown as tabs: the latest run's (all but Preview while none).
    fn shown_parts(&self) -> Vec<Part> {
        let state =
            self.response.as_ref().zip(self.data.as_ref()).and_then(|((id, _, _), data)| {
                data.runs.with_shown(|s| {
                    crate::application::runs_query::run(s.runs.get(), *id)
                        .map(|run| run.state.clone())
                })
            });
        match state {
            Some(state) => Part::of(&state),
            None => Part::ALL.into_iter().chain([Part::Tests]).collect(),
        }
    }

    /// `message` to the file's model, applied now.
    pub(super) fn tell(&mut self, message: RequestMessage) {
        self.file.send(message);
        self.file.drain();
    }

    /// The request as the file has it now: its text, its index, its label.
    pub(super) fn place(&self) -> &crate::application::request_file::Place {
        self.file.model().place.get()
    }

    /// The run going for it, if one is.
    fn running(&self) -> Option<RunId> {
        let data = self.data.as_ref()?;
        let (file, label) = (&data.file, self.place().label.as_deref()?);
        data.runs.with_shown(|s| {
            crate::application::runs_query::running_for(s.runs.get(), (file, label))
        })
    }

    /// What a `{{` typed before the caret of `focus` offers, listed (nothing: closed).
    fn suggest(&mut self, focus: Focus) {
        // A field of one line or many (a body, a script): only what's typed after `{{` taken
        // (not the field's whole text).
        let typed = |text: &str, cursor: usize| {
            suggest::typed(text, cursor).map(|(start, prefix)| (start, prefix.to_owned()))
        };
        let open = match focus {
            Focus::Area(area) => match self.area(area) {
                Some(field) => typed(field.text(), field.cursor()),
                None => return,
            },
            _ => match self.input(focus) {
                Some(input) => typed(input.text(), input.cursor()),
                None => return,
            },
        };
        let Some((start, prefix)) = open else {
            if matches!(self.picking, Some(Pick::Suggest(..))) {
                self.picker.close();
                self.picking = None;
            }
            return;
        };
        let Some(data) = self.data.clone() else { return };
        let environment = data.runs.with_shown(|s| s.environment(&data.file));
        let answer = |request: &str| -> crate::assist::Answer {
            let outcome = data.runs.latest(&data.file, request)?;
            let headers = outcome.response.headers.iter().map(|h| h.name.clone()).collect();
            Some((headers, outcome.json.clone()))
        };
        let file = std::sync::Arc::clone(self.file_names.get_or_insert_with(|| {
            std::sync::Arc::new(suggest::FileNames::of(&self.file.model().place.get().text))
        }));
        self.suggestions = suggest::suggestions(
            &prefix,
            (
                &self.file.model().environments.get().clone().unwrap_or_default(),
                environment.as_deref(),
            ),
            (&file, &answer),
        );
        if self.suggestions.is_empty() {
            self.picker.close();
            self.picking = None;
            return;
        }
        let items = self
            .suggestions
            .iter()
            .map(|s| PickerItem {
                label: s.label.clone(),
                detail: s.detail.clone(),
                ..PickerItem::default()
            })
            .collect();
        self.picker.open_suggestions(items, None, true);
        self.picking = Some(Pick::Suggest(focus, start));
    }

    /// A change typed: the draft written a moment after the last one.
    fn changed(&mut self) {
        let Some(draft) = self.form.as_ref().map(Form::draft) else { return };
        self.tell(RequestMessage::Edited(draft));
    }

    /// The request as the form has it written now (on a worker); then run, if `send`.
    fn save(&mut self, send: bool) {
        let Some(draft) = self.form.as_ref().map(Form::draft) else { return };
        self.tell(RequestMessage::Edited(draft));
        self.tell(RequestMessage::SaveNow { send });
    }

    /// A change waiting to be written, or a write going on.
    pub fn unsaved(&self) -> bool {
        self.file.model().unsaved()
    }

    /// What's changed and not written yet written now (the tab closing, another write of
    /// its file waiting).
    pub fn flush(&mut self) {
        if self.file.model().unsaved() {
            self.tell(RequestMessage::SaveNow { send: false });
        }
    }

    /// A change typed into it, as its form tells it (tests of whoever holds it).
    #[cfg(test)]
    pub(crate) fn edited(&mut self, draft: http_requests::draft::Draft) {
        self.tell(RequestMessage::Edited(draft));
    }

    /// The file read again.
    #[cfg(test)]
    fn load(&mut self) {
        self.tell(RequestMessage::Reload);
    }

    /// The file read again (written from beside it: the request renamed, another moved),
    /// when it holds nothing unwritten: what's waiting is kept, and its write finds the
    /// block changed and reads it again, said.
    pub fn reread(&mut self) {
        if !self.unsaved() {
            self.tell(RequestMessage::Reload);
        }
    }
}

impl Viewer for RequestEditor {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn web(&self) -> Option<&dyn ui_components::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_components::WebView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<EditorData>() else { return };
        self.data = Some(data.clone());
        // Its file on the module's disk.
        if self.form.is_none() {
            self.file = Store::new(RequestFile::new(crate::files()));
        }
        self.tell(RequestMessage::Open(data.clone()));
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.file.set_waker(&ctx.waker);
        if let (Some(data), Some(waker)) = (&self.data, &ctx.waker)
            && !self.waker_known
        {
            data.runs.follow(waker);
            self.waker_known = true;
        }
        self.take_work();
        self.paint_editor(ctx.lend());
        self.frames().ask(ctx.scene, "http-request");
    }

    fn poll(&mut self) -> bool {
        let mut changed = self.take_work();
        let generation = self.data.as_ref().map_or(0, |d| d.runs.with_shown(|s| s.generation()));
        if generation != self.generation {
            self.generation = generation;
            self.follow_response();
            changed = true;
        }
        if let Some((_, _, view)) = self.response.as_mut() {
            changed |= view.poll();
        }
        changed
    }

    /// The wheel to the part under the mouse.
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let at = self.mouse.unwrap_or(NOWHERE);
        self.with_controls(|c, parts| c.scroll(parts, at, (dx, dy))).is_some()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.dragging = None;
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.mouse = Some(p);
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    /// An edit command (⌘A, cut, undo, redo) for the part with the keys.
    fn command(&mut self, id: &str) -> bool {
        let id = if id == "select-all" { "select_all" } else { id };
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        // An OAuth sign-in's page, asked for by its run.
        if let Some(asked) = self.data.as_ref().and_then(|d| d.runs.take_asked()) {
            return Some(asked);
        }
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

/// The editor's tab.
#[derive(Debug, Default)]
pub struct EditorProvider;

impl ViewerProvider for EditorProvider {
    fn id(&self) -> &'static str {
        "http-request"
    }

    fn kind(&self, path: &std::path::Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &std::path::Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(RequestEditor::default()))
    }
}

/// `area` (a page over a pane) without the part a splitter's `handle` overlaps on its near
/// side: its left edge (or top, the panes stacked) moved past the handle.
pub(crate) fn past_handle(
    area: Rect,
    handle: Rect,
    orientation: ui_components::splitter::Orientation,
) -> Rect {
    use ui_components::splitter::Orientation;
    if handle.size.width <= 0.0 || area.intersect(&handle).is_none() {
        return area;
    }
    match orientation {
        Orientation::Vertical => {
            let left = handle.max_x().min(area.max_x());
            Rect::new((left, area.min_y()), (area.max_x() - left, area.size.height))
        }
        Orientation::Horizontal => {
            let top = handle.max_y().min(area.max_y());
            Rect::new((area.min_x(), top), (area.size.width, area.max_y() - top))
        }
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../../tests/unit/views/editor/mod.rs"]
mod tests;
