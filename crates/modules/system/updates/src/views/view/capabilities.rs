//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for NotesView {
    /// Over the notes the I-beam (they're selected); elsewhere, the bar too, the arrow (the
    /// buttons are the footer's: a hand).
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        Some(self.controls.cursor_at(p).unwrap_or(ViewerCursor::Arrow))
    }

    /// A press: the notes' selection (⇧ extends it), or their bar.
    fn press_with(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        self.action.take()
    }
}

impl ui_components::Selecting for NotesView {
    fn select_all(&mut self) -> bool {
        self.with_controls(|c, parts| c.command(parts, "select_all")).is_some()
    }

    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| (i == READ).then_some(&self.read as &dyn Control))
    }

    fn clear_selection(&mut self) -> bool {
        self.read.clear_selection()
    }
}

impl ui_components::Upkeep for NotesView {
    // Its scrollbar asks for its own frames while it's drawn.
}

impl ui_components::InTab for NotesView {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for NotesView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Enter => self.press(Hit::Go),
            ViewerKey::Escape => self.press(Hit::Close),
            _ => return false,
        }
        true
    }
}

impl ui_components::ModalView for NotesView {
    /// As tall as its notes (unwrapped: a long line taking two rows scrolls a little),
    /// between a short window and [`MAX_HEIGHT`]; past it, they scroll.
    fn modal_height(&self) -> Option<f32> {
        let notes: f32 = self
            .read
            .blocks()
            .iter()
            .map(|b| match b.kind {
                BlockKind::Heading => HEADING_ROW,
                BlockKind::Gap => GAP_ROW,
                _ => BODY_ROW,
            })
            .sum();
        Some((notes + FOOTER + HEADER).clamp(MIN_HEIGHT, MAX_HEIGHT))
    }

    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_title_widens(&self) -> bool {
        false
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some(crate::ICON)
    }

    /// In the window's footer, the first the rightmost: the main one (↵), Skip, Close.
    /// While it downloads, Skip can't be pressed (it would stop it); Close only hides the
    /// window (the download goes on, its notification follows it).
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let (go, can_go) = self.go_label();
        // Downloaded: only when to restart is left (now, or later — at the next start);
        // skipping it means nothing any more.
        if matches!(state::phase(), Phase::Ready { .. }) {
            return vec![
                ModalButton::main("go", go, can_go),
                ModalButton::other("close", t("updates.notes_later")),
            ];
        }
        let mut skip = ModalButton::other("skip", t("updates.notes_skip"));
        skip.enabled = !matches!(state::phase(), Phase::Downloading { .. });
        vec![
            ModalButton::main("go", go, can_go),
            skip,
            ModalButton::other("close", t("updates.notes_close")),
        ]
    }

    /// Why the download failed (its progress is under the notes).
    fn modal_status(&self) -> Option<ui_components::ModalStatus> {
        use ui_components::ModalStatus;
        match state::phase() {
            // How far it went is under the notes: only a failure here.
            Phase::Downloading { .. } | Phase::Ready { .. } => None,
            _ => state::download_failed().map(ModalStatus::Failed),
        }
    }

    fn subtitle(&self) -> Option<String> {
        let notes = self.notes.as_ref()?;
        Some(i18n::tr!(
            "updates.notes_subtitle",
            current = kernel::brand::version(),
            date = notes.date.as_str(),
            size = i18n::bytes(notes.size)
        ))
    }
}

impl NotesView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        matches!(state::phase(), Phase::Downloading { .. })
    }
}
