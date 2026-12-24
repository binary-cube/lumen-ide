//! The diagrams' rows moved through with the keys once the window is clicked into (no name
//! being typed): ↑ ↓, Home / End, Page Up / Down, → / ← unfolding and folding a folder (or
//! going up to it), ↵ opening a diagram (its tab then has the keyboard) or folding a folder —
//! the shared `TreeView`'s (letters jumping to a name, the filter: its own too). The row chosen is kept by its
//! path (a listing again keeps it). A diagram rested on is shown in its group's provisional
//! tab, the keys staying here (plan 117).

use std::path::{Path, PathBuf};

use ui_components::list_view::ListEvent;
use ui_components::{ToolPanelAction, ViewerKey, row_keys};

use super::DiagramsPanel;

impl DiagramsPanel {
    /// A diagram chosen from the keys and rested on: a glance at it (once the action waiting
    /// before it was taken; a folder shows nothing).
    pub(super) fn glance_rested(&mut self) {
        if self.action.is_some() {
            return;
        }
        let Some(path) = self.tree.take_rested() else { return };
        let diagram = self.entries.iter().any(|e| e.path == path && !e.is_dir);
        if diagram {
            let asked = workbench_model::FileOpening::of(path).glance();
            self.action = Some(ToolPanelAction::View(ui_components::ViewerAction::Open(asked)));
        }
    }

    /// A key on the rows: `true` if it moved or opened something (an end reached on a row key
    /// is taken all the same).
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        let source = super::Entries::bare(&self.entries, self.generation);
        match self.tree.key(key, &source) {
            Some(ListEvent::Chosen(path)) => {
                // Where something new goes, as a click says it: the folder, or the diagram's.
                self.current = Some(self.folder_of(path));
                true
            }
            Some(ListEvent::Opened(path)) => {
                let asked = workbench_model::FileOpening::of(path);
                self.action = Some(ToolPanelAction::View(ui_components::ViewerAction::Open(asked)));
                true
            }
            Some(_) => true,
            None => row_keys::is_row_key(key),
        }
    }

    /// The folder `path` is or is in.
    fn folder_of(&self, path: PathBuf) -> PathBuf {
        let is_dir = self.entries.iter().any(|e| e.path == path && e.is_dir);
        if is_dir { path } else { path.parent().map(Path::to_path_buf).unwrap_or_default() }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/window/keys.rs"]
mod tests;
