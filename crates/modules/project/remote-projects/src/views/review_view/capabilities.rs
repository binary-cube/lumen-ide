//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for TransferReview {
    /// Its parts' (the list's scrollbar), else a hand over what can be pressed.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_or(p, || self.hit(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Upkeep for TransferReview {
    fn purge(&mut self) {
        // The copies read for comparing go; the list stays.
        self.tell(ReviewMessage::Purge);
    }
}

impl ui_components::TextEditing for TransferReview {
    fn wants_text(&self) -> bool {
        // Space checks the highlighted row.
        *self.phase() == Phase::Review
    }

    fn text_input(&mut self, text: &str) -> bool {
        if text == " "
            && *self.phase() == Phase::Review
            && let Some(i) = self.highlight
        {
            self.toggle(i);
        }
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let len = self.rows().len();
        // While transferring, the list is locked: Esc stops it.
        if *self.phase() == Phase::Applying {
            if key == ViewerKey::Escape {
                self.stop();
            }
            return true;
        }
        match key {
            ViewerKey::Down if len > 0 => {
                self.highlight = Some(self.highlight.map_or(0, |h| (h + 1).min(len - 1)));
            }
            ViewerKey::Up => self.highlight = self.highlight.map(|h| h.saturating_sub(1)),
            ViewerKey::Left | ViewerKey::Right => {
                let server = key == ViewerKey::Left;
                if let Some(h) = self.highlight
                    && self.rows().get(h).is_some_and(|r| r.change.conflict)
                {
                    self.tell(ReviewMessage::Take(h, server));
                }
            }
            ViewerKey::Enter => match self.phase() {
                Phase::Review => self.apply(),
                Phase::Done { .. } | Phase::Failed(_) => self.action = Some(ViewerAction::Close),
                _ => {}
            },
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            _ => return false,
        }
        true
    }
}

impl TransferReview {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        matches!(self.phase(), Phase::Planning | Phase::Applying)
    }
}
