//! The Notes window (a side panel): the project's notes in their folders — the pinned ones
//! first, the labels last —, a search above them (words, `#label`, `color:red`,
//! `is:pinned`; the pages' text searched too, after a quiet), a note clicked opened (its
//! main page, beside its preview), dragged into a folder or between rows, renamed in its row,
//! colored, labeled, pinned, deleted (to the system's trash) from its menu.
//!
//! The panel holds the project's notes ([`Live`]) only while it's made: hidden long
//! enough, it's let go (`parked`), and the notes with it if no page of a note is open.

mod act;
mod menus;
pub(crate) mod rows;

use std::sync::Arc;

use i18n::t;
use kernel::{Point, Rect, Subscription};
use notes_domain::filter::{Filter, parse};
use notes_domain::outline::Line;
use notes_domain::{FolderId, Node};
use reactive::Seen;
use ui_components::list_view::{EditKey, ListLook, SPRING_OPEN};
use ui_components::tools::panel::KeyReach;
use ui_components::tree_view::{Filter as FieldText, Letters, Preset, TreePreset, TreeView};
use ui_components::{
    PanelButton, PanelContext, ToolPanel, ToolPanelAction, ViewerKey, ViewerPaint, ds,
};
use workbench_model::{Opening, ProjectView};

use crate::application::{Done, Live, NotesMessage};
use rows::{Items, Look, Prepared, Source};

/// How the window's tree is made: its search field (the owner filters: labels, colors, the
/// pages' text), rows of their own heights, rows dragged between others or into a folder
/// (opening under a drag).
pub(crate) struct NotesLook;

impl TreePreset<Line> for NotesLook {
    fn made() -> TreeView<Line> {
        let filter = FieldText {
            placeholder: t("notes.search"),
            nothing: t("notes.nothing_found"),
            letters: Letters::Jump,
            by_owner: true,
        };
        let look = ListLook {
            spring_open: Some(SPRING_OPEN),
            reorder: true,
            own_heights: true,
            ..ListLook::default()
        };
        TreeView::new(look).with_filter(filter)
    }
}

pub(crate) type NotesTree = Preset<Line, NotesLook>;

/// The panel (see the module's doc).
#[derive(Default)]
pub struct NotesPanel {
    pub(crate) project: Option<kernel::ProjectId>,
    /// The project's notes, while the panel is made.
    pub(crate) live: Option<Arc<Live>>,
    woken: Option<Subscription>,
    pub(crate) waker: kernel::WakeSlot,
    /// The model's parts last read.
    seen: (Seen, Seen, Seen),
    /// The filter the rows were prepared for (its text, lowercase).
    filtered_by: Option<String>,
    pub(crate) items: Items,
    pub(crate) tree: NotesTree,
    /// What the disk did, taken so far.
    done_taken: usize,
    /// The requests this panel made (what the disk does for one comes back with it).
    pub(crate) requests: std::collections::HashSet<u64>,
    /// Where something new goes: the folder last clicked (or a note's).
    pub(crate) current: Option<FolderId>,
    /// The row a menu was opened on.
    pub(crate) menu_target: Option<Line>,
    /// The attachment's name that row showed then (its command acts on that file only).
    pub(crate) menu_attachment: Option<String>,
    /// A row to rename once it shows (a label just made).
    pub(crate) rename_when_shown: Option<Line>,
    /// The notes whose attachments' folder was listed: folded at first, then as the user
    /// leaves it.
    attachments_seen: std::collections::HashSet<notes_domain::NoteId>,
    /// A row made here, shown (its folders opened, it chosen) once it's listed.
    pub(crate) reveal_when_shown: Option<Line>,
    /// What's asked of the app.
    pub(crate) action: Option<ToolPanelAction>,
    pressed_clicks: u32,
    /// The theme is dark (its menus' swatches in the right shade), as last painted.
    pub(crate) palette: Option<ui_components::Palette>,
}

impl std::fmt::Debug for NotesPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotesPanel").field("rows", &self.items.rows.len()).finish_non_exhaustive()
    }
}

impl NotesPanel {
    /// The panel on `live` (a project's notes; tests give their own).
    pub(crate) fn on(&mut self, live: Arc<Live>) {
        self.woken = Some(live.notes.add_waker(self.waker.waker()));
        // What was told before (to another view) isn't this panel's to say again.
        self.done_taken = live.notes.read(|s| s.model().done.get().len());
        self.live = Some(live);
        self.seen = Default::default();
        self.filtered_by = None;
    }

    /// A message to the notes.
    pub(crate) fn send(&mut self, message: NotesMessage) {
        if let Some(live) = &self.live {
            live.notes.send(message);
            live.notes.drain();
        }
    }

    /// A new request's number, unique among the views of the notes (never 0: 0 asks for
    /// nothing back).
    pub(crate) fn request(&mut self) -> u64 {
        let request = (kernel::id::new_uuid() as u64) | 1;
        self.requests.insert(request);
        request
    }

    /// The rows prepared again when the notes or the filter changed: `true` if they were.
    fn follow(&mut self) -> bool {
        let Some(live) = self.live.clone() else { return false };
        live.notes.drain();
        self.take_done(&live);
        let wanted = self.tree.filter().to_owned();
        let text_changed = self.filtered_by.as_deref() != Some(wanted.as_str());
        let query = parse(&wanted);
        if text_changed {
            self.send(NotesMessage::Search(query.words.clone()));
        }
        let changed = live.notes.read(|store| {
            let model = store.model();
            let stamps = (model.notebook.stamp(), model.notes.stamp(), model.search.stamp());
            self.seen.0.changed(stamps.0)
                | self.seen.1.changed(stamps.1)
                | self.seen.2.changed(stamps.2)
        });
        if !changed && !text_changed {
            return false;
        }
        self.filtered_by = Some(wanted);
        let untitled = t("notes.untitled");
        live.notes.read(|store| {
            let model = store.model();
            let notebook = model.notebook.get();
            let mut filter = Filter::of(&query, (&[], &[], false), notebook);
            let search = model.search.get();
            if search.words == query.words {
                filter.found_in_text = search.hits.iter().map(|h| h.id).collect();
            }
            let from = Prepared {
                notebook,
                notes: model.notes.get(),
                filter: &filter,
                untitled: &untitled,
            };
            self.items.prepare(&from);
        });
        // A note's attachments folded the first time they're listed.
        let new: Vec<Line> = self
            .items
            .rows
            .iter()
            .filter_map(|r| match r.line {
                Line::Attachments(id) if self.attachments_seen.insert(id) => Some(r.line),
                _ => None,
            })
            .collect();
        for line in new {
            self.tree.set_folded(line, true);
        }
        if let Some(line) = self.rename_when_shown.take_if(|l| self.items.get(l).is_some()) {
            let name = self.items.get(&line).map(|i| i.label.clone()).unwrap_or_default();
            self.tree.list_mut().begin_edit(line, &name);
        }
        if let Some(line) = self.reveal_when_shown.take_if(|l| self.items.get(l).is_some()) {
            self.tree.reveal(line, &rows::Source::bare(&self.items));
        }
        true
    }

    /// What the disk did for this panel's requests: a note made opened, a failure said.
    fn take_done(&mut self, live: &Live) {
        let done: Vec<Done> = live.notes.read(|store| {
            let all = store.model().done.get();
            let new = all.get(self.done_taken..).unwrap_or_default().to_vec();
            self.done_taken = all.len();
            new
        });
        for d in done {
            match d {
                Done::Created { request, id, page } if self.requests.remove(&request) => {
                    self.reveal_when_shown = Some(Line::Node(Node::Note(id)));
                    self.action = Some(act::open(page, Opening::Kept));
                }
                Done::Failed { request, why } if request == 0 || self.requests.remove(&request) => {
                    tracing::warn!(error = %why, "a note's change failed");
                    self.action = Some(act::tell(workbench_model::Notification::error(why)));
                }
                _ => {}
            }
        }
    }

    /// The notes are read (an empty notebook then says so).
    fn loaded(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.notes.read(|s| *s.model().loaded.get()))
    }
}

impl ToolPanel for NotesPanel {
    fn update(&mut self, _ctx: &PanelContext<'_>) {}

    /// Its project: the notes made at its first show (nothing read before).
    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(view) = data.downcast_ref::<ProjectView>() else { return };
        if view.project == self.project {
            return;
        }
        self.project = view.project;
        self.live = None;
        self.woken = None;
        self.items = Items::default();
        self.tree = NotesTree::default();
        if let Some(live) = view.project.and_then(crate::live) {
            self.on(live);
        }
    }

    fn poll(&mut self) -> bool {
        let changed = self.follow();
        self.glance_rested();
        changed
    }

    /// New Note, New Folder, New Label; the filter's menu.
    fn header(&self) -> Option<Vec<PanelButton>> {
        let button = |id, icon, key: &str, group| PanelButton { id, icon, tooltip: t(key), group };
        Some(vec![
            button("new-note", "plus", "notes.new_note", 0),
            button("new-folder", "folder-plus", "notes.new_folder", 0),
            button("new-label", "tag", "notes.new_label", 0),
            button("filter", "filter", "notes.filter", 1),
        ])
    }

    fn header_action(&mut self, id: &str) -> Option<ToolPanelAction> {
        match id {
            "new-note" => self.begin_new(false),
            "new-folder" => self.begin_new(true),
            "new-label" => self.new_label(),
            "filter" => return Some(ToolPanelAction::Menu(self.filter_menu())),
            _ => {}
        }
        None
    }

    fn give_up_drag(&mut self) {
        self.tree.list_mut().cancel_drag();
    }

    fn dragged_files(&self) -> Vec<std::path::PathBuf> {
        let Some(line) = self.tree.list().dragged().copied() else { return Vec::new() };
        let file = match line {
            Line::Attachment(..) => self.attachment(&line).map(|(_, path)| path),
            // The folder: every file in it.
            Line::Attachments(id) => {
                return self.live.as_ref().map_or_else(Vec::new, |l| {
                    l.notes.read(|s| {
                        let model = s.model();
                        let names = model.note(id).map(|n| n.attachments.as_slice());
                        let names = names.unwrap_or_default();
                        names.iter().map(|a| model.store().attachment_file(id, &a.name)).collect()
                    })
                });
            }
            line => match act::node_of(&line) {
                Some(Node::Note(id)) => self.live.as_ref().and_then(|l| {
                    l.notes.read(|s| {
                        let model = s.model();
                        model.note(id).map(|n| model.store().page_file(id, n.main()))
                    })
                }),
                _ => None,
            },
        };
        file.into_iter().collect()
    }

    fn take_action(&mut self) -> Option<ToolPanelAction> {
        self.action.take()
    }

    fn menu_at(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.row_menu(p)
    }

    fn menu_command(&mut self, id: &str) -> bool {
        self.command_of_menu(id)
    }

    fn wants_text(&self) -> bool {
        self.tree.list().is_editing() || self.tree.typing()
    }

    fn text_input(&mut self, text: &str) -> bool {
        let used = self.tree.list_mut().edit_text(text) || self.tree.text_input(text);
        self.follow();
        used
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    /// A name being typed takes the keys (↵ names it); then the search (Tab to it and back,
    /// Esc empties it); otherwise the rows.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = match self.tree.list_mut().edit_key(key) {
            EditKey::Ignored if !self.tree.list().is_editing() => {
                self.tree.field_key(key, reach) || self.row_key(key)
            }
            EditKey::Ignored => false,
            EditKey::Taken => true,
            EditKey::Done(event) => {
                if let Some(action) = self.act((event, Opening::Kept)) {
                    self.action = Some(action);
                }
                true
            }
        };
        self.follow();
        used
    }

    /// The keyboard went elsewhere: a name being typed kept as ↵ would.
    fn focus_lost(&mut self) {
        self.tree.list_mut().focus_lost();
        self.apply_left_edit();
    }

    fn takes_keys(&self) -> bool {
        true
    }

    fn text_on_rows(&mut self, text: &str) -> bool {
        let source = Source::bare(&self.items);
        !self.tree.list().is_editing() && self.tree.text_on_rows(text, &source)
    }

    fn keeps_keyboard(&mut self) -> bool {
        self.tree.list_mut().keeps_keyboard()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.tree.follow_focus(ctx.focused);
        self.waker.set(ctx.waker.as_ref());
        // Let go while hidden: made again now it shows.
        if self.live.is_none()
            && let Some(live) = self.project.and_then(crate::live)
        {
            self.on(live);
        }
        self.palette = Some(ctx.palette.clone());
        self.follow();
        let ds = ds::Ctx::new(ctx.palette, ctx.scale);
        let file = ctx.icons.id_or_file("file");
        let look = Look {
            note: ctx.icons.id("note").unwrap_or(file),
            label: ctx.icons.id("tag").unwrap_or(file),
            pin: ctx.icons.id("pin"),
            attachments: ctx.icons.id("paperclip").unwrap_or(file),
            file,
            palette: ctx.palette,
        };
        let empty = self.items.rows.is_empty() && self.tree.filter().is_empty();
        let mut pen = ds::ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        let source = Source { items: &self.items, look: Some(look) };
        self.tree.paint(&mut pen, (ctx.bounds, &source));
        if empty && self.loaded() {
            paint_empty(&mut pen, ctx.bounds);
        }
    }

    fn scroll(&mut self, dy: f32) -> bool {
        self.tree.list_mut().scroll(dy)
    }

    fn click(&mut self, p: Point) -> Option<ToolPanelAction> {
        let source = Source::bare(&self.items);
        let event = self.tree.click(p, &source);
        self.apply_left_edit();
        self.act((event?, Opening::Provisional))
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ToolPanelAction> {
        self.pressed_clicks = clicks;
        let source = Source::bare(&self.items);
        // A press elsewhere keeps the name being typed, as ↵ would.
        if !self.tree.press(p, &source) {
            self.tree.list_mut().leave_edit();
        }
        self.apply_left_edit();
        self.follow();
        None
    }

    /// A row dragged: a note or a folder (never a title, a label, a pinned row) into a
    /// folder, the top, or between rows (never into itself).
    fn drag(&mut self, p: Point) -> bool {
        let source = Source::bare(&self.items);
        let live = self.live.clone();
        let accepts = |from: &Line, into: &ui_components::list_view::DropInto<Line>| {
            live.as_ref().is_some_and(|l| act::accepts(&l.notes, (from, into)))
        };
        let moved = self.tree.drag(p, &source, &accepts);
        self.apply_left_edit();
        moved
    }

    fn release(&mut self) -> bool {
        let source = Source::bare(&self.items);
        let released = self.tree.release(&source);
        self.apply_left_edit();
        let opening = Opening::of_clicks(std::mem::take(&mut self.pressed_clicks));
        if let Some(action) = released.event.and_then(|e| self.act((e, opening))) {
            self.action = Some(action);
        }
        released.held
    }

    // Its tree asks for its own frames while it's drawn (a fold sliding, its scrollbar fading).

    fn hover(&mut self, p: Point) -> bool {
        self.tree.hover(p)
    }

    fn clickable(&self, p: Point) -> bool {
        self.tree.key_at(p, &Source::bare(&self.items)).is_some()
            || self.tree.cursor_at(p).is_some()
    }

    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.tree.cursor_at(p)
    }

    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    fn command(&mut self, id: &str) -> bool {
        let used = self.tree.field_command(id);
        self.follow();
        used
    }

    /// Hidden long enough: the notes let go (made again at the next show).
    fn parked(&mut self) {
        self.live = None;
        self.woken = None;
        self.items = Items::default();
        self.seen = Default::default();
        self.filtered_by = None;
    }
}

impl NotesPanel {
    /// The name being typed when it was left (a press elsewhere, a drag, the keyboard gone):
    /// applied as ↵ applies it.
    fn apply_left_edit(&mut self) {
        let Some(event) = self.tree.list_mut().take_left_edit() else { return };
        if let Some(action) = self.act((event, Opening::Kept)) {
            self.action = Some(action);
        }
    }

    /// A note or a folder named in its place, where something new goes.
    /// Its place: the folder a menu named, else beside the row chosen (in the folder it is,
    /// or into the folder chosen); the folder it goes into opened once it's made.
    pub(crate) fn begin_new(&mut self, folder: bool) {
        let under = self.current.take().or_else(|| self.chosen_folder());
        let under = under.map(|f| Line::Node(Node::Folder(f)));
        let hint = t(if folder { "notes.folder_name" } else { "notes.note_title" });
        let item = ui_components::list_view::NewItem {
            under,
            folder,
            icon: ui_components::list_view::RowIcon::None,
            hint,
        };
        self.tree.begin_new(item);
    }
}

impl NotesPanel {
    /// The folder of the row chosen: itself, or the one a note is in.
    fn chosen_folder(&self) -> Option<FolderId> {
        match self.tree.list().chosen()? {
            Line::Node(Node::Folder(f)) => Some(*f),
            Line::Node(node) => {
                let live = self.live.as_ref()?;
                live.notes.read(|s| s.model().notebook.get().parent(*node))
            }
            _ => None,
        }
    }
}

/// No note yet: what the window is for, and how to start.
fn paint_empty(pen: &mut ds::ScenePen<'_, '_>, bounds: Rect) {
    let ctx = pen.ds;
    let ds::ScenePen { scene, text, icons, .. } = pen.lend();
    let layer = scene.push_layer(Some(bounds));
    let title = t("notes.none");
    let detail = t("notes.none_detail");
    ds::empty_state(&mut ds::Pen { layer, text, icons, ds: ctx }, bounds, (&title, Some(&detail)));
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/mod.rs"]
pub(crate) mod tests;
