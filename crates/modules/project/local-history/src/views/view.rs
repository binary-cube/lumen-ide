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
use ui_components::ds::space;
use ui_components::ds::type_scale;

use history::{HistoryStore, Revision};

use crate::application::{ProjectVersions, Versions, VersionsMessage};
use history::WorkingFiles;
use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use rows::{Listed, REVERT, VersionList, VersionRows};

/// The page's sizes (logical pixels): its column at most this wide, its room on both sides
/// together, above its title.
const PAGE_W: f32 = 860.0;
const PAGE_MARGINS: f32 = 48.0;
const PAGE_TOP: f32 = 28.0;
/// The title's line, the file's badge in its middle, and the explanation's line with the room
/// it takes.
const TITLE_H: f32 = 48.0;
const BADGE_MID: f32 = 14.0;
const SUMMARY_H: f32 = 20.0;
const SUMMARY_ROOM: f32 = 34.0;

use text_layout::Font;
use ui_components::control::{Control, Controls, ListBar};
use ui_components::ds::{self, Ctx, ScenePen, Tone, radius};
use ui_components::list_view::ListEvent;
use ui_components::{Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint};
use ui_kit::draw_text;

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

#[derive(Debug, Default)]
pub struct HistoryView {
    data: Option<HistoryData>,
    revisions: Vec<Revision>,
    /// The hash of the file as it is on disk (the version matching it is marked).
    current: Option<u64>,
    /// Their texts, as the list shows them.
    listed: Listed,
    /// The versions' list (its rows chosen and scrolled, its scrollbar) and where it's drawn.
    list: VersionList,
    area: Rect,
    /// What's under the mouse, and where "Revert" was drawn.
    under: Under,
    pending: Option<ViewerAction>,
    /// A click's work being read (a comparison, a version brought back).
    opening: ui_components::deferred::Deferred,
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
    /// Its controls (the versions' scrollbar), the topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut bar = ListBar { list: &mut self.list };
        let mut parts: [&mut dyn Control; 1] = [&mut bar];
        f(&mut self.controls, &mut parts)
    }

    /// The versions taken (their texts made once, here).
    fn set_revisions(&mut self, revisions: Vec<Revision>, current: Option<u64>) {
        self.listed.take(&revisions, current);
        self.revisions = revisions;
        self.current = current;
    }

    /// What a version's row asked: opened (a click, ↵) compares it.
    fn listed_event(&mut self, event: Option<ListEvent<u64>>) -> Option<ViewerAction> {
        let Some(ListEvent::Opened(at)) = event else { return None };
        let i = self.listed.index_of(at)?;
        self.compare(i)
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
        self.set_revisions(listed.revisions, listed.current);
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
        self.set_revisions(Vec::new(), None);
        self.list = VersionList::default();
        self.under = Under::default();
    }

    /// No list: why (the fixed tab).
    fn clear(&mut self, shown: Shown) {
        self.unwatch();
        self.data = None;
        self.set_revisions(Vec::new(), None);
        self.list = VersionList::default();
        self.under = Under::default();
        self.shown = Some(shown);
    }

    /// Version `i` compared with the file.
    fn compare(&mut self, i: usize) -> Option<ViewerAction> {
        let data = self.data.clone()?;
        // Nobody shows comparisons: the file itself, rather than a click that does nothing.
        if !workbench_model::presence::compare() {
            return Some(ViewerAction::Open(workbench_model::FileOpening::of(data.file)));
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

    /// The version whose "Revert" is at `p`, as drawn last: a row that drew its size there
    /// (chosen or hovered since, not yet drawn again) is never taken for it.
    fn revert_at(&self, p: Point) -> Option<usize> {
        let (n, _, _) = self.list.decoration_at(p).filter(|(_, k, _)| *k == REVERT)?;
        let at = Some(self.listed.at(n)?);
        let (chosen, hovered) = self.under.drawn;
        (self.area.contains(p) && (chosen == at || hovered == at)).then_some(n)
    }

    /// The version whose row is at `p` (within the list's area), as drawn last.
    fn row_at(&self, p: Point) -> Option<usize> {
        if !self.area.contains(p) {
            return None;
        }
        self.list.drawn().iter().find(|(r, _)| r.contains(p)).map(|(_, n)| *n)
    }
}

/// What's under the mouse: where it was last, the version there and the one whose "Revert"
/// it's on; and the versions whose "Revert" was drawn last (chosen, hovered), as a click
/// finds it only where it was drawn.
#[derive(Debug, Default, Clone, Copy)]
struct Under {
    at: Option<Point>,
    hovered: Option<u64>,
    on_button: Option<u64>,
    drawn: (Option<u64>, Option<u64>),
    /// The button under the mouse changed at the last paint: a frame shows it lit.
    relit: bool,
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

impl Viewer for HistoryView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|follow: &FollowData| {
                self.follow = Some(follow.clone());
                self.followed = None;
                self.follow_active();
            })
            .on(|data: &HistoryData| self.take(data.clone()));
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
        if let Some(i) = self.revert_at(p) {
            return self.revert(i);
        }
        if !self.area.contains(p) {
            return None;
        }
        let source = VersionRows::of(&self.listed, self.list.chosen().copied(), &self.under);
        let event = self.list.click(p, &source);
        self.listed_event(event)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.list.scroll(dy)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hovered = self.row_at(p).and_then(|n| self.listed.at(n));
        let on_button = self.revert_at(p).and_then(|n| self.listed.at(n));
        let changed = (hovered, on_button) != (self.under.hovered, self.under.on_button);
        self.under = Under { at: Some(p), hovered, on_button, ..self.under };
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

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_page(ctx.lend());
        ui_components::Frames { moving: self.under.relit, ..Default::default() }
            .ask(ctx.scene, "local-history");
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
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let width = px(PAGE_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = b.min_y() + px(PAGE_TOP);

        // The title, the file.
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = ctx.text.shape_line(&t("history.title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        if let Some(data) = &self.data {
            let bx = x0 + title.width + px(space::MD);
            ds::Badge::new(&data.path).tone(Tone::Accent).paint(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                bx,
                y + px(BADGE_MID),
            );
        }
        y += px(TITLE_H);
        let small = ds.ui_font(type_scale::SECONDARY);
        let summary = ctx.text.shape_line(&t("history.explain"), &small);
        draw_text(
            layer,
            (&summary, (x0, ds::optical_baseline(y, px(SUMMARY_H), &small)), p.text_muted),
        );
        y += px(SUMMARY_ROOM);

        self.area = Rect::new((x0, y), (width, (b.max_y() - y - px(space::LG)).max(0.0)));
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
                self.area,
                (&title, detail.as_deref()),
            );
            return;
        }
        // The ages follow the clock (a minute at a time); the rows, the list's.
        self.listed.age();
        self.list.cursor_mut().follow_focus(ctx.focused);
        let source = VersionRows::of(&self.listed, self.list.chosen().copied(), &self.under);
        let drawn = source.with_button;
        let mut pen = ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.list.paint(&mut pen, (self.area, &source));
        self.under.drawn = drawn;
        // A button just drawn under a mouse that hasn't moved since: lit at the next frame.
        let on = self.under.at.and_then(|p| self.revert_at(p)).and_then(|n| self.listed.at(n));
        self.under.relit = on != self.under.on_button;
        self.under.on_button = on;
    }
}

mod capabilities;
mod rows;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
