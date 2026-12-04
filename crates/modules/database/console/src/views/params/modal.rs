//! What the view says as a modal (its `ModalView` side).

use super::*;

impl ui_components::ModalView for ParamsView {
    fn modal_height(&self) -> Option<f32> {
        self.request.as_ref().map(content_height)
    }

    fn modal_icon(&self) -> Option<&'static str> {
        Some("parameter")
    }

    fn subtitle(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        Some(i18n::tr!(
            "console.confirm_subtitle",
            console = r.console.as_str(),
            source = r.source.as_str()
        ))
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        let label = self.request.as_ref().map(ParamsRequest::go_label).unwrap_or_default();
        vec![(vec!["tab"], t("console.params_next")), (vec!["↵"], label)]
    }
}
