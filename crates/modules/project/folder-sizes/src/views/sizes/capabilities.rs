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
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        if self.ring_at.contains(p) {
            return Control::tooltip(&self.chart, p);
        }
        None
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        match self.hit(p)? {
            Hit::Row(i) | Hit::Slice(i) => {
                let child = self.node()?.children.get(i)?;
                (!child.other && (!child.dir || !child.children.is_empty()))
                    .then_some(ViewerCursor::Pointer)
            }
            _ => Some(ViewerCursor::Pointer),
        }
    }
}

impl ui_components::Upkeep for SizesView {
    fn is_loading(&self) -> bool {
        // The ring's slices being drawn (on a worker) too.
        self.sizes.model().busy() || self.chart.busy()
    }

    /// Its ring moving (a transition, a slice lit). Reading and measuring aren't motion: they
    /// show as loading (`is_loading`: the progress line at a loader's pace).
    fn is_animating(&self) -> bool {
        self.chart.animating()
    }
}

impl ui_components::TextEditing for SizesView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Backspace | ViewerKey::Left
                if !self.sizes.model().trail.get().is_empty() =>
            {
                let up = self.sizes.model().trail.get().len() - 1;
                self.tell(SizesMessage::Up(up));
                self.scroll = 0.0;
                true
            }
            _ => false,
        }
    }
}
