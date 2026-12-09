//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ConnectView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // An open list's (a hand on its rows, the arrow elsewhere: never what's under it).
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        if self.on_rows(p) {
            // A hand only where a click acts (a file of the listing keeps the arrow).
            return self.rows_act_at(p).then_some(ViewerCursor::Pointer);
        }
        match self.hit(p)? {
            Hit::Field(_) => None,
            _ => Some(ViewerCursor::Pointer),
        }
    }
}

impl ui_components::Upkeep for ConnectView {
    // Its lists and its picker ask for their own frames while they're drawn.
}

impl ui_components::TextEditing for ConnectView {
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        if self.picker.is_open() {
            return self.picker.text_input(text);
        }
        self.type_text(text);
        true
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        if self.picker.is_open() {
            let event = self.picker.key(key, ui_components::KeyReach::default());
            self.picked(event);
            return true;
        }
        if self.on_list && self.step() != Step::Connection {
            return self.list_key(key);
        }
        let field = self.focused();
        // The path's suggestions (the local copy's, the server's): ↑ ↓ choose, Tab / ↵
        // complete, Esc closes them.
        if matches!(field, Field::Local | Field::Path) && !self.suggestions.is_empty() {
            let len = self.suggestions.len();
            match key {
                ViewerKey::Down => {
                    self.suggested = Some(self.suggested.map_or(0, |s| (s + 1) % len));
                    return true;
                }
                ViewerKey::Up => {
                    self.suggested = Some(self.suggested.map_or(len - 1, |s| (s + len - 1) % len));
                    return true;
                }
                ViewerKey::Tab => {
                    self.complete(self.suggested.unwrap_or(0));
                    return true;
                }
                ViewerKey::Enter if self.suggested.is_some() => {
                    self.complete(self.suggested.unwrap_or(0));
                    return true;
                }
                ViewerKey::Escape => {
                    self.close_suggestions();
                    return true;
                }
                _ => {}
            }
        }
        match key {
            ViewerKey::Tab | ViewerKey::Down => self.focus_next(1),
            ViewerKey::Up => self.focus_next(-1),
            ViewerKey::Enter => self.next(),
            // Working: Esc stops it (the wizard stays); else it closes.
            ViewerKey::Escape if self.busy() => self.stop(),
            ViewerKey::Escape => {
                self.action = Some(ViewerAction::Close);
                return true;
            }
            // The focused field's editing keys, when it's the step's.
            _ => {
                let reach = ui_components::KeyReach::default();
                return self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
            }
        }
        true
    }
}

impl ui_components::ModalView for ConnectView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some("server")
    }

    fn draws_footer(&self) -> bool {
        true
    }

    fn subtitle(&self) -> Option<String> {
        Some(t(if self.editing() { "remote.edit_subtitle" } else { "remote.connect_subtitle" }))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        let next = match self.step() {
            Step::Connection | Step::Contents if self.editing() => t("remote.save"),
            Step::Connection => t("remote.continue"),
            Step::Folder => t("remote.choose_folder"),
            Step::Contents if self.form_choices().mode == Mode::OnDemand => {
                t("remote.connect_on_demand")
            }
            Step::Contents => t("remote.connect"),
        };
        vec![(vec!["tab"], t("remote.hint_next_field")), (vec!["↵"], next.to_lowercase())]
    }
}

impl ConnectView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.busy() || self.model().reading_secret()
    }
}
