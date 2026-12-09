//! Pull / Push / Sync, reviewed before anything moves (a tab): what changed on either side
//! since the last transfer — for the project, a folder or a file — each change with why
//! (new / changed / removed, here or on the server), checked to be done. Removals wait
//! unchecked; a file changed on both sides is a conflict: the server's copy or ours is
//! chosen, compared beside first. "Apply" transfers the checked ones in parallel (each in
//! the Remote log) — the list locked meanwhile, the bytes moved shown on a bar, and a stop
//! that ends it mid-file (nothing half-written is left in place) — then says how it went.
//!
//! What it reviews and how far it got is its model ([`Review`]); comparing with the server
//! and transferring are the model's work, on its pools (`remote-plan`, `remote-apply`).

mod rows;
use std::path::Path;
use std::sync::Arc;

use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::Store;
use remote::application::{Action, Change, Direction};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Check, Ctx, Tone, button_size, radius};
use ui_components::{
    Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;

pub use crate::application::review::ReviewData;
use crate::application::review::{Phase, Reach, Review, ReviewMessage, Row, is_removal};
use crate::views::paint::{Column, Pen};

/// The extension of the review's tab.
pub const EXTENSION: &str = "view-remote-review";

/// A row under the mouse: the text's alpha over it.
const ROW_HOVER: f32 = 0.05;

#[derive(Debug)]
pub(crate) struct ReviewProvider;

impl ViewerProvider for ReviewProvider {
    fn id(&self) -> &'static str {
        "remote.review"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(TransferReview::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Check(usize),
    /// Every change checked or unchecked (conflicts stay: a side is chosen for each).
    CheckAll,
    /// Every removal checked or unchecked.
    CheckRemovals,
    /// A conflict decided: the server's copy (`true`) or ours.
    Take(usize, bool),
    Compare(usize),
    Apply,
    Close,
    /// Stops the transfer going on.
    Stop,
}

pub struct TransferReview {
    /// What it reviews, where it is, the changes ([`Review`]).
    review: Store<Review>,
    /// Compared once: at its first paint (with the app's waker in hand).
    started: bool,
    highlight: Option<usize>,
    scroll: f32,
    max_scroll: f32,
    bar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`TransferReview::with_controls`]).
    controls: Controls,
    /// The highlighted row last scrolled into sight.
    shown: Option<usize>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for TransferReview {
    fn default() -> Self {
        Self {
            review: Store::default(),
            started: false,
            highlight: None,
            scroll: 0.0,
            max_scroll: 0.0,
            bar: Default::default(),
            controls: Controls::default(),
            shown: None,
            hits: Vec::new(),
            hover: None,
            action: None,
            waker: None,
        }
    }
}

impl std::fmt::Debug for TransferReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransferReview").field("phase", self.phase()).finish_non_exhaustive()
    }
}

/// Why a change is there, for the user.
fn reason(change: &Change) -> (String, Tone) {
    let key =
        match (change.conflict, change.action, change.local.is_some(), change.remote.is_some()) {
            (true, ..) => "remote.why_conflict",
            (false, Action::Download, false, _) => "remote.why_new_there",
            (false, Action::Download, true, _) => "remote.why_changed_there",
            (false, Action::DeleteLocal, ..) => "remote.why_removed_there",
            (false, Action::Upload, _, false) => "remote.why_new_here",
            (false, Action::Upload, _, true) => "remote.why_changed_here",
            (false, Action::DeleteRemote, ..) => "remote.why_removed_here",
        };
    let tone = match (change.conflict, change.action) {
        (true, _) | (_, Action::DeleteLocal | Action::DeleteRemote) => Tone::Danger,
        _ => Tone::Neutral,
    };
    (t(key), tone)
}

/// The icon and color key of a change's action.
fn action_icon(action: Action) -> &'static str {
    match action {
        Action::Download => "download",
        Action::Upload => "upload",
        Action::DeleteLocal | Action::DeleteRemote => "trash",
    }
}

impl TransferReview {
    /// Its controls (the list's scrollbar), with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut list = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut list];
        f(&mut self.controls, &mut parts)
    }

    fn phase(&self) -> &Phase {
        self.review.model().phase.get()
    }

    fn rows(&self) -> &[Row] {
        self.review.model().rows.get()
    }

    /// The model put as a test says.
    #[cfg(test)]
    fn seed(&mut self, seed: impl FnOnce(&mut Review, &mut reactive::Write) + Send + 'static) {
        self.tell(ReviewMessage::Seed(Box::new(seed)));
    }

    /// `message` to the model, applied now.
    fn tell(&mut self, message: ReviewMessage) {
        self.review.send(message);
        self.review.drain();
    }

    /// Compares with the server (again).
    fn start(&mut self) {
        self.started = true;
        self.highlight = None;
        self.scroll = 0.0;
        self.tell(ReviewMessage::Start);
    }

    /// Transfers what's checked, in parallel.
    fn apply(&mut self) {
        self.tell(ReviewMessage::Apply);
    }

    /// The transfer going on stops (the one mid-file too).
    fn stop(&mut self) {
        self.tell(ReviewMessage::Stop);
    }

    fn toggle(&mut self, i: usize) {
        self.tell(ReviewMessage::Toggle(i));
    }

    fn checked_of(&self, reach: Reach) -> (usize, usize) {
        self.review.model().checked_of(reach)
    }

    /// Both copies of conflict `i`, beside the review.
    fn compare(&mut self, i: usize) -> Option<ViewerAction> {
        let data = self.review.model().data.get().as_ref()?;
        let row = self.rows().get(i)?;
        let (server, mine) = row.texts.clone()?;
        let path = data.root.join(&row.change.path);
        let input = diff::CompareInput {
            left: (path.clone(), server),
            right: (path, mine),
            labels: [Some(t("remote.server_copy")), Some(t("remote.local_copy"))],
            read_only: [true, false],
        };
        let title = tr!("remote.compare_tab", path = row.change.path.as_str());
        Some(ViewerAction::CompareBeside(Box::new(input), title))
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    fn summary(&self) -> String {
        let rows = self.rows();
        let conflicts = rows.iter().filter(|r| r.change.conflict).count();
        let removals = rows.iter().filter(|r| is_removal(&r.change)).count();
        let mut parts = vec![tr!("remote.review_changes", count = rows.len())];
        if conflicts > 0 {
            parts.push(tr!("remote.review_conflicts", count = conflicts));
        }
        if removals > 0 {
            parts.push(tr!("remote.review_removals", count = removals));
        }
        parts.join(" · ")
    }
}

impl Viewer for TransferReview {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(data) = data.downcast_ref::<ReviewData>() {
            self.tell(ReviewMessage::Open(data.clone()));
            // Compared on the next paint (with the app's waker in hand).
            self.started = false;
        }
    }

    fn poll(&mut self) -> bool {
        self.review.drain().changed
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its controls first: the scrollbar's thumb is held or jumped to.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        let hit = self.hit(p)?;
        // While transferring, only the stop answers.
        if *self.phase() == Phase::Applying && hit != Hit::Stop {
            return None;
        }
        match hit {
            Hit::Stop => self.stop(),
            Hit::Check(i) => {
                self.highlight = Some(i);
                self.toggle(i);
            }
            Hit::CheckAll => self.tell(ReviewMessage::CheckAll(Reach::Every)),
            Hit::CheckRemovals => self.tell(ReviewMessage::CheckAll(Reach::Removals)),
            Hit::Take(i, server) => {
                self.highlight = Some(i);
                self.tell(ReviewMessage::Take(i, server));
            }
            Hit::Compare(i) => {
                self.highlight = Some(i);
                return self.compare(i);
            }
            Hit::Apply => match self.phase() {
                Phase::Review => self.apply(),
                Phase::Done { .. } | Phase::Failed(_) => return Some(ViewerAction::Close),
                _ => {}
            },
            Hit::Close => return Some(ViewerAction::Close),
        }
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let bar = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        // While transferring, only the stop lights up.
        let hover = self.hit(p).filter(|h| *self.phase() != Phase::Applying || *h == Hit::Stop);
        let changed = hover != self.hover;
        self.hover = hover;
        changed || bar
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "remote-review");
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

/// How the change rows are laid out (measured once a frame): their column and list, fonts,
/// the conflict's controls (labels and widths), where the path starts, one line or two.
struct RowLayout {
    column: Column,
    list: Rect,
    font: Font,
    badge_font: Font,
    /// Where the row's content ends (the scrollbar's room kept).
    right: f32,
    server_label: String,
    mine_label: String,
    compare_label: String,
    compare_w: f32,
    controls_w: f32,
    path_x: f32,
    /// The conflict's controls fit on the path's line.
    one_line: bool,
    row_h: f32,
    line_h: f32,
}

/// A row's hit, only its part inside the list (a row under the header or the footer must not
/// take their clicks).
fn push_row_hit(hits: &mut Vec<(Rect, Hit)>, (r, list): (Rect, Rect), hit: Hit) {
    if let Some(r) = r.intersect(&list) {
        hits.push((r, hit));
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/review_view.rs"]
mod tests;
