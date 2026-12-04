//! What submitting a table's changes will run, shown before it does: a modal of the
//! module's own (`host.open_modal`: closed only by its buttons, × or Esc — never by a click
//! outside), listing the SQL statements exactly as the domain wrote them (they're what runs)
//! or, for a source that writes none (a CSV file), a line per change. Deleting rows asks
//! for a tick first ([`crate::settings::CONFIRM_DELETE`]). The answer goes back to the data
//! view that asked through a shared slot (the view takes it at its next poll); a modal
//! closed any other way is a "no".
//!
//! The view can't open a modal itself: it leaves its request in [`PENDING`] and asks the app
//! to run [`PREVIEW`], whose handler opens it.

use std::path::Path;
use std::sync::Arc;

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Ctx, radius};
use ui_components::{
    EdgeScrollbar, Viewer, ViewerAction, ViewerKey, ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-data-preview";

/// What the modal shows and where its answer goes.
#[derive(Clone)]
pub struct PreviewRequest {
    pub table: String,
    /// The statements (SQL), or the summary's lines (`sql` false).
    pub lines: Vec<String>,
    pub sql: bool,
    pub changes: usize,
    /// Rows deleted (a tick asked first when the setting says so).
    pub deletes: usize,
    pub confirm: bool,
    /// `true`: submit; `false`: given up.
    pub answer: kernel::Slot<bool>,
    /// Wakes the view that asked.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for PreviewRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewRequest").field("table", &self.table).finish_non_exhaustive()
    }
}

impl PreviewRequest {
    fn answer(&self, yes: bool) {
        // The first answer stands (the modal's buttons, then its closing).
        if self.answer.is_empty() {
            self.answer.put(yes);
            (self.wake)();
        }
    }
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct PreviewProvider;

impl ViewerProvider for PreviewProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(PreviewView::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Confirm,
}

/// The footer's buttons (the window draws them): their commands.
const SUBMIT: &str = "database.preview.submit";
const CANCEL: &str = "database.preview.cancel";

/// The modal's view.
#[derive(Default)]
pub struct PreviewView {
    request: Option<PreviewRequest>,
    /// The deletion ticked (when asked).
    confirmed: bool,
    scroll: f32,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

impl std::fmt::Debug for PreviewView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewView").field("request", &self.request).finish_non_exhaustive()
    }
}

impl PreviewView {
    /// Submitting is allowed (the deletion ticked, when asked).
    pub fn can_submit(&self) -> bool {
        self.request.as_ref().is_some_and(|r| !r.confirm || r.deletes == 0 || self.confirmed)
    }

    /// Submit (when it can): the answer given, the modal closed.
    pub fn submit(&mut self) -> bool {
        if !self.can_submit() {
            return false;
        }
        if let Some(r) = &self.request {
            r.answer(true);
        }
        self.action = Some(ViewerAction::Close);
        true
    }

    pub fn cancel(&mut self) {
        if let Some(r) = &self.request {
            r.answer(false);
        }
        self.action = Some(ViewerAction::Close);
    }

    /// Its parts (the statements' scrollbar), the topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut statements = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut statements];
        f(&mut self.controls, &mut parts)
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }
}

impl Drop for PreviewView {
    /// Closed without an answer (×, Esc): given up.
    fn drop(&mut self) {
        if let Some(r) = &self.request {
            r.answer(false);
        }
    }
}

/// SQL's words drawn in the accent color.
const KEYWORDS: [&str; 22] = [
    "SELECT",
    "INSERT",
    "INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "IS",
    "NULL",
    "NOT",
    "RETURNING",
    "BEGIN",
    "COMMIT",
    "ROLLBACK",
    "CREATE",
    "TABLE",
    "ALTER",
    "DROP",
];

impl Viewer for PreviewView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(request) = data.downcast_ref::<PreviewRequest>() {
            self.request = Some(request.clone());
        }
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    /// A press on the statements' scrollbar takes its thumb (a drag follows); elsewhere the
    /// tick.
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        if self.hit(p) == Some(Hit::Confirm) {
            self.confirmed = !self.confirmed;
        }
        self.action.take()
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.scroll = (self.scroll + dy).max(0.0);
        true
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            "submit" | SUBMIT => self.submit(),
            CANCEL => {
                self.cancel();
                true
            }
            _ => false,
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/preview.rs"]
mod tests;
