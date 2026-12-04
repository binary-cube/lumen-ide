//! A response's page in a tab (plan 77h): shown by the system's web engine over the tab's
//! area ([`ui_components::WebPage`]: the app places it, hides it while something is open
//! over it, lets it go when the tab closes), with its address and Open in Browser above it.
//! Under the page (while it's hidden, or where the system has no engine) the tab says what
//! it holds. The page is made once, when the tab opens (on a worker).

use std::path::PathBuf;
use std::sync::Arc;

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::diagram;
use ui_components::ds::{self, Ctx, ToolbarButton};
use ui_components::{
    Viewer, ViewerAction, ViewerCursor, ViewerKind, ViewerPaint, ViewerProvider, WebPage, WebSource,
};

/// The extension its tab is opened by.
pub const EXTENSION: &str = "view-http-preview";
/// The bar's height above the page (logical pixels).
const BAR: f32 = 40.0;

/// What the tab is opened with: the page (its `<base>` in it), where it came from, the
/// folder a copy for the browser is written to.
#[derive(Debug, Clone)]
pub struct PreviewData {
    pub html: Arc<str>,
    pub url: String,
    pub folder: PathBuf,
}

#[derive(Default)]
pub struct PreviewView {
    data: Option<PreviewData>,
    /// Its page's identity (another for each page given).
    id: u128,
    /// Where the page goes, as last painted (physical pixels).
    area: Rect,
    browser: Rect,
    hover: bool,
    action: Option<ViewerAction>,
    /// The page written for the browser, then opened (prepared for the click).
    writing: ui_components::deferred::Deferred,
}

impl std::fmt::Debug for PreviewView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewView").field("url", &self.data.as_ref().map(|d| &d.url)).finish()
    }
}

impl Viewer for PreviewView {
    fn web(&self) -> Option<&dyn ui_components::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_components::WebView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<PreviewData>() else { return };
        self.data = Some(data.clone());
        self.id = kernel::id::new_uuid();
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn poll(&mut self) -> bool {
        match self.writing.poll() {
            Some(action) => {
                self.action = Some(action);
                true
            }
            None => false,
        }
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.browser.contains(p);
        std::mem::replace(&mut self.hover, hover) != hover
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

/// The preview's tab.
#[derive(Debug, Default)]
pub struct PreviewProvider;

impl ViewerProvider for PreviewProvider {
    fn id(&self) -> &'static str {
        "http-preview"
    }

    fn kind(&self, path: &std::path::Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &std::path::Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(PreviewView::default()))
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/preview_view.rs"]
mod tests;
