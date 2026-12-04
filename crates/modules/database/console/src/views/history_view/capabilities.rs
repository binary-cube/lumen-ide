//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for HistoryView {
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        // A double click on a statement inserts it.
        if clicks >= 2
            && self.clearing.is_none()
            && let Some(Hit::Row(k)) = self.hit(p)
        {
            self.selected = k;
            self.choose(Pick::Insert);
            return self.action.take();
        }
        self.click(p)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if self.clearing.is_none()
            && let Some(cursor) = self.controls.cursor_at(p)
        {
            return Some(cursor);
        }
        match self.hit(p)? {
            Hit::ClearYes | Hit::ClearNo => Some(ViewerCursor::Pointer),
            _ if self.clearing.is_some() => None,
            _ => Some(ViewerCursor::Pointer),
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (rect, hit) = self.hits.iter().rev().find(|(r, _)| r.contains(p))?;
        let Hit::Row(k) = hit else { return None };
        if self.clearing.is_some() {
            return None;
        }
        let i = *self.shown.get(*k)?;
        let entry = self.entries.as_ref()?.get(i)?;
        // The whole statement when its first line doesn't say it all.
        let text = database::console::summary(&entry.text, 400);
        Some(Tip::new(*rect, text))
    }
}

impl ui_components::Selecting for HistoryView {
    /// The search's selection, else the entry chosen.
    fn selected_text(&self) -> Option<String> {
        let search = |i| (i == SEARCH).then_some(&self.query as &dyn Control);
        self.controls.selected_text_with(search).or_else(|| self.chosen().map(|e| e.text.clone()))
    }
}

impl ui_components::Upkeep for HistoryView {
    fn is_loading(&self) -> bool {
        self.entries.is_none() && self.request.is_some()
    }
}

impl ui_components::InTab for HistoryView {
    fn closed(&self) -> bool {
        self.done
    }
}
