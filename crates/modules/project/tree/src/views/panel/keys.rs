//! The tree's rows moved through with the keys (while they have the keyboard, no field open):
//! ↑ ↓, Home / End, Page Up / Down, → / ← on folders, ↵ opening — the shared
//! `ui_components::row_keys` over the rows shown; what a step means here (a row revealed, a
//! folder opened as a click opens it, a file into the editor) is this panel's.

use ui_components::ViewerKey;
use ui_components::row_keys::{self, At, Rows, Step};
use workspace::{FileTree, NodeKind};

use super::{ProjectPanel, open};

/// The rows shown, as the keys see them: a folder being read to open counts as open (← takes
/// that back, → doesn't ask again).
struct Shown<'a> {
    tree: &'a FileTree,
    opening: &'a std::collections::HashSet<std::path::PathBuf>,
}

impl Rows for Shown<'_> {
    fn len(&self) -> usize {
        self.tree.rows().len()
    }

    fn depth(&self, i: usize) -> usize {
        self.tree.rows().get(i).map_or(0, |r| usize::from(r.depth))
    }

    fn folder(&self, i: usize) -> Option<bool> {
        let id = self.tree.rows().get(i)?.id;
        (self.tree.kind(id) == NodeKind::Directory)
            .then(|| self.tree.is_expanded(id) || self.opening.contains(&self.tree.path(id)))
    }

    fn name(&self, i: usize) -> &str {
        self.tree.rows().get(i).map_or("", |r| self.tree.name(r.id))
    }
}

impl ProjectPanel {
    /// A key on the rows: `true` if it moved or opened something.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        let Some(tree) = self.tree.as_mut() else { return false };
        tree.visible_rows();
        let current = self.view.selected().and_then(|id| shown_at(tree, id));
        let at = At { current, page: self.view.page_rows() };
        let rows = Shown { tree, opening: &self.opening };
        let Some(step) = row_keys::step(key, at, &rows) else {
            // At an end, on a file: taken all the same.
            return row_keys::is_row_key(key);
        };
        let id_of = |i: usize| tree.rows().get(i).map(|r| r.id);
        let Some(id) = id_of(match step {
            Step::Select(i) | Step::Unfold(i) | Step::Fold(i) | Step::Open(i) => i,
        }) else {
            return false;
        };
        // A file chosen is shown once it's rested on; anything else, nothing waits.
        match (step, tree.kind(id)) {
            (Step::Select(_), NodeKind::File) => {
                self.resting.chose(tree.path(id), Some(ui_components::list_view::REST_AFTER));
            }
            _ => self.resting.forget(),
        }
        match step {
            Step::Select(_) => self.view.reveal(id, tree),
            // Opened only: a folder already being read isn't asked again (two → never
            // take each other back as two clicks would).
            Step::Unfold(_) => {
                if !tree.is_expanded(id) && !self.opening.contains(&tree.path(id)) {
                    self.toggle_dir(id);
                }
            }
            // Closed, or its opening taken back while it's still being read.
            Step::Fold(_) => {
                let path = tree.path(id);
                if !self.opening.remove(&path) && tree.is_expanded(id) {
                    self.toggle_dir(id);
                }
            }
            Step::Open(_) => match tree.kind(id) {
                NodeKind::Directory => self.toggle_dir(id),
                NodeKind::File => {
                    self.action = Some(open(tree.path(id), None));
                    // The file opened: the keyboard goes to it (what's typed next is its).
                    self.hand_over = true;
                }
            },
        }
        true
    }
}

/// Where `id` is among the rows shown; hidden (its folder closed since), its nearest shown
/// folder's place — the keys go on from where the user was.
fn shown_at(tree: &FileTree, id: workspace::NodeId) -> Option<usize> {
    let rows = tree.rows();
    if let Some(i) = rows.iter().position(|r| r.id == id) {
        return Some(i);
    }
    let path = tree.path(id);
    path.ancestors()
        .skip(1)
        .filter_map(|dir| tree.find(dir))
        .find_map(|dir| rows.iter().position(|r| r.id == dir))
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/keys.rs"]
mod tests;
