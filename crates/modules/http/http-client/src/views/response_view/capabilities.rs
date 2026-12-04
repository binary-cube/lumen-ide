//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Selecting for ResponseView {
    fn select_all(&mut self) -> bool {
        false
    }
}

impl ui_components::Placed for ResponseView {
    /// Word wrap: the body's lines go on in rows under them.
    fn set_text_options(&mut self, options: &ui_components::TextOptions) {
        self.wrap = options.word_wrap;
    }
    fn follows_text_options(&self) -> bool {
        true
    }
}

impl ui_components::Upkeep for ResponseView {
    /// What it made to show (the readable text, the page) let go: made again from the run
    /// when it's shown next (its body from its file, if it was left there).
    fn purge(&mut self) {
        self.tell(ResponseMessage::Purge);
        self.generation = (u64::MAX, u64::MAX);
    }
}

impl ui_components::WebView for ResponseView {
    fn web_page(&self) -> Option<ui_components::WebPage> {
        if self.part != Part::Preview || self.body.size.height <= 0.0 {
            return None;
        }
        Some(ui_components::WebPage {
            id: self.page_id,
            source: ui_components::WebSource::Html(Arc::clone(
                self.response.model().page.get().as_ref()?,
            )),
            area: self.body,
            freeze: false,
            engine: ui_components::WebEngine::Any,
        })
    }
}
