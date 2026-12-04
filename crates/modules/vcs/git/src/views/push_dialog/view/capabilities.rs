//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PushDialog {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_or(p, || self.hit(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for PushDialog {
    /// Read from `&self`: the names' part lends the row typed in (only it has one: the
    /// focus leaving it lets the row go).
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| {
            let row = (i == NAMES).then_some(self.typing?)?;
            Some(&self.form.as_ref()?.lines.get(row)?.remote_name as &dyn Control)
        })
    }
}

impl ui_components::Upkeep for PushDialog {
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::InTab for PushDialog {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for PushDialog {
    fn wants_text(&self) -> bool {
        self.typing.is_some() || (self.picker.is_open() && self.picker.searches())
    }

    fn text_input(&mut self, typed: &str) -> bool {
        let took = self.with_controls(|c, parts| c.text(parts, typed)).is_some();
        // Typed with nowhere to take it: still a change of mind about a force push.
        if !took {
            self.confirming = false;
        }
        took
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // The remotes' list open has every key; a row's name its editing keys and Tab.
        if self.with_controls(|c, parts| c.key(parts, key, reach)).is_some() {
            let event = self.picker.take_event();
            self.picked(event);
            return true;
        }
        match key {
            // No key pushes: only its button, clicked.
            ViewerKey::Enter => false,
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                true
            }
            // No rows to type in.
            ViewerKey::Tab => true,
            _ => false,
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        let took = self.with_controls(|c, parts| c.paste(parts, line)).is_some();
        // Pasted with nowhere to take it: still a change of mind about a force push.
        if !took {
            self.confirming = false;
        }
        took
    }
}

impl ui_components::ModalView for PushDialog {
    fn modal_height(&self) -> Option<f32> {
        Some(44.0 + 24.0 + TABLE_TOP + ROW_H * ROWS_SHOWN as f32 + 8.0 + 30.0 + 20.0 + 10.0)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("arrow-up")
    }

    /// Push (a force push: in the danger color, asked once more), Cancel — in the footer;
    /// pressed by a click only (a push is the user's to choose: no `↵`).
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let ready = self.form.as_ref().is_some_and(|f| f.problem().is_none());
        let go = if self.confirming { t("git.push_force_confirm") } else { t("git.push_go") };
        vec![
            ModalButton::main(GO, go, ready).dangerous(self.confirming).keyless(),
            ModalButton::other(CANCEL, t("git.ref_cancel")),
        ]
    }
}
