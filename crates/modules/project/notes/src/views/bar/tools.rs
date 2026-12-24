//! What the note's bar does: a format applied to the editor's text (one undo step, the
//! selection kept on what it formatted), a reference or an attachment's link put at the
//! cursor, another page opened, a page made (empty, or from the selection: the selection
//! then replaced by its link), the note's color and labels changed.

use std::ops::Range;
use std::path::PathBuf;

use i18n::t;
use markdown_edit::{Edit, Format};
use notes_domain::links::{Part, attachment_path, markdown_link, page_path, part_of, relative};
use notes_domain::{Attachment, LabelId, NoteId, names};
use ui_components::button_row::Item;
use ui_components::editor_toolbar::ToolbarAction;
use ui_components::picker::PickerItem;
use ui_components::{AppRequest, ViewMenuEntry, ViewerAction, WithHost, tag_colors};

use super::{NoteBar, Then, Tool};
use crate::application::{Done, NotesMessage};

/// The row's buttons, in their groups.
pub(super) fn items() -> Vec<Item<Tool>> {
    let format = |f, icon, key: &str, group| Item { id: Tool::Format(f), icon, tip: t(key), group };
    vec![
        format(Format::Bold, "bold", "notes.format_bold", 0),
        format(Format::Italic, "italic", "notes.format_italic", 0),
        format(Format::Strike, "strikethrough", "notes.format_strike", 0),
        format(Format::Heading, "heading", "notes.format_heading", 1),
        format(Format::Bullets, "list", "notes.format_bullets", 1),
        format(Format::Numbers, "list-ordered", "notes.format_numbers", 1),
        format(Format::Tasks, "list-checks", "notes.format_tasks", 1),
        format(Format::Table, "table", "notes.format_table", 2),
        format(Format::Quote, "quote", "notes.format_quote", 2),
        format(Format::Code, "code", "notes.format_code", 2),
        format(Format::Link, "link", "notes.format_link", 3),
        Item { id: Tool::Reference, icon: "file-text", tip: t("notes.reference"), group: 3 },
        Item { id: Tool::Attach, icon: "paperclip", tip: t("notes.attach"), group: 3 },
    ]
}

/// A request's number, unique among the views of the notes.
fn request() -> u64 {
    // The low half of a fresh identity: never 0 (0 asks for nothing back).
    (kernel::id::new_uuid() as u64) | 1
}

/// `edit` done in the active document as one undo step, its selection chosen after.
fn edited(edit: Edit) -> ToolbarAction {
    ToolbarAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
        if host.edit_active(edit.range.clone(), &edit.text) {
            host.select_active(edit.select);
        }
    })))
}

impl NoteBar {
    /// The editor's text and its selection (the cursor's place when nothing's selected).
    fn text_and_selection(&self) -> Option<(&str, Range<usize>)> {
        let state = self.editor.as_ref()?;
        let selection = state.selection.clone().unwrap_or(state.cursor..state.cursor);
        Some((&state.text, selection))
    }

    /// This page's path inside the notes' folder.
    fn here(&self) -> String {
        page_path(self.note, &self.page)
    }

    /// A button of the row pressed.
    pub(super) fn press(&mut self, tool: Tool, anchor: kernel::Rect) -> Option<ToolbarAction> {
        match tool {
            Tool::Format(format) => {
                let (text, selection) = self.text_and_selection()?;
                format.apply(text, selection).map(edited)
            }
            Tool::Reference => {
                let (rows, _) = self.references();
                Some(ToolbarAction::List { anchor, rows, chosen: None })
            }
            Tool::Attach => Some(ToolbarAction::Menu {
                anchor,
                entries: vec![
                    ViewMenuEntry::item("note-bar.attach-pick", t("notes.attach_pick"))
                        .with_icon("paperclip"),
                    ViewMenuEntry::item("note-bar.attach-clipboard", t("notes.attach_clipboard"))
                        .with_icon("clipboard"),
                ],
            }),
        }
    }

    /// The pages and the notes to link to: every note's pages, this one's first.
    fn references(&self) -> (Vec<(String, PickerItem)>, Option<usize>) {
        let untitled = t("notes.untitled");
        let mut notes: Vec<(NoteId, String, Vec<String>)> = self.live.notes.read(|s| {
            s.model()
                .notes
                .get()
                .values()
                .map(|n| (n.id, n.title_or(&untitled).to_owned(), n.pages.clone()))
                .collect()
        });
        notes.sort_by_cached_key(|(id, title, _)| (*id != self.note, title.to_lowercase()));
        let mut rows = Vec::new();
        for (id, title, pages) in notes {
            for (i, page) in pages.iter().enumerate() {
                if id == self.note && *page == self.page {
                    continue;
                }
                let stem = page.strip_suffix(".md").unwrap_or(page);
                let label = if i == 0 { title.clone() } else { format!("{title} › {stem}") };
                let item = PickerItem {
                    label,
                    detail: page.clone(),
                    icon: Some("note"),
                    ..PickerItem::default()
                };
                rows.push((format!("ref:{}", page_path(id, page)), item));
            }
        }
        (rows, None)
    }

    /// The pages' dropdown: this note's pages, a new page, the selection moved to one.
    pub(super) fn pages_list(&self) -> (Vec<(String, PickerItem)>, Option<usize>) {
        let pages = self.shown.as_ref().map(|n| n.pages.clone()).unwrap_or_default();
        let chosen = pages.iter().position(|p| *p == self.page);
        let mut rows: Vec<(String, PickerItem)> = pages
            .into_iter()
            .map(|p| {
                let label = p.strip_suffix(".md").unwrap_or(&p).to_owned();
                (
                    format!("page:{p}"),
                    PickerItem { label, icon: Some("file-text"), ..PickerItem::default() },
                )
            })
            .collect();
        let action = |id: &str, key: &str, icon| {
            (id.to_owned(), PickerItem { label: t(key), icon: Some(icon), ..PickerItem::default() })
        };
        rows.push(action("note-bar.new-page", "notes.new_page", "plus"));
        if self.editor.as_ref().is_some_and(|e| e.selection.is_some()) {
            rows.push(action("note-bar.extract", "notes.extract_page", "scissors"));
        }
        (rows, chosen)
    }

    /// The note's menu (its color and pin).
    pub(super) fn note_menu(&self) -> Vec<ViewMenuEntry> {
        let color = self.shown.as_ref().and_then(|n| n.meta.color.clone()).unwrap_or_default();
        let mut colors =
            vec![ViewMenuEntry::item("color:", t("notes.color_none")).checked_if(color.is_empty())];
        colors.extend(tag_colors::NAMES.iter().map(|name| {
            let row =
                ViewMenuEntry::item(format!("color:{name}"), t(&format!("notes.color_{name}")))
                    .checked_if(color == *name);
            match self.palette.as_ref().and_then(|p| tag_colors::named(name, p)) {
                Some(c) => {
                    let [r, g, b, _] = c.to_rgba8();
                    row.with_swatch((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
                }
                None => row,
            }
        }));
        let pinned = self.live.notes.read(|s| s.model().notebook.get().is_pinned(self.note));
        vec![
            ViewMenuEntry::submenu(t("notes.color"), colors),
            ViewMenuEntry::item(
                "note-bar.pin",
                t(if pinned { "notes.unpin" } else { "notes.pin" }),
            )
            .with_icon("pin"),
        ]
    }

    /// The labels' menu: each checked if the note has it.
    pub(super) fn labels_menu(&self) -> Vec<ViewMenuEntry> {
        let has: Vec<LabelId> =
            self.shown.as_ref().map(|n| n.meta.labels.clone()).unwrap_or_default();
        let labels = self.live.notes.read(|s| s.model().notebook.get().labels.clone());
        if labels.is_empty() {
            return vec![ViewMenuEntry::item("none", t("notes.no_labels")).disabled_if(true)];
        }
        labels
            .into_iter()
            .map(|l| {
                ViewMenuEntry::item(format!("label:{}", l.id), l.name)
                    .checked_if(has.contains(&l.id))
            })
            .collect()
    }

    /// A row of one of its menus or lists, or a command meant for it (a file picked).
    pub(super) fn run(&mut self, id: &str) -> bool {
        match id {
            "note-bar.new-page" => self.new_page(false),
            "note-bar.extract" => self.new_page(true),
            "note-bar.pin" => {
                let pinned =
                    self.live.notes.read(|s| s.model().notebook.get().is_pinned(self.note));
                self.send(NotesMessage::Apply(notes_domain::Change::Pin {
                    id: self.note,
                    pinned: !pinned,
                }));
            }
            "note-bar.attach-pick" => {
                self.action =
                    Some(ToolbarAction::View(ViewerAction::Request(AppRequest::PickFile(None))));
            }
            "note-bar.attach-clipboard" => self.attach_clipboard(false),
            _ => return self.run_with_value(id),
        }
        true
    }

    /// The commands carrying a value: a page, a reference, a color, a label, a file picked.
    fn run_with_value(&mut self, id: &str) -> bool {
        if let Some(page) = id.strip_prefix("page:") {
            let path = self.live.notes.read(|s| s.model().store().page_file(self.note, page));
            let asked = workbench_model::FileOpening::of(path);
            self.action = Some(ToolbarAction::View(ViewerAction::Open(asked)));
        } else if let Some(target) = id.strip_prefix("ref:") {
            self.link_reference(target);
        } else if let Some(color) = id.strip_prefix("color:") {
            self.change_meta(|m| m.color = (!color.is_empty()).then(|| color.to_owned()));
        } else if let Some(label) = id.strip_prefix("label:").and_then(LabelId::parse) {
            self.change_meta(|m| match m.labels.iter().position(|l| *l == label) {
                Some(i) => {
                    m.labels.remove(i);
                }
                None => m.labels.push(label),
            });
        } else if let Some(path) = id.strip_prefix("picked-file:") {
            self.attach(vec![Attachment::File(path.into())]);
        } else {
            return false;
        }
        true
    }

    fn send(&self, message: NotesMessage) {
        self.live.notes.send(message);
        self.live.notes.drain();
    }

    /// The note's metadata changed by `change`.
    fn change_meta(&mut self, change: impl FnOnce(&mut notes_domain::NoteMeta)) {
        let Some(mut meta) = self.shown.as_ref().map(|n| n.meta.clone()) else { return };
        change(&mut meta);
        self.send(NotesMessage::SetMeta(self.note, meta));
    }

    /// A link to `target` (a page, inside the notes' folder) put at the cursor, labeled by
    /// the selection or the page's title.
    fn link_reference(&mut self, target: &str) {
        let Some((text, selection)) = self.text_and_selection() else { return };
        let label = self.reference_label(target);
        let link = relative(&self.here(), target);
        self.action = markdown_edit::link_to(
            text,
            selection,
            markdown_edit::LinkTo { label: &label, target: &link },
        )
        .map(edited);
    }

    /// What a link to `target` is labeled by: its note's title (and its page's name if it
    /// isn't the main one).
    fn reference_label(&self, target: &str) -> String {
        let untitled = t("notes.untitled");
        let Some((id, notes_domain::links::Part::Page(page))) =
            notes_domain::links::part_of(target)
        else {
            return untitled;
        };
        self.live.notes.read(|s| {
            let Some(note) = s.model().note(id) else { return untitled.clone() };
            let title = note.title_or(&untitled).to_owned();
            if note.main() == page {
                title
            } else {
                format!("{title} › {}", page.trim_end_matches(".md"))
            }
        })
    }

    /// A page added to the note: empty (a link to it put at the cursor, then opened), or
    /// holding the selection (the selection then replaced by its link).
    fn new_page(&mut self, extract: bool) {
        let Some((text, selection)) = self.text_and_selection() else { return };
        let (name, body, range) = match text.get(selection.clone()) {
            Some(moved) if extract && !moved.is_empty() => {
                (page_name_of(moved), moved.to_owned(), selection)
            }
            _ => {
                let name = t("notes.page");
                let body = format!("# {name}\n\n");
                (name, body, selection.end..selection.end)
            }
        };
        let moved = if range.is_empty() { String::new() } else { body.clone() };
        let request = request();
        self.waiting.insert(request, Then::LinkPage { range, moved, open: !extract });
        self.send(NotesMessage::AddPage { request, id: self.note, name, text: body });
    }

    /// The files on the clipboard attached (or its image), their links at the cursor;
    /// `quiet`: nothing said when nothing is there to attach (a paste, not the button).
    pub(super) fn attach_clipboard(&mut self, quiet: bool) {
        let request = request();
        self.waiting.insert(request, Then::LinkAttachments);
        let (inbox, id) = (self.live.notes.inbox(), self.note);
        self.action =
            Some(ToolbarAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                let files: Vec<Attachment> =
                    host.clipboard_files().into_iter().map(Attachment::File).collect();
                if !files.is_empty() {
                    inbox.send(NotesMessage::Attach { request, id, items: files });
                    return;
                }
                let Some(read) = host.clipboard_image_reader() else {
                    say_empty(host, quiet);
                    return;
                };
                // A screenshot decoded on a worker, never on the window's thread.
                let name = pasted_name();
                host.spawn(Box::new(move || {
                    let Some(image) = read().and_then(|image| pixels(image, name)) else {
                        return Box::new(move |host| say_empty(host, quiet));
                    };
                    inbox.send(NotesMessage::Attach { request, id, items: vec![image] });
                    Box::new(|_| {})
                }));
            }))));
    }

    /// Files of the notes dragged in and let go at byte `at`: a link to each written there
    /// (an attachment by its name, a page by its note's title), nothing copied. Files from
    /// elsewhere aren't taken here.
    pub(super) fn dropped(&mut self, (paths, at): (Vec<PathBuf>, usize)) -> Option<ToolbarAction> {
        let links = self.dropped_links(&paths);
        if links.is_empty() {
            return None;
        }
        let (text, _) = self.text_and_selection()?;
        let at = clamp(text, at..at)?;
        markdown_edit::insert(text, at, (&links.join("\n"), false)).map(edited)
    }

    /// The links to the notes' files among `paths`, relative to this page.
    pub(super) fn dropped_links(&self, paths: &[PathBuf]) -> Vec<String> {
        let here = self.here();
        self.live.notes.read(|s| {
            let model = s.model();
            let store = model.store();
            paths
                .iter()
                .filter_map(|path| part_of(&store.inside(path)?))
                .map(|(id, part)| match part {
                    Part::Attachment(name) => markdown_link(
                        &name,
                        &relative(&here, &attachment_path(id, &name)),
                        names::is_image(&name),
                    ),
                    Part::Page(page) => {
                        let stem = page.strip_suffix(".md").unwrap_or(&page).to_owned();
                        let label = match model.note(id) {
                            Some(note) if note.main() == page => note.title_or(&stem).to_owned(),
                            _ => stem,
                        };
                        markdown_link(&label, &relative(&here, &page_path(id, &page)), false)
                    }
                })
                .collect()
        })
    }

    /// `items` attached; their links put at the cursor once copied.
    fn attach(&mut self, items: Vec<Attachment>) {
        let request = request();
        self.waiting.insert(request, Then::LinkAttachments);
        self.send(NotesMessage::Attach { request, id: self.note, items });
    }

    /// What the disk did for the bar's requests.
    pub(super) fn take_done(&mut self) {
        let done: Vec<Done> = self.live.notes.read(|s| {
            let all = s.model().done.get();
            let new = all.get(self.done_taken..).unwrap_or_default().to_vec();
            self.done_taken = all.len();
            new
        });
        for d in done {
            self.done(d);
        }
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Attached { request, names, .. } if self.waiting.remove(&request).is_some() => {
                let here = self.here();
                let links: Vec<String> = names
                    .iter()
                    .map(|n| {
                        markdown_link(
                            n,
                            &relative(&here, &attachment_path(self.note, n)),
                            names::is_image(n),
                        )
                    })
                    .collect();
                let Some((text, selection)) = self.text_and_selection() else { return };
                self.action =
                    markdown_edit::insert(text, selection, (&links.join("\n"), true)).map(edited);
            }
            Done::PageAdded { request, name, page, .. } => {
                let Some(Then::LinkPage { range, moved, open }) = self.waiting.remove(&request)
                else {
                    return;
                };
                let label = name.strip_suffix(".md").unwrap_or(&name).to_owned();
                let link = markdown_link(
                    &label,
                    &relative(&self.here(), &page_path(self.note, &name)),
                    false,
                );
                let Some(edit) = self.text_and_selection().and_then(|(text, selection)| {
                    // The text moved is replaced only where it still is.
                    let still =
                        !moved.is_empty() && text.get(range.clone()) == Some(moved.as_str());
                    let range = if still { range } else { selection.end..selection.end };
                    let range = clamp(text, range)?;
                    markdown_edit::insert(text, range, (&link, true))
                }) else {
                    return;
                };
                self.action = Some(ToolbarAction::View(ViewerAction::WithHost(WithHost::once(
                    move |host| {
                        host.edit_active(edit.range.clone(), &edit.text);
                        if open {
                            host.open_file(&page);
                        }
                    },
                ))));
            }
            Done::Failed { request, .. } => {
                self.waiting.remove(&request);
            }
            _ => {}
        }
    }
}

/// `range` still inside `text` on characters' edges.
fn clamp(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    (range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end))
    .then_some(range)
}

/// A page's name from the text moved to it: its first line, without its marks.
fn page_name_of(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let name = first.trim_start_matches(['#', '>', '-', '*', ' ']);
    let name = kernel::Text::of(name).one_line().without_controls().trim().limit(60).into_string();
    if name.is_empty() { t("notes.page") } else { name }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/bar/tools.rs"]
mod tests;

/// A pasted image's file name: its own UUID v4 in it, so two pastes never meet.
pub(super) fn pasted_name() -> String {
    format!("{}-{}.png", t("notes.pasted"), kernel::id::uuid_text(kernel::id::new_uuid()))
}

/// The clipboard's image as an attachment named `name` (`None`: too large to say its size).
fn pixels(image: workbench_model::ClipboardImage, name: String) -> Option<Attachment> {
    let (Ok(width), Ok(height)) = (u32::try_from(image.width), u32::try_from(image.height)) else {
        return None;
    };
    Some(Attachment::Pixels { name, width, height, rgba: image.rgba })
}

/// Nothing on the clipboard to attach: said, unless it was a paste (`quiet`).
fn say_empty(host: &mut dyn workbench_model::WorkbenchHost, quiet: bool) {
    if !quiet {
        host.notify(workbench_model::Notification::info(t("notes.clipboard_empty")));
    }
}
