//! A diagram opened larger: a modal of the module's own (`host.open_modal`: closed only
//! by ×, Esc or its buttons) showing the preview's diagram to pan and zoom (drag, scroll,
//! pinch or ⌘-scroll, `0` fits it, `1` is 100%), its shapes drawn again for the zoom on
//! the render pool, its texts by the app (crisp at any zoom). Copied as PNG (to the
//! clipboard) or SVG (as text), or its source; saved as either.
//!
//! The preview opens it through its action (`ViewerAction::OpenView`): asks
//! the app to run [`OPEN`], whose handler opens it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::diagram::{Release, Viewport};
use ui_components::{
    AppRequest, ViewMenuEntry, Viewer, ViewerAction, ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;

use crate::application::diagram_picture::{DiagramPicture, Export, PictureMessage};
use crate::diagrams::text_items;
use crate::jobs::{self, Jobs};
use crate::layout::Item;
use crate::mermaid::Look;
use crate::mermaid::scene::{self, Scene};
use reactive::{Handoff, Seen, Store};

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-markdown-diagram";

/// What the modal shows.
#[derive(Clone)]
pub struct DiagramRequest {
    pub scene: Arc<Scene>,
    pub source: String,
    pub title: Option<String>,
    /// Where it's saved first (the document's folder).
    pub dir: PathBuf,
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct DiagramProvider;

impl ViewerProvider for DiagramProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(DiagramView::default()))
    }
}

#[derive(Default)]
pub struct DiagramView {
    request: Option<DiagramRequest>,
    viewport: Viewport,
    look: Option<Look>,
    tiles: Jobs<Arc<Vec<crate::tiles::Mask>>>,
    /// The last scale whose tiles in view were all there (shown, stretched, while the
    /// zoom's are made).
    shown_k: Option<f32>,
    /// Its picture made and its files written (its model), the picture taken once.
    picture: Store<DiagramPicture>,
    made_seen: Seen,
    /// A save asked for: the format the chosen path gets.
    saving: Option<bool>,
    action: Option<ViewerAction>,
    notifications: Vec<workbench_model::Notification>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 6.0;

impl DiagramView {
    fn scene(&self) -> Option<&Arc<Scene>> {
        self.request.as_ref().map(|r| &r.scene)
    }

    fn bounds(&self) -> Rect {
        self.scene().map_or(Rect::default(), |s| Rect::new((0.0, 0.0), (s.width, s.height)))
    }

    /// The picture made on the pool (2× the diagram), for the clipboard or a file.
    fn export(&mut self, export: Export) {
        let (Some(scene), Some(look)) = (self.scene().cloned(), self.look.clone()) else { return };
        self.picture.set_waker(&self.wake);
        self.picture.send(PictureMessage::Make(Box::new((export, scene, look))));
        self.picture.drain();
    }

    fn take_export(&mut self) -> bool {
        self.picture.drain();
        if !self.made_seen.changed(self.picture.model().made.stamp()) {
            return false;
        }
        let made = self.picture.model().made.get().as_ref().and_then(Handoff::take);
        let Some((export, picture)) = made else { return false };
        let Some((w, h, rgba, png)) = picture else { return true };
        match export {
            Export::CopyPng => {
                self.action = Some(ViewerAction::Request(AppRequest::CopyImage {
                    width: w as usize,
                    height: h as usize,
                    rgba: Arc::new(rgba),
                }));
                self.notifications.push(workbench_model::Notification::success(i18n::t(
                    "markdown.diagram_copied",
                )));
            }
            Export::SavePng(path) => self.write(&path, png),
        }
        true
    }

    /// `bytes` written to `path` on the pool (never the UI thread's disk), told once done.
    fn write(&mut self, path: &Path, bytes: Vec<u8>) {
        self.picture.set_waker(&self.wake);
        self.picture.send(PictureMessage::Write(path.to_path_buf(), bytes));
        self.picture.drain();
    }

    /// The files written meanwhile: their notes.
    fn take_written(&mut self) -> bool {
        self.picture.drain();
        let notes = self.picture.model().take_notes();
        let any = !notes.is_empty();
        self.notifications.extend(notes);
        any
    }

    fn svg(&self) -> Option<String> {
        let (scene, look) = (self.scene()?, self.look.as_ref()?);
        let font = match &look.font {
            text_layout::FontFamily::Named(name) => name.to_string(),
            _ => "sans-serif".to_owned(),
        };
        Some(scene::svg(scene, Some(look.background), &font))
    }

    fn save_as(&mut self, png: bool) {
        let Some(r) = &self.request else { return };
        let name = format!("{}.{}", file_stem(r.title.as_deref()), if png { "png" } else { "svg" });
        self.saving = Some(png);
        self.action = Some(ViewerAction::Request(AppRequest::PickSavePath {
            start: Some(r.dir.clone()),
            name,
        }));
    }
}

/// A file name from the diagram's title.
fn file_stem(title: Option<&str>) -> String {
    let stem: String = title
        .unwrap_or("diagram")
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let stem = stem.trim_matches('-');
    if stem.is_empty() { "diagram".to_owned() } else { stem.to_owned() }
}

impl Viewer for DiagramView {
    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(request) = data.downcast_ref::<DiagramRequest>() {
            self.request = Some(request.clone());
            self.viewport = Viewport::new(0.0);
            self.viewport.fit_pending = true;
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "markdown-diagram");
    }

    fn poll(&mut self) -> bool {
        self.tiles.poll() | self.take_export() | self.take_written()
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.viewport.scroll(dx, dy);
        true
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        if clicks >= 2 {
            self.viewport.zoom_at(1.6, p, (MIN_ZOOM, MAX_ZOOM));
            return None;
        }
        self.viewport.press(p);
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        self.viewport.drag(p)
    }

    fn release(&mut self) -> bool {
        !matches!(self.viewport.release(), Release::None)
    }

    fn key(&mut self, key: char) -> bool {
        match key {
            '0' => {
                let bounds = self.bounds();
                self.viewport.fit(bounds, None, (MIN_ZOOM, MAX_ZOOM));
                true
            }
            '1' => self.viewport.reset_zoom(MIN_ZOOM, MAX_ZOOM),
            '+' | '=' => {
                let c = self.viewport.visible().center();
                self.viewport.zoom_at(1.25, c, (MIN_ZOOM, MAX_ZOOM))
            }
            '-' => {
                let c = self.viewport.visible().center();
                self.viewport.zoom_at(0.8, c, (MIN_ZOOM, MAX_ZOOM))
            }
            _ => false,
        }
    }

    fn context_menu(&mut self, _p: Point) -> Option<Vec<ViewMenuEntry>> {
        Some(menu())
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(path) = id.strip_prefix("picked-save:") {
            let path = PathBuf::from(path);
            match self.saving.take() {
                Some(true) => self.export(Export::SavePng(path)),
                Some(false) => {
                    if let Some(svg) = self.svg() {
                        self.write(&path, svg.into_bytes());
                    }
                }
                None => {}
            }
            return true;
        }
        run_menu(self, id)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notifications)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }
}

/// The diagram's menu (the preview's and the modal's).
pub fn menu() -> Vec<ViewMenuEntry> {
    vec![
        ViewMenuEntry::item("diagram.copy-png", i18n::t("markdown.diagram_copy_png"))
            .with_icon("copy"),
        ViewMenuEntry::item("diagram.copy-svg", i18n::t("markdown.diagram_copy_svg")),
        ViewMenuEntry::item("diagram.copy-source", i18n::t("markdown.diagram_copy_source")),
        ViewMenuEntry::Separator,
        ViewMenuEntry::item("diagram.save-png", i18n::t("markdown.diagram_save_png"))
            .with_icon("download"),
        ViewMenuEntry::item("diagram.save-svg", i18n::t("markdown.diagram_save_svg")),
    ]
}

fn run_menu(view: &mut DiagramView, id: &str) -> bool {
    match id {
        "diagram.copy-png" | "copy" => view.export(Export::CopyPng),
        "diagram.copy-svg" => {
            if let Some(svg) = view.svg() {
                view.action = Some(ViewerAction::Request(AppRequest::CopyText(svg)));
                view.notifications.push(workbench_model::Notification::success(i18n::t(
                    "markdown.diagram_copied",
                )));
            }
        }
        "diagram.copy-source" => {
            if let Some(r) = &view.request {
                view.action = Some(ViewerAction::Request(AppRequest::CopyText(r.source.clone())));
            }
        }
        "diagram.save-png" => view.save_as(true),
        "diagram.save-svg" => view.save_as(false),
        _ => return false,
    }
    true
}

/// A view of the preview's diagram (its menu's rows run there as here).
pub fn for_preview(request: DiagramRequest, look: Look) -> DiagramView {
    DiagramView { request: Some(request), look: Some(look), ..DiagramView::default() }
}

impl DiagramView {
    /// A row of the diagram's menu chosen (from the preview).
    pub fn run(&mut self, id: &str) -> bool {
        run_menu(self, id)
    }

    /// What the view asked for meanwhile (a copy).
    pub fn waiting(&self) -> bool {
        self.picture.model().waiting()
    }

    pub fn set_waker(&mut self, wake: Option<Arc<dyn Fn() + Send + Sync>>) {
        self.wake = wake;
    }

    /// The export arrived: what it asks for.
    pub fn settle(&mut self) -> (Option<ViewerAction>, Vec<workbench_model::Notification>) {
        self.take_export();
        self.take_written();
        (self.action.take(), std::mem::take(&mut self.notifications))
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
