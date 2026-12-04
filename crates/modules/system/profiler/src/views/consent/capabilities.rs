//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ConsentView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A part under the mouse (the length's list open): its own cursor, never the text's
        // under it.
        if self.controls.hovered().is_some() {
            return Some(self.controls.cursor_at(p).unwrap_or(ViewerCursor::Arrow));
        }
        Some(self.hit(p).map_or(ViewerCursor::Arrow, |_| ViewerCursor::Pointer))
    }
}

impl ui_components::TextEditing for ConsentView {
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // The part with the focus (the open list: every key its own).
        if self.with_controls(|c, parts| c.key(parts, key, reach)).is_some() {
            let event = self.picker.take_event();
            self.picked(event);
            return true;
        }
        match key {
            ViewerKey::Enter => {
                self.start();
                true
            }
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                true
            }
            _ => false,
        }
    }
}

impl ui_components::ModalView for ConsentView {
    fn modal_height(&self) -> Option<f32> {
        Some(HEIGHT)
    }

    fn modal_width(&self) -> Option<f32> {
        Some(560.0)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some(crate::ICON)
    }

    fn draws_footer(&self) -> bool {
        true
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], t("profiler.start")), (vec!["esc"], t("profiler.cancel"))]
    }

    fn subtitle(&self) -> Option<String> {
        Some(t("profiler.consent_subtitle"))
    }
}
