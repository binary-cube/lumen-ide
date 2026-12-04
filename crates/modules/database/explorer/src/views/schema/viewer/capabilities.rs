//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for SchemaView {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        // Not through an open popup over them.
        if self.popup.is_some() {
            return None;
        }
        let (r, label) = self.tips.iter().rev().find(|(r, _)| r.contains(p))?;
        Some(ui_components::tooltip::Tip::new(*r, label.clone()))
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A part's (an open list's, never what's under it).
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        match self.hit(p)? {
            Hit::Field(_) => Some(ViewerCursor::Text),
            _ => Some(ViewerCursor::Pointer),
        }
    }
}

impl ui_components::Selecting for SchemaView {
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| self.part(i))
    }
}

impl ui_components::Upkeep for SchemaView {
    fn is_loading(&self) -> bool {
        self.work.model().busy()
    }
}

impl ui_components::TextEditing for SchemaView {
    fn wants_text(&self) -> bool {
        self.focus.is_some() || (self.choosing() && self.picker.searches())
    }

    fn text_input(&mut self, text: &str) -> bool {
        // A choice's list's search, else the focused field (under its suggestions too).
        let used = self.with_controls(|c, parts| c.text(parts, text)).is_some();
        self.heard_keys();
        used
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // An open list over everything first (a choice's has every key; a field's
        // suggestions are lit by the arrows, taken by ↵ or ⇥), then the focused field.
        let choosing = self.choosing();
        let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
        if choosing {
            let event = self.picker.take_event();
            self.picked(event);
            return true;
        }
        if self.heard_keys() || used {
            return true;
        }
        match key {
            ViewerKey::Tab | ViewerKey::Down => self.focus_step(true),
            ViewerKey::Up => self.focus_step(false),
            ViewerKey::Enter => {
                self.popup = None;
                self.submit();
            }
            ViewerKey::Escape => self.cancel(),
            _ => return false,
        }
        true
    }
}

impl ui_components::ModalView for SchemaView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some(if self.is_catalog() { "database" } else { "table" })
    }

    /// The submit (in the danger color when it only takes away), Cancel.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let drops = self.form.as_ref().is_some_and(|f| f.kind.drops());
        let submit = ModalButton::main(SUBMIT, self.submit_label(), self.can_submit());
        vec![submit.dangerous(drops), ModalButton::other(CANCEL, t("database.preview_cancel"))]
    }

    /// Running; else what runs is: SQL on the server, or a file written.
    fn modal_status(&self) -> Option<ui_components::ModalStatus> {
        use ui_components::ModalStatus;
        if *self.work.model().run_going.get() {
            return Some(ModalStatus::Busy(t("schema.running")));
        }
        let sql = self.form.as_ref().is_some_and(|f| f.ctx.sql());
        let note = if sql { t("database.preview_sql_note") } else { crate::schema::file_note() };
        Some(ModalStatus::Note(note))
    }

    fn subtitle(&self) -> Option<String> {
        let form = self.form.as_ref()?;
        Some(match form.table() {
            Some(table) => match &form.kind {
                Kind::AlterColumn(c) | Kind::DropColumn(c) | Kind::MoveColumn(c) => {
                    format!("{table}.{c}")
                }
                Kind::DropIndex(name) => format!("{table} · {name}"),
                _ => table.to_string(),
            },
            None if form.kind.is_catalog() => String::new(),
            None => t("schema.subtitle_new_table"),
        })
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        let fields = self.form.as_ref().is_some_and(|f| !f.texts().is_empty());
        let mut hints = Vec::new();
        if fields {
            hints.push((vec!["tab"], t("schema.hint_next")));
        }
        hints.push((vec!["↵"], self.submit_label()));
        hints
    }
}
