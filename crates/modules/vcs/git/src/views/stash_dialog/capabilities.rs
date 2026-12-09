//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for StashDialog {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        let (r, tip) = self.tips.iter().find(|(r, _)| r.contains(p))?;
        Some(ui_components::Tip::new(*r, tip.clone()))
    }

    /// The field's own over it; the boxes' and the rows' a hand.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p).or_else(|| self.hit(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for StashDialog {
    /// Read from `&self`: the field's own, lent by its place.
    fn selected_text(&self) -> Option<String> {
        self.controls
            .selected_text_with(|i| (i == MESSAGE).then_some(&self.message as &dyn Control))
    }
}

impl ui_components::Upkeep for StashDialog {}

impl ui_components::InTab for StashDialog {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for StashDialog {
    fn wants_text(&self) -> bool {
        self.pushing()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        if !self.pushing() {
            return false;
        }
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => {
                self.go();
                true
            }
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                true
            }
            _ => self.with_controls(|c, parts| c.key(parts, key, reach)).is_some(),
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        // One line: its breaks made spaces.
        let line = text.split(['\n', '\r']).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if !self.pushing() {
            return false;
        }
        self.with_controls(|c, parts| c.paste(parts, &line)).is_some()
    }
}

impl ui_components::ModalView for StashDialog {
    fn modal_height(&self) -> Option<f32> {
        Some(if self.pushing() { 220.0 } else { 110.0 })
    }

    fn modal_width(&self) -> Option<f32> {
        Some(560.0)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some(if self.pushing() { "archive-down" } else { "archive-up" })
    }

    /// Stash / Apply (↵), Cancel — in the window's footer; Stash greyed while it runs or
    /// while the options don't go together.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let can = !self.write.model().running() && self.options().check().is_ok();
        vec![
            ModalButton::main("go", self.go_label(), can),
            ModalButton::other("cancel", t("git.ref_cancel")),
        ]
    }

    fn subtitle(&self) -> Option<String> {
        Some(match &self.request.as_ref()?.asked {
            StashAsked::Push { branch, paths, .. } if paths.is_empty() => {
                tr!("git.stash_on", name = branch.as_str())
            }
            StashAsked::Push { paths, .. } => tr!("git.stash_files", count = paths.len()),
            StashAsked::Apply(stash) => stash.message.clone(),
        })
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], self.go_label())]
    }
}

impl StashDialog {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.write.model().running()
    }
}
