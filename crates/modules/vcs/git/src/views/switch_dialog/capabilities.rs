//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for SwitchDialog {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        let (r, state) = self.badges.iter().rev().find(|(r, _)| r.contains(p))?;
        Some(ui_components::Tip::new(*r, crate::views::files_tree::state_name(*state)))
    }

    fn cursor_at(&self, _p: Point) -> Option<ViewerCursor> {
        Some(ViewerCursor::Arrow)
    }
}

impl ui_components::Upkeep for SwitchDialog {}

impl ui_components::InTab for SwitchDialog {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for SwitchDialog {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Enter if !self.write.model().running() => {
                self.go(true);
            }
            ViewerKey::Escape if !self.write.model().running() => {
                self.action = Some(ViewerAction::Close);
            }
            _ => return false,
        }
        true
    }
}

impl ui_components::ModalView for SwitchDialog {
    fn modal_height(&self) -> Option<f32> {
        let rows = self.request.as_ref()?.files.len().clamp(1, ROWS_SHOWN);
        Some(110.0 + rows as f32 * ROW_H + 8.0)
    }

    fn modal_width(&self) -> Option<f32> {
        Some(620.0)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("arrow-left-right")
    }

    /// Right to left: Stash and Switch (↵), Discard and Switch (in the danger color once
    /// armed), Cancel; Commit First apart. Greyed while the switch runs.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let free = !self.write.model().running();
        let discard =
            if self.armed { t("git.switch_discard_sure") } else { t("git.switch_discard_go") };
        vec![
            ModalButton::main(Hit::Stash.id(), t("git.switch_stash_go"), free),
            ModalButton::other(Hit::Discard.id(), discard).dangerous(self.armed).enabled(free),
            ModalButton::other(Hit::Cancel.id(), t("git.ref_cancel")),
            ModalButton::other(Hit::Commit.id(), t("git.switch_commit_first"))
                .enabled(free)
                .separated(),
        ]
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(tr!("git.switch_blocked_subtitle", name = r.label.as_str(), count = r.files.len()))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], t("git.switch_stash_go")), (vec!["esc"], t("git.ref_cancel"))]
    }
}

impl SwitchDialog {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.write.model().running()
    }
}
