//! The recordings' tab: every recording kept (the app's data folder, `profiles/`), the
//! newest first, as the shared table shows rows; a filter over them (its date or its
//! name); a click opens one; a right-click offers Open, Copy Summary (its findings and
//! figures as Markdown, read on a worker), Show in Folder and Delete (asked first, moved to
//! the trash). The folder is read on a worker (`profiler-read`), again after a recording or
//! a deletion; nothing is kept but the rows shown.

use std::path::PathBuf;

pub use profiling::files::{Listed, MOST};
pub use profiling_collect::recordings::when_made;
use reactive::{Seen, Store};

use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, Controls, Press, Thumb};
use ui_components::ds::{self, Ctx};
use ui_components::search_field::SearchField;
use ui_components::{
    AppRequest, EdgeScrollbar, KeyReach, ViewMenuEntry, Viewer, ViewerAction, ViewerCursor,
    ViewerKey, ViewerPaint, WithHost,
};

use crate::application::recordings::{Recordings, RecordingsMessage};
use crate::views::view::page::{Cell, Col, Page};

/// The extension the tab is opened by.
pub const EXTENSION: &str = "view-profiler-recordings";
/// The filter's place among its parts (see [`RecordingsView::with_controls`]).
const FILTER: usize = 1;

/// The edit command choosing a whole field (it changes nothing listed).
const SELECT_ALL: &str = "select_all";

/// The filter field's height (logical pixels).
const FIELD_H: f32 = 34.0;

/// The tab's view.
pub struct RecordingsView {
    /// The recordings as listed, and a summary read for the clipboard (its model).
    store: Store<Recordings>,
    /// The summary copied last (a new one: copied once).
    seen_copied: Seen,
    /// The recordings' count last seen written (a new one: listed again).
    seen: u64,
    /// The filter (the app's search field: ×, ⌘A; its focus the parts').
    filter: SearchField,
    /// The rows as drawn (their place in the filtered list), the one under the mouse, the
    /// one a menu was opened on.
    drawn: Vec<(Rect, usize)>,
    lit: Option<usize>,
    /// The recording its open menu is for (by its file: the rows may change under it).
    menu_on: Option<PathBuf>,
    scroll: f32,
    content_h: f32,
    view_h: f32,
    bar: EdgeScrollbar,
    /// Its parts' state of use (see [`RecordingsView::with_controls`]).
    controls: Controls,
    action: Option<ViewerAction>,
}

impl std::fmt::Debug for RecordingsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingsView").finish_non_exhaustive()
    }
}

impl RecordingsView {
    pub fn new(files: std::sync::Arc<dyn profiling::files::RecordingFiles>) -> Self {
        Self {
            store: Store::new(Recordings::new(crate::recording::folder(), files)),
            seen_copied: Seen::new(),
            seen: crate::recording::written(),
            filter: SearchField::new(),
            drawn: Vec::new(),
            lit: None,
            menu_on: None,
            scroll: 0.0,
            content_h: 0.0,
            view_h: 0.0,
            bar: EdgeScrollbar::default(),
            controls: Controls::default(),
            action: None,
        }
    }

    /// Its parts (the page's scrollbar with its offset, the filter at [`FILTER`]), the
    /// topmost first,
    /// with their state of use: the one with the focus has the keys.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut page = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut filter = FilterField { field: &mut self.filter };
        let mut parts: [&mut dyn Control; 2] = [&mut page, &mut filter];
        f(&mut self.controls, &mut parts)
    }

    /// A part has the keys (the filter: the only one that takes them).
    fn typing(&self) -> bool {
        self.controls.focused().is_some()
    }

    /// The folder listed again (on a worker: the model's work).
    fn read(&mut self) {
        self.store.send(RecordingsMessage::List);
    }

    /// What came for the model applied: the rows listed, a summary to copy (once); a
    /// recording written or deleted meanwhile: listed again.
    fn take_read(&mut self) -> bool {
        let written = crate::recording::written();
        if written != self.seen {
            self.seen = written;
            self.read();
        }
        let changed = self.store.drain().changed;
        let copied = &self.store.model().copied;
        if self.seen_copied.changed(copied.stamp())
            && let Some(text) = copied.get().clone()
        {
            self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
        }
        changed
    }

    /// The rows the filter leaves (by date or name, any case).
    fn shown(&self) -> Vec<&Listed> {
        let query = self.filter.text().trim().to_lowercase();
        self.store
            .model()
            .rows
            .get()
            .iter()
            .flatten()
            .filter(|r| {
                query.is_empty()
                    || r.when.contains(&query)
                    || r.name.to_lowercase().contains(&query)
            })
            .collect()
    }

    fn row_at(&self, p: Point) -> Option<usize> {
        self.drawn.iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i)
    }

    fn path_of(&self, row: usize) -> Option<PathBuf> {
        self.shown().get(row).map(|r| r.path.clone())
    }

    /// Recording `row`'s summary read on a worker (the model's work), then copied.
    fn copy_summary(&mut self, path: PathBuf) {
        self.store.send(RecordingsMessage::Copy(path));
    }

    /// Recording `row` deleted (moved to the trash), asked first.
    fn delete(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let question = workbench_model::Question {
            title: t("profiler.delete_title"),
            message: t("profiler.delete_message"),
            icon: "trash",
            yes: t("profiler.delete"),
            danger: true,
            list: vec![name],
        };
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            host.confirm(
                question,
                Box::new(move |host| {
                    host.spawn(Box::new(move || {
                        let moved = fs_local::move_to_trash(std::slice::from_ref(&path));
                        if let Err(e) = &moved {
                            tracing::warn!(error = %e, "a profile recording couldn't be deleted");
                        }
                        crate::recording::touched();
                        Box::new(|_host: &mut dyn workbench_model::WorkbenchHost| {})
                    }));
                }),
            );
        })));
    }
}

impl Viewer for RecordingsView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "profiles");
    }

    fn poll(&mut self) -> bool {
        self.take_read()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // On its parts: the scrollbar's thumb taken (or the page jumped there, a drag
        // follows), the filter's caret put or the filter cleared (it has the keys then);
        // elsewhere none has them.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            // × emptied the filter: the list from its top.
            if self.filter.take_cleared() {
                self.scroll = 0.0;
            }
            return None;
        }
        let path = self.path_of(self.row_at(p)?)?;
        Some(ViewerAction::Open(workbench_model::FileOpening::of(path)))
    }

    fn hover(&mut self, p: Point) -> bool {
        let lit = self.row_at(p);
        let changed = lit != self.lit;
        self.lit = lit;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, (self.content_h - self.view_h).max(0.0));
        self.scroll != before
    }

    /// The recording its menu was opened on (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        self.menu_on.clone().map(crate::recording_target).into_iter().collect()
    }

    /// The profiler's: its own menu isn't offered again under its rows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::TOOL)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let row = self.row_at(p)?;
        self.menu_on = Some(self.path_of(row)?);
        Some(vec![
            ViewMenuEntry::item("open", t("profiler.open")).with_icon("file-text"),
            ViewMenuEntry::item("summary", t("profiler.copy_summary")).with_icon("copy"),
            ViewMenuEntry::item("reveal", t("profiler.reveal")).with_icon("folder"),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("delete", t("profiler.delete")).with_icon("trash"),
        ])
    }

    fn command(&mut self, id: &str) -> bool {
        // The filter with the keys: the app's editing commands are its (⌘A, ⌘X, ⌘Z, ⌘⇧Z).
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            if id != SELECT_ALL {
                self.scroll = 0.0;
            }
            return true;
        }
        if !matches!(id, "open" | "summary" | "reveal" | "delete") {
            return false;
        }
        let Some(path) = self.menu_on.take() else { return false };
        match id {
            "open" => {
                self.action = Some(ViewerAction::Open(workbench_model::FileOpening::of(path)));
            }
            "summary" => self.copy_summary(path),
            "reveal" => self.action = Some(ViewerAction::Request(AppRequest::Reveal(path))),
            _ => self.delete(path),
        }
        true
    }

    /// Its scrollbar's thumb dragged: the page follows.
    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, changed)| changed)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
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

/// The filter as a control: the app's search field (a press puts its caret, a drag selects,
/// × empties it; the editing keys, ⌘A / ⌘X / ⌘Z, the copy of what's selected), the text
/// typed going in on one line (the field's own way: its breaks as spaces); Esc empties it. Tab is kept
/// (it does nothing here, the focus stays).
struct FilterField<'a> {
    field: &'a mut SearchField,
}

impl Control for FilterField<'_> {
    fn area(&self) -> Option<Rect> {
        Control::area(&*self.field)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        Control::press(&mut *self.field, p, clicks)
    }

    fn drag(&mut self, p: Point) -> bool {
        Control::drag(&mut *self.field, p)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        Control::hover(&mut *self.field, p)
    }

    fn cursor(&self, p: Point) -> Option<ViewerCursor> {
        Control::cursor(&*self.field, p)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if key == ViewerKey::Escape {
            self.field.set_text("");
            return true;
        }
        Control::key(&mut *self.field, key, reach)
    }

    fn text(&mut self, typed: &str) -> bool {
        Control::text(&mut *self.field, typed)
    }

    fn selected_text(&self) -> Option<String> {
        Control::selected_text(&*self.field)
    }

    fn command(&mut self, id: &str) -> bool {
        Control::command(&mut *self.field, id)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/list.rs"]
mod tests;
