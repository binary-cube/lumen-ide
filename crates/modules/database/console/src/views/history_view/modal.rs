//! What the view says as a modal (its `ModalView` side).

use super::*;

impl ui_components::ModalView for HistoryView {
    fn modal_height(&self) -> Option<f32> {
        Some(HEIGHT)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("clock")
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(i18n::tr!(
            "console.confirm_subtitle",
            console = r.console_name.as_str(),
            source = r.source_name.as_str()
        ))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        // The question in the footer: its own buttons say what the keys do.
        if self.clearing.is_some() {
            return Vec::new();
        }
        vec![
            (vec!["↑", "↓"], t("keys.choose")),
            (vec!["↵"], t("console.history_insert")),
            (vec!["⌦"], t("console.history_delete")),
        ]
    }
}
