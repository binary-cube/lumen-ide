//! What the Notes window's rows ask: a note opened (its main page; browsed on a click, kept
//! on two), a folder folded (where something new goes), a name typed applied (a note's
//! title, a folder's or a label's name; a new note or folder made), a row dropped moved, a
//! label clicked put in the search; the keys moving through the rows.

use std::path::PathBuf;

use notes_domain::filter::query_name;
use notes_domain::outline::Line;
use notes_domain::{Change, FolderId, Label, LabelId, Node, NoteId, Place};
use reactive::Shared;
use ui_components::list_view::{DropInto, ListEvent};
use ui_components::{ToolPanelAction, ViewerAction, ViewerKey, row_keys};
use workbench_model::{FileOpening, Notification, Opening};

use super::NotesPanel;
use super::rows::Source;
use crate::application::{NotesMessage, NotesModel};

/// Page `path` opened as `opening` says.
pub(crate) fn open(path: PathBuf, opening: Opening) -> ToolPanelAction {
    ToolPanelAction::View(ViewerAction::Open(FileOpening::of(path).opening(opening)))
}

/// `notification` told.
pub(crate) fn tell(notification: Notification) -> ToolPanelAction {
    ToolPanelAction::View(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
        host.notify(notification);
    })))
}

/// The node a row stands for (a pinned note's row: the note).
pub(crate) fn node_of(line: &Line) -> Option<Node> {
    match line {
        Line::Node(node) => Some(*node),
        Line::Pinned(id) => Some(Node::Note(*id)),
        Line::PinnedTitle
        | Line::LabelsTitle
        | Line::Label(_)
        | Line::Attachments(_)
        | Line::Attachment(..) => None,
    }
}

/// Where a drop `into` puts a node.
fn place_of(into: &DropInto<Line>) -> Option<Place> {
    match into {
        DropInto::Top => Some(Place::Into(None)),
        DropInto::Folder(Line::Node(Node::Folder(f))) => Some(Place::Into(Some(*f))),
        DropInto::Before(Line::Node(node)) => Some(Place::Before(*node)),
        DropInto::After(Line::Node(node)) => Some(Place::After(*node)),
        _ => None,
    }
}

/// A row may be dropped there: a node of the tree (not a pinned row, a title, a label) to a
/// place in the tree, never into itself.
pub(crate) fn accepts(notes: &Shared<NotesModel>, (from, into): (&Line, &DropInto<Line>)) -> bool {
    let (Line::Node(node), Some(place)) = (from, place_of(into)) else { return false };
    notes.read(|s| s.model().notebook.get().can_move(*node, place))
}

/// The next label's color: the catalog's colors taken in turn.
fn next_color(taken: usize) -> &'static str {
    let names = ui_components::tag_colors::NAMES;
    names[taken % (names.len() - 1)]
}

impl NotesPanel {
    /// What a row's event asks (see the module's doc).
    pub(crate) fn act(
        &mut self,
        (event, opening): (ListEvent<Line>, Opening),
    ) -> Option<ToolPanelAction> {
        match event {
            ListEvent::Opened(line) => self.opened(line, opening),
            ListEvent::Dropped { from: Line::Node(node), into } => {
                let to = place_of(&into)?;
                self.send(NotesMessage::Apply(Change::Move { nodes: vec![node], to }));
                None
            }
            ListEvent::Renamed { key, name } => {
                self.renamed(key, &name);
                None
            }
            ListEvent::Created { under, name, folder } => {
                self.created((under, &name), folder);
                None
            }
            _ => None,
        }
    }

    /// A row opened: a note's main page; a label put in the search (or taken out).
    fn opened(&mut self, line: Line, opening: Opening) -> Option<ToolPanelAction> {
        if let Line::Label(id) = line {
            self.toggle_in_search(&format!("#{}", self.label_query(id)?));
            return None;
        }
        if let Line::Attachment(..) = line {
            let (_, path) = self.attachment(&line)?;
            return Some(open(path, opening));
        }
        let Some(Node::Note(id)) = node_of(&line) else { return None };
        let live = self.live.clone()?;
        let page = live.notes.read(|s| {
            let model = s.model();
            model.note(id).map(|n| model.store().page_file(id, n.main()))
        })?;
        Some(open(page, opening))
    }

    /// The attachment row `line` shows: by the name drawn on it, never by its place (the
    /// list may have changed under it since: another file there now).
    pub(crate) fn attachment(&self, line: &Line) -> Option<(String, PathBuf)> {
        let Line::Attachment(id, _) = *line else { return None };
        let name = self.items.get(line)?.label.clone();
        let path = self.attachment_named(id, &name)?;
        Some((name, path))
    }

    /// Note `id`'s attachment `name`, while the note still has it: its file.
    pub(crate) fn attachment_named(&self, id: NoteId, name: &str) -> Option<PathBuf> {
        let live = self.live.as_ref()?;
        live.notes.read(|s| {
            let model = s.model();
            let had = model.note(id)?.attachments.iter().any(|a| a.name == name);
            had.then(|| model.store().attachment_file(id, name))
        })
    }

    /// Label `id` as the search's short syntax writes it.
    pub(crate) fn label_query(&self, id: LabelId) -> Option<String> {
        let live = self.live.as_ref()?;
        live.notes.read(|s| s.model().notebook.get().label(id).map(|l| query_name(&l.name)))
    }

    /// `word` added to the search, or taken out of it when it's there.
    pub(crate) fn toggle_in_search(&mut self, word: &str) {
        let text = self.tree.filter().to_owned();
        let mut words: Vec<&str> = text.split_whitespace().collect();
        let lower = word.to_lowercase();
        match words.iter().position(|w| *w == lower) {
            Some(i) => {
                words.remove(i);
            }
            None => words.push(&lower),
        }
        self.tree.set_field_text(&words.join(" "));
    }

    /// A name typed for a row.
    fn renamed(&mut self, line: Line, name: &str) {
        let name = name.trim();
        match line {
            Line::Node(Node::Folder(id)) => {
                self.send(NotesMessage::Apply(Change::RenameFolder { id, name: name.to_owned() }));
            }
            Line::Label(id) => {
                let Some(label) = self.label(id) else { return };
                self.send(NotesMessage::Apply(Change::PutLabel(Label {
                    name: name.to_owned(),
                    ..label
                })));
            }
            line => {
                let Some(Node::Note(id)) = node_of(&line) else { return };
                let Some(live) = self.live.clone() else { return };
                let Some(mut meta) =
                    live.notes.read(|s| s.model().note(id).map(|n| n.meta.clone()))
                else {
                    return;
                };
                meta.title = name.to_owned();
                self.send(NotesMessage::SetMeta(id, meta));
            }
        }
    }

    /// Label `id`, as the catalog holds it.
    pub(crate) fn label(&self, id: LabelId) -> Option<Label> {
        let live = self.live.as_ref()?;
        live.notes.read(|s| s.model().notebook.get().label(id).cloned())
    }

    /// A new note or folder named: made under the folder it was typed in.
    fn created(&mut self, (under, name): (Option<Line>, &str), folder: bool) {
        let parent: Option<FolderId> = match under {
            Some(Line::Node(Node::Folder(f))) => Some(f),
            _ => None,
        };
        let at = Place::Into(parent);
        if folder {
            let id = FolderId::of(kernel::id::new_uuid());
            self.send(NotesMessage::Apply(Change::AddFolder { id, name: name.to_owned(), at }));
            self.reveal_when_shown = Some(Line::Node(Node::Folder(id)));
            return;
        }
        let request = self.request();
        let title = name.trim().to_owned();
        let text = if title.is_empty() { String::new() } else { format!("# {title}\n\n") };
        self.send(NotesMessage::Create { request, title, at, text });
    }

    /// A new label in the catalog, its name typed in its row once it shows.
    pub(crate) fn new_label(&mut self) {
        let Some(live) = self.live.clone() else { return };
        let taken = live.notes.read(|s| s.model().notebook.get().labels.len());
        let id = LabelId::of(kernel::id::new_uuid());
        let label = Label { id, name: i18n::t("notes.label"), color: next_color(taken).to_owned() };
        self.send(NotesMessage::Apply(Change::PutLabel(label)));
        self.rename_when_shown = Some(Line::Label(id));
    }

    /// A note chosen from the keys and rested on: a glance at it.
    pub(super) fn glance_rested(&mut self) {
        if self.action.is_some() {
            return;
        }
        let Some(line) = self.tree.take_rested() else { return };
        if !matches!(node_of(&line), Some(Node::Note(_))) {
            return;
        }
        if let Some(ToolPanelAction::View(ViewerAction::Open(asked))) =
            self.opened(line, Opening::Provisional)
        {
            self.action = Some(ToolPanelAction::View(ViewerAction::Open(asked.glance())));
        }
    }

    /// A key on the rows: `true` if it moved or opened something.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        let source = Source::bare(&self.items);
        match self.tree.key(key, &source) {
            Some(ListEvent::Opened(line)) => {
                self.action = self.opened(line, Opening::Kept);
                true
            }
            Some(_) => true,
            None => row_keys::is_row_key(key),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/act.rs"]
mod tests;
