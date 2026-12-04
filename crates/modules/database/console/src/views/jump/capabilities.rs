//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for JumpView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        match self.hit(p)? {
            Hit::Inside => None,
            _ => Some(ViewerCursor::Pointer),
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (rect, hit) = self.hits.iter().rev().find(|(r, _)| r.contains(p))?;
        let label = match hit {
            Hit::Rename(_) => t("console.rename"),
            Hit::Delete(_) => t("console.delete"),
            _ => return None,
        };
        Some(Tip::new(*rect, label))
    }
}

impl ui_components::Selecting for JumpView {
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| (i == FILTER).then_some(&self.filter as &dyn Control))
    }
}

impl ui_components::InTab for JumpView {
    fn closed(&self) -> bool {
        self.done
    }
}
