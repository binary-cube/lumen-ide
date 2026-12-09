//! The properties window as a viewer.

use super::*;
mod capabilities;
mod paint;

impl Viewer for PropertiesView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<PropertiesData>() else { return };
        self.data = Some(data.clone());
        #[cfg(feature = "snapshot")]
        if let Some(sample) = data.paths.first().and_then(|p| p.strip_prefix(SAMPLE)) {
            self.sample(sample);
            return;
        }
        let (project, paths) = (data.project, data.paths.clone());
        self.tell(PropertiesMessage::Open { project, paths });
        // The project's window woken when what it asks comes back.
        if let Some(wake) = crate::session::session(project).map(|s| s.wake()) {
            self.model.set_waker(&Some(wake));
        }
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.with_controls(|c, parts| c.scroll_hovered(parts, (dx, dy))).is_some()
    }

    fn poll(&mut self) -> bool {
        let drained = self.model.drain().changed;
        if drained {
            self.take_model();
        }
        // Measuring or applying: its count read when drawn.
        let counting = *self.model().measuring.get() || matches!(self.phase(), Phase::Applying(_));
        drained | counting | self.sums.poll()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notes)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "remote-properties");
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        // Its controls first. An open list takes the press (outside it, it closes) as one
        // click (its search selects no word); the octal field takes the caret (while it can
        // be edited); a press elsewhere takes the keys from it.
        let clicks = if self.picker.is_open() { 1 } else { clicks };
        match self.with_controls(|c, parts| c.press(parts, p, clicks)) {
            Some((LIST, _)) => {
                self.list_answered();
                return None;
            }
            Some(_) => return None,
            None => {}
        }
        let mut hit = self.hit(p);
        // Asked or running: only the footer's buttons (nothing changes meanwhile).
        let footer = matches!(hit, Some(Hit::Ok | Hit::Back | Hit::Stop | Hit::Close));
        if !matches!(self.phase(), Phase::Editing | Phase::Failed(_)) && !footer {
            hit = None;
        }
        match hit {
            Some(Hit::Choice(choice)) => self.open_list(choice),
            Some(Hit::Tab(tab)) => self.tab = tab,
            Some(Hit::Algo) => self.open_algos(),
            Some(Hit::Calculate) if self.sums.is_running() => self.sums.stop(),
            Some(Hit::Calculate) => self.calculate(),
            Some(Hit::Copy(i)) => self.copy(i),
            Some(Hit::Bit(bit)) => self.toggle(bit),
            Some(Hit::Octal) => {}
            Some(Hit::Measure) if *self.model().measuring.get() => self.stop_measure(),
            Some(Hit::Measure) => self.measure(),
            Some(Hit::Recursive) => self.tell(PropertiesMessage::Recursive),
            Some(Hit::XOnFolders) => self.tell(PropertiesMessage::XOnFolders),
            Some(hit @ (Hit::Ok | Hit::Back | Hit::Stop | Hit::Close)) => self.footer(hit),
            None => {}
        }
        // What the mouse is over may have changed (a list opened under it).
        self.with_controls(|c, parts| c.hover(parts, Some(p)));
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn drag(&mut self, p: Point) -> bool {
        // A control holding the pointer (the list's thumb, its search's selection).
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        // Its controls: an open list takes the mouse over everything.
        let list = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        if self.picker.is_open() {
            return list;
        }
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed
    }

    fn command(&mut self, id: &str) -> bool {
        // The footer's buttons (the window draws them).
        if let Some(hit) = FOOTER.iter().find(|(i, _)| *i == id).map(|(_, h)| *h) {
            self.footer(hit);
            return true;
        }
        // The part with the keys: an open list's search (⌘A…), the octal field.
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}
