//! A run's response, as a tab of its node in the Services window: a line saying how it went
//! (the status in its class's color, the time, the size, the type; a failure's reason),
//! then the body made readable ([`crate::format`]) and colored as code of its kind, the
//! rows in view drawn only; its menu: Open in Editor (the body as saved), Copy Body, Copy
//! as cURL. Running, it says so and follows the run (its runs wake the app; it's polled).

use std::sync::Arc;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_components::code_tokens::{CodeLine, draw_code};
use ui_components::ds::{self, Ctx};
use ui_components::wrapped::{WrappedRows, estimate};
use ui_components::{AppRequest, ViewMenuEntry, Viewer, ViewerAction, ViewerPaint};
use ui_kit::draw_text;

use crate::application::response::{Body, Lines, Response, ResponseMessage, Shown};
pub use crate::application::response::{POOL as THREAD, Part};
use crate::format::{self, Kind};
use crate::runs::{Outcome, RunId, Runs};
use reactive::Store;

/// Between the status line's parts (logical pixels).
const STATUS_GAP: f32 = 14.0;

/// Its status row's height: the request editor's tabs' beside it, so their lines meet.
pub const STATUS: f32 = 38.0;
/// The mark at a wrapped row's end (its line goes on below).
const WRAP_END: &str = "↩";

/// The body's lines wrapped: what they were laid out for (the text's place and length, the
/// columns), and their rows.
type Wrapped = (Option<(usize, usize, usize)>, WrappedRows);

/// Each of `lines`' rows when they wrap at `columns`, estimated from its length (nothing
/// read: a long response, or one coming in, laid out again at once); the lines shown are wrapped
/// for real at the paint ([`settle_shown`]).
fn estimated_rows(lines: &Lines, columns: usize, rows: &mut WrappedRows) {
    rows.fill((0..lines.len()).map(|i| {
        let line = lines.shown(i);
        // Short enough for any tab: one row, not read.
        if line.len() <= columns / 4 { (1, true) } else { estimate(line.len(), columns) }
    }));
}

/// The rows around screen row `top` (a body `screen` rows tall) wrapped for real, the line at
/// the top kept: the screen rows the scroll moves by.
fn settle_shown(
    lines: &Lines,
    (top, screen, columns): (u32, u32, usize),
    rows: &mut WrappedRows,
) -> i64 {
    let mut parts = Vec::new();
    rows.anchor((top, screen), |i| {
        ui_components::text_options::wrap_rows(lines.shown(i), (columns, 4), &mut parts);
        parts.len() as u32
    })
}

pub struct ResponseView {
    runs: Arc<Runs>,
    run: RunId,
    part: Part,
    /// The runs' generation and their live one, as last read.
    generation: (u64, u64),
    /// What it shows and its page ([`Response`]).
    response: Store<Response>,
    scroll: f32,
    row_h: f32,
    body: Rect,
    action: Option<ViewerAction>,
    /// What a menu row asked for, being made on a worker (a body read whole to copy, a page
    /// written for the browser).
    acting: ui_components::deferred::Deferred,
    /// Its page (Preview): the same identity for every response it shows (one engine,
    /// loaded again).
    page_id: u128,
    /// Lines wrap at the body's width ([`ui_components::TextOptions::word_wrap`]).
    wrap: bool,
    /// While wrapping: each line's first row, for the lines (their text's place and
    /// length) and the columns they were made for; one more at the end, all of them.
    wrapped: Wrapped,
}

impl std::fmt::Debug for ResponseView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResponseView").field("run", &self.run).finish_non_exhaustive()
    }
}

impl ResponseView {
    pub fn new(runs: Arc<Runs>, run: RunId, part: Part) -> Self {
        let mut view = Self {
            runs,
            run,
            part,
            generation: (u64::MAX, u64::MAX),
            scroll: 0.0,
            row_h: 18.0,
            body: Rect::default(),
            action: None,
            response: Store::new(Response::new(crate::files())),
            acting: ui_components::deferred::Deferred::default(),
            page_id: kernel::id::new_uuid(),
            wrap: false,
            wrapped: (None, WrappedRows::default()),
        };
        view.tell(ResponseMessage::Show(part));
        view.refresh();
        view
    }

    /// `message` to the model, applied now.
    fn tell(&mut self, message: ResponseMessage) {
        self.response.send(message);
        self.response.drain();
    }

    /// What it shows, read again when its runs changed. `true` if they did.
    fn refresh(&mut self) -> bool {
        // What came to it while it goes counts too (told apart from the runs' changes).
        let generation = self.runs.with_shown(|s| (s.generation(), s.live.stamp().get()));
        if generation == self.generation {
            return false;
        }
        self.generation = generation;
        let id = self.run;
        let state = self.runs.with_shown(|s| {
            crate::application::runs_query::run(s.runs.get(), id).map(|run| run.state.clone())
        });
        let live = state.as_ref().filter(|s| matches!(s, crate::runs::RunState::Running));
        let live = live.and_then(|_| self.runs.live(self.run));
        let before = self.response.model().shown.stamp();
        self.tell(ResponseMessage::Run(state, live));
        self.response.model().shown.stamp() != before
    }

    /// What was prepared on a worker, taken: the part readable, the page, a menu row's
    /// action.
    fn take_prepared(&mut self) -> bool {
        let mut changed = self.response.drain().changed;
        if let Some(action) = self.acting.poll() {
            self.action = Some(action);
            changed = true;
        }
        changed
    }

    fn shown(&self) -> &Shown {
        self.response.model().shown.get()
    }

    fn outcome(&self) -> Option<&Arc<Outcome>> {
        match self.shown() {
            Shown::Done { outcome, .. } => Some(outcome),
            _ => None,
        }
    }

    fn paint_status(&self, pen: &mut Pen<'_, '_>, row: Rect) {
        let Pen { layer, text, ds, .. } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let mid_base = ds::optical_baseline(row.min_y(), row.size.height, &font);
        let mut x = row.min_x() + px(space::MD);
        let mut word =
            |layer: &mut Layer, text: &mut TextSystem, s: &str, color: Rgba, bold: bool| {
                let f = if bold { font.clone().with_weight(Font::SEMIBOLD) } else { font.clone() };
                let shaped = text.shape_line(s, &f);
                draw_text(layer, (&shaped, (x.round(), mid_base), color));
                x += shaped.width + px(STATUS_GAP);
            };
        match self.shown() {
            Shown::Running => word(layer, text, &t("http.running"), p.text_muted, false),
            Shown::Streaming(body) => {
                word(layer, text, &t("http.receiving"), p.accent, true);
                word(layer, text, &format::size(body.lines.text.len() as u64), p.text_muted, false);
            }
            Shown::Failed(why) => word(layer, text, why, p.danger, true),
            Shown::Done { outcome, body } => {
                let r = &outcome.response;
                let color = match r.status {
                    200..300 => p.vcs_added,
                    300..400 => p.accent,
                    400..500 => p.warning,
                    _ => p.danger,
                };
                word(layer, text, &format!("{} {}", r.status, r.reason), color, true);
                let ms = r.timings.total.as_millis();
                word(layer, text, &tr!("http.took", ms = ms as i64), p.text_muted, false);
                word(layer, text, &format::size(r.body.len()), p.text_muted, false);
                if let Some(media) = r.media_type() {
                    word(layer, text, &media, p.text_muted, false);
                }
                if !r.hops.is_empty() {
                    let hops = tr!("http.redirects", count = r.hops.len() as i64);
                    word(layer, text, &hops, p.text_muted, false);
                }
                if body.as_ref().is_some_and(|b| b.cut) {
                    word(layer, text, &t("http.cut"), p.warning, false);
                }
            }
        }
    }
}

/// The whole body as text, to copy (on a worker: one in a file is read).
fn whole_body(outcome: &Outcome) -> String {
    String::from_utf8_lossy(&crate::runs::body_bytes(&outcome.response.body)).into_owned()
}

impl Viewer for ResponseView {
    fn web(&self) -> Option<&dyn ui_components::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_components::WebView> {
        Some(self)
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn poll(&mut self) -> bool {
        let refreshed = self.refresh();
        self.take_prepared() || refreshed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).max(0.0);
        self.scroll != before
    }

    fn context_menu(&mut self, _p: Point) -> Option<Vec<ViewMenuEntry>> {
        let outcome = self.outcome()?;
        let mut entries = Vec::new();
        if outcome.saved.is_some() {
            entries.push(ViewMenuEntry::item("open", t("http.open_in_editor")).with_icon("file"));
        }
        let kind = format::kind(outcome.response.media_type().as_deref());
        if kind == Kind::Html && outcome.response.body.len() <= crate::page::LARGEST as u64 {
            entries.push(ViewMenuEntry::item("preview", t("http.preview")).with_icon("eye"));
            entries.push(
                ViewMenuEntry::item("open-in-browser", t("http.open_in_browser"))
                    .with_icon("globe"),
            );
        }
        if !matches!(kind, Kind::Image | Kind::Binary) {
            entries.push(ViewMenuEntry::item("copy-body", t("http.copy_body")).with_icon("copy"));
        }
        entries.push(ViewMenuEntry::item("copy-curl", t("http.copy_curl")).with_icon("terminal"));
        entries
            .push(ViewMenuEntry::item("copy-guzzle", t("http.copy_guzzle")).with_icon("file-code"));
        Some(entries)
    }

    fn command(&mut self, id: &str) -> bool {
        let action = match id {
            "open" => self
                .outcome()
                .and_then(|o| o.saved.clone())
                .map(|path| ViewerAction::Open(workbench_model::FileOpening::of(path))),
            // The body as it came (not as shown: cut, indented), read on a worker.
            "copy-body" => {
                let Some(outcome) = self.outcome().cloned() else { return false };
                self.acting.start(THREAD, move || {
                    Some(ViewerAction::Request(AppRequest::CopyText(whole_body(&outcome))))
                });
                return true;
            }
            // The page in a tab, shown by the system's web engine.
            "preview" => {
                let Some(outcome) = self.outcome().cloned() else { return false };
                let folder = crate::job::own_folder(&self.runs);
                self.acting.start(THREAD, move || {
                    let html = crate::page::html_of(&outcome)?;
                    let url = outcome.response.url.clone();
                    let title = tr!("http.preview_tab", url = url.as_str());
                    let data =
                        crate::views::preview_view::PreviewData { html: html.into(), url, folder };
                    Some(ViewerAction::OpenView(ui_components::OpenView::new(
                        title,
                        crate::views::preview_view::EXTENSION,
                        data,
                    )))
                });
                return true;
            }
            // Written with its `<base>` beside the project's responses, then opened.
            "open-in-browser" => {
                let Some(outcome) = self.outcome().cloned() else { return false };
                let folder = crate::job::own_folder(&self.runs);
                self.acting.start(THREAD, move || {
                    let html = crate::page::html_of(&outcome)?;
                    crate::page::open_in_browser(&folder, &html)
                });
                return true;
            }
            "copy-guzzle" => self.outcome().map(|o| {
                ViewerAction::Request(AppRequest::CopyText(http_requests::curl::to_guzzle(
                    &o.request,
                )))
            }),
            "copy-curl" => self.outcome().map(|o| {
                ViewerAction::Request(AppRequest::CopyText(http_requests::curl::to_curl(
                    &o.request,
                )))
            }),
            _ => return false,
        };
        self.action = action;
        self.action.is_some()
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

    fn placed(&self) -> Option<&dyn ui_components::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_components::Placed> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/response_view.rs"]
pub(crate) mod tests;
