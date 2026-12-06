//! The sources' list as the shared tree (`ui_components::tree_view`, its rows read from the
//! editor: [`super::rows`]): moved through with the keys as every tree (↑ ↓, Home / End, Page
//! Up / Down through its folders and sources — a list's title isn't a row —, → opening a
//! folder or going into it, ← closing it or going up to its parent); a click chooses a row (a
//! folder's chevron folds it); a folder or a source dragged onto a folder or a list's title
//! moves there. What the tree says happened is done on the editor here; the editor's choice
//! is given back to the tree at each paint (a source added, chosen from a menu).

use ui_components::ViewerKey;
use ui_components::list_view::{DropInto, ListEvent};
use ui_components::tree_view::TreeView;

use super::SourcesView;
use super::rows::{RowKey, SourceRows};
use crate::sources::form::{Field, Place};
use database::Scope;
use kernel::Point;

impl SourcesView {
    /// `f` with the tree and the editor's rows (no icons: those are drawn only by the paint);
    /// `None`: no editor yet.
    fn with_rows<R>(
        &mut self,
        f: impl FnOnce(&mut TreeView<RowKey>, &SourceRows<'_>) -> R,
    ) -> Option<R> {
        self.fresh_rows();
        let editor = self.editor.as_ref()?;
        let (stamp, rows) = (self.rows.0, &self.rows.1);
        let source = SourceRows::new(editor, ((stamp, rows), &self.texts), None);
        if let Some(key) = super::rows::chosen(editor)
            && self.tree.list().chosen() != Some(&key)
        {
            self.tree.list_mut().choose(key);
        }
        Some(f(&mut self.tree, &source))
    }

    /// The editor's rows made again if what they're made of changed since
    /// (`Editor::rows_stamp`: a walk allocating nothing; the rows, far dearer, only then).
    pub(super) fn fresh_rows(&mut self) {
        let Some(editor) = &self.editor else { return };
        let stamp = editor.rows_stamp();
        // Never made yet: they always hold the lists' titles.
        if self.rows.0 != stamp || self.rows.1.is_empty() {
            self.rows = (stamp, editor.list_rows());
        }
    }

    /// `key` goes to the list: ↑ ↓ Home End Page Up / Down while nothing or the filter has
    /// the keys; ← → too, while the filter has nothing typed (else they're its caret's).
    pub(super) fn list_has_keys(&self, key: ViewerKey) -> bool {
        let filter = self.focus == Some(Field::Filter);
        if self.focus.is_some() && !filter {
            return false;
        }
        match key {
            ViewerKey::Up
            | ViewerKey::Down
            | ViewerKey::Home
            | ViewerKey::End
            | ViewerKey::PageUp
            | ViewerKey::PageDown => true,
            ViewerKey::Left | ViewerKey::Right => {
                !filter || self.editor.as_ref().is_none_or(|e| e.filter.text().is_empty())
            }
            _ => false,
        }
    }

    /// A key on the list's rows: `true` if it moved or folded something. ↵ isn't one: it's
    /// the window's OK. The list keeps the keys it had (the filter's, or none).
    pub(super) fn tree_key(&mut self, key: ViewerKey) -> bool {
        if matches!(key, ViewerKey::Enter) {
            return false;
        }
        let Some(event) = self.with_rows(|tree, source| tree.key(key, source)).flatten() else {
            return false;
        };
        let focus = self.focus.clone();
        self.act(event);
        self.focus = focus;
        self.sync_focus();
        true
    }

    /// A press on the list at `p` (a row, its bar): `true` if it took it.
    pub(super) fn press_list(&mut self, p: Point) -> bool {
        if !self.list_area.contains(p) {
            return false;
        }
        self.tree_held = self.with_rows(|tree, source| tree.press(p, source)).unwrap_or(false);
        self.tree_held
    }

    /// The mouse held on the list, at `p` (a row dragged, its bar): `None` if it isn't
    /// the list's.
    pub(super) fn drag_list(&mut self, p: Point) -> Option<bool> {
        if !self.tree_held {
            return None;
        }
        // Never into itself.
        let accepts = |from: &RowKey, into: &DropInto<RowKey>| match into {
            DropInto::Folder(key) => key != from,
            DropInto::Top => true,
            DropInto::Before(_) | DropInto::After(_) => false,
        };
        self.with_rows(|tree, source| tree.drag(p, source, &accepts))
    }

    /// The mouse released on the list: a click's choice or fold, a drop. `None` if it isn't
    /// the list's.
    pub(super) fn release_list(&mut self) -> Option<bool> {
        if !std::mem::take(&mut self.tree_held) {
            return None;
        }
        let released = self.with_rows(|tree, source| tree.release(source))?;
        if let Some(event) = released.event {
            self.act(event);
        }
        Some(released.held)
    }

    /// What the tree says happened, done: a row chosen, a folder folded, a row moved.
    fn act(&mut self, event: ListEvent<RowKey>) {
        match event {
            ListEvent::Chosen(key) | ListEvent::Opened(key) => self.choose_row(key),
            ListEvent::Toggled(RowKey::Folder(id)) => {
                if let Some(editor) = &mut self.editor {
                    editor.toggle_folder(id);
                }
            }
            ListEvent::Dropped { from, into } => {
                // Below the rows: the last list's top.
                let place = match into {
                    DropInto::Folder(key) => key.place(),
                    DropInto::Top => Some(Place::Top(Scope::Global)),
                    DropInto::Before(_) | DropInto::After(_) => None,
                };
                if let (Some(item), Some(place)) = (from.item(), place) {
                    self.move_to(item, place);
                }
            }
            ListEvent::Toggled(_)
            | ListEvent::Renamed { .. }
            | ListEvent::Created { .. }
            | ListEvent::Checked(_) => {}
        }
    }

    /// Row `key` chosen, as a click does: its folder or its source shown in the form.
    fn choose_row(&mut self, key: RowKey) {
        match key {
            RowKey::Folder(id) => self.select_folder(id),
            RowKey::Source(id) => {
                let at = self
                    .editor
                    .as_ref()
                    .and_then(|e| e.entries.iter().position(|e| e.source.id == id));
                if let Some(at) = at {
                    self.select(at);
                }
            }
            RowKey::Section(_) | RowKey::Empty(_) => {}
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/sources/list.rs"]
mod tests;
