//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for Canvas {
    fn status(&self) -> Option<String> {
        let graph = self.graph.as_ref()?;
        Some(format!(
            "{} · {}%",
            graph.files[graph.focus].path.display(),
            (self.zoom * 100.0).round()
        ))
    }
}

impl ui_components::Pointing for Canvas {
    /// A press, `clicks` in a row (two select a word in the search, three all of it).
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.clicks = clicks;
        let action = self.click(p);
        self.clicks = 1;
        action
    }

    /// A hand over a card, a row, a button.
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        // The open search's field: the text's cursor, a hand on its ×.
        if let Some(search) = &self.search
            && search.field.area().contains(p)
        {
            return Control::cursor(&search.field, p);
        }
        self.hit(p).map(|_| ui_components::ViewerCursor::Pointer)
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }
}

impl ui_components::Selecting for Canvas {
    /// ⌘C: what's selected in the open search.
    fn selected_text(&self) -> Option<String> {
        self.search.as_ref().and_then(|s| Control::selected_text(&s.field))
    }
}

impl ui_components::Zoomable for Canvas {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.zoom_at(factor, at)
    }

    fn zoom_level(&self) -> Option<f32> {
        Some(self.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        self.zoom_at(1.0 / self.zoom, self.center())
    }
}

impl ui_components::Upkeep for Canvas {
    fn is_loading(&self) -> bool {
        self.builder.is_building()
    }
}

impl ui_components::TextEditing for Canvas {
    fn wants_text(&self) -> bool {
        self.search.is_some() || self.editing.is_some()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        let took = self.with_controls(|c, parts| c.text(parts, typed));
        self.follow_keys();
        took.is_some()
    }

    /// The search's keys while it's open, else the edited code's.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    /// The search's keys by word or extending (⌥⌫, ⇧←).
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = self.with_controls(|c, parts| c.key(parts, key, reach));
        self.follow_keys();
        used.is_some()
    }

    /// Pasted into the open search (on one line), found again.
    fn paste(&mut self, text: &str) -> bool {
        let took = self.with_controls(|c, parts| c.paste(parts, text));
        self.follow_keys();
        took.is_some()
    }
}
