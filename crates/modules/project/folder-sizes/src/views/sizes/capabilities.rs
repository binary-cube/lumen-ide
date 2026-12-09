//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for SizesView {
    fn status(&self) -> Option<String> {
        let node = self.node()?;
        Some(format!("{} · {}", i18n::bytes(node.size), tr!("sizes.files", count = node.files)))
    }
}

impl ui_components::Pointing for SizesView {
    /// A press in its tab, `clicks` in a row: the press's (two keep a file opened).
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        ui_components::Viewer::press(self, p, clicks)
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        if self.ring_at.contains(p) {
            return Control::tooltip(&self.chart, p);
        }
        None
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if self.list.0.on_bar(p) || self.list.0.holds_bar() {
            return Some(ui_components::scrollbar::CURSOR);
        }
        if let Some(i) = self.row_at(p) {
            return self.listed.answers(i).then_some(ViewerCursor::Pointer);
        }
        match self.hit(p)? {
            Hit::Slice(i) => {
                let child = self.node()?.children.get(i)?;
                (!child.other && (!child.dir || !child.children.is_empty()))
                    .then_some(ViewerCursor::Pointer)
            }
            _ => Some(ViewerCursor::Pointer),
        }
    }
}

impl ui_components::Upkeep for SizesView {
    // Its ring asks for its own frames while it's drawn (a transition, a slice lit). Reading
    // and measuring aren't motion: they show as loading (`Frames::loading`: a loader's pace).
}

impl ui_components::TextEditing for SizesView {
    /// ↑ ↓ (Home, End, pages) through the entries, ↵ into a folder or opening a file;
    /// ⌫ or ← back up a folder.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let trail = self.sizes.model().trail.get().len();
        if matches!(key, ViewerKey::Backspace | ViewerKey::Left) && trail > 0 {
            self.up(trail - 1);
            return true;
        }
        let source = entries((&self.listed, &self.colors), (self.under, self.hover));
        let event = self.list.0.key(key, &source);
        let taken = event.is_some();
        if let Some(action) = self.opened((event, workbench_model::Opening::Kept)) {
            self.pending = Some(action);
        }
        // At an end: taken all the same (never the tab's hidden document's).
        taken || ui_components::row_keys::is_row_key(key)
    }
}

impl SizesView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        // The ring's slices being drawn (on a worker) too.
        self.sizes.model().busy() || self.chart.busy()
    }
}
