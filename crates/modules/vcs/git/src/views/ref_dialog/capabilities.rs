//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RefDialog {
    /// The fields' own over them; the checkbox's a hand.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p).or_else(|| self.hit(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for RefDialog {
    /// Read from `&self`: the focused field's own, lent by its place.
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| match i {
            NAME => Some(&self.name as &dyn Control),
            MESSAGE => Some(&self.message as &dyn Control),
            _ => None,
        })
    }
}

impl ui_components::InTab for RefDialog {
    fn closed(&self) -> bool {
        self.done
    }
}

impl ui_components::TextEditing for RefDialog {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        match key {
            ViewerKey::Enter => {
                self.give();
            }
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            _ => return self.with_controls(|c, parts| c.key(parts, key, reach)).is_some(),
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        self.with_controls(|c, parts| c.paste(parts, line)).is_some()
    }
}

impl ui_components::ModalView for RefDialog {
    fn modal_height(&self) -> Option<f32> {
        self.request.as_ref().map(|r| height(&r.kind))
    }

    fn modal_width(&self) -> Option<f32> {
        Some(WIDTH)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some(if self.is_tag() { "tag" } else { "git-branch" })
    }

    /// Create / Rename (↵), Cancel — in the window's footer.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let can = self.problem().is_none() && !self.write.model().running();
        vec![
            ModalButton::main("go", self.go_label(), can),
            ModalButton::other("cancel", t("git.ref_cancel")),
        ]
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(match &r.kind {
            RefKindAsked::NewBranch { from_label, .. } => {
                tr!("git.new_branch_from", from = from_label.as_str())
            }
            RefKindAsked::RenameBranch { old } => tr!("git.rename_branch_of", name = old.as_str()),
            RefKindAsked::NewTag { on_label, .. } => tr!("git.new_tag_on", on = on_label.as_str()),
            RefKindAsked::FromStash { message, .. } => message.clone(),
        })
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], self.go_label())]
    }
}
