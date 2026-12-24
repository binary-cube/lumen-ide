//! The sessions' rows moved through with the keys while the list has them (no field taking
//! them): the shared tree's ↑ ↓, Home / End, Page Up / Down, → / ← opening and closing a
//! folder (or going up to it), ↵ continuing a session (its terminal then has the keys),
//! opening a folder or showing more; typing on the rows starts the search.

use ui_components::ViewerKey;
use ui_components::list_view::ListEvent;

use super::rows::source;
use super::{Row, SEARCH_FIELD, SessionsPanel};

/// A row's identity, held by the tree: the list is made again (a read, a pin, a folder
/// opened) and a place would then be another row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum RowId {
    /// A session: its agent and its id.
    Session(&'static str, String),
    /// A folder: its id.
    Folder(String),
    /// A favorite whose session is gone: its agent and id.
    Missing(String, String),
    /// "Show more…", after the last.
    More,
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
            Row::More => RowId::More,
        })
    }

    /// The row of `id` (its place in the list).
    #[cfg(test)]
    pub(super) fn row_of(&self, id: &RowId) -> Option<usize> {
        (0..self.rows.len()).find(|n| self.row_id(*n).as_ref() == Some(id))
    }

    /// Where the row chosen is now (`None`: none, or gone).
    #[cfg(test)]
    pub(super) fn chosen_row(&self) -> Option<usize> {
        self.row_of(self.tree.0.list().cursor().chosen()?)
    }

    /// A key on the rows: `true` if it moved or opened something.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        let source = source!(self);
        let event = self.tree.0.key(key, &source);
        match event {
            Some(ListEvent::Opened(id)) => self.open_row(&id, true),
            Some(ListEvent::Toggled(id)) => self.toggle_folder(&id),
            Some(_) => {}
            // At an end, on a leaf: taken all the same.
            None => return ui_components::row_keys::is_row_key(key),
        }
        true
    }

    /// Row `id` opened (↵, a click): a session continued (`keys`: from the keys, its
    /// terminal then has them), a folder opened or closed, more sessions read.
    pub(super) fn open_row(&mut self, id: &RowId, keys: bool) {
        // The rows keep the keys unless a terminal takes them (the tree handed them over).
        self.tree.0.list_mut().cursor_mut().keep_keys();
        match id {
            RowId::Session(agent, session) => {
                let at = self.sessions.iter().position(|s| s.agent == *agent && s.id == *session);
                if let Some(i) = at {
                    self.resume(i, true);
                    // Its terminal opened: what's typed next is its.
                    if keys {
                        self.tree.0.list_mut().cursor_mut().hand_over();
                    }
                }
            }
            RowId::Folder(_) => self.toggle_folder(id),
            RowId::More => {
                self.limit = self.limit.saturating_add(super::MORE);
                self.read();
            }
            RowId::Missing(..) => {}
        }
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

    /// Folder `id` opened or closed (searching, every folder shows open: nothing to do).
    pub(super) fn toggle_folder(&mut self, id: &RowId) {
        let RowId::Folder(folder) = id else { return };
        if self.searched() {
            return;
        }
        if let Some(project) = self.project {
            crate::folders::toggle_open(project, folder);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/keys.rs"]
mod tests;
