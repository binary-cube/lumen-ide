//! What the view says of its tab (`InTab`): its menu's rows, its icon, its name.

use super::*;

impl ui_components::InTab for ChatView {
    fn tab_icon(&self) -> Option<&'static str> {
        self.icon
    }

    fn closed(&self) -> bool {
        matches!(self.phase(), Phase::Moved) && self.action.is_none()
    }

    fn restorable(&self) -> bool {
        false
    }
}
