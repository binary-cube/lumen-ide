//! The picker under the keys and the mouse: typed into, its keys and commands, a press, a drag, the wheel, hover and its tooltip.

use super::*;

impl Picker {
    /// Text typed (the search).
    pub fn text_input(&mut self, typed: &str) -> bool {
        if !self.open || !self.searches() {
            return false;
        }
        Control::text(&mut self.query, typed);
        self.filter();
        true
    }

    /// A key, while open (all of them are its own).
    pub fn key(&mut self, key: ViewerKey, reach: KeyReach) -> Option<PickerEvent> {
        if !self.open {
            return None;
        }
        let len = self.shown.len();
        let page = ROWS.saturating_sub(1).max(1);
        // Suggestions: the first ↓ (↑) lights the first (last) one.
        if self.suggest && !self.moved && matches!(key, ViewerKey::Down | ViewerKey::Up) {
            self.moved = len > 0;
            self.highlight = if key == ViewerKey::Up { len.saturating_sub(1) } else { 0 };
            self.reveal = true;
            return None;
        }
        match key {
            ViewerKey::Escape => {
                self.open = false;
                return Some(PickerEvent::Closed);
            }
            ViewerKey::Enter => {
                let chosen = self.highlighted()?;
                return Some(self.take(chosen));
            }
            ViewerKey::Down if len > 0 => self.highlight = (self.highlight + 1) % len,
            ViewerKey::Up if len > 0 => self.highlight = (self.highlight + len - 1) % len,
            ViewerKey::PageDown if len > 0 => self.highlight = (self.highlight + page).min(len - 1),
            ViewerKey::PageUp => self.highlight = self.highlight.saturating_sub(page),
            // The field's editing keys (what's typed changes: the rows filtered again).
            ViewerKey::Backspace | ViewerKey::Delete if self.searches() => {
                Control::key(&mut self.query, key, reach);
                self.filter();
            }
            ViewerKey::Left | ViewerKey::Right | ViewerKey::Home | ViewerKey::End => {
                Control::key(&mut self.query, key, reach);
            }
            _ => {}
        }
        self.reveal = true;
        None
    }

    /// An edit command on the search (`select_all`, `cut`, `undo`, `redo`); `false`: not
    /// one of its own.
    pub fn command(&mut self, id: &str) -> bool {
        if !self.open || !self.searches() {
            return false;
        }
        let Some(edited) = self.query.input.edit_command(id) else { return false };
        // What's typed changed (a cut, an undo, a case changed): the rows filtered again.
        if edited.changed {
            self.filter();
        }
        true
    }

    /// The mouse dragged after a press: its scrollbar's thumb followed (the rows scroll),
    /// or in the search what it covers selected.
    pub fn drag(&mut self, p: Point) -> bool {
        if !self.open {
            return false;
        }
        if let Some(offset) = self.bar.drag(p) {
            let changed = offset != self.scroll;
            self.scroll = offset;
            return changed;
        }
        if !self.selecting {
            return false;
        }
        Control::drag(&mut self.query, p)
    }

    /// The mouse let go (the thumb, a selection in the search).
    pub fn release(&mut self) -> bool {
        self.bar.release() | std::mem::take(&mut self.selecting)
    }

    /// Text pasted into the search: on one line (its breaks made spaces).
    pub fn paste(&mut self, text: &str) -> bool {
        self.text_input(&kernel::text::pasted_line(text))
    }

    /// What's selected in the search (copied).
    pub fn selected_text(&self) -> Option<String> {
        self.open.then(|| Control::selected_text(&self.query)).flatten()
    }

    /// A press: a row chosen, outside closes it, elsewhere on it nothing.
    pub fn press(&mut self, p: Point) -> Option<PickerEvent> {
        self.press_with(p, 1)
    }

    /// [`press`](Self::press) as the `clicks`-th of a quick series: in the search, two
    /// select a word, three all of it.
    pub fn press_with(&mut self, p: Point, clicks: u32) -> Option<PickerEvent> {
        self.selecting = false;
        if !self.open {
            return None;
        }
        if !self.area.contains(p) {
            self.open = false;
            return Some(PickerEvent::Closed);
        }
        // On its scrollbar: the thumb taken (or the rows jumped there); a drag follows.
        if let Some(offset) = self.bar.press(p) {
            self.scroll = offset;
            return None;
        }
        // Its search: × empties it (all the rows back), else the caret put, a drag selecting.
        if self.search.contains(p) {
            if Control::press(&mut self.query, p, clicks) == Press::Held {
                self.selecting = true;
            } else if self.query.take_cleared() {
                self.filter();
            }
            return None;
        }
        let (_, i) = self.rows.iter().find(|(r, _)| r.contains(p))?;
        let chosen = self.shown.get(*i).copied()?;
        Some(self.take(chosen))
    }

    /// The tooltip of the row at `p`, as its rows say ([`PickerRows::tooltip`]).
    pub fn tooltip_at(&self, p: Point) -> Option<crate::Tip> {
        let (rect, at) = self.rows.iter().find(|(r, _)| r.contains(p))?;
        let item = self.items.get(*self.shown.get(*at)?)?;
        Some(crate::Tip::new(*rect, self.render.0.tooltip(item)?))
    }

    /// The cursor over it: a hand on a row, the text cursor in the search, the arrow
    /// elsewhere on it (`None`: not over it — the view's own).
    pub fn cursor_at(&self, p: Point) -> Option<crate::ViewerCursor> {
        if !self.contains(p) {
            return None;
        }
        Some(if self.search.contains(p) {
            Control::cursor(&self.query, p).unwrap_or(crate::ViewerCursor::Text)
        } else if self.rows.iter().any(|(r, _)| r.contains(p)) {
            crate::ViewerCursor::Pointer
        } else {
            crate::ViewerCursor::Arrow
        })
    }

    /// The mouse moved: the row under it lit.
    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.rows.iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i);
        let changed = hover != self.hover;
        self.hover = hover;
        let on_search = self.search.contains(p).then_some(p);
        let clear_changed = Control::hover(&mut self.query, on_search);
        changed | clear_changed | self.bar.hover(p)
    }

    /// Its scrollbar's thumb is held (the mouse's moves go to [`Self::drag`]).
    pub fn dragging(&self) -> bool {
        self.open && self.bar.is_dragging()
    }

    /// The wheel over it.
    pub fn scroll(&mut self, dy: f32) -> bool {
        let max = (self.shown.len() as f32 * self.row_h - self.list.size.height).max(0.0);
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    /// It moves now (open, appearing): its host asks for frames while it does (else it stays
    /// half drawn until something else draws).
    pub fn is_animating(&self) -> bool {
        self.open && self.appear.animating()
    }

    /// A frame when its scrollbar next fades.
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        let appearing = (self.open && self.appear.animating()).then(kernel::time::now);
        [appearing, self.bar.next_frame()].into_iter().flatten().min()
    }
}
