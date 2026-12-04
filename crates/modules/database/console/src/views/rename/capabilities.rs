//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RenameView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        self.hit(p).map(|_| ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for RenameView {
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| (i == FIELD).then_some(&self.input as &dyn Control))
    }
}

impl ui_components::InTab for RenameView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for RenameView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed));
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => {
                self.give();
            }
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Tab => return false,
            // The field's editing keys (⌦ at its end too: nothing to delete).
            ViewerKey::Delete => {
                self.with_controls(|c, parts| c.key(parts, key, reach));
            }
            key => return self.with_controls(|c, parts| c.key(parts, key, reach)).is_some(),
        }
        true
    }
}

impl ui_components::ModalView for RenameView {
    fn modal_height(&self) -> Option<f32> {
        Some(HEIGHT)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("file-pen")
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(i18n::tr!(
            "console.confirm_subtitle",
            console = r.name.as_str(),
            source = r.source_name.as_str()
        ))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], t("console.rename"))]
    }
}
