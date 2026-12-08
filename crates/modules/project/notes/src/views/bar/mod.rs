//! A note's page's bar, above its text: the note's color and title, its labels (each a
//! menu away), its pages (a dropdown: another page, a new one, the selection moved to a new
//! one), then the formats (bold, a list, a table… — each toggling, lit where the cursor is
//! in it), a reference to another note or page, a link, an attachment (files picked or
//! copied). The tab carries the note's title and color.
//!
//! The bar follows the editor's text and selection (the formats apply to them) and the
//! note (its title, color, pages) from the project's notes, read once per change.

mod paint;
mod tools;

use std::collections::HashMap;
use std::sync::Arc;

use kernel::{Point, Rect, Subscription};
use markdown_edit::Format;
use notes_domain::links::{Part, part_of};
use notes_domain::{Note, NoteId};
use reactive::Seen;
use ui_components::button_row::{ButtonRow, Item};
use ui_components::editor_toolbar::{EditorState, EditorToolbar, ToolbarAction, ToolbarPaint};
use ui_components::{Palette, Tip, ViewerCursor};

use crate::application::Live;

/// The bar's height (logical pixels).
const HEIGHT: f32 = 36.0;

/// What a button of the row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    Format(Format),
    /// A link to another note or page.
    Reference,
    /// Files attached.
    Attach,
}

/// Note `note`'s page `page` from its path inside the notes' folder
/// (`<uuid>/pages/<name>.md`).
pub(crate) fn page_of(inside: &str) -> Option<(NoteId, String)> {
    match part_of(inside)? {
        (id, Part::Page(page)) if notes_domain::names::is_page(&page) => Some((id, page)),
        _ => None,
    }
}

/// The note's page at `path`, known by its shape (`<project dir>/notes/<uuid>/pages/<name>.md`),
/// never by the project's root as it was written: a root opened with another case or through
/// a link names the same files as the tab's real path does.
pub(crate) fn page_at(path: &std::path::Path) -> Option<(NoteId, String)> {
    let mut parts = path.components().rev().map(|c| c.as_os_str().to_str());
    let (name, pages, id, folder, data) =
        (parts.next()??, parts.next()??, parts.next()??, parts.next()??, parts.next()??);
    let shaped = pages == notes_domain::PAGES
        && folder == notes_domain::FOLDER
        && data == kernel::brand::PROJECT_DIR;
    shaped.then(|| page_of(&format!("{id}/{pages}/{name}"))).flatten()
}

/// What the disk is doing for the bar: once done, what follows.
#[derive(Debug, Clone)]
pub(crate) enum Then {
    /// Links to the attachments put at the cursor.
    LinkAttachments,
    /// A link to the new page put in place of `range` while it still holds `moved` (the
    /// selection moved there; changed since, or nothing moved: at the cursor, nothing
    /// replaced), then the page opened.
    LinkPage { range: std::ops::Range<usize>, moved: String, open: bool },
}

/// The bar (see the module's doc).
pub struct NoteBar {
    pub(crate) live: Arc<Live>,
    _woken: Subscription,
    pub(crate) note: NoteId,
    pub(crate) page: String,
    /// The note as last read (`None`: gone, or not read yet).
    pub(crate) shown: Option<Note>,
    seen: (Seen, Seen),
    /// The editor's text and selection, as last handed.
    pub(crate) editor: Option<EditorState>,
    /// The formats lit at the cursor (worked out when the editor's state changes).
    pub(crate) lit: Vec<Format>,
    pub(crate) tools: Vec<Item<Tool>>,
    pub(crate) row: ButtonRow<Tool>,
    /// Where the color, the title, the labels, the pages were drawn.
    pub(crate) rects: Rects,
    pub(crate) hovered: Option<Point>,
    pub(crate) action: Option<ToolbarAction>,
    /// The disk's work asked, by request: what follows it.
    pub(crate) waiting: HashMap<u64, Then>,
    done_taken: usize,
    /// The theme last painted with (its swatches).
    pub(crate) palette: Option<Palette>,
}

/// Where the bar's parts were drawn last.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Rects {
    pub note: Option<Rect>,
    pub labels: Option<Rect>,
    pub pages: Option<Rect>,
}

impl std::fmt::Debug for NoteBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoteBar")
            .field("note", &self.note)
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

impl NoteBar {
    /// Page `page` of note `note`'s bar, on the project's notes; `wake` wakes the app when
    /// they change.
    pub fn new(
        live: Arc<Live>,
        (note, page): (NoteId, String),
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let woken = live.notes.add_waker(wake);
        let mut bar = Self {
            live,
            _woken: woken,
            note,
            page,
            shown: None,
            seen: Default::default(),
            editor: None,
            lit: Vec::new(),
            tools: tools::items(),
            row: ButtonRow::default(),
            rects: Rects::default(),
            hovered: None,
            action: None,
            waiting: HashMap::new(),
            done_taken: 0,
            palette: None,
        };
        // What's done already isn't this bar's.
        bar.done_taken = bar.live.notes.read(|s| s.model().done.get().len());
        bar.follow();
        bar
    }

    /// The note read again when the notes changed: `true` if it was.
    fn follow(&mut self) -> bool {
        self.live.notes.drain();
        self.take_done();
        let id = self.note;
        let (changed, note) = self.live.notes.read(|s| {
            let model = s.model();
            let changed = self.seen.0.changed(model.notes.stamp())
                | self.seen.1.changed(model.notebook.stamp());
            (changed, changed.then(|| model.note(id).cloned()).flatten())
        });
        if changed {
            self.shown = note;
        }
        changed
    }

    /// The note's title (or its placeholder).
    pub(crate) fn title_text(&self) -> String {
        let untitled = i18n::t("notes.untitled");
        self.shown.as_ref().map_or(untitled.clone(), |n| n.title_or(&untitled).to_owned())
    }

    /// The page's name without `.md`.
    fn page_stem(&self) -> &str {
        self.page.strip_suffix(".md").unwrap_or(&self.page)
    }
}

impl EditorToolbar for NoteBar {
    fn height(&self) -> f32 {
        HEIGHT
    }

    fn paint(&mut self, ctx: ToolbarPaint<'_>) {
        self.palette = Some(ctx.palette.clone());
        self.paint_bar(ctx);
    }

    fn pointer_down(&mut self, p: Point) -> Option<ToolbarAction> {
        if let Some(tool) = self.row.at(p) {
            let anchor = self.row.rect_of(tool).unwrap_or_default();
            return self.press(tool, anchor);
        }
        let Rects { note, labels, pages } = self.rects;
        if let Some(anchor) = note.filter(|r| r.contains(p)) {
            return Some(ToolbarAction::Menu { anchor, entries: self.note_menu() });
        }
        if let Some(anchor) = labels.filter(|r| r.contains(p)) {
            return Some(ToolbarAction::Menu { anchor, entries: self.labels_menu() });
        }
        if let Some(anchor) = pages.filter(|r| r.contains(p)) {
            let (rows, chosen) = self.pages_list();
            return Some(ToolbarAction::List { anchor, rows, chosen });
        }
        None
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        let row = self.row.hover(p);
        let was = self.hovered.and_then(|p| self.part_at(p));
        self.hovered = p;
        row || was != p.and_then(|p| self.part_at(p))
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        (self.row.at(p).is_some() || self.part_at(p).is_some()).then_some(ViewerCursor::Pointer)
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        if let Some(tip) = self.row.tooltip_at(p, &self.tools) {
            return Some(tip);
        }
        let Rects { note, labels, pages } = self.rects;
        let tip = |r: Option<Rect>, key: &str| {
            r.filter(|r| r.contains(p)).map(|r| Tip::new(r, i18n::t(key)))
        };
        tip(note, "notes.tip_note")
            .or_else(|| tip(labels, "notes.tip_labels"))
            .or_else(|| tip(pages, "notes.tip_pages"))
    }

    fn poll(&mut self) -> bool {
        self.follow()
    }

    fn title(&self) -> Option<String> {
        let title = self.title_text();
        let main = self.shown.as_ref().is_some_and(|n| n.main() == self.page);
        Some(if main { title } else { format!("{title} › {}", self.page_stem()) })
    }

    fn icon(&self) -> Option<&'static str> {
        Some("note")
    }

    fn crumbs(&self) -> Vec<String> {
        vec![i18n::t("notes.window"), self.title_text()]
    }

    /// Renamed or moved: still a page of a note (its new name followed), else let go.
    fn moved(&mut self, path: &std::path::Path) -> bool {
        let inside = self.live.notes.read(|s| s.model().store().inside(path));
        match inside.as_deref().and_then(page_of) {
            Some((note, page)) if note == self.note => {
                self.page = page;
                true
            }
            _ => false,
        }
    }

    fn command(&mut self, id: &str) -> bool {
        self.run(id)
    }

    fn take_action(&mut self) -> Option<ToolbarAction> {
        self.action.take()
    }

    /// Files or an image pasted into the page: attached, their links at the cursor (as the
    /// bar's "Attach What's Copied").
    fn accepts_files(&self, paths: &[std::path::PathBuf]) -> bool {
        !self.dropped_links(paths).is_empty()
    }

    fn drop_files(&mut self, dropped: (Vec<std::path::PathBuf>, usize)) -> Option<ToolbarAction> {
        self.dropped(dropped)
    }

    fn paste_files(&mut self) -> Option<ToolbarAction> {
        self.attach_clipboard(true);
        self.action.take()
    }

    fn follows_editor(&self) -> bool {
        true
    }

    /// The editor's text and selection: the formats lit where the cursor is.
    fn sync_editor(&mut self, state: &EditorState) {
        let selection = state.selection.clone().unwrap_or(state.cursor..state.cursor);
        self.lit =
            Format::ALL.into_iter().filter(|f| f.active(&state.text, selection.clone())).collect();
        self.editor = Some(state.clone());
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/bar.rs"]
pub(crate) mod tests;
