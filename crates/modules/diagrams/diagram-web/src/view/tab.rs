//! What the view says of its tab (`InTab`): its menu's rows, its icon, its name.

use super::*;

impl ui_components::InTab for DiagramWebView {
    /// Its sleeping's rows ("Put to Sleep"; asleep, "Wake Up").
    fn tab_menu(&self) -> Vec<ui_components::ViewMenuEntry> {
        self.sleep_menu()
    }

    fn tab_icon(&self) -> Option<&'static str> {
        let asleep = matches!(self.slumber, Slumber::Asleep { .. });
        Some(if asleep { ui_components::sleep::ASLEEP_ICON } else { "file-pen" })
    }

    /// "Wake Up" brings its tab to the front first: shown, it comes back.
    fn tab_row_activates(&self, id: &str) -> bool {
        id == ui_components::sleep::WAKE_ACTION
    }
}
