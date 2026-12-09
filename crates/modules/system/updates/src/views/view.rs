//! What's New: a modal of the module's own (`host.open_modal`: closed only by its buttons,
//! × or Esc) with the version found, the one running, when it was released and how much
//! it downloads, its notes as written for the app ([`app_updates::notes::for_app`]: titles,
//! points, paragraphs — a [`ReadText`]: selected, copied, scrolled by the wheel and its
//! bar), and the choice: update (or restart, once it's ready), skip this version, or close.

use std::path::Path;
use ui_components::Pointing;

use app_updates::notes::{Kind, Line};
use i18n::t;
use kernel::{Point, Rect};
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Ctx};
use ui_components::{
    Block, BlockKind, PressMods, ReadText, Viewer, ViewerAction, ViewerCursor, ViewerKey,
    ViewerKind, ViewerPaint, ViewerProvider, WithHost,
};

use crate::state::{self, Phase};

/// The modal's virtual extension.
pub const EXTENSION: &str = "view-update-notes";

/// One version's notes in the What's New dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionNotes {
    pub version: String,
    pub date: String,
    pub lines: Vec<Line>,
}

/// What the modal is opened with: the newest version and those between it and the user's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notes {
    pub version: String,
    pub date: String,
    pub size: u64,
    pub lines: Vec<Line>,
    /// The versions between the newest and the user's, newest first (each one's notes shown
    /// under the offered version's).
    pub prior: Vec<VersionNotes>,
}

impl Notes {
    /// The version found now, if any.
    pub fn current() -> Option<Self> {
        let phase = state::phase();
        let available = phase.available()?;
        let release = &available.release;
        let notes = app_updates::notes::for_app(&release.notes);
        let prior: Vec<VersionNotes> = available
            .prior
            .iter()
            .map(|r| {
                let text = app_updates::notes::for_app(&r.notes);
                VersionNotes {
                    version: r.version.to_string(),
                    date: r.published.get(..10).unwrap_or("").to_owned(),
                    lines: app_updates::notes::lines(&text),
                }
            })
            .filter(|v| !v.lines.is_empty())
            .collect();
        Some(Self {
            version: release.version.to_string(),
            date: release.published.get(..10).unwrap_or(&available.manifest.date).to_owned(),
            size: available.file.size,
            lines: app_updates::notes::lines(&notes),
            prior,
        })
    }

    /// Its title.
    pub fn title(&self) -> String {
        i18n::tr!("updates.notes_title", app = kernel::brand::NAME, version = self.version.as_str())
    }
}

#[derive(Debug, Default)]
pub struct NotesProvider;

impl ViewerProvider for NotesProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(NotesView::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Go,
    Skip,
    Close,
}

/// The notes' place among the view's parts (see [`NotesView::with_controls`]): its only one.
const READ: usize = 0;

/// The modal's view.
#[derive(Debug)]
pub struct NotesView {
    notes: Option<Notes>,
    read: ReadText,
    action: Option<ViewerAction>,
    done: bool,
    /// Its notes' state of use: they keep the focus (a press beside them leaves it), so
    /// ⌘A, ⌘C and the wheel reach them wherever the window was pressed or the mouse is.
    controls: Controls,
}

impl Default for NotesView {
    fn default() -> Self {
        Self {
            notes: None,
            read: ReadText::default(),
            action: None,
            done: false,
            controls: Controls::sticky(),
        }
    }
}

/// Lines as blocks to read.
fn lines_to_blocks(lines: &[Line]) -> Vec<Block> {
    lines
        .iter()
        .map(|line| {
            let kind = match line.kind {
                Kind::Title => BlockKind::Heading,
                Kind::Point { depth } => BlockKind::Point { depth },
                Kind::Text => BlockKind::Paragraph,
                Kind::Gap => BlockKind::Gap,
            };
            Block::new(kind, line.text.clone())
        })
        .collect()
}

/// The notes as blocks to read: the newest version's notes, then each prior version's with
/// its heading (none written: a line saying so).
fn blocks(notes: &Notes) -> Vec<Block> {
    if notes.lines.is_empty() && notes.prior.is_empty() {
        return vec![Block::new(BlockKind::Paragraph, t("updates.notes_none"))];
    }
    let mut out = lines_to_blocks(&notes.lines);
    for prior in &notes.prior {
        out.push(Block::new(BlockKind::Gap, String::new()));
        let heading = i18n::tr!(
            "updates.notes_prior_heading",
            version = prior.version.as_str(),
            date = prior.date.as_str()
        );
        out.push(Block::new(BlockKind::Heading, heading));
        out.extend(lines_to_blocks(&prior.lines));
    }
    out
}

/// Logical sizes: a block's row as the notes draw it, the window's least and most.
const HEADING_ROW: f32 = 28.0;
const BODY_ROW: f32 = 22.0;
const GAP_ROW: f32 = 10.0;
const MIN_HEIGHT: f32 = 240.0;
const MAX_HEIGHT: f32 = 520.0;
/// As wide as the projects list (a medium modal): notes are short lines, read better
/// narrow; a long title is cut with `…`, never widening it.
const WIDTH: f32 = 680.0;
/// Room under the notes for the download's progress (the buttons are the window's footer).
const FOOTER: f32 = 48.0;
const HEADER: f32 = 40.0;

impl NotesView {
    /// Its parts (the notes, which always have the focus), with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut parts: [&mut dyn Control; 1] = [&mut self.read];
        self.controls.focus(&mut parts, Some(READ));
        f(&mut self.controls, &mut parts)
    }

    fn press(&mut self, hit: Hit) {
        match hit {
            // Downloaded here (the window stays, its progress shown); once ready, the
            // restart. Downloading: nothing to press.
            Hit::Go => match state::phase() {
                Phase::Available(_) => crate::checker::download(),
                Phase::Ready { .. } => self.finish(|host| crate::install(host)),
                Phase::Downloading { .. } | Phase::Idle => {}
            },
            Hit::Skip => self.finish(|host| crate::skip(host)),
            Hit::Close => {
                // Downloaded (Later): in place for the next start.
                crate::later();
                self.done = true;
                self.action = Some(ViewerAction::Close);
            }
        }
    }

    fn finish(
        &mut self,
        job: impl FnOnce(&mut dyn workbench_model::WorkbenchHost) + Send + 'static,
    ) {
        self.done = true;
        self.action = Some(ViewerAction::WithHost(WithHost::once(job)));
    }

    /// The main button's label as things are: update, downloading (how far), restart.
    fn go_label(&self) -> (String, bool) {
        match state::phase() {
            Phase::Ready { .. } => (t("updates.restart_now"), true),
            Phase::Downloading { received, total, .. } => {
                let percent = received.saturating_mul(100).checked_div(total).unwrap_or(0);
                (i18n::tr!("updates.notes_downloading", percent = percent), false)
            }
            _ => (t("updates.notes_update"), true),
        }
    }
}

/// Closed: the download's notification can show again.
impl Drop for NotesView {
    fn drop(&mut self) {
        if self.notes.is_some() {
            state::notes_open(false);
        }
    }
}

impl Viewer for NotesView {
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
        if let Some(notes) = data.downcast_ref::<Notes>() {
            self.read.set_blocks(blocks(notes));
            self.notes = Some(notes.clone());
            state::notes_open(true);
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "updates");
    }

    fn hover(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    /// The wheel anywhere over the window scrolls the notes (its margins and the progress
    /// under them too, not only the part under the mouse).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.with_controls(|c, parts| c.scroll_focused(parts, (dx, dy))).is_some()
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.press_with(p, clicks, PressMods::default())
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    /// A right-click on the notes: the text's own menu (Copy, Copy All).
    fn context_menu(&mut self, p: kernel::Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.with_controls(|c, parts| c.menu(parts, p)).map(|(_, menu)| menu)
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(text) = self.read.copied(id) {
            self.action = Some(ViewerAction::Request(ui_components::AppRequest::CopyText(text)));
            return true;
        }
        match id {
            "go" => self.press(Hit::Go),
            "skip" => self.press(Hit::Skip),
            "close" => self.press(Hit::Close),
            "select_all" => return ui_components::Selecting::select_all(self),
            _ => return false,
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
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

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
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
#[path = "../../tests/unit/views/view.rs"]
mod tests;
