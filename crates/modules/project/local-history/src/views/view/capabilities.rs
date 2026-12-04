//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for HistoryView {
    fn status(&self) -> Option<String> {
        Some(tr!("history.versions", count = self.revisions.len()))
    }
}

impl ui_components::Pointing for HistoryView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let rows = || self.hit(p).map(|_| ViewerCursor::Pointer);
        self.controls.cursor_at(p).or_else(rows)
    }
}

impl ui_components::Upkeep for HistoryView {
    /// Its scrollbar fading: a frame when it next changes (as its parts said at the paint).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::TextEditing for HistoryView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let last = self.revisions.len().saturating_sub(1);
        let next = match (key, self.selected) {
            (ViewerKey::Down, Some(i)) => (i + 1).min(last),
            (ViewerKey::Up, Some(i)) => i.saturating_sub(1),
            (ViewerKey::Down | ViewerKey::Up, None) => 0,
            (ViewerKey::Enter, Some(i)) => {
                self.pending = self.compare(i);
                return true;
            }
            _ => return false,
        };
        if self.revisions.is_empty() {
            return false;
        }
        self.selected = Some(next);
        self.reveal(next);
        true
    }
}
