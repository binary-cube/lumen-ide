//! The sources' list moved through with the keys, as every tree: ↑ ↓, Home / End, Page Up /
//! Down through its folders and sources (a list's title isn't a row), → opening a folder or
//! going into it, ← closing it or going up to its parent — the shared
//! `ui_components::row_keys` over the rows shown; a step chooses a row as a click does, and
//! the list scrolls to it at its next paint.

use ui_components::ViewerKey;
use ui_components::row_keys::{self, At, Rows, Step};

use crate::sources::form::{Editor, ListRow};

use super::SourcesView;

/// The rows the keys move through: the folders and the sources shown, in order.
struct Shown<'a> {
    editor: &'a Editor,
    rows: Vec<ListRow>,
}

impl<'a> Shown<'a> {
    fn of(editor: &'a Editor) -> Self {
        let rows = editor
            .list_rows()
            .into_iter()
            .filter(|r| matches!(r, ListRow::Folder { .. } | ListRow::Source { .. }))
            .collect();
        Self { editor, rows }
    }

    /// The row chosen now (a folder or a source).
    fn chosen(&self) -> Option<usize> {
        self.rows.iter().position(|r| chosen(self.editor, r))
    }
}

/// Row `row` is the one chosen (its folder or its source selected).
pub(super) fn chosen(editor: &Editor, row: &ListRow) -> bool {
    match row {
        ListRow::Folder { id, .. } => editor.selected_folder == Some(*id),
        ListRow::Source { index, .. } => editor.selected == Some(*index),
        _ => false,
    }
}

impl Rows for Shown<'_> {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn depth(&self, i: usize) -> usize {
        match self.rows.get(i) {
            Some(ListRow::Folder { depth, .. } | ListRow::Source { depth, .. }) => {
                usize::from(*depth)
            }
            _ => 0,
        }
    }

    fn folder(&self, i: usize) -> Option<bool> {
        match self.rows.get(i) {
            Some(ListRow::Folder { open, .. }) => Some(*open),
            _ => None,
        }
    }

    fn name(&self, i: usize) -> &str {
        match self.rows.get(i) {
            Some(ListRow::Folder { id, .. }) => self.editor.folder(*id).map_or("", |f| &f.name),
            Some(ListRow::Source { index, .. }) => {
                self.editor.entries.get(*index).map_or("", |e| &e.source.name)
            }
            _ => "",
        }
    }
}

/// How many rows a page of the list moves (Page Up / Down).
const PAGE: usize = 8;

impl SourcesView {
    /// `key` goes to the list: ↑ ↓ Home End Page Up / Down while nothing or the filter has
    /// the keys; ← → too, while the filter has nothing typed (else they're its caret's).
    pub(super) fn list_has_keys(&self, key: ViewerKey) -> bool {
        use crate::sources::form::Field;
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

    /// A key on the list's rows: `true` if it moved or opened something. ↵ isn't one: it's
    /// the window's OK.
    pub(super) fn tree_key(&mut self, key: ViewerKey) -> bool {
        if matches!(key, ViewerKey::Enter) {
            return false;
        }
        let Some(editor) = &self.editor else { return false };
        let shown = Shown::of(editor);
        let at = At { current: shown.chosen(), page: PAGE };
        let Some(step) = row_keys::step(key, at, &shown) else { return false };
        let row = |i: usize| shown.rows.get(i).copied();
        match step {
            Step::Select(i) => {
                let focus = self.focus.clone();
                match row(i) {
                    Some(ListRow::Folder { id, .. }) => self.select_folder(id),
                    Some(ListRow::Source { index, .. }) => self.select(index),
                    _ => return false,
                }
                // The list keeps the keys it had (the filter's, or none).
                self.focus = focus;
                self.sync_focus();
                self.reveal_chosen = true;
            }
            Step::Unfold(i) | Step::Fold(i) | Step::Open(i) => {
                let Some(ListRow::Folder { id, .. }) = row(i) else { return false };
                if let Some(editor) = &mut self.editor {
                    editor.toggle_folder(id);
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/sources/keys.rs"]
mod tests;
