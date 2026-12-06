//! The tree under the keys and the mouse: its search's keys and the rows' (the shared tree's),
//! a press (its head's buttons, a row chosen, a folder folded), a drag, the wheel, hover and
//! its tooltip.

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
                self.searched();
            }
            return Some(None);
        }
        if self.rows.is_empty() {
            return None;
        }
        let (nodes, source) = self.split();
        let Some(event) = nodes.key(key, &source) else {
            // Its keys with nothing to do (the top, the bottom, a file's →): taken all the same.
            return crate::row_keys::is_row_key(key).then_some(None);
        };
        Some(self.answer(event, true))
    }

    /// What the tree's `event` asks (`opens`: a file opened opens its change): a fold done
    /// here, a file's change.
    fn answer(&mut self, event: ListEvent<RowKey>, opens: bool) -> Option<TreeEvent> {
        match event {
            ListEvent::Toggled(key) => self.toggle_key(key),
            ListEvent::Opened(key) if opens => {
                if let Some(Target::File(i)) = self.targets.get(&key) {
                    return Some(TreeEvent::Open(*i));
                }
            }
            _ => {}
        }
        None
    }

    /// The search changed: the rows again, from the top.
    fn searched(&mut self) {
        self.nodes.list_mut().scroll_to(0.0);
        self.rebuild();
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
            self.searched();
        }
        true
    }

    /// Text typed into its search (`false`: the search hasn't the keys).
    pub fn text_input(&mut self, typed: &str) -> bool {
        if !self.searching {
            return false;
        }
        Control::text(&mut self.query, typed);
        self.searched();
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
        if self.nodes.list_mut().press_bar(p) {
            return Some(None);
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let Some(hit) = hit else { return self.press_row((p, clicks), mods) };
        self.searching = hit == Hit::Search;
        self.selecting = self.searching;
        match hit {
            // × empties it (every file back), else the caret put, a drag selecting.
            Hit::Search => {
                self.selecting = Control::press(&mut self.query, p, clicks) == Press::Held;
                if self.query.take_cleared() {
                    self.searched();
                }
            }
            Hit::Mode => {
                self.flat = !self.flat;
                self.rebuild();
            }
            Hit::ExpandAll => self.expand_all(true),
            Hit::CollapseAll => self.expand_all(false),
        }
        Some(None)
    }

    /// A press on the rows: one chosen (⌘ / ⇧: more); a folder's chevron (or a double click)
    /// folds it, a file's double click opens its change. `None`: no row there.
    fn press_row(
        &mut self,
        (p, clicks): (Point, u32),
        mods: PressMods,
    ) -> Option<Option<TreeEvent>> {
        if !self.list.contains(p) {
            return None;
        }
        self.searching = false;
        self.selecting = false;
        let (nodes, source) = self.split();
        let event = nodes.click_with((p, mods), &source)?;
        let plain = !mods.shift && !mods.primary;
        match event {
            // A folder clicked twice beside its chevron.
            ListEvent::Chosen(key) if plain && clicks >= 2 => {
                if matches!(self.targets.get(&key), Some(Target::Folder(_))) {
                    let (nodes, source) = self.split();
                    nodes.folding(key, &source);
                    self.toggle_key(key);
                }
                Some(None)
            }
            event => Some(self.answer(event, clicks >= 2)),
        }
    }

    /// The row under `p` for a right click's menu: chosen alone unless it's among those
    /// chosen (the menu is then theirs, [`Self::chosen`]). What it is (a folder: its path).
    pub fn choose_at(&mut self, p: Point) -> Option<RowKind> {
        let i = self.row_at(p)?;
        self.choose_for_menu(i);
        Some(self.rows.get(i)?.kind.clone())
    }

    /// The file under `p` (a right click's menu).
    pub fn file_at(&mut self, p: Point) -> Option<usize> {
        let i = self.row_at(p)?;
        let RowKind::File { index, .. } = self.rows.get(i)?.kind else { return None };
        self.choose_for_menu(i);
        Some(index)
    }

    /// The row under `p`, as drawn last.
    fn row_at(&mut self, p: Point) -> Option<usize> {
        let (nodes, source) = self.split();
        let key = nodes.key_at(p, &source)?;
        self.keys.iter().position(|k| *k == key)
    }

    /// Row `i` chosen alone, unless it's among those chosen.
    fn choose_for_menu(&mut self, i: usize) {
        let Some(&key) = self.keys.get(i) else { return };
        let list = self.nodes.list_mut();
        if !list.is_selected(&key) {
            list.choose(key);
        }
    }

    /// When it next needs a frame: now while a fold slides, else its scrollbar's (fading).
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        self.nodes.frame_deadline()
    }

    /// The tree is under `p` (it scrolls under the wheel).
    pub fn contains(&self, p: Point) -> bool {
        self.list.contains(p) || self.hits.iter().any(|(r, _)| r.contains(p))
    }

    pub fn scroll_by(&mut self, dy: f32) -> bool {
        self.nodes.list_mut().scroll(dy)
    }

    pub fn drag(&mut self, p: Point) -> bool {
        // From a press in the search: its text selected.
        if self.selecting {
            return Control::drag(&mut self.query, p);
        }
        self.nodes.list_mut().drag_bar(p).unwrap_or(false)
    }

    pub fn release(&mut self) -> bool {
        self.selecting = false;
        self.nodes.list_mut().release_bar()
    }

    /// The mouse at `p`. `true` if a redraw is needed.
    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let changed = hover != self.hover;
        self.hover = hover;
        let clear = Control::hover(&mut self.query, Some(p));
        let rows = if self.list.contains(p) { self.nodes.hover(p) } else { self.nodes.hover_out() };
        rows | changed | clear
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
