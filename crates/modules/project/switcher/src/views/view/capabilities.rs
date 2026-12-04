//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for SwitcherView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        self.cards.iter().any(|(r, _)| r.contains(p)).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::Selecting for SwitcherView {
    /// Read from `&self`: the filter lends its field by its place.
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| (i == FILTER).then_some(&self.filter as &dyn Control))
    }
}

impl ui_components::TextEditing for SwitcherView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    /// The filter's keys first (erasing), then the cards'.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        if self.with_controls(|c, parts| c.key(parts, key, KeyReach::default())).is_some() {
            return true;
        }
        match key {
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Enter => self.take_chosen(),
            ViewerKey::Left => self.step(-1),
            ViewerKey::Right => self.step(1),
            ViewerKey::Up => self.step(-(COLUMNS as isize)),
            ViewerKey::Down => self.step(COLUMNS as isize),
            _ => return false,
        }
        true
    }

    /// Tab goes to the next card as → does, ⇧Tab to the one before as ←.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Tab => {
                self.step(if reach.extend { -1 } else { 1 });
                true
            }
            _ => self.edit_key(key),
        }
    }
}

impl ui_components::ModalView for SwitcherView {
    fn modal_height(&self) -> Option<f32> {
        let card_w = (WIDTH - 2.0 * PAD - GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
        let rows = self.rows() as f32;
        Some(PAD + FIELD_H + GAP + rows * Self::card_height(card_w) + (rows - 1.0) * GAP + PAD)
    }

    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("folder")
    }

    fn subtitle(&self) -> Option<String> {
        Some(i18n::t("projects.switcher_subtitle"))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![
            (vec!["↑", "↓", "←", "→", "⇥"], i18n::t("projects.hint_choose")),
            (vec!["↵"], i18n::t("projects.hint_switch")),
        ]
    }
}
