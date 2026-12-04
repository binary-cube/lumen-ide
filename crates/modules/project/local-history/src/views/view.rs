//! A file's local history, in a tab: its versions newest first (age, date, why it was kept,
//! size; the one matching the file now marked). A click compares a version with the file;
//! "Revert" brings it back into the editor (unsaved, one undo step). The window's fixed tab
//! ("Current file", [`FollowData`]) shows the active file's, following the editor's tabs while
//! it's seen ([`crate::follow`]). The versions are its project's ([`crate::application`]):
//! read on a worker, never while drawing, and read again when a version of the file is kept.
//! A version brought back or compared is read in the background too: a click reads nothing.

use std::path::PathBuf;
use std::sync::Arc;
use ui_components::ds::Pen;

use history::{HistoryStore, Revision, RevisionKind};

use crate::application::{ProjectVersions, Versions, VersionsMessage};
use history::WorkingFiles;
use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, button_size, radius};
use ui_components::{Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint};
use ui_kit::draw_text;

/// A revision's row: the chosen one's accent alpha; the text's alpha under the mouse and at
/// rest (every row a faint card).
const ROW_CHOSEN: f32 = 0.14;
const ROW_HOVER: f32 = 0.05;
const ROW_REST: f32 = 0.02;

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-local-history";

/// What the fixed tab is opened with: the project (its active file followed), its root and
/// its versions' store (`None`: no project open — the tab says so).
#[derive(Debug, Clone)]
pub struct FollowData {
    pub project: Option<kernel::ProjectId>,
    pub root: PathBuf,
    pub store: Option<Arc<dyn HistoryStore>>,
    /// The working files, read to compare (the domain's port).
    pub working: Arc<dyn WorkingFiles>,
}

/// What the fixed tab shows when it shows no versions' list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// No file is active (or no project is open).
    NoFile,
    /// The active file isn't the project's.
    Outside,
}

/// What the view is opened with.
#[derive(Debug, Clone)]
pub struct HistoryData {
    /// Its project (its versions shared with its service: a version kept shows at once);
    /// none, the view reads its own.
    pub project: Option<kernel::ProjectId>,
    pub store: Arc<dyn HistoryStore>,
    pub working: Arc<dyn WorkingFiles>,
    /// The file, relative to the project (the store's key), and on disk.
    pub path: String,
    pub file: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Row(usize),
    Revert(usize),
}

#[derive(Debug, Default)]
pub struct HistoryView {
    data: Option<HistoryData>,
    revisions: Vec<Revision>,
    /// The hash of the file as it is on disk (the version matching it is marked).
    current: Option<u64>,
    selected: Option<usize>,
    scroll: f32,
    list: Rect,
    row_h: f32,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    pending: Option<ViewerAction>,
    /// A click's work being read (a comparison, a version brought back).
    opening: ui_components::deferred::Deferred,
    /// The versions' scrollbar, hidden at rest (beside them, in the margin).
    bar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`HistoryView::with_controls`]).
    controls: Controls,
    /// The fixed tab: what it follows, and the change of the active file it last took.
    follow: Option<FollowData>,
    followed: Option<u64>,
    /// Why it shows no list (the fixed tab without a project's file).
    shown: Option<Shown>,
    /// The versions it reads (its project's, or its own), the list's stamp it last took,
    /// and what wakes the app when a list comes (held while it shows).
    versions: Option<Arc<ProjectVersions>>,
    seen: reactive::Seen,
    woken: Option<kernel::Subscription>,
}

impl Drop for HistoryView {
    /// Its file no longer watched (from whichever thread lets the view go: through the inbox).
    fn drop(&mut self) {
        self.unwatch();
    }
}

impl HistoryView {
    /// Its controls (the versions' scrollbar with its offset), the topmost first, with
    /// their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut bar = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut bar];
        f(&mut self.controls, &mut parts)
    }

    /// The versions listed (tests).
    pub fn revisions(&self) -> &[Revision] {
        &self.revisions
    }

    /// Reads the list again (names only) and the file's current hash, on a worker.
    fn reload(&mut self) {
        let (Some(data), Some(versions)) = (&self.data, &self.versions) else { return };
        versions.send(VersionsMessage::Reload { path: data.path.clone() });
    }

    /// Its file's list taken from its versions, if it changed since: `true` if it did.
    fn take_read(&mut self) -> bool {
        let (Some(data), Some(versions)) = (&self.data, &self.versions) else { return false };
        versions.drain();
        let listed = versions.read(|store| {
            let watched = store.model().file(&data.path)?;
            self.seen.changed(watched.listed.stamp()).then(|| watched.listed.get().clone())
        });
        let Some(listed) = listed else { return false };
        self.revisions = listed.revisions;
        self.current = listed.current;
        self.selected = self.selected.filter(|i| *i < self.revisions.len());
        true
    }

    /// Its file's list is being read.
    fn reading(&self) -> bool {
        let (Some(data), Some(versions)) = (&self.data, &self.versions) else { return false };
        versions.read(|store| store.model().file(&data.path).is_some_and(|w| w.reading()))
    }

    /// Its file no longer watched.
    fn unwatch(&mut self) {
        let (Some(data), Some(versions)) = (&self.data, &self.versions) else { return };
        versions.inbox().send(VersionsMessage::Unwatch { path: data.path.clone() });
    }

    /// The fixed tab: the active file taken, when it changed since (its versions read).
    fn follow_active(&mut self) -> bool {
        let Some(follow) = &self.follow else { return false };
        let Some(project) = follow.project else {
            let changed = self.shown != Some(Shown::NoFile);
            self.shown = Some(Shown::NoFile);
            return changed;
        };
        crate::follow::seen(project);
        let (generation, file) = crate::follow::file(project);
        // Not asked yet (the first poll comes after it's drawn): nothing said meanwhile.
        if generation == 0 || self.followed == Some(generation) {
            return false;
        }
        self.followed = Some(generation);
        let (root, store) = (follow.root.clone(), follow.store.clone());
        let relative = file.as_deref().and_then(|f| version_control::relative_path(&root, f));
        match (file, relative, store) {
            (Some(file), Some(path), Some(store)) => {
                if self.data.as_ref().is_some_and(|d| d.file == file) {
                    return false;
                }
                self.shown = None;
                let working = Arc::clone(&follow.working);
                self.take(HistoryData { project: Some(project), store, working, path, file });
            }
            (Some(_), None, _) => self.clear(Shown::Outside),
            _ => self.clear(Shown::NoFile),
        }
        true
    }

    /// `data`'s versions shown (read on a worker): its project's versions, else its own.
    fn take(&mut self, data: HistoryData) {
        self.unwatch();
        let versions = data.project.and_then(crate::application::of).unwrap_or_else(|| {
            Arc::new(reactive::Shared::new(Versions::new(
                Arc::clone(&data.store),
                Arc::clone(&data.working),
            )))
        });
        versions.send(VersionsMessage::Watch { path: data.path.clone(), file: data.file.clone() });
        // Taken at once: its read starts now (and it says it's reading).
        versions.drain();
        let changed = !self.versions.as_ref().is_some_and(|v| Arc::ptr_eq(v, &versions));
        if changed {
            self.woken = None;
        }
        self.versions = Some(versions);
        self.seen = reactive::Seen::new();
        self.data = Some(data);
        self.revisions.clear();
        self.current = None;
        self.selected = None;
        self.scroll = 0.0;
    }

    /// No list: why (the fixed tab).
    fn clear(&mut self, shown: Shown) {
        self.unwatch();
        self.data = None;
        self.revisions.clear();
        self.selected = None;
        self.shown = Some(shown);
    }

    /// Version `i` compared with the file.
    fn compare(&mut self, i: usize) -> Option<ViewerAction> {
        let data = self.data.clone()?;
        // Nobody shows comparisons: the file itself, rather than a click that does nothing.
        if !workbench_model::presence::compare() {
            return Some(ViewerAction::OpenFile { path: data.file, line: None, column: None });
        }
        let at = self.revisions.get(i)?.at;
        // Read in the background: the version and the file may be large.
        self.opening.start("local-history", move || {
            let current = data.working.read(&data.file).unwrap_or_default();
            let current = String::from_utf8_lossy(&current).into_owned();
            let label = when(at);
            let input = history::application::compare_with_current(
                (data.store.as_ref(), &data.path, at),
                (&data.file, &current, &label),
            )?;
            let name = data.path.rsplit('/').next().unwrap_or(&data.path);
            Some(ViewerAction::CompareBeside(Box::new(input), format!("{name} · {label}")))
        });
        None
    }

    /// Version `i` back in the editor (read in the background: it may be large).
    fn revert(&mut self, i: usize) -> Option<ViewerAction> {
        let data = self.data.clone()?;
        let at = self.revisions.get(i)?.at;
        self.opening.start("local-history", move || {
            let text = data.store.read(&data.path, at)?;
            crate::DISK.read(text.len() as u64);
            Some(ViewerAction::SetText {
                path: data.file,
                text: String::from_utf8_lossy(&text).into_owned(),
            })
        });
        None
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    fn reveal(&mut self, i: usize) {
        let top = i as f32 * self.row_h;
        if top < self.scroll {
            self.scroll = top;
        } else if top + self.row_h > self.scroll + self.list.size.height {
            self.scroll = top + self.row_h - self.list.size.height;
        }
    }
}

/// `2026-10-21 14:32` (UTC).
fn when(at: u64) -> String {
    let seconds = (at / 1000) as i64;
    let (y, m, d) = version_control::date(seconds);
    let in_day = seconds.rem_euclid(86_400);
    format!("{y}-{m:02}-{d:02} {:02}:{:02}", in_day / 3600, in_day % 3600 / 60)
}

/// `12 KB`.
fn size(bytes: u64) -> String {
    if bytes < 1024 { format!("{bytes} B") } else { format!("{} KB", bytes.div_ceil(1024)) }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Viewer for HistoryView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(follow) = data.downcast_ref::<FollowData>() {
            self.follow = Some(follow.clone());
            self.followed = None;
            self.follow_active();
            return;
        }
        let Some(data) = data.downcast_ref::<HistoryData>() else { return };
        self.take(data.clone());
    }

    /// Its action: `reload` (the module's command).
    fn command(&mut self, id: &str) -> bool {
        if id == "reload" {
            self.reload();
            return true;
        }
        false
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its controls first: the scrollbar's thumb is held or jumped to.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        match self.hit(p)? {
            Hit::Row(i) => {
                self.selected = Some(i);
                self.compare(i)
            }
            Hit::Revert(i) => self.revert(i),
        }
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        let content = self.revisions.len() as f32 * self.row_h;
        self.scroll = (self.scroll + dy).clamp(0.0, (content - self.list.size.height).max(0.0));
        self.scroll != before
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn poll(&mut self) -> bool {
        let opened = self.opening.poll();
        let ready = opened.is_some();
        if ready {
            self.pending = opened;
        }
        let read = self.take_read();
        ready || read || self.opening.is_busy()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_page(ctx);
        // What its parts want of the frames, as drawn.
        self.with_controls(|c, parts| c.settle(parts));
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

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}

impl HistoryView {
    /// The page: the title, the explanation, the versions and their scrollbar.
    fn paint_page(&mut self, ctx: ViewerPaint<'_>) {
        self.opening.set_waker(&ctx.waker);
        if let (None, Some(wake), Some(versions)) = (&self.woken, &ctx.waker, &self.versions) {
            self.woken = Some(versions.add_waker(Arc::clone(wake)));
        }
        // Drawn: it shows — the fixed tab follows the active file (only while it does).
        self.follow_active();
        self.take_read();
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let width = px(860.0).min(b.size.width - px(48.0));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = b.min_y() + px(28.0);

        // The title, the file.
        let title_font = ds.ui_font(4.0).with_weight(Font::SEMIBOLD);
        let title = ctx.text.shape_line(&t("history.title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        if let Some(data) = &self.data {
            let bx = x0 + title.width + px(12.0);
            ds::badge(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                ds::BadgeSpec {
                    label: &data.path,
                    x: bx,
                    mid: y + px(14.0),
                    align_right: false,
                    tone: Tone::Accent,
                },
            );
        }
        y += px(48.0);
        let small = ds.ui_font(-1.0);
        let summary = ctx.text.shape_line(&t("history.explain"), &small);
        draw_text(layer, (&summary, (x0, ds::optical_baseline(y, px(20.0), &small)), p.text_muted));
        y += px(34.0);

        self.list = Rect::new((x0, y), (width, (b.max_y() - y - px(16.0)).max(0.0)));
        if self.revisions.is_empty() {
            let (title, detail) = match self.shown {
                Some(Shown::NoFile) => (t("history.no_file"), Some(t("history.no_file_detail"))),
                Some(Shown::Outside) => (t("history.outside_project"), None),
                // Still being read: nothing said yet.
                None if self.reading() || self.data.is_none() => return,
                None => (t("history.empty"), Some(t("history.empty_detail"))),
            };
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.list,
                (&title, detail.as_deref()),
            );
            return;
        }
        let font = ds.ui_font(-0.5);
        self.row_h = px(40.0);
        let rows = ctx.scene.push_layer(Some(self.list));
        let now = now_seconds();
        let first = (self.scroll / self.row_h).floor() as usize;
        let visible = (self.list.size.height / self.row_h).ceil() as usize + 2;
        for i in first..(first + visible).min(self.revisions.len()) {
            let revision = &self.revisions[i];
            let top = (self.list.min_y() + i as f32 * self.row_h - self.scroll).round();
            let row = Rect::new((x0, top), (width, self.row_h - px(4.0)));
            let hovered = matches!(self.hover, Some(Hit::Row(h) | Hit::Revert(h)) if h == i);
            let selected = self.selected == Some(i);
            // Every row a faint card, brighter under the mouse.
            let rest = if hovered { ROW_HOVER } else { ROW_REST };
            ds::RowHighlight::new(selected, true)
                .selected_alpha(ROW_CHOSEN)
                .hover(ds::HoverFill::Faint(rest))
                .paint(rows, &ds, row);
            // Only the visible part: a row under the header must not take its clicks.
            if let Some(hit) = row.intersect(&self.list) {
                self.hits.push((hit, Hit::Row(i)));
            }
            let mid = row.min_y() + row.size.height / 2.0;
            let base = ds::optical_baseline(row.min_y(), row.size.height, &font);
            // Age (prominent), then the date and why it was kept.
            let age = i18n::ago(now - (revision.at / 1000) as i64);
            let shaped = ctx.text.shape_line(&age, &font);
            let mut x = row.min_x() + px(14.0);
            draw_text(rows, (&shaped, (x, base), p.text));
            x += px(150.0).max(shaped.width + px(12.0));
            let date = ctx.text.shape_line(&when(revision.at), &small);
            let small_base = ds::optical_baseline(row.min_y(), row.size.height, &small);
            draw_text(rows, (&date, (x, small_base), p.text_muted));
            x += date.width + px(14.0);
            let kind = match revision.kind {
                RevisionKind::Saved => t("history.saved"),
                RevisionKind::BeforeSave => t("history.before_save"),
            };
            let chip = ds::badge(
                &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds },
                ds::BadgeSpec { label: &kind, x, mid, align_right: false, tone: Tone::Neutral },
            );
            x = chip.max_x() + px(8.0);
            if self.current == Some(revision.hash) {
                ds::badge(
                    &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds },
                    ds::BadgeSpec {
                        label: &t("history.current"),
                        x,
                        mid,
                        align_right: false,
                        tone: Tone::Accent,
                    },
                );
            }
            // Size, and "Revert" on the right (on hover / selection).
            let mut right = row.max_x() - px(10.0);
            if hovered || selected {
                let label = t("history.revert");
                let shaped = ctx.text.shape_line(&label, &small);
                let w = shaped.width + px(22.0);
                let h = px(button_size::MEDIUM);
                let r = Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w.round(), h));
                let spec = ButtonSpec::new(ButtonKind::Soft)
                    .label(&label)
                    .tone(Tone::Accent)
                    .hovered(self.hover == Some(Hit::Revert(i)));
                ds::button(
                    &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds },
                    r,
                    spec,
                );
                if let Some(hit) = r.intersect(&self.list) {
                    self.hits.push((hit, Hit::Revert(i)));
                }
                right = r.min_x() - px(12.0);
            }
            let shaped = ctx.text.shape_line(&size(revision.size), &small);
            draw_text(rows, (&shaped, ((right - shaped.width).round(), small_base), p.text_muted));
        }
        // The scrollbar just right of the rows (in the margin around them).
        let l = self.list;
        let lane = Rect::new((l.min_x(), l.min_y()), (l.size.width + px(14.0), l.size.height));
        let content = self.revisions.len() as f32 * self.row_h;
        self.bar.set_auto_hiding(true);
        self.bar.paint(ctx.scene, (p, ctx.scale), (lane, content, self.scroll));
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
