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

    /// The keys of the listing (step 2) and of the tree (step 3).
    pub(super) fn list_key(&mut self, key: ViewerKey) -> bool {
        let step = self.step();
        let len = if step == Step::Folder { self.listing().len() } else { self.tree().len() };
        match key {
            ViewerKey::Down if len > 0 => {
                self.highlight = Some(self.highlight.map_or(0, |h| (h + 1).min(len - 1)));
            }
            ViewerKey::Up => self.highlight = self.highlight.map(|h| h.saturating_sub(1)),
            ViewerKey::Tab => {
                self.on_list = false;
                self.focus(if step == Step::Folder { Field::Path } else { Field::Name });
            }
            ViewerKey::Right | ViewerKey::Enter if step == Step::Folder => {
                match self.highlight.and_then(|h| self.listing().get(h)).filter(|e| e.is_dir) {
                    Some(entry) => {
                        let name = entry.path.rsplit('/').next().unwrap_or("").to_owned();
                        let dir = join(self.current(), &name);
                        self.go(dir);
                    }
                    None if key == ViewerKey::Enter => self.choose(),
                    None => {}
                }
            }
            ViewerKey::Left | ViewerKey::Backspace if step == Step::Folder => {
                let up = parent(self.current());
                self.go(up);
            }
            ViewerKey::Right | ViewerKey::Left => {
                let Some(h) = self.highlight.filter(|h| *h < len) else { return true };
                let node = &self.tree()[h];
                if node.is_dir && node.expanded != (key == ViewerKey::Right) {
                    self.expand(h);
                } else if key == ViewerKey::Left {
                    // On its folder.
                    let depth = node.depth;
                    self.highlight =
                        self.tree()[..h].iter().rposition(|n| n.depth < depth).or(Some(h));
                }
            }
            ViewerKey::Enter if self.editing() => self.save(),
            ViewerKey::Enter => self.connect(),
            ViewerKey::Escape if self.busy() => self.stop(),
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            _ => return false,
        }
        true
    }
}
