//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ChangesList {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for ChangesList {
    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }
}

impl ui_components::Upkeep for ChangesList {
    /// The files' scrollbar fading: a frame when it next changes.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::InTab for ChangesList {
    /// Opened on demand ("Show Changes"), no longer a fixed tab: closed like any.
    fn closable(&self) -> bool {
        true
    }

    /// Not made again at the next start (the Git window's fixed tabs are the Log and the
    /// Commit).
    fn restorable(&self) -> bool {
        false
    }

    fn panel_key(&self) -> Option<&'static str> {
        Some(KEY)
    }

    /// Made again where there's no repository any more: it goes.
    fn closed(&self) -> bool {
        self.gone
    }
}

impl ui_components::TextEditing for ChangesList {
    fn wants_text(&self) -> bool {
        self.tree.searching
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, ui_components::KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        if self.with_controls(|c, parts| c.key(parts, key, reach)).is_none() {
            return false;
        }
        if self.opened.is_some() {
            self.pending = self.take_opened();
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        self.with_controls(|c, parts| c.paste(parts, line)).is_some()
    }
}
