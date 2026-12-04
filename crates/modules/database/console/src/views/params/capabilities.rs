//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ParamsView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        self.hit(p).map(|_| ViewerCursor::Pointer)
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (rect, hit) = self.hits.iter().rev().find(|(r, _)| r.contains(p))?;
        let label = match hit {
            Hit::Kind(_, ValueKind::Text) => t("console.param_text_tip"),
            Hit::Kind(_, ValueKind::Number) => t("console.param_number_tip"),
            Hit::Kind(_, ValueKind::Null) => t("console.param_null_tip"),
            Hit::Kind(_, ValueKind::Raw) => t("console.param_raw_tip"),
            Hit::Remember(_) => t("console.params_remember_tip"),
            _ => return None,
        };
        Some(Tip::new(*rect, label))
    }
}

impl ui_components::Selecting for ParamsView {
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| {
            (i == VALUES).then(|| self.inputs.get(self.row).map(|f| f as &dyn Control)).flatten()
        })
    }
}

impl ui_components::InTab for ParamsView {
    fn closed(&self) -> bool {
        self.done
    }
}
