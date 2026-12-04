//! What the view says as the host of its web pages (its `WebView` side).

use super::*;

impl ui_components::WebView for DiagramWebView {
    fn web_page(&self) -> Option<WebPage> {
        let dir = self.doc.model().page_dir.as_ref()?;
        let freeze = self.page_wanted()?;
        (self.page_ready() && self.area.size.height > 0.0 && self.area.size.width > 0.0).then(
            || WebPage {
                id: self.page_id,
                source: WebSource::App { root: Arc::clone(dir), entry: Arc::clone(&self.entry) },
                area: self.area,
                freeze,
            },
        )
    }

    fn web_event(&mut self, page: u128, event: WebEvent) {
        if page != self.page_id {
            return;
        }
        match event {
            WebEvent::Message(text) => {
                // A draw.io starting in a page that was drawn (made again after its tab was
                // hidden a while): its loader under it until it's drawn again.
                if self.page == PageState::Shown && text.contains(r#""event":"configure""#) {
                    self.page = PageState::Opening;
                }
                tracing::debug!(bytes = text.len(), "draw.io said");
                self.change(move |session| session.page_message(&text));
            }
            WebEvent::OpenLink(url) if crate::protocol::web_link(&url) => {
                self.actions.push(ViewerAction::OpenLink(url));
            }
            WebEvent::OpenLink(_) => {}
            WebEvent::Shown => {
                self.page = PageState::Shown;
                self.page_shown();
            }
            WebEvent::Failed => {
                self.page = PageState::Failed;
                // Coming back and it can't be made: no longer shown as coming back.
                if let Slumber::Waking(picture) = std::mem::take(&mut self.slumber) {
                    if let Some(picture) = picture {
                        picture.release();
                    }
                    if let Some(part) = &mut self.sleep {
                        part.waking(false);
                    }
                }
            }
            WebEvent::Picture(picture) => self.got_picture(picture),
        }
    }

    fn take_web_sends(&mut self) -> Vec<(u128, String)> {
        let id = self.page_id;
        let mut sends = std::mem::take(&mut self.sends);
        sends.retain(|(page, _)| *page == id);
        sends
    }
}
