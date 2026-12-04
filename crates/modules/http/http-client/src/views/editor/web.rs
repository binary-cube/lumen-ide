//! What the view says as the host of its web pages (its `WebView` side).

use super::*;

impl ui_components::WebView for RequestEditor {
    fn web_page(&self) -> Option<ui_components::WebPage> {
        // The response's page (its Preview tab), over where the response is shown — begun past
        // the splitter's handle: the system's page is drawn over the app's frame, so the part
        // of the handle it covered was hidden (only what's left of it showed).
        let mut page = self.response.as_ref()?.2.web_page()?;
        if let Some(splitter) = &self.splitter {
            page.area = past_handle(page.area, splitter.handle(), splitter.orientation());
        }
        Some(page)
    }
}
