//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ResultsTab {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.shown.as_ref()?.1.tooltip_at(p)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.shown.as_ref()?.1.cursor_at(p)
    }
}

impl ui_components::Selecting for ResultsTab {
    fn selected_text(&self) -> Option<String> {
        self.shown.as_ref()?.1.selected_text()
    }
}

impl ui_components::Placed for ResultsTab {
    /// How text is shown: handed to the view shown (the next one gets it when made).
    fn set_text_options(&mut self, options: &ui_components::TextOptions) {
        self.text_options = *options;
        if let Some(view) = self.view() {
            view.set_text_options(options);
        }
    }

    /// As the view it shows.
    fn follows_text_options(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, v)| v.follows_text_options())
    }
}

impl ui_components::Upkeep for ResultsTab {
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.shown.as_ref()?.1.frame_deadline()
    }

    fn is_animating(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, v)| v.is_animating())
    }

    fn is_loading(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, v)| v.is_loading())
    }
}

impl ui_components::TextEditing for ResultsTab {
    fn wants_text(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, v)| v.wants_text())
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.view().is_some_and(|v| v.text_input(text))
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.view().is_some_and(|v| v.edit_key(key))
    }

    fn paste(&mut self, text: &str) -> bool {
        self.view().is_some_and(|v| v.paste(text))
    }
}
