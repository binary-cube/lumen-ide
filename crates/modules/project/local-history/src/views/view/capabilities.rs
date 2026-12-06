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
        let rows = || self.row_at(p).map(|_| ViewerCursor::Pointer);
        self.controls.cursor_at(p).or_else(rows)
    }
}

impl ui_components::Upkeep for HistoryView {
    /// Its scrollbar fading, its rows' motion: a frame when either next changes (as they
    /// said at the paint); one now when "Revert" was just drawn under the mouse.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        if self.under.relit {
            return Some(kernel::time::now());
        }
        let list = self.list.frame_deadline();
        match (self.controls.next_frame(), list) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

impl ui_components::TextEditing for HistoryView {
    /// The revisions: the shared keys (↑ ↓ Home End Page Up / Down, letters); ↵ compares
    /// the one chosen.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let source = VersionRows::of(&self.listed, self.list.chosen().copied(), &self.under);
        let event = self.list.key(key, &source);
        let taken = event.is_some();
        self.pending = self.listed_event(event).or(self.pending.take());
        // At an end: taken all the same (never the tab's hidden document's).
        taken || ui_components::row_keys::is_row_key(key)
    }
}
