//! What the view says as a modal (its `ModalView` side).

use super::*;

impl ui_components::ModalView for FormatsView {
    fn modal_height(&self) -> Option<f32> {
        Some(HEIGHT)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("table")
    }

    fn subtitle(&self) -> Option<String> {
        Some(t("extract.configure_subtitle"))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![(vec!["↵"], t("extract.configure_ok"))]
    }
}
