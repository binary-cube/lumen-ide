//! "Open Remote Project…", a wizard (a tab) in three steps:
//!
//! 1. **The connection**: protocol, server, sign-in (the password masked, an eye to show
//!    it). "Continue" connects — an unknown server's key / certificate shows its
//!    fingerprint for the user to trust first.
//! 2. **The folder on the server**: browsed from where the user lands (up, into a folder),
//!    the files shown dimmed to recognize the project; "Choose this folder".
//! 3. **What comes down**: the project's tree with checkboxes (unchecked: never transferred;
//!    folders open on demand), the exclusions listed with their full paths; the name, the
//!    local folder, where the connection and its secret are kept. "Connect and download":
//!    the project comes down in parallel (its progress shown), the connection is saved and
//!    the local copy opens.
//!
//! Browsing keeps one session open on its own thread (`remote-browse`).
//!
//! **Editing** a remote project's connection ([`EditConnection`]) is the same form,
//! prefilled with what's saved: every field editable but the project's folder (its local
//! copy, open as the project: shown with why it stays); the password never shown — left
//! empty, the kept one stays (the keychain, the vault). "Test Connection" signs in and says
//! how it went, "Continue" browses from the saved folder, "Save" keeps it all (from any
//! step) and reconnects the project if it's open, what still transfers asked about first.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use reactive::Store;
use remote::{Mode, Protocol, RemoteEntry, SavedIn, SecretsIn, WriteAs};
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Check, Ctx, Tone, radius};
use ui_components::{
    AppRequest, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::{TextInput, TextInputStyle, draw_text};

pub(crate) use crate::application::wizard::{
    AuthKind, Choices, Ended, FIELDS, Field, Form, Node, PROTOCOLS, Said, Step, Wizard,
    WizardMessage, explain, join, parent,
};
use crate::config::Saved;
use crate::views::paint::{Column, Pen};

mod browser;
mod fields;
mod lists;
mod owner;
mod paint;
mod rows;
mod sizes;
mod steps;
mod suggestions;
mod view;
use owner::Account;
use sizes::*;

/// The extension of the wizard's tab.
pub const EXTENSION: &str = "view-remote-connect";

#[derive(Debug)]
pub(crate) struct ConnectProvider;

impl ViewerProvider for ConnectProvider {
    fn id(&self) -> &'static str {
        "remote.connect"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ConnectView::new()))
    }
}

/// What the form edits: a saved connection (its project's), prefilled; the view's data.
#[derive(Debug, Clone)]
pub struct EditConnection {
    pub saved: Saved,
}

/// The controls before the text fields (see [`ConnectView::with_controls`]): the open
/// list, the step's scrollbar.
const FIELD_PARTS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Field(Field),
    Protocol(usize),
    Auth(AuthKind),
    SavedIn(SavedIn),
    /// How the project is worked on: a local copy kept in sync, or on the server.
    Mode(Mode),
    /// Uploads / downloads at once for this connection (`None`: as in the settings).
    Uploads(Option<usize>),
    Downloads(Option<usize>),
    /// Moves and deletions made here go to the server too (on / off).
    Moves,
    /// A save uploads at once (on / off).
    AutoUpload,
    SecretsIn(SecretsIn),
    Eye,
    /// Stops connecting / downloading (the wizard stays).
    Cancel,
    /// The local folder: the system's picker.
    Browse,
    /// A folder suggested for the field being typed (the local copy's, the server's).
    Suggestion(usize),
    Next,
    Back,
    Up,
    Choose,
    /// Editing: signs in with what's typed (the result said in the footer).
    Test,
    /// Editing: keeps the connection (from any step).
    Save,
    /// An exclusion's × in the list.
    Unexclude(usize),
    /// Who files written belong to: the server's way, the project folder's, chosen.
    WriteAs(usize),
    /// The chosen owner's / group's list.
    Account(Account),
    Connect,
}

/// The wizard as drawn: its text fields and their focus, the lists' keys, what the mouse is
/// over, where things were drawn. What it shows and waits for is its model ([`Wizard`]).
pub struct ConnectView {
    wizard: Store<Wizard>,
    /// Its text fields, in [`FIELDS`]' order (their places among its controls follow it).
    inputs: [(Field, TextInput); FIELDS.len()],
    /// The model's outputs as last taken: the texts put in, the kept password, the end, the
    /// step, the folder shown, the folders read, the field found wrong.
    seen: Seen,
    /// The keyboard is on the listing / tree (steps 2, 3).
    on_list: bool,
    /// The step's lists (the listing, the tree: their rows chosen, under the mouse), what
    /// their rows are drawn with, where they are in the step.
    lists: rows::Lists,
    colors: rows::RowColors,
    list_place: lists::ListPlace,
    /// The scale it was drawn at, and whether it had the keys.
    scale: f32,
    has_keys: bool,
    /// Folders completing the focused field's typed path (the local copy's, the server's:
    /// full paths), the one chosen with ↑ ↓, and where the field is (the list opens under it).
    suggestions: Vec<String>,
    suggested: Option<usize>,
    completed_field: Rect,
    /// The owner's / group's list, open from its field; where their fields are.
    picker: ui_components::picker::Picker,
    picking: Option<Account>,
    account_fields: Vec<(Account, Rect)>,
    scroll: f32,
    /// How far the step scrolls (measured when painted), and its scrollbar.
    max_scroll: f32,
    bar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`ConnectView::with_controls`]).
    controls: Controls,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    /// Where the folder picker starts, worked out in the background.
    browsing: ui_components::deferred::Deferred,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Who the model wakes as a download goes.
    wake: kernel::WakeSlot,
}

/// The model's outputs as the view last took them (each by its stamp).
#[derive(Debug, Default)]
struct Seen {
    fills: reactive::Generation,
    kept: reactive::Generation,
    ended: reactive::Generation,
    step: reactive::Generation,
    current: reactive::Generation,
    folders: reactive::Generation,
    local: reactive::Generation,
    invalid: reactive::Generation,
}

impl std::fmt::Debug for ConnectView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the secret.
        f.debug_struct("ConnectView").field("step", &self.step()).finish_non_exhaustive()
    }
}

impl Default for ConnectView {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectView {
    /// Its controls, the topmost first, with their state of use: an open list over
    /// everything, the step's scrollbar, the text fields ([`fields::FormField`], one of them
    /// always focused: a press beside them leaves it the keys). The wizard moves the focus
    /// itself (Tab and the arrows walk the step's fields, a step given focuses one), and asks
    /// the open list and the path's suggestions first; what a field typed is followed after.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut shown = self.inputs.each_ref().map(|(field, _)| self.in_step(*field)).into_iter();
        let edited = std::cell::Cell::new(None);
        let answer = {
            let hits = &self.hits;
            let mut fields = self.inputs.each_mut().map(|(field, input)| fields::FormField {
                field: *field,
                input,
                hits,
                in_step: shown.next().unwrap_or(false),
                edited: &edited,
            });
            let [f0, f1, f2, f3, f4, f5, f6, f7, f8] = &mut fields;
            let mut step = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
            let mut parts: [&mut dyn Control; FIELD_PARTS + FIELDS.len()] =
                [&mut self.picker, &mut step, f0, f1, f2, f3, f4, f5, f6, f7, f8];
            f(&mut self.controls, &mut parts)
        };
        if let Some(field) = edited.get() {
            self.edited(field);
        }
        answer
    }

    /// The field with the keys (the form's first before any is given them).
    fn focused(&self) -> Field {
        let at = self.controls.focused().and_then(|i| i.checked_sub(FIELD_PARTS));
        at.and_then(|i| self.inputs.get(i)).map_or(Field::Host, |(field, _)| *field)
    }

    /// The keys given to `field`.
    fn focus(&mut self, field: Field) {
        let Some(at) = self.inputs.iter().position(|(f, _)| *f == field) else { return };
        self.with_controls(|c, parts| c.focus(parts, Some(FIELD_PARTS + at)));
    }

    /// The part that was pressed is a field (its place among the controls).
    fn is_field(part: usize) -> bool {
        part >= FIELD_PARTS
    }

    pub fn new() -> Self {
        Self::with(Wizard::default().with_folders(crate::local_folders()))
    }

    /// A wizard on `model` (the tests': its connectors, its stores).
    pub(crate) fn with(model: Wizard) -> Self {
        let mut inputs = FIELDS.map(|f| (f, TextInput::default()));
        for (field, input) in &mut inputs {
            match field {
                Field::Port => input.set_text("22"),
                Field::Secret => input.set_masked(true),
                _ => {}
            }
        }
        let wizard = Store::new(model);
        let wake = kernel::WakeSlot::default();
        let mut view = Self {
            wizard,
            inputs,
            seen: Seen::default(),
            on_list: false,
            lists: Default::default(),
            colors: Default::default(),
            list_place: Default::default(),
            scale: 1.0,
            has_keys: false,
            suggestions: Vec::new(),
            suggested: None,
            completed_field: Rect::default(),
            picker: Default::default(),
            picking: None,
            account_fields: Vec::new(),
            scroll: 0.0,
            max_scroll: 0.0,
            bar: Default::default(),
            controls: Controls::sticky(),
            hits: Vec::new(),
            hover: None,
            action: None,
            browsing: Default::default(),
            waker: None,
            wake,
        };
        let inbox = view.wizard.inbox();
        view.tell(WizardMessage::Wire(inbox, view.wake.clone()));
        // The keys in the first field from the start.
        view.focus(Field::Host);
        view
    }

    /// The model put as a test says (`seed`), what it gives back taken.
    #[cfg(test)]
    pub(crate) fn seed(
        &mut self,
        seed: impl FnOnce(&mut Wizard, &mut reactive::Write) + Send + 'static,
    ) {
        self.tell(WizardMessage::Seed(Box::new(seed)));
    }

    /// A test's browsing session: what's asked of it, and how it answers.
    #[cfg(test)]
    pub(crate) fn fake_session(
        &mut self,
    ) -> (
        std::sync::mpsc::Receiver<crate::application::wizard::Request>,
        impl Fn(crate::application::wizard::Reply) + use<>,
    ) {
        // a stream: what the test's session is asked, in order.
        let (tx, requests) = std::sync::mpsc::channel();
        self.seed(move |w, _| w.attach_session(tx));
        let (number, inbox) = (self.model().session_number(), self.wizard.inbox());
        (requests, move |reply| {
            inbox.send(WizardMessage::Browsed(number, reply));
        })
    }

    /// The wizard's state.
    fn model(&self) -> &Wizard {
        self.wizard.model()
    }

    pub fn step(&self) -> Step {
        *self.model().step.get()
    }

    fn form_choices(&self) -> &Choices {
        self.model().choices.get()
    }

    fn status(&self) -> Option<(String, Tone)> {
        self.model().status.get().as_ref().map(|(text, said)| {
            let tone = match said {
                Said::Neutral => Tone::Neutral,
                Said::Success => Tone::Success,
                Said::Danger => Tone::Danger,
            };
            (text.clone(), tone)
        })
    }

    fn tree(&self) -> &[Node] {
        self.model().tree.get()
    }

    fn listing(&self) -> &[RemoteEntry] {
        self.model().listing.get()
    }

    fn current(&self) -> &str {
        self.model().current.get()
    }

    fn root(&self) -> &str {
        self.model().root.get()
    }

    #[cfg(test)]
    fn excluded(&self) -> &std::collections::BTreeSet<String> {
        self.model().excluded.get()
    }

    fn invalid(&self) -> Option<Field> {
        *self.model().invalid.get()
    }

    /// Connecting, listing, downloading or saving.
    fn busy(&self) -> bool {
        self.model().busy()
    }

    /// What its fields hold now.
    fn form(&self) -> Form {
        Form::new(self.inputs.iter().map(|(f, input)| (*f, input.text().to_owned())))
    }

    /// `message` to the model, applied now; what it gives back taken.
    fn tell(&mut self, message: WizardMessage) {
        self.wizard.send(message);
        self.wizard.drain();
        self.take_model();
    }

    /// What the model gives back, taken once each: the texts it puts in the fields, the kept
    /// password (in its field if that's still empty), how it ended, a new step or folder,
    /// the folders read, the field found wrong.
    fn take_model(&mut self) {
        let fresh = |seen: &mut reactive::Generation, now: reactive::Generation| {
            std::mem::replace(seen, now) != now
        };
        let m = self.wizard.model();
        let (fills, kept, ended) = (m.fills.stamp(), m.kept.stamp(), m.ended.stamp());
        let (step, current) = (m.step.stamp(), m.current.stamp());
        let (folders, local, invalid) =
            (m.server_folders.stamp(), m.local_folders.stamp(), m.invalid.stamp());
        if fresh(&mut self.seen.fills, fills) {
            for (field, text) in self.model().fills.get().clone() {
                self.input_mut(field).set_text(&text);
            }
        }
        if fresh(&mut self.seen.kept, kept)
            && let Some(secret) = self.model().kept.get().clone()
            && self.input(Field::Secret).text().is_empty()
        {
            self.input_mut(Field::Secret).set_text(secret.expose());
        }
        if fresh(&mut self.seen.ended, ended) {
            self.action = match self.model().ended.get().clone() {
                Some(Ended::Closed) => Some(ViewerAction::Close),
                Some(Ended::Opened(local)) => {
                    Some(ViewerAction::Request(AppRequest::OpenProject(local)))
                }
                None => self.action.take(),
            };
        }
        if fresh(&mut self.seen.step, step) {
            self.stepped();
        }
        if fresh(&mut self.seen.current, current) {
            // Gone into another folder: its listing has the keys.
            self.suggestions.clear();
            self.on_list = true;
            self.lists.new_listing();
            self.scroll = 0.0;
        }
        if fresh(&mut self.seen.folders, folders)
            && self.step() == Step::Folder
            && self.focused() == Field::Path
            && !self.on_list
        {
            self.suggest_server();
        }
        if fresh(&mut self.seen.local, local) {
            self.local_folders_read();
        }
        if fresh(&mut self.seen.invalid, invalid)
            && let Some(field) = self.invalid().filter(|f| self.fields().contains(f))
        {
            self.focus(field);
            self.on_list = false;
        }
    }

    /// A new step shown: from its top, the keys on its first part.
    fn stepped(&mut self) {
        self.scroll = 0.0;
        self.lists = rows::Lists::default();
        self.suggestions.clear();
        match self.step() {
            Step::Connection => {
                self.on_list = false;
                self.focus(Field::Host);
            }
            Step::Folder => self.on_list = true,
            Step::Contents => {
                self.focus(Field::Name);
                self.on_list = true;
            }
        }
    }

    /// The form shows `saved` to edit it: every field as kept (the password read in the
    /// background and put in, masked; left empty, the kept one stays), its identity kept.
    pub fn edit(&mut self, saved: Saved) {
        self.tell(WizardMessage::Edit(saved));
        self.focus(Field::Host);
    }

    /// The form edits a saved connection.
    pub fn editing(&self) -> bool {
        self.model().editing.get().is_some()
    }

    fn input(&self, field: Field) -> &TextInput {
        self.inputs.iter().find(|(f, _)| *f == field).map_or(&self.inputs[0].1, |(_, i)| i)
    }

    fn input_mut(&mut self, field: Field) -> &mut TextInput {
        let i = self.inputs.iter().position(|(f, _)| *f == field).unwrap_or(0);
        &mut self.inputs[i].1
    }

    fn value(&self, field: Field) -> String {
        self.input(field).text().trim().to_owned()
    }

    /// The fields of the current step, in their order.
    fn fields(&self) -> Vec<Field> {
        FIELDS.into_iter().filter(|f| self.in_step(*f)).collect()
    }

    /// `field` is one of the current step's.
    fn in_step(&self, field: Field) -> bool {
        self.model().in_step(field)
    }

    /// Types `text` into the focused field.
    pub fn type_text(&mut self, text: &str) {
        if self.on_list && self.step() != Step::Connection {
            if text == " " && self.step() == Step::Contents {
                self.tick_chosen();
            }
            return;
        }
        // The focused field takes it, when it's the step's.
        self.with_controls(|c, parts| c.text(parts, text));
    }

    fn edited(&mut self, field: Field) {
        let form = self.form();
        self.tell(WizardMessage::Edited(field, form));
        match field {
            Field::Local => self.suggested = None,
            Field::Path => self.suggest_server(),
            _ => {}
        }
    }

    /// Stops what's going on: a download is cancelled (what came stays, the connection
    /// isn't saved), a connection or a listing is no longer waited for. The wizard stays,
    /// to change something and try again.
    fn stop(&mut self) {
        self.tell(WizardMessage::Stop);
    }

    fn focus_next(&mut self, step: isize) {
        let fields = self.fields();
        if fields.is_empty() {
            return;
        }
        let focused = self.focused();
        let at = fields.iter().position(|f| *f == focused).unwrap_or(0) as isize;
        let to = at + step;
        // Steps 2, 3: before the first field / past the last one, the listing / tree.
        if self.step() != Step::Connection && (to < 0 || to >= fields.len() as isize) {
            self.on_list = true;
            return;
        }
        self.focus(fields[to.rem_euclid(fields.len() as isize) as usize]);
    }

    fn select_protocol(&mut self, index: usize) {
        let port = self.value(Field::Port);
        self.tell(WizardMessage::Protocol { index, port });
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }
}

/// The fonts the last step draws with: its labels, the small ones, the paths.
struct Fonts {
    ui: text_layout::Font,
    small: text_layout::Font,
    mono: text_layout::Font,
}

/// The footer's room left of its buttons: where it starts and ends, the footer, its middle.
#[derive(Clone, Copy)]
struct FooterBar {
    x0: f32,
    right: f32,
    rect: Rect,
    mid: f32,
}

#[cfg(test)]
#[path = "../../tests/unit/views/connect_view.rs"]
mod tests;
