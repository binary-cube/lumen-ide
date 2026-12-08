//! The Notes window's menus: a row's (a note: open, rename, its color, its labels, pin,
//! show in the file manager, delete; a folder: a note or a folder in it, rename, delete it
//! alone or with its notes; a label: rename, its color, delete), and the filter's (only the
//! pinned, a color, a label — each written into the search, so the field always says what
//! the rows are filtered by).

use i18n::t;
use kernel::Point;
use notes_domain::outline::Line;
use notes_domain::{Change, FolderId, Label, LabelId, Node, NoteId};
use ui_components::{ToolPanelAction, ViewMenuEntry, ViewerAction, WithHost, tag_colors};
use workbench_model::Question;

use super::NotesPanel;
use super::act::node_of;
use super::rows::Source;
use crate::application::NotesMessage;

/// A swatch's color as a menu row takes it.
fn swatch(rgba: kernel::Rgba) -> u32 {
    let [r, g, b, _] = rgba.to_rgba8();
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

impl NotesPanel {
    /// The colors offered, each with its swatch, `chosen` checked (`prefix` before its name
    /// in the row's id).
    fn color_rows(&self, prefix: &str, chosen: &dyn Fn(&str) -> bool) -> Vec<ViewMenuEntry> {
        tag_colors::NAMES
            .iter()
            .map(|name| {
                let row = ViewMenuEntry::item(
                    format!("{prefix}{name}"),
                    t(&format!("notes.color_{name}")),
                )
                .checked_if(chosen(name));
                match self.palette.as_ref().and_then(|p| tag_colors::named(name, p)) {
                    Some(color) => row.with_swatch(swatch(color)),
                    None => row,
                }
            })
            .collect()
    }

    /// The catalog's labels, `chosen` checked (`prefix` before the identity in the row's id).
    fn label_rows(&self, prefix: &str, chosen: &dyn Fn(LabelId) -> bool) -> Vec<ViewMenuEntry> {
        let Some(live) = self.live.as_ref() else { return Vec::new() };
        let labels: Vec<Label> = live.notes.read(|s| s.model().notebook.get().labels.clone());
        labels
            .into_iter()
            .map(|l| {
                let row = ViewMenuEntry::item(format!("{prefix}{}", l.id), l.name)
                    .checked_if(chosen(l.id));
                match self.palette.as_ref().and_then(|p| tag_colors::named(&l.color, p)) {
                    Some(color) => row.with_swatch(swatch(color)),
                    None => row,
                }
            })
            .collect()
    }

    /// The menu of the row at `p`.
    pub(crate) fn row_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        let line = self.tree.key_at(p, &Source::bare(&self.items))?;
        self.menu_target = Some(line);
        self.menu_attachment = self.attachment(&line).map(|(name, _)| name);
        match line {
            Line::PinnedTitle | Line::LabelsTitle => None,
            Line::Attachments(_) => Some(vec![ViewMenuEntry::item("reveal", t("notes.reveal"))]),
            Line::Attachment(..) => Some(vec![
                ViewMenuEntry::item("open", t("notes.open")),
                ViewMenuEntry::item("reveal", t("notes.reveal")),
                ViewMenuEntry::Separator,
                ViewMenuEntry::item("delete", t("notes.delete_attachment")).danger_if(true),
            ]),
            Line::Label(id) => {
                let label = self.label(id)?;
                Some(vec![
                    ViewMenuEntry::item("rename", t("notes.rename")),
                    ViewMenuEntry::submenu(
                        t("notes.color"),
                        self.color_rows("color:", &|n| n == label.color),
                    ),
                    ViewMenuEntry::Separator,
                    ViewMenuEntry::item("delete", t("notes.delete_label")).danger_if(true),
                ])
            }
            Line::Node(Node::Folder(_)) => Some(vec![
                ViewMenuEntry::item("new-note", t("notes.new_note")).with_icon("plus"),
                ViewMenuEntry::item("new-folder", t("notes.new_folder")).with_icon("folder-plus"),
                ViewMenuEntry::Separator,
                ViewMenuEntry::item("rename", t("notes.rename")),
                ViewMenuEntry::Separator,
                ViewMenuEntry::item("delete-keep", t("notes.delete_folder_only")),
                ViewMenuEntry::item("delete", t("notes.delete_folder")).danger_if(true),
            ]),
            line => {
                let Node::Note(id) = node_of(&line)? else { return None };
                self.note_menu(id)
            }
        }
    }

    /// A note's menu.
    fn note_menu(&self, id: NoteId) -> Option<Vec<ViewMenuEntry>> {
        let live = self.live.as_ref()?;
        let (meta, pinned) = live.notes.read(|s| {
            let model = s.model();
            (model.note(id).map(|n| n.meta.clone()), model.notebook.get().is_pinned(id))
        });
        let meta = meta?;
        let color = meta.color.clone().unwrap_or_default();
        let mut colors =
            vec![ViewMenuEntry::item("color:", t("notes.color_none")).checked_if(color.is_empty())];
        colors.extend(self.color_rows("color:", &|n| n == color));
        let labels = self.label_rows("label:", &|l| meta.labels.contains(&l));
        let mut entries = vec![
            ViewMenuEntry::item("open", t("notes.open")),
            ViewMenuEntry::item("rename", t("notes.rename")),
            ViewMenuEntry::Separator,
            ViewMenuEntry::submenu(t("notes.color"), colors),
        ];
        if !labels.is_empty() {
            entries.push(ViewMenuEntry::submenu(t("notes.labels"), labels));
        }
        let pin = if pinned { "notes.unpin" } else { "notes.pin" };
        entries.extend([
            ViewMenuEntry::item("pin", t(pin)).with_icon("pin"),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("reveal", t("notes.reveal")),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item("delete", t("notes.delete")).danger_if(true),
        ]);
        Some(entries)
    }

    /// The filter's menu (its rows written into the search).
    pub(crate) fn filter_menu(&self) -> Vec<ViewMenuEntry> {
        let text = self.tree.filter().to_owned();
        let has = |word: &str| text.split_whitespace().any(|w| w == word);
        let mut entries = vec![
            ViewMenuEntry::item("f-pinned", t("notes.only_pinned")).checked_if(has("is:pinned")),
        ];
        entries.push(ViewMenuEntry::submenu(
            t("notes.color"),
            self.color_rows("f-color:", &|n| has(&format!("color:{n}"))),
        ));
        let labels = self.label_rows("f-label:", &|l| {
            self.label_query(l).is_some_and(|q| has(&format!("#{q}")))
        });
        if !labels.is_empty() {
            entries.push(ViewMenuEntry::submenu(t("notes.labels"), labels));
        }
        entries.push(ViewMenuEntry::Separator);
        entries.push(
            ViewMenuEntry::item("f-clear", t("notes.clear_filter")).disabled_if(text.is_empty()),
        );
        entries
    }

    /// A row of a menu chosen.
    pub(crate) fn command_of_menu(&mut self, id: &str) -> bool {
        if let Some(filter) = id.strip_prefix("f-") {
            self.filter_command(filter);
            return true;
        }
        let Some(line) = self.menu_target.take() else { return false };
        match (line, id) {
            (_, "rename") => self.begin_rename(line),
            (Line::Node(Node::Folder(f)), "new-note" | "new-folder") => {
                self.current = Some(f);
                self.begin_new(id == "new-folder");
            }
            (Line::Label(label), _) => self.label_command(label, id),
            (Line::Attachments(note), "reveal") => {
                let dir = self.live.as_ref().map(|l| {
                    l.notes
                        .read(|s| s.model().store().note_dir(note).join(notes_domain::ATTACHMENTS))
                });
                if let Some(dir) = dir {
                    self.reveal(dir);
                }
            }
            (Line::Attachment(note, _), _) => self.attachment_command(note, id),
            (Line::Node(Node::Folder(f)), "delete" | "delete-keep") => {
                self.ask_delete_folder(f, id == "delete-keep")
            }
            (line, _) => {
                let Some(Node::Note(note)) = node_of(&line) else { return false };
                self.note_command(note, id);
            }
        }
        true
    }

    /// A row's name typed in its place.
    fn begin_rename(&mut self, line: Line) {
        let Some(item) = self.items.get(&line) else { return };
        let name = item.label.clone();
        // An untitled note's field starts empty.
        let name = if item.subtitle.is_empty() && name == t("notes.untitled") {
            String::new()
        } else {
            name
        };
        self.tree.list_mut().begin_edit(line, &name);
    }

    /// A filter's row: its word put in the search or taken out.
    fn filter_command(&mut self, id: &str) {
        match id {
            "pinned" => self.toggle_in_search("is:pinned"),
            "clear" => self.tree.set_field_text(""),
            _ => {
                if let Some(color) = id.strip_prefix("color:") {
                    self.toggle_in_search(&format!("color:{color}"));
                } else if let Some(label) = id.strip_prefix("label:").and_then(LabelId::parse)
                    && let Some(name) = self.label_query(label)
                {
                    self.toggle_in_search(&format!("#{name}"));
                }
            }
        }
    }

    /// A label's row: its color, its deletion.
    fn label_command(&mut self, id: LabelId, command: &str) {
        let Some(label) = self.label(id) else { return };
        if let Some(color) = command.strip_prefix("color:") {
            self.send(NotesMessage::Apply(Change::PutLabel(Label {
                color: color.to_owned(),
                ..label
            })));
        } else if command == "delete" {
            self.send(NotesMessage::Apply(Change::RemoveLabel(id)));
            self.strip_label(id);
        }
    }

    /// A label deleted from the catalog taken off the notes that had it.
    fn strip_label(&mut self, id: LabelId) {
        let Some(live) = self.live.clone() else { return };
        let metas: Vec<_> = live.notes.read(|s| {
            s.model()
                .notes
                .get()
                .values()
                .filter(|n| n.meta.labels.contains(&id))
                .map(|n| (n.id, n.meta.clone()))
                .collect()
        });
        for (note, mut meta) in metas {
            meta.labels.retain(|l| *l != id);
            self.send(NotesMessage::SetMeta(note, meta));
        }
    }

    /// A note's row: open, color, a label, pin, show, delete.
    fn note_command(&mut self, id: NoteId, command: &str) {
        let Some(live) = self.live.clone() else { return };
        let (meta, pinned, dir) = live.notes.read(|s| {
            let model = s.model();
            let meta = model.note(id).map(|n| n.meta.clone());
            (meta, model.notebook.get().is_pinned(id), model.store().note_dir(id))
        });
        let Some(mut meta) = meta else { return };
        match command {
            "open" => self.action = self.act_open(id),
            "pin" => self.send(NotesMessage::Apply(Change::Pin { id, pinned: !pinned })),
            "reveal" => self.reveal(dir),
            "delete" => {
                let title =
                    if meta.title.is_empty() { t("notes.untitled") } else { meta.title.clone() };
                self.ask_delete(vec![Node::Note(id)], (title, false));
            }
            _ => {
                if let Some(color) = command.strip_prefix("color:") {
                    meta.color = (!color.is_empty()).then(|| color.to_owned());
                } else if let Some(label) = command.strip_prefix("label:").and_then(LabelId::parse)
                {
                    match meta.labels.iter().position(|l| *l == label) {
                        Some(i) => {
                            meta.labels.remove(i);
                        }
                        None => meta.labels.push(label),
                    }
                } else {
                    return;
                }
                self.send(NotesMessage::SetMeta(id, meta));
            }
        }
    }

    /// An attachment's row: open, show in the file manager, delete (asked first).
    fn attachment_command(&mut self, note: NoteId, command: &str) {
        let Some(name) = self.menu_attachment.take() else { return };
        let Some(path) = self.attachment_named(note, &name) else { return };
        match command {
            "open" => self.action = Some(super::act::open(path, workbench_model::Opening::Kept)),
            "reveal" => self.reveal(path),
            "delete" => self.ask_delete_attachment(note, name),
            _ => {}
        }
    }

    /// `path` shown in the system's file manager.
    fn reveal(&mut self, path: std::path::PathBuf) {
        self.action =
            Some(ToolPanelAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                host.reveal_in_file_manager(&path);
            }))));
    }

    /// Attachment `name` of note `note` deleted for good once the user says so (its room
    /// given back: never to the trash).
    fn ask_delete_attachment(&mut self, note: NoteId, name: String) {
        let Some(live) = self.live.clone() else { return };
        let inbox = live.notes.inbox();
        let question = Question {
            title: t("notes.delete_attachment_title"),
            message: i18n::tr!("notes.delete_attachment_message", name = name.as_str()),
            icon: "trash",
            yes: t("notes.delete"),
            danger: true,
            list: Vec::new(),
        };
        self.action =
            Some(ToolPanelAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                host.confirm(
                    question,
                    Box::new(move |_| {
                        inbox.send(NotesMessage::DeleteAttachment { id: note, name });
                    }),
                );
            }))));
    }

    /// Note `id` opened, kept.
    fn act_open(&mut self, id: NoteId) -> Option<ToolPanelAction> {
        let live = self.live.clone()?;
        let page = live.notes.read(|s| {
            let model = s.model();
            model.note(id).map(|n| model.store().page_file(id, n.main()))
        })?;
        Some(super::act::open(page, workbench_model::Opening::Kept))
    }

    /// A folder deleted: alone (its notes and folders lifted where it was) or with all it
    /// holds — asked first when that takes notes.
    fn ask_delete_folder(&mut self, id: FolderId, keep_contents: bool) {
        let Some(live) = self.live.clone() else { return };
        let (name, notes) = live.notes.read(|s| {
            let nb = s.model().notebook.get();
            (
                nb.folder(id).map(|f| f.name.clone()).unwrap_or_default(),
                nb.notes_within(Node::Folder(id)).len(),
            )
        });
        if keep_contents || notes == 0 {
            self.send(NotesMessage::Delete { nodes: vec![Node::Folder(id)], keep_contents });
            return;
        }
        self.ask_delete(vec![Node::Folder(id)], (name, false));
    }

    /// `nodes` deleted once the user says so (the notes to the system's trash).
    fn ask_delete(&mut self, nodes: Vec<Node>, (name, keep_contents): (String, bool)) {
        let Some(live) = self.live.clone() else { return };
        let inbox = live.notes.inbox();
        let question = Question {
            title: t("notes.delete_title"),
            message: i18n::tr!("notes.delete_message", name = name),
            icon: "trash",
            yes: t("notes.delete"),
            danger: true,
            list: Vec::new(),
        };
        self.action =
            Some(ToolPanelAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                host.confirm(
                    question,
                    Box::new(move |_| {
                        inbox.send(NotesMessage::Delete { nodes, keep_contents });
                    }),
                );
            }))));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/menus.rs"]
mod tests;
