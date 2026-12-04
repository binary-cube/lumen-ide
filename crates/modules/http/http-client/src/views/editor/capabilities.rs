//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RequestEditor {
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        self.action.take()
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p)
    }

    /// Read from the last paint, not from the last hover: a button that changed under a
    /// still mouse (Send become Cancel) tells its own label.
    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        self.tip_at(p)
    }
}

impl ui_components::Selecting for RequestEditor {
    /// What the part with the keys has selected: an open list's search, else the field
    /// typed in.
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|part| match part {
            LIST => Some(&self.picker as &dyn control::Control),
            FORM => self.typed_field(),
            _ => None,
        })
    }

    fn select_all(&mut self) -> bool {
        self.command("select_all")
    }
}

impl ui_components::Upkeep for RequestEditor {
    /// A request running: its loader turns at a loader's pace — only while its tab shows
    /// (the app asks the shown views alone; a hidden one is woken when its run ends).
    fn is_loading(&self) -> bool {
        self.running().is_some()
    }

    /// The separator moving (as last drawn).
    fn is_animating(&self) -> bool {
        self.controls.is_animating()
    }
}

impl ui_components::ModalView for RequestEditor {
    fn may_close(&mut self) -> bool {
        // What's changed and not written yet: written now (it's quick, on a worker).
        self.flush();
        true
    }
}

impl ui_components::InTab for RequestEditor {
    fn closed(&self) -> bool {
        false
    }
}

impl ui_components::TextEditing for RequestEditor {
    fn takes_keyboard(&self) -> bool {
        true
    }

    fn wants_text(&self) -> bool {
        self.focus.is_some() || self.picker.is_open()
    }

    /// To the part with the keys: an open list's search, else the field typed in.
    fn text_input(&mut self, typed: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, typed)).is_some()
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.with_controls(|c, parts| c.key(parts, key, reach)).is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}
