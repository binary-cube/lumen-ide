//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ConfirmView {
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.hit(p).map(|_| ui_components::ViewerCursor::Pointer)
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
            ViewerKey::Escape => self.answer(false),
            ViewerKey::Enter => self.answer(self.on_yes),
            ViewerKey::Tab | ViewerKey::Left | ViewerKey::Right => self.on_yes = !self.on_yes,
            _ => return false,
        }
        true
    }
}

impl ui_components::ModalView for ConfirmView {
    fn modal_height(&self) -> Option<f32> {
        // As many lines as its body wrapped to last (the most before its first paint).
        let lines = self.lines.as_ref().map_or(LINES, |(_, l)| l.len().max(1));
        Some(TOP + LINE_H * lines as f32 + FOOTER_H + TOP)
    }

    /// As wide as the app's own questions, wider only for a long title.
    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        self.question.as_ref().map(|q| q.icon)
    }
}
