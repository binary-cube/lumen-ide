//! What the Diagrams window does to its entries: a diagram or a folder made (on a worker, in
//! the folder last clicked; a diagram opened once it's there), an entry renamed in its row
//! (the list's field; the app renames it: its tab follows), moved to another folder (the app moves it), or put
//! in the system's trash (on a worker; its deletion told on the project's events).

use std::path::{Path, PathBuf};

use i18n::t;
use kernel::Point;
use ui_components::{ToolPanelAction, ViewMenuEntry};

use crate::window::DiagramsPanel;

pub use diagram_files_domain::Done;
use diagram_files_domain::Job;

use crate::application::diagram_files::FilesMessage;

/// A diagram's name without its `.drawio` (any case).
pub fn stem(name: &str) -> &str {
    let cut = name.len().saturating_sub(EXTENSION.len());
    match (name.get(..cut), name.get(cut..)) {
        (Some(stem), Some(ext)) if ext.eq_ignore_ascii_case(EXTENSION) && !stem.is_empty() => stem,
        _ => name,
    }
}

const EXTENSION: &str = ".drawio";

impl DiagramsPanel {
    /// Where something new goes: the folder last clicked, else the diagrams' own.
    fn target_dir(&self) -> Option<PathBuf> {
        self.current
            .clone()
            .filter(|c| self.dir.as_ref().is_some_and(|d| c.starts_with(d)))
            .or_else(|| self.dir.clone())
    }

    /// A diagram (or a folder) made on the worker.
    pub(crate) fn create(&mut self, folder: bool) {
        let (Some(root), Some(dir)) = (self.root.clone(), self.target_dir()) else { return };
        let job = if folder { Job::NewFolder { root, dir } } else { Job::NewDiagram { root, dir } };
        self.run(job);
    }

    /// `job` on the worker, its outcome taken at a poll.
    fn run(&mut self, job: Job) {
        self.files.set_waker(&Some(self.waker.waker()));
        self.files.send(FilesMessage::Run(job));
        self.files.drain();
    }

    /// What the worker did, taken: a diagram made opened, a folder made chosen (where the
    /// next goes), a deletion told, a failure said. Listed again either way.
    pub(crate) fn take_done(&mut self) {
        let all = self.files.model().done.get();
        let done: Vec<Done> = all.get(self.done_taken..).unwrap_or_default().to_vec();
        self.done_taken = all.len();
        if done.is_empty() {
            return;
        }
        for d in done {
            match d {
                Done::Made { path, folder: true } => self.current = Some(path),
                Done::Made { path, folder: false } => {
                    let asked = workbench_model::FileOpening::of(path);
                    self.action =
                        Some(ToolPanelAction::View(ui_components::ViewerAction::Open(asked)));
                }
                Done::Trashed(path) => {
                    if let Some(events) = &self.events {
                        events.publish(&workspace::events::EntriesDeleted { paths: vec![path] });
                    }
                }
                Done::Failed(why) => {
                    tracing::warn!(error = %why, "a diagram's entry wasn't changed")
                }
            }
        }
        self.list();
    }

    /// The menu of the row at `p`: rename, move to a folder, delete.
    pub(crate) fn row_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let entry = self.entries.get(self.entry_at(p)?)?;
        // Kept by its path: a listing made again meanwhile doesn't change what it acts on.
        self.menu_target = Some(entry.path.clone());
        let mut folders = vec![ViewMenuEntry::item("move:", format!("{}/", crate::window::FOLDER))];
        folders.extend(
            self.entries
                .iter()
                .filter(|e| e.is_dir && e.path != entry.path && !e.path.starts_with(&entry.path))
                .map(|e| {
                    ViewMenuEntry::item(
                        format!("move:{}", e.path.display()),
                        "  ".repeat(e.depth + 1) + &e.name,
                    )
                }),
        );
        Some(vec![
            ViewMenuEntry::item("rename", t("diagram_files.rename")),
            ViewMenuEntry::submenu(t("diagram_files.move_to"), folders),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("delete", t("diagram_files.delete")),
        ])
    }

    /// A row of that menu chosen.
    pub(crate) fn row_command(&mut self, id: &str) -> bool {
        let Some(target) = self.menu_target.take() else { return false };
        let Some(e) = self.entries.iter().find(|e| e.path == target).cloned() else { return false };
        if id == "rename" {
            let name = if e.is_dir { e.name.as_str() } else { stem(&e.name) };
            self.tree.list_mut().begin_edit(e.path, name);
            return true;
        }
        if id == "delete" {
            let path = e.path;
            self.run(Job::Trash(path));
            return true;
        }
        if let Some(to) = id.strip_prefix("move:") {
            let into = if to.is_empty() { self.dir.clone() } else { Some(PathBuf::from(to)) };
            if let Some(into) = into.filter(|into| e.path.parent() != Some(into.as_path())) {
                self.action = Some(ToolPanelAction::Move { from: e.path, into });
            }
            return true;
        }
        false
    }

    /// A name typed for `path` (↵): a name that's a name (not empty, no folder in it, not
    /// hidden) renames it; a diagram's keeps its `.drawio`.
    pub(crate) fn renamed(&mut self, path: &Path, name: &str) -> Option<ToolPanelAction> {
        let e = self.entries.iter().find(|e| e.path == path)?;
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
            return None;
        }
        let file = if e.is_dir || stem(name) != name {
            name.to_owned()
        } else {
            format!("{name}{EXTENSION}")
        };
        let to = e.path.parent().unwrap_or(Path::new("")).join(file);
        (to != e.path).then(|| ToolPanelAction::Rename { from: e.path.clone(), to })
    }
}
