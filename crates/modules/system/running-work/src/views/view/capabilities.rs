//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RunningView {
    /// Its parts' (the list's scrollbar); elsewhere the modal's own.
    fn cursor_at(&self, p: kernel::Point) -> Option<ui_components::ViewerCursor> {
        self.controls.cursor_at(p)
    }
}

impl ui_components::Upkeep for RunningView {}

impl ui_components::InTab for RunningView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for RunningView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        // Stopping: every key kept (Esc leaves nothing midway), none does anything.
        if self.stopping().is_some() {
            return true;
        }
        let count = self.buttons().len();
        match key {
            ViewerKey::Escape => self.answer(CloseAnswer::Cancel),
            ViewerKey::Enter => {
                let button = self.buttons().get(self.focus).copied().unwrap_or(Button::Cancel);
                self.answer(button.answer());
            }
            ViewerKey::Tab | ViewerKey::Right => self.focus = (self.focus + 1) % count,
            ViewerKey::Left => self.focus = (self.focus + count - 1) % count,
            _ => return false,
        }
        true
    }
}

impl ui_components::ModalView for RunningView {
    fn modal_height(&self) -> Option<f32> {
        if let Some(stopping) = self.stopping() {
            return Some(crate::stopping::height(stopping));
        }
        let (rows, more) = self.shown();
        let more = if more > 0 { MORE_H } else { 0.0 };
        Some(
            TOP + LINE_H * self.intro_lines.unwrap_or(INTRO_LINES) as f32
                + ds::space::MD
                + GROUP_H * self.shown_groups() as f32
                + ROW_H * rows as f32
                + more,
        )
    }

    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some(if self.stopping().is_some() { "log-out" } else { "clock" })
    }

    /// While stopping: nothing to leave midway (no `esc`, × does nothing).
    fn modal_closable(&self) -> bool {
        self.stopping().is_none()
    }

    /// Right to left: Stop and close (in the danger color), Wait, Cancel — the one with the
    /// keys ringed (Cancel at first: ↵ never stops anything by itself).
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        self.buttons()
            .iter()
            .enumerate()
            .rev()
            .map(|(i, b)| {
                let button = match b {
                    Button::Cancel => ModalButton::other(b.id(), t("running.cancel")),
                    Button::Wait => ModalButton::other(b.id(), t("running.wait")),
                    Button::Stop => ModalButton::danger(b.id(), t(self.stop_label())),
                };
                button.focused(i == self.focus)
            })
            .collect()
    }

    fn may_close(&mut self) -> bool {
        self.stopping().is_none()
    }
}

impl RunningView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.waiting() || self.stopping().is_some_and(|s| !s.done())
    }
}
