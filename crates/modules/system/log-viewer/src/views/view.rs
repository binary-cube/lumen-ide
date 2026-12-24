//! A log file's view, in its editor tab: a bar (the file, how many lines, live or paused,
//! Pause / Resume, the file before and after) over the app's grid of its lines — the newest
//! first, filtered by the grid's own WHERE (`level = 'ERROR'`, `msg LIKE '%save%'`). A row
//! chosen (a click, the arrows) shows its details under the grid: its message whole, what
//! it is, each field on its own, the spans it ran in — selectable, scrolled, closed by ×. The
//! file is read by its own thread (`source`), made at the first paint (when the view's
//! waker is known) and let go with the view.

use std::path::{Path, PathBuf};
use ui_components::Pointing;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, NOWHERE};
use ui_components::data_grid::{DataGrid, GridPaint};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, button_size};
use ui_components::tools::panel::KeyReach;
use ui_components::{PressMods, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint};
use ui_kit::draw_text;

use crate::source::LogSource;

/// Between the title and the live / paused dot after it (points).
const STATE_GAP: f32 = 14.0;

mod parts;

/// The bar's height (logical pixels).
const BAR_H: f32 = 44.0;
/// The bar's live / paused dot (logical pixels).
const STATE_DOT: f32 = 7.0;
/// How far in from the details' right edge their × is centered (logical pixels): 16 of
/// room, then half its 14-pixel icon.
const CLOSE_CENTER: f32 = 23.0;
/// Its parts' places (see [`LogFileView::with_controls`]): the bar's buttons, the details.
const BUTTONS: usize = 0;
const DETAILS: usize = 1;
/// The grid, under the others: it has the keys.
const GRID: usize = 2;
/// The details' header (logical pixels), and their share of the height under the bar.
const DETAILS_HEAD: f32 = 34.0;
const DETAILS_SHARE: f32 = 0.4;

/// What the bar's buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Pause,
    Older,
    Newer,
}

/// The view of one log file.
pub struct LogFileView {
    path: PathBuf,
    grid: Option<DataGrid<LogSource>>,
    /// The thread couldn't start (said in the view).
    failed: bool,
    buttons: Vec<(Rect, Button)>,
    hover: Option<Button>,
    grid_area: Rect,
    action: Option<ViewerAction>,
    /// The details of the row chosen (the source's row), and their text.
    details: Option<(u64, ui_components::ReadText)>,
    /// Closed by ×: none shown until another row is chosen.
    details_closed: Option<u64>,
    details_area: Rect,
    details_close: Rect,
    close_hover: bool,
    /// Where the mouse was last (the wheel goes to the part there).
    mouse: Option<Point>,
    /// Its parts' state of use (see [`LogFileView::with_controls`]).
    controls: Controls,
    /// The details' line as written (what "Copy the Line" copies).
    details_raw: String,
}

/// The details' right-click menu beyond the text's own (Copy, Copy All): the message, the
/// line as written.
const COPY_MESSAGE: &str = "log.copy_message";
const COPY_LINE: &str = "log.copy_line";

/// The details' menu after the text's own: the message, the line as written.
fn details_menu() -> Vec<ui_components::ViewMenuEntry> {
    use ui_components::ViewMenuEntry;
    vec![
        ViewMenuEntry::Separator,
        ViewMenuEntry::item(COPY_MESSAGE, t("log_viewer.copy_message")),
        ViewMenuEntry::item(COPY_LINE, t("log_viewer.copy_line")),
    ]
}

impl std::fmt::Debug for LogFileView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogFileView").field("path", &self.path).finish_non_exhaustive()
    }
}

impl LogFileView {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            grid: None,
            failed: false,
            buttons: Vec::new(),
            hover: None,
            grid_area: Rect::default(),
            action: None,
            details: None,
            details_closed: None,
            details_area: Rect::default(),
            details_close: Rect::default(),
            close_hover: false,
            mouse: None,
            controls: Controls::default(),
            details_raw: String::new(),
        }
    }

    /// Its parts (the bar's buttons, the details while shown, the grid under them), the
    /// topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut buttons = parts::BarButtons { buttons: &self.buttons, hover: &mut self.hover };
        let mut details = parts::DetailsPart {
            read: self.details.as_mut().map(|(_, r)| r),
            area: self.details_area,
            close: self.details_close,
            close_hover: &mut self.close_hover,
            extra: details_menu,
        };
        let mut grid = parts::GridPart { grid: self.grid.as_mut(), area: self.grid_area };
        let mut parts: [&mut dyn Control; 3] = [&mut buttons, &mut details, &mut grid];
        f(&mut self.controls, &mut parts)
    }

    /// The row chosen in the grid (the source's), if any.
    fn chosen(&self) -> Option<u64> {
        let grid = self.grid.as_ref()?;
        let cursor = grid.selection().cursor()?;
        Some(grid.row_of(cursor.row))
    }

    /// The details follow the row chosen: made when it changes (its line here), gone when
    /// none is; closed by ×, none until another row is chosen.
    fn sync_details(&mut self) -> bool {
        let chosen = self.chosen();
        if chosen.is_none() || chosen == self.details_closed {
            let had = self.details.take().is_some();
            if chosen.is_none() {
                self.details_closed = None;
            }
            return had;
        }
        let row = chosen.unwrap_or_default();
        if self.details.as_ref().is_some_and(|(r, _)| *r == row) {
            return false;
        }
        self.details_closed = None;
        let raw = self.grid.as_ref().and_then(|g| g.source().entry_at(row)).map(|e| e.raw.clone());
        match raw {
            Some(raw) => {
                self.details =
                    Some((row, ui_components::ReadText::new(crate::entry::details(&raw))));
                self.details_raw = raw;
                true
            }
            // Its block still coming: made at a later poll.
            None => false,
        }
    }

    fn close_details(&mut self) {
        if let Some((row, _)) = self.details.take() {
            self.details_closed = Some(row);
        }
    }

    /// The details' panel under the grid: a line, "Details" and ×, their text.
    fn paint_details(&mut self, ctx: &mut ViewerPaint<'_>, area: Rect) {
        let Some((_, read)) = &mut self.details else { return };
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let p = ctx.palette;
        let head = Rect::new((area.min_x(), area.min_y()), (area.size.width, px(DETAILS_HEAD)));
        {
            let layer = ctx.scene.push_layer(Some(area));
            layer.quad(Quad::filled(area, p.editor_background));
            ds::Divider::across((area.min_x(), area.max_x()), area.min_y()).paint((layer, &ds));
            let font = ds.ui_font(type_scale::SECONDARY).with_weight(text_layout::Font::SEMIBOLD);
            let title = ctx.text.shape_line(&t("log_viewer.details"), &font);
            draw_text(
                layer,
                (
                    &title,
                    (
                        area.min_x() + px(space::LG),
                        ds::optical_baseline(head.min_y(), head.size.height, &font),
                    ),
                    p.text_muted,
                ),
            );
            let size = px(button_size::SMALL);
            let center = area.max_x() - px(CLOSE_CENTER);
            self.details_close = ds::square_button(
                &ds,
                (center - size / 2.0, head.min_y() + head.size.height / 2.0),
                button_size::SMALL,
            );
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("x")
                .rest_tone(ds::Tone::Neutral)
                .hovered(self.close_hover);
            ds::button(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.details_close,
                spec,
            );
        }
        let body = Rect::new(
            (area.min_x() + px(space::SM), head.max_y()),
            (area.size.width - px(space::LG), (area.max_y() - head.max_y()).max(0.0)),
        );
        read.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            body,
        );
    }

    fn button_at(&self, p: Point) -> Option<Button> {
        self.buttons.iter().find(|(r, _)| r.contains(p)).map(|(_, b)| *b)
    }

    fn press_button(&mut self, button: Button) {
        let Some(grid) = &mut self.grid else { return };
        let source = grid.source_mut();
        match button {
            Button::Pause => source.pause(!source.paused()),
            Button::Older | Button::Newer => {
                let (older, newer) = source.neighbors().clone();
                let target = if button == Button::Older { older } else { newer };
                if let Some(path) = target {
                    self.action = Some(ViewerAction::Open(workbench_model::FileOpening::of(path)));
                }
            }
        }
    }

    /// The bar: the file's name and what's shown, then the buttons on the right.
    /// The bar's left: the file's name, then a dot (live or paused) and how many lines.
    fn paint_bar_status(
        &self,
        pen: &mut Pen<'_, '_>,
        (bar, mid, right): (Rect, f32, f32),
        Lines { paused, shown, latest }: Lines,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let p = ds.palette;
        // The file, then how many lines (and how many came while paused).
        let left = bar.min_x() + px(space::LG);
        let name =
            self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let font = ds.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
        let shaped = pen.text.shape_line(&name, &font);
        draw_text(
            pen.layer,
            (&shaped, (left, ds::optical_baseline(bar.min_y(), bar.size.height, &font)), p.text),
        );
        let status = if paused && latest > shown {
            tr!("log_viewer.paused_count", shown = shown, new = latest - shown)
        } else if paused {
            tr!("log_viewer.paused_lines", count = shown)
        } else {
            tr!("log_viewer.live_lines", count = shown)
        };
        let small = ds.ui_font(type_scale::SECONDARY);
        let x = left + shaped.width + px(STATE_GAP);
        // A dot: live (green) or paused (the warning color).
        let dot = px(STATE_DOT);
        let color = if paused { p.warning } else { ds::Tone::Success.color(p) };
        ds::dot((pen.layer, ds), (Point::new(x + dot / 2.0, mid), STATE_DOT), color);
        let room = (right - x - dot - px(space::SM)).max(0.0);
        ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&status, &small, p.text_muted),
            (
                (
                    x + dot + px(space::SM),
                    ds::optical_baseline(bar.min_y(), bar.size.height, &small),
                ),
                room,
            ),
        );
    }

    fn paint_bar(&mut self, ctx: &mut ViewerPaint<'_>, bar: Rect) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(bar));
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y() - ds.line())
            .paint((layer, &ds));
        let (paused, shown, latest, older, newer) = match &self.grid {
            Some(grid) => {
                let source = grid.source();
                let (shown, latest) = source.counts();
                let (older, newer) = source.neighbors();
                (source.paused(), shown, latest, older.is_some(), newer.is_some())
            }
            None => (false, 0, 0, false, false),
        };
        // The buttons, right to left.
        self.buttons.clear();
        let mut right = bar.max_x() - px(space::MD);
        let mid = bar.min_y() + bar.size.height / 2.0;
        let h = px(ds::TOOLBAR_BUTTON_H);
        let pause_label = t(if paused { "log_viewer.resume" } else { "log_viewer.pause" });
        let buttons = [
            (Button::Newer, t("log_viewer.newer"), "chevron-right", newer, false),
            (Button::Older, t("log_viewer.older"), "chevron-left", older, false),
            (Button::Pause, pause_label, if paused { "play" } else { "pause" }, true, paused),
        ];
        for (button, label, icon, enabled, accent) in buttons {
            if !enabled {
                continue;
            }
            let w = ds::toolbar_button_width(ctx.text, &ds, &label);
            let rect = Rect::new((right - w, (mid - h / 2.0).round()), (w, h));
            let look = ds::ToolbarButton {
                label: &label,
                icon,
                accent,
                hovered: self.hover == Some(button),
            };
            ds::toolbar_button(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                rect,
                look,
            );
            self.buttons.push((rect, button));
            right = rect.min_x() - px(space::SM);
        }
        // The file, then how many lines (and how many came while paused).
        let pen = &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.paint_bar_status(pen, (bar, mid, right), Lines { paused, shown, latest });
    }
}

/// What the bar says of the lines: paused or live, how many shown, how many there are.
#[derive(Debug, Clone, Copy)]
struct Lines {
    paused: bool,
    shown: u64,
    latest: u64,
}

impl Viewer for LogFileView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames {
            loading: ui_components::Upkeep::working(self),
            ..Default::default()
        }
        .ask(ctx.scene, "log-viewer");
    }

    fn poll(&mut self) -> bool {
        let polled = self.grid.as_mut().is_some_and(DataGrid::poll);
        polled | self.sync_details()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.pointer_down(p, 1, PressMods::default())
    }

    /// The held part (a selection in the details or the grid, a column, a thumb) follows.
    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.mouse = Some(p);
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    /// The wheel to the topmost part under the mouse that scrolls (the details over the grid).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // The mouse not over it yet: the grid's (it's under every part, everywhere).
        let at = self.mouse.unwrap_or(NOWHERE);
        self.with_controls(|c, parts| c.scroll(parts, at, (dx, dy))).is_some()
    }

    fn key(&mut self, c: char) -> bool {
        self.with_controls(|controls, parts| controls.char_key(parts, c)).is_some()
    }

    /// The menu of the part there: the details' (the text's own, then the line's), or the
    /// grid's.
    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.with_controls(|c, parts| c.menu(parts, p)).map(|(_, menu)| menu)
    }

    fn command(&mut self, id: &str) -> bool {
        // The details' menu: what it copies.
        let copied = match id {
            _ if self.details.as_ref().is_some_and(|(_, r)| r.copied(id).is_some()) => {
                self.details.as_ref().and_then(|(_, r)| r.copied(id))
            }
            COPY_MESSAGE => self
                .details
                .is_some()
                .then(|| crate::entry::parse(&self.details_raw).cell(crate::entry::MSG).to_owned()),
            COPY_LINE => self.details.is_some().then(|| self.details_raw.clone()),
            _ => None,
        };
        if let Some(text) = copied {
            self.action = Some(ViewerAction::Request(ui_components::AppRequest::CopyText(text)));
            return true;
        }
        let used = self.with_controls(|c, parts| c.command(parts, id)).is_some();
        // A row chosen by a command (select, find): its details follow.
        self.sync_details();
        used
    }

    /// The menu its grid's toolbar asked for ("…", the page sizes): the app shows it.
    fn take_menu(&mut self) -> Option<(kernel::Rect, Vec<ui_components::ViewMenuEntry>)> {
        self.grid.as_mut().and_then(DataGrid::take_menu)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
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
