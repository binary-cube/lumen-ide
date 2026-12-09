//! The Remote tool window: the connection, and every transfer (newest first) — when, which
//! way, the file, its size, and why it failed if it did; a loader while transfers run.

use std::path::Path;

use i18n::{t, tr};
use kernel::{Point, Rect};
use remote::application::Action;
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Ctx, Tone, radius};
use ui_components::{EdgeScrollbar, Viewer, ViewerAction, ViewerKind, ViewerPaint, ViewerProvider};
use ui_kit::draw_text;

/// The extension of the view (in the Remote tool window).
pub const EXTENSION: &str = "view-remote-log";

/// What the view is opened with: the remote project's root, and its events (the view
/// follows its transfers through them).
#[derive(Debug, Clone)]
pub struct LogData {
    pub project: kernel::ProjectId,
    pub events: kernel::EventBus,
}

#[derive(Debug)]
pub(crate) struct LogProvider;

impl ViewerProvider for LogProvider {
    fn id(&self) -> &'static str {
        "remote.log"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(TransferLog::default()))
    }
}

#[derive(Debug, Default)]
pub struct TransferLog {
    project: Option<kernel::ProjectId>,
    /// A transfer ended or the work changed since the last look (heard on the project's
    /// events): a redraw.
    heard: std::sync::Arc<std::sync::atomic::AtomicBool>,
    subscriptions: Vec<kernel::Subscription>,
    scroll: f32,
    /// How far the list scrolls (measured when painted).
    max_scroll: f32,
    bar: EdgeScrollbar,
    /// Its controls' state of use (see [`TransferLog::with_controls`]).
    controls: Controls,
    list: Rect,
    row_h: f32,
    /// The file of the right-clicked row (its menu acts on it), and what's asked of the app.
    menu: Option<String>,
    action: Option<ViewerAction>,
}

/// The rows' menu: the file's properties on the server.
const PROPERTIES: &str = "remote.log.properties";

impl TransferLog {
    /// Its controls (the list's scrollbar), with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut list = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut list];
        f(&mut self.controls, &mut parts)
    }

    /// The file of the row at `p` (the newest first, as shown).
    fn path_at(&self, p: Point) -> Option<String> {
        if !self.list.contains(p) || self.row_h <= 0.0 {
            return None;
        }
        let i = ((p.y - self.list.min_y() + self.scroll.round()) / self.row_h) as usize;
        let state = self.project.and_then(crate::session::session)?;
        state.with_shown(|s| s.log.get().iter().rev().nth(i).map(|t| t.path.clone()))
    }
}

/// `14:32:05` (UTC).
fn clock(at: i64) -> String {
    let s = at.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

impl Viewer for TransferLog {
    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(data) = data.downcast_ref::<LogData>() {
            self.project = Some(data.project);
            let (finished, changed) = (self.heard.clone(), self.heard.clone());
            let heard = |flag: &std::sync::atomic::AtomicBool| {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            };
            self.subscriptions = vec![
                data.events.subscribe(move |_: &remote::events::TransferFinished| heard(&finished)),
                data.events.subscribe(move |_: &remote::events::TransfersChanged| heard(&changed)),
            ];
        }
    }

    fn poll(&mut self) -> bool {
        self.heard.swap(false, std::sync::atomic::Ordering::Relaxed)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press(parts, p, 1));
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.menu = Some(self.path_at(p)?);
        let entry = ui_components::ViewMenuEntry::item(PROPERTIES, t("remote.menu_properties"));
        Some(vec![entry.with_icon("info")])
    }

    /// The transfer's file, of the local copy: the other modules' menus for it follow (plan
    /// 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        crate::views::local_targets(self.project, self.menu.iter())
    }

    /// The remote project's: its own menu isn't offered again under its rows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::TOOL)
    }

    fn command(&mut self, id: &str) -> bool {
        let (PROPERTIES, Some(project)) = (id, self.project) else { return false };
        let Some(path) = self.menu.take() else { return false };
        self.action = Some(crate::views::properties_view::action(project, vec![path]));
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "remote-log");
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/log_view.rs"]
mod tests;
