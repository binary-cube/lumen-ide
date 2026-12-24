//! A server's log in the group below the editor: its stderr, its messages, the protocol's
//! traffic when it's followed (Settings), the newest at the bottom (followed while the view
//! is scrolled to its end).

use std::path::Path;

use i18n::t;
use kernel::{Point, ProjectId, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Ctx, radius};
use ui_components::{EdgeScrollbar, Viewer, ViewerAction, ViewerKind, ViewerPaint, ViewerProvider};
use ui_kit::draw_text;

use crate::projects;

/// The view's extension.
pub const EXTENSION: &str = "view-lsp-log";

/// What the view shows: a project's server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogData {
    pub project: ProjectId,
    pub server: u128,
}

/// The log chosen for `project`, else its first server's.
pub fn chosen(project: ProjectId) -> Option<LogData> {
    let servers = projects::project(project)?;
    let chosen = servers.take_log_choice().map(|server| LogData { project, server });
    chosen.or_else(|| servers.servers(|s| s.first().map(|r| LogData { project, server: r.id })))
}

#[derive(Debug)]
pub(crate) struct LogProvider;

impl ViewerProvider for LogProvider {
    fn id(&self) -> &'static str {
        "lsp.log"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(LogView::default()))
    }
}

#[derive(Debug, Default)]
pub struct LogView {
    data: Option<LogData>,
    /// The log's generation last drawn.
    seen: u64,
    scroll: f32,
    max_scroll: f32,
    /// Scrolled to the end: new lines keep it there.
    follow: bool,
    bar: EdgeScrollbar,
    list: Rect,
    /// Its parts' state of use (see [`LogView::with_controls`]).
    controls: Controls,
}

impl LogView {
    fn status(&self) -> Option<std::sync::Arc<lsp_client::status::Status>> {
        let data = self.data?;
        let project = projects::project(data.project)?;
        project.servers(|s| {
            s.iter().find(|r| r.id == data.server).map(|r| std::sync::Arc::clone(r.client.status()))
        })
    }

    /// Its parts (the lines' scrollbar with their offset), with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut lines = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut lines];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for LogView {
    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(data) = data.downcast_ref::<LogData>() {
            self.data = Some(*data);
            self.follow = true;
            self.seen = 0;
        }
    }

    fn poll(&mut self) -> bool {
        let generation = self.status().map_or(0, |s| s.log_generation());
        generation != self.seen
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.follow = self.scroll >= self.max_scroll;
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press(parts, p, 1));
        None
    }

    /// The held part follows the pointer; moved to the end, new lines keep it there.
    fn drag(&mut self, p: Point) -> bool {
        let Some((_, changed)) = self.with_controls(|c, parts| c.drag(parts, p)) else {
            return false;
        };
        self.follow = self.scroll >= self.max_scroll;
        changed
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }
}

mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/log_view.rs"]
mod tests;
