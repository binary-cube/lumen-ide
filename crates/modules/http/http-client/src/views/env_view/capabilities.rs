//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for EnvView {
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.press_at(p, clicks)
    }

    /// A part's (a cell's text cursor), else a hand on what's clickable.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let own = top_hit(&self.hits, p).filter(|h| !matches!(h, Hit::Cell(..)));
        self.controls.cursor_at(p).or_else(|| own.map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for EnvView {
    /// What the part with the keys has selected: the cell typed in (the name being typed on
    /// a tab is never copied out).
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|part| match part {
            CELLS => self.typed_cell(),
            _ => None,
        })
    }

    fn select_all(&mut self) -> bool {
        self.with_controls(|c, parts| c.command(parts, "select_all")).is_some()
    }
}

impl ui_components::Upkeep for EnvView {}

impl ui_components::ModalView for EnvView {
    fn may_close(&mut self) -> bool {
        self.finish_rename();
        self.save();
        self.tell(EnvMessage::SaveNow);
        true
    }
}

impl EnvView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.files.model().unsaved()
    }
}
