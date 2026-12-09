//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ProfileView {
    /// It says when a move changes what's under the mouse (the timeline's reading, a row,
    /// a button): nothing is drawn again for a move that changes nothing.
    fn hover_tells_changes(&self) -> bool {
        true
    }

    /// A scrollbar's (over it, or held): the bar's; a hand on what's clicked (a button, a
    /// part's own: a bar of the flame graph).
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.bar_or(p, || match self.hit(p) {
            Some(_) => Some(ViewerCursor::Pointer),
            None => Some(self.controls.cursor_at(p).unwrap_or(ViewerCursor::Arrow)),
        })
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        // The timeline's reading: every series at the moment under the mouse.
        if self.timeline.is_some_and(|r| r.contains(p)) {
            return self.chart.tooltip(p);
        }
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Upkeep for ProfileView {}

impl ui_components::TextEditing for ProfileView {
    /// The keys: the part's under the mouse that takes them (the flame graph's), else the
    /// page's scroll.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        // Only a part that has them: with none, Tab isn't one to give them to one.
        if self.controls.focused().is_some()
            && self.with_controls(|c, parts| c.key(parts, key, KeyReach::default())).is_some()
        {
            return true;
        }
        let page = (self.view_h - LINE).max(LINE);
        let to = match key {
            ViewerKey::Up => self.scroll - LINE,
            ViewerKey::Down => self.scroll + LINE,
            ViewerKey::PageUp => self.scroll - page,
            ViewerKey::PageDown => self.scroll + page,
            ViewerKey::Home => 0.0,
            ViewerKey::End => self.content_h,
            _ => return false,
        };
        self.scroll = to;
        self.clamp_scroll();
        true
    }
}

impl ProfileView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.store.running() > 0
    }
}
