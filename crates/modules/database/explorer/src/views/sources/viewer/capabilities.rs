//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for SourcesView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A part's (an open list's anywhere: never what's under it).
        if let Some(cursor) = self.controls.0.cursor_at(p) {
            return Some(cursor);
        }
        match self.hit(p)? {
            Hit::Field(Field::Filter) => {
                self.editor.as_ref().and_then(|e| Control::cursor(&e.filter, p))
            }
            Hit::Field(_) => Some(ViewerCursor::Text),
            _ => Some(ViewerCursor::Pointer),
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        // Not through an open list over them.
        if self.popup.is_some() {
            return None;
        }
        let (r, label) = self.tips.iter().find(|(r, _)| r.contains(p))?;
        Some(ui_components::tooltip::Tip::new(*r, label.clone()))
    }
}

impl ui_components::Selecting for SourcesView {
    /// The focused field's (never the password's), its part lent to be read.
    fn selected_text(&self) -> Option<String> {
        let editor = self.editor.as_ref()?;
        let fields: Vec<FieldPart<'_, &ui_kit::TextInput>> = editor
            .inputs()
            .into_iter()
            .map(|(field, input)| FieldPart { field, input, hits: &self.hits })
            .collect();
        self.controls.0.selected_text_with(|i| {
            let part = fields.get(i.checked_sub(FIELDS)?)?;
            // A place out of step with the field having the keys lends nothing.
            (self.focus.as_ref() == Some(&part.field)).then_some(part as &dyn Control)
        })
    }
}

impl ui_components::Upkeep for SourcesView {
    fn is_loading(&self) -> bool {
        self.editor.is_none() || self.tester.probe() == Probe::Running
    }

    /// A list appearing (its dropdown's), the sources' rows scrolling under a drag.
    fn is_animating(&self) -> bool {
        self.picker.is_animating() || self.tree.is_animating()
    }
}

impl ui_components::TextEditing for SourcesView {
    fn wants_text(&self) -> bool {
        self.focus.is_some() || (self.picker.is_open() && self.picker.searches())
    }

    fn text_input(&mut self, text: &str) -> bool {
        if self.picker.is_open() {
            return self.picker.text_input(text);
        }
        if self.focus.is_none() {
            return false;
        }
        self.type_text(text);
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = self.key_pressed(key, reach);
        self.sync_focus();
        used
    }
}

impl ui_components::ModalView for SourcesView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some("database")
    }

    /// Right to left: OK, Apply, Cancel, then Test Connection apart; asking before changes
    /// are let go: Discard, Keep Editing.
    fn modal_buttons(&self) -> Vec<ui_components::ModalButton> {
        use ui_components::ModalButton;
        let button = |b: Footer, key: &str| ModalButton::other(footer_id(b), t(key));
        if self.confirm_close {
            return vec![
                ModalButton::danger(footer_id(Footer::Discard), t("datasources.discard")),
                button(Footer::KeepEditing, "datasources.keep_editing"),
            ];
        }
        let dirty = self.editor.as_ref().is_some_and(Editor::dirty);
        let has = self.editor.as_ref().is_some_and(|e| e.current().is_some());
        let running = self.probe_shown() == Probe::Running;
        let test = if running { "datasources.test_cancel" } else { "datasources.test" };
        vec![
            ModalButton::main(footer_id(Footer::Ok), t("datasources.ok"), true),
            button(Footer::Apply, "datasources.apply").enabled(dirty),
            button(Footer::Cancel, "datasources.cancel"),
            button(Footer::Test, test).enabled(has).separated(),
        ]
    }

    /// The question before changes are let go; else why Apply didn't go through, or how
    /// the test went.
    fn modal_status(&self) -> Option<ui_components::ModalStatus> {
        use ui_components::ModalStatus;
        if self.confirm_close {
            return Some(ModalStatus::Warning(t("datasources.discard_question")));
        }
        if let Some(error) = &self.error {
            return Some(ModalStatus::Failed(error.clone()));
        }
        match self.probe_shown() {
            Probe::Idle => None,
            Probe::Running => Some(ModalStatus::Busy(t("datasources.testing"))),
            Probe::Connected { server, millis, .. } => Some(ModalStatus::Done(i18n::tr!(
                "datasources.test_ok",
                server = server.as_str(),
                millis = millis
            ))),
            Probe::Failed(why) => Some(ModalStatus::Failed(why)),
            Probe::Cancelled => Some(ModalStatus::Note(t("datasources.test_cancelled"))),
        }
    }

    fn subtitle(&self) -> Option<String> {
        Some(t("datasources.modal_subtitle"))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["tab"], t("datasources.hint_next")), (vec!["↵"], t("datasources.ok"))]
    }

    fn may_close(&mut self) -> bool {
        self.close();
        matches!(self.action, Some(ViewerAction::Close))
    }
}
