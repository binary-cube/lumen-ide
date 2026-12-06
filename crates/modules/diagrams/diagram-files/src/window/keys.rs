//! The diagrams' rows moved through with the keys once the window is clicked into (no name
//! being typed): ↑ ↓, Home / End, Page Up / Down, → / ← unfolding and folding a folder (or
//! going up to it), ↵ opening a diagram (its tab then has the keyboard) or folding a folder —
//! the shared `TreeView`'s (letters jumping to a name, the filter: its own too). The row chosen is kept by its
//! path (a listing again keeps it).

use std::path::{Path, PathBuf};

use ui_components::list_view::ListEvent;
use ui_components::{ToolPanelAction, ViewerKey, row_keys};

use super::DiagramsPanel;

impl DiagramsPanel {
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
                self.action = Some(ToolPanelAction::Open { path, line: 0 });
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
#[path = "../../tests/unit/window/keys.rs"]
mod tests;
