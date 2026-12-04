//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ConfirmView {
    /// Its parts' (the statements' scrollbar), else a hand over its buttons.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_or(p, || self.hit(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::InTab for ConfirmView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for ConfirmView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Enter => {
                self.press(Hit::Go);
                true
            }
            ViewerKey::Escape => {
                self.cancel();
                true
            }
            _ => false,
        }
    }
}

impl ui_components::ModalView for ConfirmView {
    /// As tall as what it shows: the source, the reasons, the statements' box (fitted to
    /// them), the note, the tick and the buttons.
    fn modal_height(&self) -> Option<f32> {
        self.request.as_ref().map(content_height)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("alert")
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(i18n::tr!(
            "console.confirm_subtitle",
            console = r.console.as_str(),
            source = r.source.as_str()
        ))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        let label = self.request.as_ref().map(ConfirmRequest::go_label).unwrap_or_default();
        vec![(vec!["↵"], label)]
    }
}
