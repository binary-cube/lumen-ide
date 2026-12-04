//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PreviewView {
    /// Its parts' (the statements' scrollbar), else a hand over what can be pressed.
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.controls.cursor_or(p, || self.hit(p).map(|_| ui_components::ViewerCursor::Pointer))
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }
}

impl ui_components::TextEditing for PreviewView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Enter => self.submit(),
            ViewerKey::Escape => {
                self.cancel();
                true
            }
            _ => false,
        }
    }
}

impl ui_components::ModalView for PreviewView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some("table")
    }

    /// Submit (once the deletion is ticked, when asked), Cancel.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        vec![
            ModalButton::main(SUBMIT, t("database.preview_submit"), self.can_submit()),
            ModalButton::other(CANCEL, t("database.preview_cancel")),
        ]
    }

    /// What it is: SQL run on the server, or a file written.
    fn modal_status(&self) -> Option<ui_components::ModalStatus> {
        let r = self.request.as_ref()?;
        let note = if r.sql { "database.preview_sql_note" } else { "database.preview_file_note" };
        Some(ui_components::ModalStatus::Note(t(note)))
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(i18n::tr!("database.preview_subtitle", table = r.table.as_str(), count = r.changes))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], t("database.preview_submit"))]
    }
}
