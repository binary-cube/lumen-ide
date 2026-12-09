//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PropertiesView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A part's own (an open list's: a hand on its rows; the octal field's), and over a
        // part saying none, the arrow: never what's under it.
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        if self.controls.hovered().is_some() {
            return Some(ViewerCursor::Arrow);
        }
        Some(match self.hit(p) {
            Some(_) => ViewerCursor::Pointer,
            // Nothing to click or select there.
            None => ViewerCursor::Arrow,
        })
    }
}

impl ui_components::Selecting for PropertiesView {
    /// Read from `&self`: the focused part's own, lent by its place (an open list has the
    /// focus while it's open).
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| match i {
            LIST => Some(&self.picker as &dyn Control),
            OCTAL => Some(&self.octal as &dyn Control),
            _ => None,
        })
    }
}

impl ui_components::Upkeep for PropertiesView {}

impl ui_components::InTab for PropertiesView {
    fn closed(&self) -> bool {
        false
    }
}

impl ui_components::TextEditing for PropertiesView {
    fn wants_text(&self) -> bool {
        self.typing() || (self.picker.is_open() && self.picker.searches())
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // The part with the keys first (an open list takes them all; the octal field its
        // own, Tab giving it the keys); the dialog's after.
        match self.with_controls(|c, parts| c.key(parts, key, reach)) {
            Some(LIST) => {
                self.list_answered();
                return true;
            }
            Some(_) => return true,
            None => {}
        }
        match key {
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Enter => self.ok(),
            // The field had the keys (or nothing takes them): they're the dialog's again.
            ViewerKey::Tab => self.with_controls(|c, parts| c.focus(parts, None)),
            _ => return false,
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.paste(parts, text.trim())).is_some()
    }
}

impl ui_components::ModalView for PropertiesView {
    fn modal_height(&self) -> Option<f32> {
        Some(HEIGHT)
    }

    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("info")
    }

    /// The footer's buttons for where applying is: Cancel / OK, Back / Apply, Stop, Close.
    fn modal_buttons(&self) -> Vec<ModalButton> {
        let button = |hit: Hit| FOOTER.iter().find(|(_, h)| *h == hit).map_or("", |(id, _)| id);
        let ready = self.model().loaded.get().is_some() && self.model().failed.get().is_none();
        let other = |hit, key: &str| ModalButton::other(button(hit), t(key));
        match &self.phase() {
            _ if !ready => vec![other(Hit::Close, "remote.props_close")],
            Phase::Editing => vec![
                ModalButton::main(button(Hit::Ok), t("remote.props_ok"), self.change().is_some()),
                other(Hit::Close, "remote.props_cancel"),
            ],
            Phase::Counting => vec![other(Hit::Back, "remote.props_back")],
            Phase::Confirm(_) => vec![
                ModalButton::main(button(Hit::Ok), t("remote.props_apply"), true),
                other(Hit::Back, "remote.props_back"),
            ],
            Phase::Applying(_) => vec![other(Hit::Stop, "remote.props_measure_stop")],
            Phase::Failed(_) => vec![other(Hit::Close, "remote.props_close")],
        }
    }

    /// What's going on, in the footer: counted, asked, applied.
    fn modal_status(&self) -> Option<ModalStatus> {
        match &self.phase() {
            Phase::Counting => Some(ModalStatus::Busy(t("remote.props_counting"))),
            Phase::Applying(total) => {
                let done = self.model().seen.load(Ordering::Relaxed);
                Some(ModalStatus::Busy(tr!("remote.props_applying", done = done, total = *total)))
            }
            Phase::Confirm(count) => {
                Some(ModalStatus::Warning(tr!("remote.props_confirm", count = *count)))
            }
            _ => None,
        }
    }

    fn subtitle(&self) -> Option<String> {
        (!self.model().place.get().address.is_empty())
            .then(|| self.model().place.get().address.clone())
    }
}

impl PropertiesView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.model().reading()
            || *self.model().measuring.get()
            || matches!(self.phase(), Phase::Applying(_))
            || self.sums.is_running()
    }
}
