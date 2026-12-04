//! The view as a lockable one (`Lockable`): read-only like a text while locked.

use super::*;

impl ui_components::Lockable for DiagramView {
    fn lockable(&self) -> bool {
        true
    }

    fn set_locked(&mut self, locked: bool) {
        if locked {
            self.end_text();
            self.gesture = None;
        }
        self.locked = locked;
    }
}
