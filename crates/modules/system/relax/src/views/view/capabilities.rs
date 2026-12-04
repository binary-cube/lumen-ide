//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RelaxView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.esc.contains(p).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::Upkeep for RelaxView {
    fn memory(&self) -> ui_components::ViewMemory {
        ui_components::ViewMemory { ram: self.scene.memory() as u64, gpu: 0 }
    }

    fn frame_deadline(&self) -> Option<Instant> {
        self.next_frame
    }

    fn purge(&mut self) {
        // Its images are made again at the next frame.
        let info = scene::find(self.scene.id()).unwrap_or(&scene::SCENES[0]);
        self.install(info, kernel::time::now());
    }
}

impl ui_components::ModalView for RelaxView {
    fn covers_window(&self) -> bool {
        true
    }
}

impl ui_components::TextEditing for RelaxView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let now = kernel::time::now();
        match key {
            ViewerKey::Escape => self.closing = true,
            ViewerKey::Right => self.switch_to(scene::next_after(self.scene.id()), now),
            ViewerKey::Left => self.switch_to(scene::previous_before(self.scene.id()), now),
            _ => return false,
        }
        true
    }
}
