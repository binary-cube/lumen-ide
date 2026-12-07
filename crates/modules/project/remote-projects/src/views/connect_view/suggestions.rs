//! The folders suggested while a path is typed: the local ones (read on a worker at each
//! key), the server's (from the browsing session), the list's keys and a suggestion taken.

use super::*;

use remote_projects_domain::suggestions::{server_suggestions, typed_server_path};

impl ConnectView {
    /// The local folders read meanwhile, shown if their text is still typed in that field
    /// (another step's, or the list closed: not).
    pub(super) fn local_folders_read(&mut self) {
        let Some((typed, found)) = self.model().local_folders.get().clone() else { return };
        let current = typed == self.value(Field::Local)
            && self.step() == Step::Contents
            && self.focused() == Field::Local;
        if current {
            self.suggestions = found;
            self.suggested = None;
        }
    }

    /// The server's folders that complete step 2's typed path: from the folders already
    /// read (the one shown counts), else asked of the browsing session once (in the
    /// background: they show when it answers, if the path still wants them).
    pub(super) fn suggest_server(&mut self) {
        self.suggested = None;
        let Some((dir, prefix)) = typed_server_path(&self.value(Field::Path), self.current())
        else {
            self.suggestions.clear();
            return;
        };
        match self.model().server_folders.get().get(&dir) {
            Some(Some(names)) => self.suggestions = server_suggestions(&dir, &prefix, names),
            Some(None) => self.suggestions.clear(),
            None => {
                self.suggestions.clear();
                self.tell(WizardMessage::Folders(dir));
            }
        }
    }

    /// The focused path completed with suggestion `i` (its folders listed next).
    pub(super) fn complete(&mut self, i: usize) {
        let Some(path) = self.suggestions.get(i).cloned() else { return };
        if self.focused() == Field::Path {
            self.input_mut(Field::Path).set_text(&format!("{path}/"));
            self.input_mut(Field::Path).end(false);
            self.suggest_server();
            return;
        }
        let path = format!("{path}{}", std::path::MAIN_SEPARATOR);
        self.input_mut(Field::Local).set_text(&path);
        self.input_mut(Field::Local).end(false);
        self.edited(Field::Local);
    }

    /// The suggestions closed (Esc, another field).
    pub(super) fn close_suggestions(&mut self) {
        self.suggestions.clear();
        self.suggested = None;
    }
}
