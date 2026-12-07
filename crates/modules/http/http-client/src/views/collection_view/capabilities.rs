//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for CollectionView {
    /// The side pressed takes the press (and the keys); the separator is held.
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        self.editor_action.take().or_else(|| self.action.take())
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p)
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for CollectionView {
    /// What the side with the keys has selected.
    fn selected_text(&self) -> Option<String> {
        if self.editor_has_keys() {
            self.editor.as_ref()?.2.selected_text()
        } else {
            self.tree.as_ref()?.selected_text()
        }
    }

    fn select_all(&mut self) -> bool {
        self.with_controls(|c, parts| c.command(parts, "select_all")).is_some()
    }
}

impl ui_components::Placed for CollectionView {
    fn set_shown(&mut self, shown: bool) {
        // Seen again: the project's files as they are now.
        if shown {
            self.ask_queries();
        }
    }
}

impl ui_components::Upkeep for CollectionView {
    /// Its parts' soonest frame (the tree's scrollbar fading, the editor's write due), as
    /// noted at their last input, paint or poll.
    fn frame_deadline(&self) -> Option<Instant> {
        self.controls.next_frame()
    }

    fn is_loading(&self) -> bool {
        self.editor.as_ref().is_some_and(|(_, _, e)| e.is_loading())
    }

    /// The separator or the editor's moving.
    fn is_animating(&self) -> bool {
        self.controls.is_animating()
    }
}

impl ui_components::ModalView for CollectionView {
    fn may_close(&mut self) -> bool {
        self.editor().is_none_or(|e| e.may_close())
    }
}

impl ui_components::TextEditing for CollectionView {
    fn takes_keyboard(&self) -> bool {
        true
    }

    /// The side with the keys wants the text typed.
    fn wants_text(&self) -> bool {
        if self.editor_has_keys() {
            self.editor.as_ref().is_some_and(|(_, _, e)| e.wants_text())
        } else {
            self.tree.as_ref().is_some_and(RequestTree::wants_text)
        }
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    /// F2 (⇧F6 too, the project tree's key) renames the tree's chosen row while its rows
    /// have the keys; the rest as the editing keys go.
    fn key_press(&mut self, key: ui_components::KeyPress) -> bool {
        let rename = !key.ctrl
            && !key.alt
            && match key.key {
                ui_components::PressedKey::F(2) => !key.shift,
                ui_components::PressedKey::F(6) => key.shift,
                _ => false,
            };
        if rename && !self.editor_has_keys() {
            let started = self.tree.as_mut().is_some_and(RequestTree::rename_chosen);
            if started {
                self.give_tree_keys();
            }
            return started;
        }
        if let ui_components::PressedKey::Char(c) = key.key {
            return !key.ctrl && self.wants_text() && self.text_input(c.encode_utf8(&mut [0; 4]));
        }
        match key.viewer_key() {
            Some((key, reach)) => self.edit_key_with(key, reach),
            None => false,
        }
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}

impl ui_components::WebView for CollectionView {
    fn web_page(&self) -> Option<WebPage> {
        self.editor.as_ref()?.2.web_page()
    }
}
