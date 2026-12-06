//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl ui_components::TextEditing for LogView {
    /// One of the filter bar's fields (the branches panel's, the files' search) has the
    /// keys.
    fn wants_text(&self) -> bool {
        self.bar.focus.is_some()
            || self.bar.picker.is_some()
            || (self.files_focused() && self.tree.searching)
            || self.branches_focused()
    }

    /// To the part with the focus (the Date picker: its field, or Space picking the day
    /// the keys are on; the files' search), else to the filter bar's field with the keys.
    fn text_input(&mut self, typed: &str) -> bool {
        self.take_text(typed, false)
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        if self.bar.picker.is_some() {
            return self.edit_key_with(key, ui_components::KeyReach::default());
        }
        // A field of the bar typed in: it has every key.
        if self.bar.focus.is_some() {
            return self.part_key(key, ui_components::KeyReach::default());
        }
        // A list open without a search (the order's): its keys, as its footer says.
        if let Some(popup) = &self.bar.popup {
            match key {
                ViewerKey::Escape => self.close_popup(),
                ViewerKey::Up => self.step_popup(-1),
                ViewerKey::Down => self.step_popup(1),
                ViewerKey::Enter => {
                    let row = popup.active.or_else(|| {
                        popup.rows.iter().position(|r| r.choice != super::filters::Choice::Header)
                    });
                    if let Some(i) = row {
                        self.choose_row(i);
                    }
                }
                _ => return false,
            }
            return true;
        }
        // The files' tree has the keys: its own (↵: the change beside).
        if self.part_key(key, ui_components::KeyReach::default()) {
            return true;
        }
        let rows = ui_components::row_keys::List(self.rows().len());
        let page = (self.list.size.height / self.row_h.max(1.0)) as usize;
        let at = ui_components::row_keys::At { current: self.selected, page };
        let next = match (key, self.selected) {
            // Enter: the (first shown) file's changes, beside.
            (ViewerKey::Enter, Some(_)) => {
                let first = self.tree.selected_file().or((!self.files.is_empty()).then_some(0));
                self.pending = first.and_then(|i| self.compare_file(i));
                return self.pending.is_some();
            }
            (ViewerKey::Escape, Some(_)) => {
                self.clear_selection_state();
                return true;
            }
            // The rows: the shared keys (↑ ↓ Home End Page Up / Down).
            // At an end: taken all the same (never the tab's hidden document's).
            _ => match ui_components::row_keys::step(key, at, &rows) {
                Some(ui_components::row_keys::Step::Select(i)) => i,
                _ => return ui_components::row_keys::is_row_key(key),
            },
        };
        if self.rows().is_empty() {
            return false;
        }
        self.select(next);
        self.reveal(next);
        true
    }

    /// The Date picker open has every key; then the filter bar's field typed in; the files'
    /// search with its reach (⌥ by word, ⇧ selecting).
    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        // The picker open (it has the focus as its parts are made).
        if self.bar.picker.is_some() {
            self.part_key(key, reach);
            return true;
        }
        if (self.bar.focus.is_some() || self.tree.searching) && self.part_key(key, reach) {
            return true;
        }
        self.edit_key(key)
    }

    /// Its first line, as typed (to the part with the focus as pasted).
    fn paste(&mut self, text: &str) -> bool {
        self.take_text(text.lines().next().unwrap_or_default(), true)
    }
}
