//! The templates' manager, a tab of the editor: the templates listed on the left (grouped by
//! where they're kept, searched), the one chosen in the middle (its abbreviations,
//! description, languages, where it applies and where it's kept, its body in the code font
//! with a bar that writes places and variables), on the right how it would be put (an
//! example page's values, its places numbered in Tab's order). A change is saved after a
//! pause in typing; a built-in one is read only (duplicated to be changed). Its state is its
//! model's (`application::editing`); the view holds its fields and where it drew things.
//! Templates are exported and imported from it too (`exchange`), an import's clashes asked
//! in the form's place (`question`).

use std::sync::Arc;

use code_intelligence::templates::{TemplateData, TemplateLanguage};
use code_templates_domain::{EntryKey, Scope};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use ui_components::button_row::ButtonRow;
use ui_components::control::{Control, Controls, RowsAsked, RowsLane};
use ui_components::control::{Divider, ReadOnly};
use ui_components::picker::Picker;
use ui_components::search_field::SearchField;
use ui_components::splitter::{Orientation, Splitter, SplitterStyle};
use ui_components::tree_view::TreeView;
use ui_components::{MultilineField, ViewerAction};
use ui_kit::TextInput;

use crate::application::editing::{Draft, Manager, ManagerMessage};
use crate::state::State;

mod capabilities;
mod exchange;
mod languages;
mod list;
mod paint;
mod places;
mod question;
mod view;

/// What the user is told of `failure`: its kind in their words, with what the reader or the
/// disk said where only that tells what's wrong.
pub(super) fn failure_text(failure: &kernel::Failure) -> String {
    use kernel::FailureKind;
    let detail = failure.detail.as_str();
    match failure.kind {
        FailureKind::Missing => i18n::t("code_templates.failure_missing"),
        FailureKind::Denied => i18n::t("code_templates.failure_denied"),
        FailureKind::Invalid => i18n::tr!("code_templates.failure_invalid", detail = detail),
        FailureKind::TooLarge => i18n::t("code_templates.failure_too_large"),
        FailureKind::NotText => i18n::t("code_templates.failure_not_text"),
        FailureKind::Busy => i18n::t("code_templates.failure_busy"),
        FailureKind::Stopped => i18n::t("code_templates.failure_stopped"),
        FailureKind::Other => i18n::tr!("code_templates.failure_other", detail = detail),
    }
}

pub(crate) use list::RowKey;
use list::Rows;

/// The extension its tab is opened by.
pub const EXTENSION: &str = "view-code-templates";

/// The preview as made: for which body and language, the example's text and its places
/// (`None`: a body that can't be read).
type Preview = ((String, String), Option<(String, code_intelligence::Places)>);

/// What the manager's tab is opened with: the window's project, and a new template's body
/// and language ("Save Selection as Template…").
#[derive(Debug, Clone, Default)]
pub struct Opening {
    pub project: Option<std::path::PathBuf>,
    pub new: Option<(String, Option<String>)>,
}

/// Its parts' places (see [`ManagerView::with_controls`]): the places' and the languages'
/// lists first, over everything while open.
const PLACES: usize = 0;
const LANGUAGES: usize = 1;
const ROWS: usize = 2;
const SEARCH: usize = 3;
const ABBREVIATIONS: usize = 4;
const DESCRIPTION: usize = 5;
const BODY: usize = 6;
// 7, 8: the separators (the list's right edge, the preview's left one), known by nothing
// but their drag.

/// What the view drew that a click acts on (beside its parts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    /// "+": a new template.
    New,
    /// Beside it: templates brought in from a file.
    Import,
    /// An answer to an import's question (`None`: let it go).
    Settle(Option<code_templates_domain::Clash>),
    /// Where it applies: its list opened.
    Applies,
    /// Its languages: their list opened.
    Languages,
    /// Where it's kept.
    Kept(Scope),
    /// "Duplicate to change" (a built-in one).
    Duplicate,
}

/// What the body's bar writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Insert {
    Place,
    PlaceAround,
    Choice,
    End,
    Variable,
}

/// The manager's view.
pub struct ManagerView {
    store: Store<Manager>,
    state: Arc<State>,
    /// Whether a project is open (its place offered).
    project: bool,
    /// Templates written: the editor's catalogs read again (once each).
    seen_written: u64,
    /// The template whose values the fields show (its id, else where it's kept): another one
    /// chosen fills them again; its own saves don't.
    shown: Option<(Option<String>, Option<EntryKey>)>,
    seen_listed: Seen,
    rows: Rows,
    list: TreeView<RowKey>,
    /// Whether the rows were last listed for a search (every language open), and the
    /// languages already shown (a new one comes folded; the user's folds of the others kept).
    searched: bool,
    seen_languages: std::collections::HashSet<RowKey>,
    /// The separators beside the list and the preview, where a dragged one's line goes, and
    /// the widths they gave (logical pixels; the preview's `None`: by the room).
    edges: [Splitter; 2],
    edges_to: [Option<f32>; 2],
    widths: (f32, Option<f32>),
    /// Where it was drawn last, and its scale (a dragged separator's place turned into a width).
    laid: (Rect, f32),
    rows_asked: Option<RowsAsked>,
    search: SearchField,
    abbreviations: TextInput,
    description: TextInput,
    body: MultilineField,
    /// The list of its languages (those the loaded languages tell, several chosen), under
    /// its field, the field, and the languages listed in the list's order.
    languages: Picker,
    languages_field: Rect,
    languages_listed: Vec<String>,
    bar: ButtonRow<Insert>,
    /// The bar's buttons and their tooltips, made once.
    bar_items: Vec<ui_components::button_row::Item<Insert>>,
    /// The list of where it applies (anywhere, its language's places), under its field.
    places: Picker,
    /// The places' field, where the list opens.
    places_field: Rect,
    /// The places listed, in the list's order (`None`: anywhere).
    places_listed: Vec<Option<String>>,
    /// The body's places and variables outlined, worked out once per text.
    marks: (String, Vec<std::ops::Range<usize>>),
    /// The preview, made once per body and language: the example's text and its places.
    preview: Option<Preview>,
    /// Where it drew what a click acts on, the one under the mouse.
    hits: Vec<(Rect, Hit)>,
    hovered: Option<Point>,
    /// Where the "Variable ▾" menu goes, once asked.
    menu: Option<Rect>,
    /// The row a menu was opened on.
    menu_on: Option<EntryKey>,
    controls: Controls,
    action: Option<ViewerAction>,
    exchanging: exchange::Exchanging,
}

impl std::fmt::Debug for ManagerView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManagerView").finish_non_exhaustive()
    }
}

impl ManagerView {
    /// A manager of the global templates and the module's built-in ones (`state`: its
    /// catalogs read again after a write); a project's too once it's told the project's
    /// ([`Self::at_project`]).
    pub fn new(state: Arc<State>) -> Self {
        Self::over(state, None)
    }

    /// A manager over the files of the project at `root` (if any) and the global ones.
    fn over(state: Arc<State>, root: Option<&std::path::Path>) -> Self {
        let store = code_templates_infra::FsStore::new(root, storage::config_dir());
        Self::with_store((Arc::new(store), state), (root.is_some(), Arc::new(kernel::work::Pools)))
    }

    /// A manager over `store`'s files (`project`: they hold a project's), its work run by
    /// `runner`.
    pub(crate) fn with_store(
        (store, state): (Arc<dyn code_templates_domain::TemplateStore>, Arc<State>),
        (project, runner): (bool, Arc<dyn kernel::work::Runner>),
    ) -> Self {
        let built_in = (*state.built_in_listed()).clone();
        let mut model = Store::run_by(Manager::new(store, built_in), runner);
        model.send(ManagerMessage::Stale);
        let mut body = MultilineField::new("");
        body.set_code(Some(""));
        Self {
            store: model,
            state,
            project,
            seen_written: 0,
            shown: None,
            seen_listed: Seen::new(),
            rows: Rows::default(),
            list: TreeView::new(ui_components::list_view::ListLook {
                aligned_details: true,
                bar_beside: Some(paint::BAR_LANE),
                ..ui_components::list_view::ListLook::default()
            }),
            searched: false,
            seen_languages: std::collections::HashSet::new(),
            edges: [
                Splitter::new(SplitterStyle::default(), Orientation::Vertical),
                Splitter::new(SplitterStyle::default(), Orientation::Vertical),
            ],
            edges_to: [None, None],
            widths: (paint::LIST_W, None),
            laid: (Rect::default(), 1.0),
            rows_asked: None,
            search: SearchField::new(),
            abbreviations: TextInput::new(""),
            description: TextInput::new(""),
            languages: Picker::default(),
            languages_field: Rect::default(),
            languages_listed: Vec::new(),
            body,
            bar: ButtonRow::default(),
            bar_items: paint::inserts(),
            places: Picker::default(),
            places_field: Rect::default(),
            places_listed: Vec::new(),
            marks: (String::new(), Vec::new()),
            preview: None,
            hits: Vec::new(),
            hovered: None,
            menu: None,
            menu_on: None,
            controls: Controls::default(),
            action: None,
            exchanging: exchange::Exchanging::default(),
        }
    }

    /// The project at `root` told (the tab opened or restored in its window): its templates
    /// listed too. Once: a tab stays with its window's project.
    pub(super) fn at_project(&mut self, root: &std::path::Path) {
        if self.project {
            return;
        }
        self.store.send(ManagerMessage::Flush);
        self.store.drain();
        *self = Self::over(Arc::clone(&self.state), Some(root));
    }

    /// A new template holding `body`, in `language`, its abbreviation to write.
    pub(super) fn new_holding(&mut self, (body, language): (String, Option<String>)) {
        let scope = if self.project { Scope::Project } else { Scope::Global };
        self.store.send(ManagerMessage::New(scope, language));
        self.store.drain();
        if let Some(draft) = self.draft() {
            let data = TemplateData { body, ..draft.data.clone() };
            self.store.send(ManagerMessage::Edit(data));
            self.store.drain();
        }
        self.fill_fields();
        self.with_controls(|c, parts| c.focus(parts, Some(ABBREVIATIONS)));
    }

    /// Its parts, with their state of use: the one with the focus has the keys.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        // A template that can't be changed (a built-in one): its fields read only.
        let locked = !self.store.model().draft.get().as_ref().is_some_and(Draft::editable);
        let mut rows = RowsLane::new(&mut self.rows_asked);
        let mut places = ui_components::control::OneClick(&mut self.places);
        let mut languages = ui_components::control::OneClick(&mut self.languages);
        let [list_edge, preview_edge] = &mut self.edges;
        let [list_to, preview_to] = &mut self.edges_to;
        let mut list_edge = Divider { splitter: list_edge, at: list_to };
        let mut preview_edge = Divider { splitter: preview_edge, at: preview_to };
        let mut parts: [&mut dyn Control; 9] = [
            &mut places,
            &mut languages,
            &mut rows,
            &mut self.search,
            &mut ReadOnly { part: &mut self.abbreviations, locked },
            &mut ReadOnly { part: &mut self.description, locked },
            &mut ReadOnly { part: &mut self.body, locked },
            &mut list_edge,
            &mut preview_edge,
        ];
        f(&mut self.controls, &mut parts)
    }

    /// The draft, if one is chosen.
    fn draft(&self) -> Option<&Draft> {
        self.store.model().draft.get().as_ref()
    }

    /// What came for the model applied: the rows made again when the templates changed, the
    /// fields filled when another template was chosen, the editor's catalogs read again
    /// after a write. `true`: something to draw.
    fn take_changes(&mut self) -> bool {
        let changed = self.store.drain().changed;
        let written = *self.store.model().written.get();
        if written != self.seen_written {
            self.seen_written = written;
            self.state.stale_all();
        }
        if self.seen_listed.changed(self.store.model().listed.stamp()) {
            self.list_again();
        }
        self.fill_fields();
        self.follow_exchange();
        changed
    }

    /// The rows made again (the templates or the search changed); the first template chosen
    /// when nothing is.
    fn list_again(&mut self) {
        let generation = self.rows.generation_next();
        let listed = Arc::clone(self.store.model().listed.get());
        let languages = self.state.languages();
        let shape = (self.search.text(), self.project);
        self.rows = Rows::make(&listed, shape, (generation, &languages));
        self.fold();
        if self.draft().is_none()
            && let Some(first) = self.rows.first_entry()
        {
            self.choose(first);
        }
    }

    /// A language comes folded the first time it's shown, and every one again when a search
    /// ends (the chosen template's open); every one is open while searching (what's found
    /// shows).
    fn fold(&mut self) {
        let searching = !self.search.text().trim().is_empty();
        let ended = std::mem::replace(&mut self.searched, searching) && !searching;
        let languages: Vec<RowKey> = self.rows.languages().cloned().collect();
        for language in languages {
            let new = self.seen_languages.insert(language.clone());
            if searching || new || ended {
                self.list.set_folded(language, !searching);
            }
        }
        if let Some(key) = self.draft().and_then(|d| d.key.clone()) {
            self.list.reveal(RowKey::Entry(key), &self.rows);
        }
    }

    /// The template at `key` chosen (its row too).
    fn choose(&mut self, key: EntryKey) {
        self.list.reveal(RowKey::Entry(key.clone()), &self.rows);
        self.store.send(ManagerMessage::Choose(key));
        self.store.drain();
        self.fill_fields();
    }

    /// The fields filled from the draft when it's another template than the one shown.
    fn fill_fields(&mut self) {
        let Some(draft) = self.draft().cloned() else {
            self.shown = None;
            return;
        };
        let identity = (draft.data.id.clone(), draft.key.clone());
        let same = self.shown.as_ref().is_some_and(|(id, key)| match id {
            Some(id) => draft.data.id.as_ref() == Some(id),
            None => key == &draft.key,
        });
        if same {
            return;
        }
        self.shown = Some(identity);
        self.abbreviations.set_text(&draft.data.abbreviations.join(", "));
        self.description.set_text(&draft.data.description);
        self.body.set_text(&draft.data.body);
        self.body.set_code(Some(draft.data.languages.first().map_or("", String::as_str)));
        if let Some(key) = &draft.key {
            self.list.reveal(RowKey::Entry(key.clone()), &self.rows);
        }
    }

    /// The draft as the fields say it now, sent to the model if it changed (saved after the
    /// pause).
    fn edited(&mut self) {
        let Some(draft) = self.draft() else { return };
        if !draft.editable() {
            return;
        }
        let data = TemplateData {
            abbreviations: names(self.abbreviations.text()),
            description: self.description.text().trim().to_owned(),
            body: self.body.text().to_owned(),
            ..draft.data.clone()
        };
        if data != draft.data {
            self.body.set_code(Some(data.languages.first().map_or("", String::as_str)));
            self.store.send(ManagerMessage::Edit(data));
            self.store.drain();
        }
    }

    /// The draft's place changed.
    fn kept_in(&mut self, scope: Scope) {
        self.store.send(ManagerMessage::Move(scope));
        self.store.drain();
    }

    /// A new template, kept in the project when there's one (else globally), in the chosen
    /// one's first language.
    fn new_template(&mut self) {
        let scope = if self.project { Scope::Project } else { Scope::Global };
        let language = self.draft().and_then(|d| d.data.languages.first().cloned());
        self.store.send(ManagerMessage::New(scope, language));
        self.store.drain();
        self.fill_fields();
        self.controls.focus(&mut [], None);
        self.with_controls(|c, parts| c.focus(parts, Some(ABBREVIATIONS)));
    }
}

/// Names written in a field, split at commas and spaces.
fn names(text: &str) -> Vec<String> {
    text.split([',', ' ']).map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect()
}

impl Drop for ManagerView {
    /// A change still waiting for its pause is written now (the write is kept: it ends
    /// though the view is gone).
    fn drop(&mut self) {
        self.store.send(ManagerMessage::Flush);
        self.store.drain();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/manager.rs"]
mod tests;
