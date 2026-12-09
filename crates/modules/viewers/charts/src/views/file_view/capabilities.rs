//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ChartFileView {
    fn pointer_down(&mut self, p: Point, clicks: u32, _mods: PressMods) -> Option<ViewerAction> {
        if self.picker.is_open() {
            if self.picker.contains(p) {
                if let Some(PickerEvent::Chosen(i)) = self.picker.press_with(p, clicks) {
                    self.show(i);
                }
                return None;
            }
            self.picker.close();
            if self.choice.contains(p) {
                return None;
            }
        }
        if self.choice.contains(p) && self.found().len() > 1 {
            let items = self
                .found()
                .iter()
                .map(|t| PickerItem { label: Self::label(t), ..PickerItem::default() })
                .collect();
            self.picker.open(items, Some(self.shown()));
            return None;
        }
        if self.pane_area.contains(p) {
            let _: Press = self.pane.press(p, clicks);
        }
        None
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        self.pane_area.contains(p).then(|| self.pane.tooltip(p)).flatten()
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if self.picker.is_open() && self.picker.contains(p) {
            return self.picker.cursor_at(p);
        }
        if self.choice.contains(p) && self.found().len() > 1 {
            return Some(ViewerCursor::Pointer);
        }
        self.pane.cursor(p)
    }
}

impl ui_components::Upkeep for ChartFileView {
    /// Its content still being made (the window's first frame waits for it).
    fn working(&self) -> bool {
        self.loading()
    }

    // Its pane's chart and its picker ask for their own frames while they're drawn.
}

impl ui_components::TextEditing for ChartFileView {
    fn wants_text(&self) -> bool {
        self.picker.is_open() || self.pane.captures_keys()
    }

    fn text_input(&mut self, text: &str) -> bool {
        if self.picker.is_open() {
            return self.picker.text_input(text);
        }
        self.pane.text(text)
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.picker.is_open() {
            if let Some(PickerEvent::Chosen(i)) = self.picker.key(key, reach) {
                self.show(i);
            }
            return true;
        }
        self.pane.key(key, reach)
    }
}

impl ChartFileView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.tables.model().reading() || self.pane.busy()
    }
}
