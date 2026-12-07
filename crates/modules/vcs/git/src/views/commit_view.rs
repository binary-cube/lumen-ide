//! The "Commit" view (a tab), as a staging screen: the changed files in two lists (staged,
//! not staged), a checkbox moving each from one to the other; beside them the selected file's
//! changes in hunks, each staged, unstaged or thrown away on its own; under them the message
//! (several lines: its first one the subject; ↵ a new line, ⌘ / Ctrl+↵ commits; the draft kept
//! per repository until it's committed) and the Commit button, committing what's staged.
//! Everything that touches the repository runs in the background; what can't be undone is
//! asked first. `git` must be installed to write — without it the view says so.

use kernel::sync::Locked;
use std::sync::Arc;

use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use text_layout::Font;
use ui_components::ds::{self, Ctx, Tone, radius, space};
use ui_components::{
    AppRequest, MultilineField, MultilineSpec, Orientation, SplitterStyle, ViewMenuEntry,
    ViewerCursor, WithHost,
};
use ui_components::{Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::draw_text;
use version_control::application::compare_with;
use version_control::staging::LineKind;
use version_control::{Commit, FileState, PatchTarget, Repository, Revision, StagedFile};
use workbench_model::{ChoiceItem, ChoiceList, LayoutSizes, Question, WorkbenchHost};

use ui_components::control::{Control, Controls, Thumb};

use crate::views::divider::{Divider, Grip};

use self::diff::*;
use self::paint::*;

mod diff;
mod file_rows;
mod menu;
mod paint;
mod parts;
mod place_rows;
mod places;
mod selection;
mod text_selection;
mod view;
mod wrap;

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-commit";

/// What the view is opened with.
#[derive(Clone)]
pub struct CommitData {
    pub repo: Arc<dyn Repository>,
    /// The project whose changes it follows (`None`: it reads them only when asked).
    pub project: Option<kernel::ProjectId>,
    /// In the Git window (its Commit tab: the repository's places beside it), not a tab.
    pub docked: bool,
}

/// The key of the Git window's Commit tab.
pub const KEY: &str = "git.commit-tab";

/// The panes that scroll.
const STAGED: usize = 0;
const UNSTAGED: usize = 1;
const DIFF: usize = 2;

/// The screen's dividers: the lists and the changes, the two lists, the rest and the message;
/// docked, the places and the rest.
#[derive(Debug)]
struct Dividers([Divider; 4]);

impl Default for Dividers {
    fn default() -> Self {
        Self([
            Divider::new((Orientation::Vertical, "git.commit-lists"), 0.36, (240.0, 280.0)),
            Divider::new((Orientation::Horizontal, "git.commit-sections"), 0.5, (96.0, 96.0)),
            Divider::new((Orientation::Horizontal, "git.commit-footer"), 0.8, (220.0, 112.0))
                .after_first(),
            Divider::new((Orientation::Vertical, "git.commit-places"), 0.18, (180.0, 640.0))
                .after_first(),
        ])
    }
}

/// The height of a card's head (its title's row).
const CARD_HEAD: f32 = 34.0;
/// A list's keys at its card's bottom (logical pixels).
const LIST_KEYS_H: f32 = 34.0;
/// The places' filter field's height (logical pixels).
const PLACES_FILTER_H: f32 = 30.0;
/// The height under which the message goes beside the lists and the changes, in a column of
/// [`MESSAGE_COLUMN`] (a short bottom window; logical pixels).
const COMPACT_H: f32 = 400.0;
const MESSAGE_COLUMN: f32 = 340.0;

/// What a click hit (`staged`: of the staged list; a file by its place in `files`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Check(usize, bool),
    Row(usize, bool),
    All(bool),
    StageHunk(usize),
    DiscardHunk(usize),
    Refresh,
    /// Stash… in the header.
    Stash,
    Commit,
    Message,
    Amend,
    /// A changed line of the changes (hunk, line).
    Line(usize, usize),
    /// A row of the places beside the screen (docked).
    Place(usize),
}

/// Where the keyboard goes (which of its lanes has the focus: [`CommitView::keys`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Keys {
    /// It types the message.
    #[default]
    Message,
    /// It moves through the lists (a file was clicked, or Tab).
    Lists,
    /// It types the places' filter (it was clicked).
    Places,
    /// It moves through the places' rows (one was clicked).
    PlaceRows,
}

/// The Git window's log shown (`reference`: only its history).
fn show_log(reference: Option<String>) -> ViewerAction {
    ViewerAction::WithHost(WithHost::once(move |host| {
        crate::views::log_view::show_log_of(host, reference);
    }))
}

use crate::application::staging::{Act, Answer, Done, Staging, StagingMessage};
use reactive::Store;

pub(crate) use self::diff::FileDiff;

#[derive(Default)]
pub struct CommitView {
    repo: Option<Arc<dyn Repository>>,
    project: Option<kernel::ProjectId>,
    /// The generation of the project's changes the lists were read after.
    generation: u64,
    /// What it shows and what it waits for: the branch, the files, the file shown and its
    /// changes, the last outcome, amending, committing ([`Staging`]).
    staging: Store<Staging>,
    /// The model's message as last put in the field, and the changes last shown (their id:
    /// a new reading lets the lines chosen in the old one go).
    message_seen: reactive::Generation,
    diff_seen: u64,
    /// What's chosen on that list (the shown file among it), where a ⇧ run starts, and the
    /// modifiers of the press being handled.
    marked: std::collections::BTreeSet<String>,
    /// Changes whenever `marked` does ([`CommitView::marked_mut`]).
    marked_version: u64,
    /// The staged and unstaged lists as the shared list shows them.
    file_lists: file_rows::FileLists,
    /// The files its last right-click menu acts on (repository paths: the one under it, or
    /// all those marked with it), the other modules' menus for them following (plan 108).
    menu_on: Vec<String>,
    anchor: Option<String>,
    mods: ui_components::PressMods,
    message: MultilineField,
    /// Where the mouse is (the wheel scrolls what's under it).
    pointer: Point,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    hits: Vec<(Rect, Hit)>,
    /// The files' state badges, as last drawn (their tooltips: the state in words).
    badges: Vec<(Rect, version_control::FileState)>,
    hover: Option<Hit>,
    /// What the files' lists were asked with the keys; the places' filter asked to leave
    /// ([`parts`]).
    lists_asked: Option<ui_components::control::RowsAsked>,
    leave_places: bool,
    /// The shown file's row is brought into view at the next paint (it was moved to by key).
    reveal: bool,
    dividers: Dividers,
    /// The project's sizes (the dividers' shares).
    sizes: Option<LayoutSizes>,
    /// What a menu row asked; a comparison being read.
    pending: Option<ViewerAction>,
    opening: ui_components::deferred::Deferred,
    /// The panes' scrollbars (hidden at rest), scroll and place.
    bars: [ui_components::EdgeScrollbar; 3],
    scrolls: [f32; 3],
    /// The changes' code scrolled sideways, and how far it can go (the widest line painted).
    diff_x: f32,
    /// The code's text selected with the mouse, and where the code was last painted.
    code: text_selection::CodeSelection,
    /// The changed lines chosen, to act on instead of their whole hunk, and where a ⇧ run starts.
    lines: std::collections::BTreeSet<(usize, usize)>,
    line_anchor: Option<(usize, usize)>,
    diff_overflow: f32,
    /// The changes' lines wrap at the code's width ([`ui_components::TextOptions`]).
    wrap: bool,
    panes: [Rect; 3],
    /// Docked in the Git window: the repository's places beside the screen, read in the
    /// background with the lists; their rows (the sections and folders folded), where they
    /// were drawn, how far they're scrolled.
    docked: bool,
    /// Made again at a start where there's no repository any more.
    gone: bool,
    places: places::Places,
    /// The repository's references every view shares ([`crate::refs_store`]): the places'
    /// branches, tags, stashes, submodules taken from them, the read taken last, the
    /// remotes (a branch's menu pushes to them).
    shared: Option<Arc<crate::refs_store::Refs>>,
    shared_taken: u64,
    remotes: Vec<String>,
    folded: std::collections::HashSet<String>,
    place_rows: Vec<places::PlaceRow>,
    /// What filters the places (their rows only those containing it): the app's search
    /// field, one of the screen's controls.
    places_filter: ui_components::search_field::SearchField,
    places_area: Rect,
    /// The places shown by the shared tree, the texts their rows share, their rows'
    /// generation (one more each time they're made again).
    place_tree: place_rows::PlaceTree,
    place_texts: place_rows::PlaceTexts,
    place_generation: u64,
    /// What the places' rows were asked while they had the keys.
    place_asked: Option<ui_components::control::RowsAsked>,
    /// Its parts' state of use (see [`CommitView::with_controls`]).
    controls: Controls,
}

impl CommitView {
    /// The changed files.
    fn files(&self) -> &[StagedFile] {
        self.staging.model().files.get()
    }

    /// The file shown beside the lists, and from which list.
    fn selected(&self) -> &Option<(String, bool)> {
        self.staging.model().selected.get()
    }

    /// The shown file's changes, once read.
    fn diff(&self) -> Option<&FileDiff> {
        self.staging.model().diff.get().as_deref()
    }

    fn branch(&self) -> &Option<String> {
        self.staging.model().branch.get()
    }

    fn outcome(&self) -> &Option<(String, bool)> {
        self.staging.model().outcome.get()
    }

    /// `message` to the model, applied now (what it starts, started).
    fn tell(&mut self, message: StagingMessage) {
        self.staging.send(message);
        self.staging.drain();
    }

    /// A view showing `files` (the tests'), nothing read.
    #[cfg(test)]
    pub(crate) fn with_files(files: Vec<StagedFile>) -> Self {
        let mut view = Self::default();
        view.tell(StagingMessage::Shown { files, selected: None, diff: None });
        view
    }

    /// A view showing `diff` (the tests'), nothing read.
    #[cfg(test)]
    pub(crate) fn with_diff(diff: FileDiff) -> Self {
        let mut view = Self::default();
        let selected = Some((diff.path.clone(), diff.staged));
        view.tell(StagingMessage::Shown { files: Vec::new(), selected, diff: Some(diff) });
        view
    }

    /// The files shown changed by `change` (the tests').
    #[cfg(test)]
    pub(crate) fn edit_files(&mut self, change: impl FnOnce(&mut Vec<StagedFile>)) {
        let model = self.staging.model();
        let (mut files, selected) = (model.files.get().clone(), model.selected.get().clone());
        let diff = model.diff.get().as_deref().cloned();
        change(&mut files);
        self.tell(StagingMessage::Shown { files, selected, diff });
    }

    /// The changes shown changed by `change` (the tests').
    #[cfg(test)]
    pub(crate) fn edit_diff(&mut self, change: impl FnOnce(&mut FileDiff)) {
        let model = self.staging.model();
        let (files, selected) = (model.files.get().clone(), model.selected.get().clone());
        let mut diff = model.diff.get().as_deref().cloned();
        if let Some(diff) = &mut diff {
            change(diff);
        }
        self.tell(StagingMessage::Shown { files, selected, diff });
    }

    fn refresh(&mut self) {
        if self.repo.is_none() {
            return;
        }
        self.staging.set_waker(&self.waker);
        self.tell(StagingMessage::Read);
        if self.docked {
            self.read_places();
        }
    }

    /// The repository's places read again, in the background (the shared references: every
    /// view of them follows).
    fn read_places(&mut self) {
        let Some(repo) = &self.repo else { return };
        match &self.shared {
            Some(shared) => shared.refresh(),
            None => self.shared = Some(crate::refs_store::of(repo, self.waker.clone())),
        }
    }

    /// The shared references' newest read taken: the places made again from it. `true` if
    /// there was one, or one is being read.
    pub(crate) fn take_places(&mut self) -> bool {
        let Some(shared) = &self.shared else { return false };
        if let Some(wake) = &self.waker {
            shared.follow(Arc::clone(wake));
        }
        let busy = shared.reading();
        let (number, read) = shared.current();
        let Some(read) = read.filter(|_| number != self.shared_taken) else { return busy };
        self.shared_taken = number;
        self.places = places::Places {
            refs: read.refs.clone(),
            stashes: read.stashes.clone(),
            submodules: read.submodules.clone(),
            states: read.states.clone(),
        };
        self.remotes.clone_from(&read.remotes);
        self.lay_places();
        true
    }

    /// The reference place row `i` is (with what a local branch tracks), for its menu.
    fn menu_ref(&self, i: usize) -> Option<crate::ref_menu::MenuRef> {
        let places::Place::Ref { name, kind, current, .. } = &self.place_rows.get(i)?.place else {
            return None;
        };
        let local = *kind == version_control::RefKind::Branch;
        let upstream = local
            .then(|| self.places.states.iter().find(|s| s.branch == *name))
            .flatten()
            .and_then(|s| s.upstream.clone());
        let (kind, current) = (Some(*kind), *current);
        Some(crate::ref_menu::MenuRef { name: name.clone(), local, upstream, kind, current })
    }

    /// The places' rows made again (what they're made of changed, or a fold).
    fn lay_places(&mut self) {
        let query = self.places_filter.text();
        let branch = self.staging.model().branch.get().as_deref();
        let rows = places::rows(&self.places, branch, (&self.folded, query));
        if rows != self.place_rows {
            self.place_texts = place_rows::PlaceTexts::of(&rows);
            self.place_rows = rows;
            self.place_generation += 1;
        }
    }

    /// `f` with the places' tree and their rows (no icons: those are drawn only by the paint).
    fn with_places<R>(
        &mut self,
        f: impl FnOnce(
            &mut ui_components::tree_view::TreeView<place_rows::PlaceKey>,
            &place_rows::PlaceNodes<'_>,
        ) -> R,
    ) -> R {
        let nodes = place_rows::PlaceNodes {
            rows: &self.place_rows,
            texts: &self.place_texts,
            look: None,
            generation: self.place_generation,
        };
        f(&mut self.place_tree, &nodes)
    }

    /// Place `i` clicked: a section or a folder folds or opens; the history, a search, a
    /// reference shows the log (that reference's history only); a submodule shows its folder.
    fn pick_place(&mut self, i: usize) -> Option<ViewerAction> {
        use places::{Place, Work};
        use ui_components::list_view::ListSource;
        let place = self.place_rows.get(i)?.place.clone();
        let fold = |view: &mut Self, key: String| {
            // The rows it holds slide in or out once they're made again.
            view.with_places(|tree, nodes| {
                let shown = ListSource::key(nodes, i);
                tree.folding(shown, nodes);
            });
            if !view.folded.remove(&key) {
                view.folded.insert(key);
            }
            view.lay_places();
            None
        };
        match place {
            Place::Section { key, .. } => fold(self, key.to_owned()),
            Place::Folder { key, .. } => fold(self, key),
            Place::Work(Work::FileStatus) | Place::Stash(_) => None,
            Place::Work(_) => Some(show_log(None)),
            Place::Ref { name, .. } => Some(show_log(Some(name))),
            Place::Submodule(path) => {
                let root = self.repo.as_ref()?.root().to_path_buf();
                Some(ViewerAction::Request(AppRequest::ShowFolder(root.join(path))))
            }
        }
    }

    /// Place row `i`'s key in the tree.
    fn place_key_of(&mut self, i: usize) -> Option<place_rows::PlaceKey> {
        use ui_components::list_view::ListSource;
        (i < self.place_rows.len()).then(|| self.with_places(|_, nodes| nodes.key(i)))
    }

    /// What the places' rows were asked with the keys, done: ↑ ↓ (pages, ends) and letters
    /// move the choice, → ← open or close a folder (or go in, up), ↵ acts on the row as a
    /// click does (a folder folds, a branch shows its history).
    fn place_asked_now(&mut self) {
        use ui_components::control::RowsAsked;
        use ui_components::list_view::{ListEvent, ListSource};
        let Some(asked) = self.place_asked.take() else { return };
        let event = self.with_places(|tree, nodes| match &asked {
            RowsAsked::Key(key, _) => tree.key(*key, nodes),
            RowsAsked::Text(typed) => tree.typed(typed, nodes),
        });
        let (Some(ListEvent::Toggled(key)) | Some(ListEvent::Opened(key))) = event else { return };
        let at = self.with_places(|_, nodes| (0..nodes.len()).find(|&i| nodes.key(i) == key));
        if let Some(i) = at {
            self.pending = self.pick_place(i);
        }
    }

    /// The stash place row `i` is.
    fn stash_at(&self, i: usize) -> Option<version_control::Stash> {
        match &self.place_rows.get(i)?.place {
            places::Place::Stash(stash) => Some(stash.clone()),
            _ => None,
        }
    }

    /// Place row `i` double-clicked: a branch or a tag switched to, a stash applied.
    fn place_twice(&mut self, i: usize) -> Option<ViewerAction> {
        match self.place_rows.get(i)?.place.clone() {
            places::Place::Ref { name, kind, current: false, .. } => {
                crate::switch::Wanted::of(&name, kind).map(crate::ref_menu::switch_action)
            }
            places::Place::Stash(stash) => Some(crate::views::stash_dialog::apply_action(stash)),
            _ => None,
        }
    }

    /// What it did itself (a commit, a stage, a discard) read again by the project's status
    /// too: the tool's count and the tree's marks follow at once, not at the next event
    /// (`.git` alone changed: nothing in the tree to tell).
    pub(crate) fn tell_status(&self) {
        if let Some(changes) = self.project.and_then(crate::status::changes) {
            changes.stale();
        }
    }

    /// The generation of the project's changes, once the project has them.
    fn changes_generation(&self) -> Option<u64> {
        Some(crate::status::changes(self.project?)?.files().0)
    }

    /// Opening the file whose row is at `p` (one that was deleted has nothing to open).
    fn open_at(&self, p: Point) -> Option<ViewerAction> {
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        let Hit::Row(i, staged) = hit else { return None };
        let file = self.files().get(i)?;
        let state = if staged { file.staged } else { file.unstaged };
        if state == Some(FileState::Deleted) {
            return None;
        }
        let path = self.repo.as_ref()?.root().join(&file.path);
        Some(ViewerAction::Open(workbench_model::FileOpening::of(path)))
    }

    /// The places in `files` of the staged (or not staged) list: the new files first, then
    /// the deleted ones, then the rest, each group by path (as read), so nothing new is
    /// missed among the changes.
    fn list(&self, staged: bool) -> Vec<usize> {
        crate::application::staging::list(self.files(), staged)
    }

    /// A job on the repository, in the background; when it ends, the lists are read again.
    fn act(&mut self, job: impl FnOnce(&dyn Repository) -> Done + Send + 'static) {
        self.tell(StagingMessage::Act(Act::new(job)));
    }

    /// File `i` moved to the other list.
    fn toggle(&mut self, i: usize, staged: bool) {
        let path = self.reached(i, staged);
        if path.is_empty() {
            return;
        }
        self.act(move |repo| if staged { repo.unstage(&path) } else { repo.stage(&path) });
    }

    /// A whole list moved to the other one.
    fn toggle_all(&mut self, staged: bool) {
        let paths: Vec<String> =
            self.list(staged).into_iter().map(|i| self.files()[i].path.clone()).collect();
        if !paths.is_empty() {
            self.act(move |repo| if staged { repo.unstage(&paths) } else { repo.stage(&paths) });
        }
    }

    /// File `i` shown, from that list.
    fn select(&mut self, i: usize, staged: bool) {
        let Some(path) = self.files().get(i).map(|f| f.path.clone()) else { return };
        *self.marked_mut() = std::iter::once(path.clone()).collect();
        self.anchor = Some(path.clone());
        self.scrolls[DIFF] = 0.0;
        self.diff_x = 0.0;
        self.tell(StagingMessage::Select(Some((path, staged))));
    }

    /// The files read again: what's chosen kept where it still is (the model kept the file
    /// shown, or took the first).
    fn files_read(&mut self) {
        let shown = self.selected().as_ref().map(|(path, _)| path.clone());
        if self.anchor.is_none() || !self.marked.iter().any(|m| Some(m) == shown.as_ref()) {
            self.anchor.clone_from(&shown);
            *self.marked_mut() = shown.into_iter().collect();
        }
        self.keep_marked();
    }

    /// What can't be undone, asked first through the host; `job` runs on "yes".
    fn asked(
        &mut self,
        question: Question,
        job: impl FnOnce(&dyn Repository) -> Done + Send + 'static,
    ) -> Option<ViewerAction> {
        self.repo.as_ref()?;
        self.tell(StagingMessage::Asking);
        // "No" (or closed) drops the answer: the model is told nothing was done.
        let answer = Answer::new(self.staging.inbox());
        Some(ViewerAction::WithHost(WithHost::once(move |host: &mut dyn WorkbenchHost| {
            host.confirm(
                question,
                Box::new(move |_: &mut dyn WorkbenchHost| answer.yes(Act::new(job))),
            );
        })))
    }

    fn can_commit(&self) -> bool {
        // Amending may change only the message.
        let model = self.staging.model();
        !model.committing()
            && !self.message.text().trim().is_empty()
            && (model.amend.get().on || self.files().iter().any(|f| f.staged.is_some()))
    }

    /// "Amend last commit" turned on (its message brought in, whether it was pushed read in
    /// the background) or off (the message as it was before).
    pub fn set_amend(&mut self, on: bool) {
        let message = self.message.text().to_owned();
        self.tell(StagingMessage::Amend { on, message });
        self.take_message();
    }

    /// The message the model asks for put in the field (amending's, the one before, empty
    /// once committed): once per change.
    fn take_message(&mut self) {
        let wanted = &self.staging.model().message;
        if wanted.stamp() != self.message_seen {
            self.message_seen = wanted.stamp();
            let text = wanted.get().clone();
            self.message.set_text(&text);
        }
    }

    fn commit(&mut self) -> bool {
        if !self.can_commit() {
            return false;
        }
        let commit = crate::application::staging::Commit {
            paths: self.staging.model().staged_paths(),
            message: self.message.text().trim().to_owned(),
        };
        self.tell(StagingMessage::Commit(commit));
        true
    }
}

/// The messages being written, by repository (in memory: the session's).
fn drafts() -> std::sync::MutexGuard<'static, std::collections::HashMap<std::path::PathBuf, String>>
{
    // process-wide: the user's drafts for this run, by repository.
    static DRAFTS: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, String>>,
    > = std::sync::LazyLock::new(Default::default);
    DRAFTS.locked()
}

#[cfg(test)]
#[path = "../../tests/unit/views/commit_view.rs"]
mod tests;
