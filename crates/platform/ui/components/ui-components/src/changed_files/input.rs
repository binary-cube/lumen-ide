//! The tree under the keys and the mouse: its keys, a press (a row chosen, a folder folded, a check toggled), a drag, the wheel, hover and its tooltip.

use super::*;

impl FilesTree {
    /// A key while the tree has the keys: ↑ ↓ among the rows, ← closes (or goes to the
    /// folder above), → opens (or goes into it), ↵ the file's change (a folder: opened /
    /// closed); in the search, editing. `None`: not one of its keys.
    pub fn key(&mut self, key: ViewerKey) -> Option<Option<TreeEvent>> {
        self.key_with(key, crate::KeyReach::default())
    }

    /// [`Self::key`] with how far it reaches in the search (⌥ / Ctrl: a word, ⇧: selecting).
    pub fn key_with(
        &mut self,
        key: ViewerKey,
        reach: crate::KeyReach,
    ) -> Option<Option<TreeEvent>> {
        if self.searching {
            match key {
                ViewerKey::Escape => {
                    self.searching = false;
                    return Some(None);
                }
                ViewerKey::Backspace
                | ViewerKey::Delete
                | ViewerKey::Left
                | ViewerKey::Right
                | ViewerKey::Home
                | ViewerKey::End => {
                    Control::key(&mut self.query, key, reach);
                }
                ViewerKey::Up | ViewerKey::Down | ViewerKey::Enter => {
                    self.searching = false;
                    return self.key_with(key, reach);
                }
                _ => return Some(None),
            }
            if matches!(key, ViewerKey::Backspace | ViewerKey::Delete) {
                self.scroll = 0.0;
                self.rebuild();
            }
            return Some(None);
        }
        use crate::row_keys::Step;
        let at = self.selected_row();
        self.rows.len().checked_sub(1)?;
        let page = ((self.list.size.height / self.row_h.max(1.0)).floor() as usize).max(1);
        let step =
            crate::row_keys::step(key, crate::row_keys::At { current: at, page }, &Listed(self));
        let Some(step) = step else {
            // Its keys with nothing to do (the top, the bottom, a file's →): taken all the same;
            // ↵ with nothing chosen goes on to the view holding it.
            return crate::row_keys::is_row_key(key).then_some(None);
        };
        let next = match step {
            Step::Select(n) => n,
            Step::Unfold(n) | Step::Fold(n) => {
                if let RowKind::Folder { key, .. } = &self.rows[n].kind {
                    let key = key.clone();
                    self.toggle(&key);
                }
                return Some(None);
            }
            Step::Open(n) => match &self.rows[n].kind {
                RowKind::Folder { key, .. } => {
                    let key = key.clone();
                    self.toggle(&key);
                    return Some(None);
                }
                RowKind::File { index, .. } => return Some(Some(TreeEvent::Open(*index))),
            },
        };
        self.choose(next, PressMods::default());
        self.reveal(next);
        Some(None)
    }

    /// What's selected in its search.
    pub fn selected_text(&self) -> Option<String> {
        self.searching.then(|| Control::selected_text(&self.query)).flatten()
    }

    /// An edit command for its search (⌘A, ⌘X, ⌘Z, ⇧⌘Z): `true` if it has the keys.
    pub fn command(&mut self, id: &str) -> bool {
        if !self.searching {
            return false;
        }
        let Some(edited) = self.query.input.edit_command(id) else { return false };
        // What's typed changed (a cut, an undo, a case changed): the rows again.
        if edited.changed {
            self.scroll = 0.0;
            self.rebuild();
        }
        true
    }

    /// Text typed into its search (`false`: the search hasn't the keys).
    pub fn text_input(&mut self, typed: &str) -> bool {
        if !self.searching {
            return false;
        }
        Control::text(&mut self.query, typed);
        self.scroll = 0.0;
        self.rebuild();
        true
    }

    /// A press at `p` (`clicks` in a row): a row chosen (twice: a file's change, a folder
    /// opened / closed), the search, the header's buttons. `None` if it's not on the tree;
    /// `Some(changed_mode)`: what it did.
    pub fn press(&mut self, p: Point, clicks: u32) -> Option<Option<TreeEvent>> {
        self.press_with(p, clicks, PressMods::default())
    }

    /// [`Self::press`] with the modifiers held: ⌘ / Ctrl chooses one more, ⇧ a range.
    pub fn press_with(
        &mut self,
        p: Point,
        clicks: u32,
        mods: PressMods,
    ) -> Option<Option<TreeEvent>> {
        if let Some(offset) = self.bar.press(p) {
            self.scroll = offset;
            return Some(None);
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        self.searching = hit == Hit::Search;
        self.selecting = self.searching;
        match hit {
            // × empties it (every file back), else the caret put, a drag selecting.
            Hit::Search => {
                self.selecting = Control::press(&mut self.query, p, clicks) == Press::Held;
                if self.query.take_cleared() {
                    self.scroll = 0.0;
                    self.rebuild();
                }
            }
            Hit::Mode => {
                self.flat = !self.flat;
                self.rebuild();
            }
            Hit::ExpandAll => self.expand_all(true),
            Hit::CollapseAll => self.expand_all(false),
            Hit::Row(i) => {
                let kind = self.rows.get(i)?.kind.clone();
                self.choose(i, mods);
                if mods.shift || mods.primary {
                    return Some(None);
                }
                match kind {
                    // A folder: its chevron (or a double click) opens / closes it.
                    RowKind::Folder { key, .. } => {
                        let chevron = p.x < self.chevron_end(i);
                        if clicks >= 2 || chevron {
                            self.toggle(&key);
                        }
                    }
                    RowKind::File { index, .. } if clicks >= 2 => {
                        return Some(Some(TreeEvent::Open(index)));
                    }
                    RowKind::File { .. } => {}
                }
            }
        }
        Some(None)
    }

    /// Where row `i`'s chevron ends (a press before it opens / closes the folder).
    pub(super) fn chevron_end(&self, i: usize) -> f32 {
        let layout = EntryLayout::new(self.scale(), 28.0, 16.0);
        let depth = self.rows.get(i).map_or(0, |r| r.depth);
        layout.icon_rect(layout.x(self.list.min_x(), depth), 0.0).min_x()
    }

    /// The row under `p` for a right click's menu: chosen alone unless it's among those
    /// chosen (the menu is then theirs, [`Self::chosen`]). What it is (a folder: its path).
    pub fn choose_at(&mut self, p: Point) -> Option<RowKind> {
        let i = self.hits.iter().rev().find_map(|(r, h)| match h {
            Hit::Row(i) if r.contains(p) => Some(*i),
            _ => None,
        })?;
        if !self.is_marked(i) {
            self.choose(i, PressMods::default());
        }
        Some(self.rows.get(i)?.kind.clone())
    }

    /// The file under `p` (a right click's menu).
    pub fn file_at(&mut self, p: Point) -> Option<usize> {
        let i = self.hits.iter().rev().find_map(|(r, h)| match h {
            Hit::Row(i) if r.contains(p) => Some(*i),
            _ => None,
        })?;
        let RowKind::File { index, .. } = self.rows.get(i)?.kind.clone() else { return None };
        self.select_file(index);
        Some(index)
    }

    /// When its scrollbar next needs a frame (fading).
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        self.bar.next_frame()
    }

    /// The tree is under `p` (it scrolls under the wheel).
    pub fn contains(&self, p: Point) -> bool {
        self.list.contains(p) || self.hits.iter().any(|(r, _)| r.contains(p))
    }

    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        let max = (self.rows.len() as f32 * self.row_h - self.list.size.height).max(0.0);
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    pub fn drag(&mut self, p: Point) -> bool {
        // From a press in the search: its text selected.
        if self.selecting {
            return Control::drag(&mut self.query, p);
        }
        let Some(offset) = self.bar.drag(p) else { return false };
        let changed = offset != self.scroll;
        self.scroll = offset;
        changed
    }

    pub fn release(&mut self) -> bool {
        self.selecting = false;
        self.bar.release()
    }

    /// The mouse at `p`. `true` if a redraw is needed.
    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let changed = hover != self.hover;
        self.hover = hover;
        let clear = Control::hover(&mut self.query, Some(p));
        self.bar.hover(p) | changed | clear
    }

    /// The cursor at `p`: the search's (the text's, a hand on its ×), else the view's.
    pub fn cursor_at(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.query.hit(p).then(|| Control::cursor(&self.query, p)).flatten()
    }

    /// The tooltip of what's under `p` (the header's buttons).
    pub fn tooltip_at(&self, p: Point) -> Option<crate::Tip> {
        let (r, hit) = self.hits.iter().rev().find(|(r, _)| r.contains(p))?;
        let key = match hit {
            Hit::Mode if self.flat => "changed_files.as_tree",
            Hit::Mode => "changed_files.as_list",
            Hit::ExpandAll => "tooltip.expand",
            Hit::CollapseAll => "tooltip.collapse",
            _ => return None,
        };
        Some(crate::Tip::new(*r, t(key)))
    }
}

/// Its rows, as the keys see them.
struct Listed<'a>(&'a FilesTree);

impl crate::row_keys::Rows for Listed<'_> {
    fn len(&self) -> usize {
        self.0.rows.len()
    }

    fn depth(&self, i: usize) -> usize {
        self.0.rows.get(i).map_or(0, |r| r.depth)
    }

    fn folder(&self, i: usize) -> Option<bool> {
        match &self.0.rows.get(i)?.kind {
            RowKind::Folder { expanded, .. } => Some(*expanded),
            RowKind::File { .. } => None,
        }
    }

    fn name(&self, i: usize) -> &str {
        match self.0.rows.get(i).map(|r| &r.kind) {
            Some(RowKind::Folder { label, .. }) => label,
            _ => "",
        }
    }
}
