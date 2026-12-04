//! The sessions' rows moved through with the keys while the list has them (no field taking
//! them): ↑ ↓, Home / End, Page Up / Down, → / ← opening and closing a folder (or going up
//! to it), ↵ continuing a session (its terminal then has the keys) or opening a folder — the
//! shared `ui_components::row_keys`; typing on the rows starts the search.

use ui_components::ViewerKey;
use ui_components::row_keys::{self, At, Rows, Step};

use super::{Row, SEARCH_FIELD, SessionsPanel};

/// A row's identity, held by the cursor: the list is made again (a read, a pin, a folder
/// opened) and a place would then be another row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RowId {
    /// A session: its agent and its id.
    Session(&'static str, String),
    /// A folder: its id.
    Folder(String),
    /// A favorite whose session is gone: its agent and id.
    Missing(String, String),
}

/// The rows listed, as the keys see them.
struct Listed<'a>(&'a SessionsPanel);

impl Rows for Listed<'_> {
    fn len(&self) -> usize {
        self.0.rows.len()
    }

    fn depth(&self, n: usize) -> usize {
        usize::from(matches!(self.0.rows.get(n), Some(Row::Session { nested: true, .. })))
    }

    fn folder(&self, n: usize) -> Option<bool> {
        match self.0.rows.get(n)? {
            Row::Folder(f) => Some(self.0.folders.get(*f)?.open || self.0.searched()),
            _ => None,
        }
    }

    fn name(&self, n: usize) -> &str {
        match self.0.rows.get(n) {
            Some(Row::Session { i, .. }) => self.0.sessions.get(*i).map_or("", |s| &s.title),
            Some(Row::Folder(f)) => self.0.folders.get(*f).map_or("", |f| &f.name),
            Some(Row::Missing(m)) => self.0.missing.get(*m).map_or("", |m| &m.title),
            None => "",
        }
    }
}

impl SessionsPanel {
    /// Row `n`'s identity.
    pub(super) fn row_id(&self, n: usize) -> Option<RowId> {
        Some(match self.rows.get(n)? {
            Row::Session { i, .. } => {
                let s = self.sessions.get(*i)?;
                RowId::Session(s.agent, s.id.clone())
            }
            Row::Folder(f) => RowId::Folder(self.folders.get(*f)?.id.clone()),
            Row::Missing(m) => {
                let m = self.missing.get(*m)?;
                RowId::Missing(m.agent.clone(), m.id.clone())
            }
        })
    }

    /// Where the row chosen is now (`None`: none, or gone).
    pub(super) fn chosen_row(&self) -> Option<usize> {
        let id = self.cursor.chosen()?;
        (0..self.rows.len()).find(|n| self.row_id(*n).as_ref() == Some(id))
    }

    /// A key on the rows: `true` if it moved or opened something.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        // A key reaching the rows: they have the keyboard.
        self.cursor.take_keys();
        let page = if self.row_h > 0.0 { (self.list.size.height / self.row_h) as usize } else { 1 };
        let at = At { current: self.chosen_row(), page };
        let Some(step) = row_keys::step(key, at, &Listed(self)) else {
            // At an end, on a leaf: taken all the same.
            return row_keys::is_row_key(key);
        };
        match step {
            Step::Select(n) => {
                if let Some(id) = self.row_id(n) {
                    self.cursor.choose(id);
                }
                let row = (n as f32 * self.row_h, self.row_h);
                let view = (self.scroll, self.list.size.height, self.max_scroll);
                self.scroll = row_keys::scrolled_to(row, view);
            }
            Step::Unfold(n) | Step::Fold(n) => self.toggle_folder_row(n),
            Step::Open(n) => match self.rows.get(n).copied() {
                Some(Row::Session { i, .. }) => {
                    self.resume(i, true);
                    // Its terminal opened: what's typed next is its.
                    self.cursor.hand_over();
                }
                Some(Row::Folder(_)) => self.toggle_folder_row(n),
                Some(Row::Missing(_)) | None => return false,
            },
        }
        true
    }

    /// Typing on the rows: the search takes the keys, what's typed going on at its end.
    pub(super) fn search_from_rows(&mut self, text: &str) -> bool {
        if self.typing() || self.renaming.is_some() || text.trim().is_empty() {
            return false;
        }
        if text.chars().any(char::is_control) {
            return false;
        }
        // What's searched stays: the letters go on at its end.
        self.with_controls(|c, parts| c.focus(parts, Some(SEARCH_FIELD)));
        self.query.input.end(false);
        let Some(part) = self.with_controls(|c, parts| c.text(parts, text)) else { return false };
        self.follow(part);
        true
    }

    /// Folder row `n` opened or closed (searching, every folder shows open: nothing to do).
    fn toggle_folder_row(&mut self, n: usize) {
        let Some(Row::Folder(f)) = self.rows.get(n).copied() else { return };
        if self.searched() {
            return;
        }
        if let (Some(project), Some(folder)) = (self.project, self.folders.get(f)) {
            crate::folders::toggle_open(project, &folder.id);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/panel/keys.rs"]
mod tests;
