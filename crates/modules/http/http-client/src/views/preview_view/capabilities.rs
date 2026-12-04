//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for PreviewView {
    fn pointer_down(
        &mut self,
        p: Point,
        _clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        if !self.browser.contains(p) {
            return None;
        }
        let data = self.data.clone()?;
        // Written beside the project's responses (on a worker), then opened.
        self.writing.start(crate::views::response_view::THREAD, move || {
            crate::page::open_in_browser(&data.folder, &data.html)
        });
        None
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.browser.contains(p).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::WebView for PreviewView {
    fn web_page(&self) -> Option<WebPage> {
        let data = self.data.as_ref()?;
        (self.area.size.height > 0.0).then(|| WebPage {
            id: self.id,
            source: WebSource::Html(Arc::clone(&data.html)),
            area: self.area,
            freeze: false,
            engine: ui_components::WebEngine::Any,
        })
    }
}
