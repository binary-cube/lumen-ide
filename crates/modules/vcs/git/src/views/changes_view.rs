//! The Git tool window's "Changes" tab: the working tree's changed files (what the button
//! counts), each with its state; a click opens the file, its "Compare" shows it beside its
//! last commit; "Commit…" in the header. The list is the project's (see [`crate::status`]:
//! read in the background, again as the files change); opening the tab reads it again.

use std::path::Path;
use std::sync::Arc;

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use text_layout::Font;
use ui_components::ds::{self, Ctx, radius};
use ui_components::{
    AppRequest, ViewMenuEntry, Viewer, ViewerAction, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::draw_text;
use version_control::application::compare_with;
use version_control::{FileState, FileStatus, Repository, Revision};

use crate::views::files_tree::{FilesTree, TreeEvent};
use crate::views::parts::{Tune, Tuned};
use ui_components::changed_files::TreePart;
use ui_components::control::{Control, Controls};

/// The extension of the view (in the Git tool window).
pub const EXTENSION: &str = "view-git-changes";
/// The name it's found by in the Git window (the same in every language).
pub const KEY: &str = "git.changes";

/// What the view is opened with: the project (its changes), its repository and queries (the
/// files' icons).
#[derive(Clone)]
pub struct ChangesData {
    pub project: kernel::ProjectId,
    pub repo: Arc<dyn Repository>,
    pub queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
}

#[derive(Debug)]
pub(crate) struct ChangesProvider;

impl ViewerProvider for ChangesProvider {
    fn id(&self) -> &'static str {
        "git.changes"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ChangesList::default()))
    }
}

/// The rows of a file's menu (its index after the prefix).
const OPEN_FILE: &str = "file.open:";
const FILE_DIFF: &str = "file.diff:";
const COPY_PATH: &str = "file.copy-path:";
const SHOW_IN_PROJECT: &str = "file.show-in-project:";
const REVEAL_FILE: &str = "file.reveal:";

#[derive(Default)]
pub struct ChangesList {
    project: Option<kernel::ProjectId>,
    repo: Option<Arc<dyn Repository>>,
    queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
    files: Arc<Vec<FileStatus>>,
    /// The list's generation shown (0: not read yet).
    generation: u64,
    tree: FilesTree,
    /// What the tree opened, as a control ([`TreePart`]).
    opened: Option<TreeEvent>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
    /// "Commit…" (from the last paint), under the mouse.
    commit: Rect,
    commit_hover: bool,
    sizes: Option<workbench_model::LayoutSizes>,
    pending: Option<ViewerAction>,
    /// The file its last right-click menu was opened on (plan 108: the other modules' menus
    /// for it follow).
    menu_on: Option<usize>,
    /// A comparison being read.
    opening: ui_components::deferred::Deferred,
    /// Made again from a session where no repository is found: its tab closes.
    gone: bool,
}

impl std::fmt::Debug for ChangesList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangesList").field("files", &self.files.len()).finish_non_exhaustive()
    }
}

impl ChangesList {
    /// File `i`, relative and on disk.
    fn relative(&self, i: usize) -> Option<&str> {
        Some(self.files.get(i)?.path.as_str())
    }

    fn path(&self, i: usize) -> Option<std::path::PathBuf> {
        Some(self.repo.as_ref()?.root().join(self.relative(i)?))
    }

    /// File `i` beside its last commit (a deleted one: what it was), read in the background.
    fn compare(&mut self, i: usize) -> Option<ViewerAction> {
        let (repo, path) = (self.repo.clone()?, self.path(i)?);
        self.opening.start("git-output", move || {
            let current = crate::tree().read(&path).unwrap_or_default();
            let input = compare_with((repo.as_ref(), &path), (&current, &Revision::Head, "HEAD"))?;
            let name = path.file_name()?.to_string_lossy().into_owned();
            Some(ViewerAction::Compare(Box::new(input), format!("{name} ↔ HEAD")))
        });
        None
    }

    /// What opening file `i` does: its change beside its last commit, or, with nobody to
    /// show comparisons, the file.
    fn open(&mut self, i: usize) -> Option<ViewerAction> {
        if workbench_model::presence::compare() {
            return self.compare(i);
        }
        self.path(i).map(|path| ViewerAction::Open(workbench_model::FileOpening::of(path)))
    }

    /// The tree's files: the project's changes.
    fn refresh(&mut self) {
        let files = self
            .files
            .iter()
            .map(|f| crate::views::files_tree::changed(&f.path, None, f.state))
            .collect();
        self.tree.set_files(files);
    }

    /// File `i`'s menu: opened, its change, its path copied, shown in the project view or
    /// the file manager.
    fn file_menu(&self, i: usize) -> Vec<ViewMenuEntry> {
        let deleted = self.files.get(i).is_some_and(|f| f.state == FileState::Deleted);
        let mut rows = Vec::new();
        if !deleted {
            rows.push(
                ViewMenuEntry::item(format!("{OPEN_FILE}{i}"), t("git.open_file"))
                    .with_icon("file"),
            );
        }
        if workbench_model::presence::compare() {
            rows.push(
                ViewMenuEntry::item(format!("{FILE_DIFF}{i}"), t("git.show_diff_working"))
                    .with_icon("compare"),
            );
        }
        rows.extend([
            ViewMenuEntry::Separator,
            ViewMenuEntry::item(format!("{COPY_PATH}{i}"), t("git.copy_path")).with_icon("link"),
            ViewMenuEntry::Separator,
        ]);
        if !deleted {
            rows.push(
                ViewMenuEntry::item(format!("{SHOW_IN_PROJECT}{i}"), t("git.show_in_project"))
                    .with_icon("crosshair"),
            );
            rows.push(
                ViewMenuEntry::item(format!("{REVEAL_FILE}{i}"), t("git.reveal_file"))
                    .with_icon("folder-open"),
            );
        }
        rows
    }

    /// Made again at a start: its project's repository found again (none: it's gone).
    fn restore(&mut self, restored: &ui_components::Restored) {
        let repo = restored.project.as_deref().and_then(git::GitRepository::discover);
        match (restored.id, repo) {
            (Some(project), Some(repo)) => {
                let data = ChangesData {
                    project,
                    repo: Arc::new(repo),
                    queries: restored.queries.clone(),
                };
                self.show_changes(&data);
            }
            _ => self.gone = true,
        }
    }

    /// The changes of the repository `data` names, read again.
    fn show_changes(&mut self, data: &ChangesData) {
        self.project = Some(data.project);
        self.repo = Some(Arc::clone(&data.repo));
        self.queries.clone_from(&data.queries);
        if let Some(changes) = crate::status::changes(data.project) {
            changes.stale();
        }
        self.poll();
    }
}

impl ChangesList {
    /// Its parts used as controls, with their state of use: the files tree, which has the
    /// keys and the text whatever else is pressed (given back the focus when it lost it),
    /// and answers Tab itself.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut tree = TreePart { tree: &mut self.tree, event: &mut self.opened };
        let tune = Tune { keeps_tab: true, ..Tune::default() };
        let mut tree = Tuned { part: &mut tree, tune };
        let mut parts: [&mut dyn Control; 1] = [&mut tree];
        if self.controls.focused().is_none() {
            self.controls.focus(&mut parts, Some(0));
        }
        f(&mut self.controls, &mut parts)
    }

    /// What a press or a key on the tree opened.
    fn take_opened(&mut self) -> Option<ViewerAction> {
        match self.opened.take()? {
            TreeEvent::Open(i) => self.open(i),
        }
    }
}

impl Viewer for ChangesList {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|sizes: &workbench_model::LayoutSizes| {
                let flat = sizes.get(crate::views::files_tree::LIST_MODE).is_some_and(|v| v > 0.5);
                self.tree.set_flat(flat);
                self.sizes = Some(sizes.clone());
            })
            // Made again at a start: its project's repository found again.
            .on(|restored: &ui_components::Restored| self.restore(restored))
            .on(|data: &ChangesData| self.show_changes(data));
    }

    /// The project's list, when it was read again.
    fn poll(&mut self) -> bool {
        let opened = self.opening.poll();
        let ready = opened.is_some();
        if ready {
            self.pending = opened;
        }
        let Some(changes) = self.project.and_then(crate::status::changes) else { return ready };
        let (generation, files) = changes.files();
        let changed = generation != self.generation;
        if changed {
            (self.generation, self.files) = (generation, files);
            self.refresh();
        }
        changed || ready || self.opening.is_busy()
    }

    /// Anywhere over it, the wheel scrolls the part that scrolls (the tree).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.with_controls(|_, parts| parts.iter_mut().any(|part| part.scroll(dx, dy)))
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        if self.commit.contains(p) {
            return Some(ViewerAction::RunCommand(crate::COMMIT.0.to_owned()));
        }
        let flat = self.tree.flat;
        self.with_controls(|c, parts| c.press(parts, p, clicks))?;
        if self.tree.flat != flat
            && let Some(sizes) = &self.sizes
        {
            sizes.set(crate::views::files_tree::LIST_MODE, if self.tree.flat { 1.0 } else { 0.0 });
        }
        self.take_opened()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let i = self.tree.file_at(p)?;
        self.menu_on = Some(i);
        Some(self.file_menu(i))
    }

    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let path = self.menu_on.and_then(|i| self.path(i));
        path.map(|p| workbench_model::Target::new(p, false)).into_iter().collect()
    }

    /// Git's: its own rows already are Git's menu for the file.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::DOMAIN)
    }

    fn command(&mut self, id: &str) -> bool {
        // The app's edit commands, for the search.
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        let file = |prefix: &str| id.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        self.pending = if let Some(i) = file(OPEN_FILE) {
            self.path(i).map(|path| ViewerAction::Open(workbench_model::FileOpening::of(path)))
        } else if let Some(i) = file(FILE_DIFF) {
            self.compare(i)
        } else if let Some(i) = file(COPY_PATH) {
            self.relative(i).map(|p| ViewerAction::Request(AppRequest::CopyText(p.to_owned())))
        } else if let Some(i) = file(SHOW_IN_PROJECT) {
            self.path(i).map(|path| ViewerAction::Request(AppRequest::ShowFolder(path)))
        } else if let Some(i) = file(REVEAL_FILE) {
            self.path(i).map(|path| ViewerAction::Request(AppRequest::Reveal(path)))
        } else {
            return false;
        };
        true
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let over = self.commit.contains(p);
        let changed = over != self.commit_hover;
        self.commit_hover = over;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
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

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/changes_view.rs"]
mod tests;
