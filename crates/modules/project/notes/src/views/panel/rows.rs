//! The Notes window's rows, prepared once per change of the notes or of the filter (never
//! per frame): each row's text — a note's title, the start of its text under it, its
//! labels —, a folder's name and how many notes it holds, a label's name; the letters the
//! search found. The tree reads them through [`Source`], borrowing the texts.

use std::collections::HashMap;

use kernel::Rgba;
use notes_domain::filter::{Filter, found_in};
use notes_domain::outline::{Line, outline};
use notes_domain::{Node, Note, NoteId, Notebook};
use ui_components::list_view::{Decoration, Decorations, IconId, Row, RowIcon};
use ui_components::tag_colors;
use ui_components::tree_view::TreeSource;
use ui_components::{Palette, list_view::ListSource};

/// A note's row with the start of its text under its title (logical pixels).
pub(crate) const TWO_LINES: f32 = 42.0;
/// The labels a note's row shows at most.
const ROW_LABELS: usize = 3;

/// A row, as prepared.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    pub line: Line,
    pub depth: usize,
    pub label: String,
    /// The start of a note's text (empty: none).
    pub subtitle: String,
    /// The letters of the label the search found.
    pub found: Vec<usize>,
    /// Its color's name (a note's, a label's).
    pub color: Option<String>,
    /// A note's labels: their names and colors' names.
    pub labels: Vec<(String, String)>,
    /// A folder's notes (all inside it); a note's attachments.
    pub count: usize,
    /// An attachment's size, as read.
    pub detail: String,
    pub pinned: bool,
}

/// The rows, and a number changing with each preparation.
#[derive(Debug, Default)]
pub(crate) struct Items {
    pub rows: Vec<Item>,
    pub generation: u64,
    /// The rows are filtered (the folders all shown open).
    pub filtering: bool,
}

/// What the rows are prepared from.
pub(crate) struct Prepared<'a> {
    pub notebook: &'a Notebook,
    pub notes: &'a HashMap<NoteId, Note>,
    pub filter: &'a Filter,
    /// A note's title while it has none.
    pub untitled: &'a str,
}

impl Items {
    /// The rows made again from `from`.
    pub(crate) fn prepare(&mut self, from: &Prepared<'_>) {
        let words = from.filter.words();
        let rows = outline(from.notebook, from.notes, from.filter);
        self.rows = Vec::with_capacity(rows.len());
        for row in &rows {
            self.rows.push(item(from, (row.line, row.depth), words));
            if let Line::Node(Node::Note(id)) = row.line {
                self.attachments(from, (id, row.depth));
            }
        }
        self.filtering = !from.filter.is_empty();
        self.generation = self.generation.wrapping_add(1);
    }

    /// Note `id`'s attachments under its row (at `depth`), when it has some: their folder,
    /// then each file (its tree hides them while the folder is folded).
    fn attachments(&mut self, from: &Prepared<'_>, (id, depth): (NoteId, usize)) {
        let Some(note) = from.notes.get(&id).filter(|n| !n.attachments.is_empty()) else {
            return;
        };
        let mut folder = blank(Line::Attachments(id), depth + 1);
        folder.label = i18n::t("notes.attachments");
        folder.count = note.attachments.len();
        self.rows.push(folder);
        for (i, file) in note.attachments.iter().enumerate() {
            let Ok(i) = u16::try_from(i) else { break };
            let mut row = blank(Line::Attachment(id, i), depth + 2);
            row.label = file.name.clone();
            row.detail = i18n::bytes(file.bytes);
            self.rows.push(row);
        }
    }

    /// The row of `line`.
    pub(crate) fn get(&self, line: &Line) -> Option<&Item> {
        self.rows.iter().find(|i| i.line == *line)
    }
}

/// `line`'s row.
fn item(from: &Prepared<'_>, (line, depth): (Line, usize), words: &[String]) -> Item {
    let mut item = blank(line, depth);
    match line {
        // Listed under their note (`Items::attachments`), never by the outline.
        Line::Attachments(_) | Line::Attachment(..) => {}
        Line::PinnedTitle => item.label = i18n::t("notes.pinned"),
        Line::LabelsTitle => item.label = i18n::t("notes.labels"),
        Line::Label(id) => {
            if let Some(label) = from.notebook.label(id) {
                item.label = label.name.clone();
                item.color = Some(label.color.clone());
            }
        }
        Line::Node(Node::Folder(id)) => {
            item.label = from.notebook.folder(id).map(|f| f.name.clone()).unwrap_or_default();
            item.count = from.notebook.notes_within(Node::Folder(id)).len();
        }
        Line::Pinned(id) | Line::Node(Node::Note(id)) => {
            item.pinned = from.notebook.is_pinned(id);
            if let Some(note) = from.notes.get(&id) {
                item.label = note.title_or(from.untitled).to_owned();
                item.subtitle = note.excerpt.clone();
                item.color = note.meta.color.clone();
                item.labels = note
                    .meta
                    .labels
                    .iter()
                    .filter_map(|l| from.notebook.label(*l))
                    .take(ROW_LABELS)
                    .map(|l| (l.name.clone(), l.color.clone()))
                    .collect();
            } else {
                item.label = from.untitled.to_owned();
            }
        }
    }
    item.found = found_in(&item.label, words);
    item
}

/// `line`'s row at `depth`, nothing in it yet.
fn blank(line: Line, depth: usize) -> Item {
    Item {
        line,
        depth,
        label: String::new(),
        subtitle: String::new(),
        found: Vec::new(),
        color: None,
        labels: Vec::new(),
        count: 0,
        detail: String::new(),
        pinned: false,
    }
}

/// What the rows are drawn with (known at a paint).
#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    pub note: IconId,
    pub label: IconId,
    pub pin: Option<IconId>,
    pub attachments: IconId,
    pub file: IconId,
    pub palette: &'a Palette,
}

/// The rows as the tree reads them.
pub(crate) struct Source<'a> {
    pub items: &'a Items,
    pub look: Option<Look<'a>>,
}

impl<'a> Source<'a> {
    /// Without looks: what the keys and the mouse read.
    pub(crate) fn bare(items: &'a Items) -> Self {
        Self { items, look: None }
    }

    /// Color `name` in the theme's shade.
    fn color(&self, name: Option<&str>) -> Option<Rgba> {
        let look = self.look?;
        tag_colors::named(name?, look.palette)
    }
}

impl ListSource for Source<'_> {
    type Key = Line;

    fn generation(&self) -> u64 {
        self.items.generation
    }

    fn len(&self) -> usize {
        self.items.rows.len()
    }

    fn key(&self, i: usize) -> Line {
        self.items.rows.get(i).map_or(Line::PinnedTitle, |r| r.line)
    }

    fn is_key(&self, i: usize, key: &Line) -> bool {
        self.items.rows.get(i).is_some_and(|r| r.line == *key)
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(item) = self.items.rows.get(i) else { return Row::new("") };
        let row = Row::new(&item.label).found(&item.found);
        match item.line {
            Line::PinnedTitle | Line::LabelsTitle => row.header(),
            Line::Label(_) => {
                let icon = self.look.map_or(RowIcon::None, |l| {
                    let color = self.color(item.color.as_deref()).unwrap_or(l.palette.text_muted);
                    RowIcon::Icon { id: l.label, color }
                });
                row.icon(icon)
            }
            Line::Node(Node::Folder(_)) => {
                let icon = self.look.map_or(RowIcon::None, |l| RowIcon::Folder {
                    name: &item.label,
                    color: l.palette.folder_icon,
                });
                row.icon(icon).decorations(Decorations::of(&[Decoration::Count(item.count)]))
            }
            Line::Pinned(_) | Line::Node(Node::Note(_)) => self.note_row(item, row),
            Line::Attachments(_) => {
                let icon = self.look.map_or(RowIcon::None, |l| RowIcon::Icon {
                    id: l.attachments,
                    color: l.palette.folder_icon,
                });
                row.icon(icon).decorations(Decorations::of(&[Decoration::Count(item.count)]))
            }
            Line::Attachment(..) => {
                let icon = self.look.map_or(RowIcon::None, |l| RowIcon::Icon {
                    id: l.file,
                    color: l.palette.text_muted,
                });
                row.icon(icon).detail(&item.detail)
            }
        }
    }
}

impl<'a> Source<'a> {
    /// A note's row: its icon in its color, its labels as pills, its pin, the start of its
    /// text under its title.
    fn note_row(&self, item: &'a Item, row: Row<'a>) -> Row<'a> {
        let icon = self.look.map_or(RowIcon::None, |l| {
            let color = self.color(item.color.as_deref()).unwrap_or(l.palette.text_muted);
            RowIcon::Icon { id: l.note, color }
        });
        let mut tags = [Decoration::Empty; ROW_LABELS];
        let mut n = 0;
        for ((name, color), slot) in item.labels.iter().zip(tags.iter_mut()) {
            if let Some(color) = self.color(Some(color)) {
                *slot = Decoration::Colored { text: name, color };
                n += 1;
            }
        }
        let pin = match (self.look, item.pinned && !matches!(item.line, Line::Pinned(_))) {
            (Some(Look { pin: Some(id), palette, .. }), true) => Some((id, palette.text_muted)),
            _ => None,
        };
        let row = row.icon(icon).tags(Decorations::of(&tags[..n])).after(pin);
        if item.subtitle.is_empty() {
            return row;
        }
        row.subtitle(Some(&item.subtitle)).height(Some(TWO_LINES))
    }
}

impl TreeSource for Source<'_> {
    fn depth(&self, i: usize) -> usize {
        self.items.rows.get(i).map_or(0, |r| r.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        self.items
            .rows
            .get(i)
            .is_some_and(|r| matches!(r.line, Line::Node(Node::Folder(_)) | Line::Attachments(_)))
    }

    /// Filtered: every folder shown open (what it holds that's found is under it); a note's
    /// attachments keep their fold.
    fn open(&self, i: usize) -> Option<bool> {
        let folder =
            self.items.rows.get(i).is_some_and(|r| matches!(r.line, Line::Node(Node::Folder(_))));
        (self.items.filtering && folder).then_some(true)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/panel/rows.rs"]
mod tests;
