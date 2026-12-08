//! The notebook as the rows its tree shows: the pinned notes first under their title (while
//! there are some), then the folders and notes in pre-order with their depths — filtered:
//! a note shows if the filter holds for it, a folder if its name holds the words (with all
//! it holds) or something inside it shows; the labels last, under their title (each a
//! filter a click away).

use std::collections::HashMap;

use crate::filter::{Filter, name_holds};
use crate::ids::NoteId;
use crate::note::Note;
use crate::notebook::{Node, Notebook};

/// A row of the outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Line {
    /// The pinned notes' title.
    PinnedTitle,
    /// A pinned note, in the pinned notes' section.
    Pinned(NoteId),
    /// A folder or a note, in its place.
    Node(Node),
    /// A note's attachments, under it (a folder of their own, shown when it has some).
    Attachments(NoteId),
    /// A note's attachment: its place in the note's list.
    Attachment(NoteId, u16),
    /// The labels' title, at the end.
    LabelsTitle,
    /// A label of the catalog (a filter, a click away).
    Label(crate::ids::LabelId),
}

/// A row and its depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub line: Line,
    pub depth: usize,
}

/// The rows of `notebook` (its notes as read in `notes`; one not read yet shows as long as
/// nothing is filtered), filtered by `filter`.
pub fn outline(notebook: &Notebook, notes: &HashMap<NoteId, Note>, filter: &Filter) -> Vec<Row> {
    let holds = |id: &NoteId| match notes.get(id) {
        Some(note) => filter.is_empty() || filter.holds(note, notebook),
        None => filter.is_empty(),
    };
    let mut rows = Vec::new();
    let pinned: Vec<NoteId> = notebook.pinned.iter().copied().filter(|id| holds(id)).collect();
    if !pinned.is_empty() {
        rows.push(Row { line: Line::PinnedTitle, depth: 0 });
        rows.extend(pinned.into_iter().map(|id| Row { line: Line::Pinned(id), depth: 0 }));
    }
    let walked = notebook.walk();
    let shown = shown(&walked, notebook, (filter, &holds));
    rows.extend(
        walked
            .iter()
            .zip(shown)
            .filter(|(_, shown)| *shown)
            .map(|((node, depth), _)| Row { line: Line::Node(*node), depth: *depth }),
    );
    if !notebook.labels.is_empty() {
        rows.push(Row { line: Line::LabelsTitle, depth: 0 });
        rows.extend(notebook.labels.iter().map(|l| Row { line: Line::Label(l.id), depth: 0 }));
    }
    rows
}

/// Which of the nodes walked show.
fn shown(
    walked: &[(Node, usize)],
    notebook: &Notebook,
    (filter, holds): (&Filter, &dyn Fn(&NoteId) -> bool),
) -> Vec<bool> {
    if filter.is_empty() {
        return vec![true; walked.len()];
    }
    let words = filter.words();
    let mut shown: Vec<bool> = walked
        .iter()
        .map(|(node, _)| match node {
            Node::Note(id) => holds(id),
            Node::Folder(_) => false,
        })
        .collect();
    // A folder whose name holds the words (and nothing else is asked): all it holds shows.
    let only_words = filter.specs.len() == 1 && !words.is_empty();
    let mut i = 0;
    while i < walked.len() {
        let (node, depth) = walked[i];
        let named = matches!(node, Node::Folder(id)
            if only_words && notebook.folder(id).is_some_and(|f| name_holds(words, &f.name)));
        if named {
            shown[i] = true;
            let mut j = i + 1;
            while j < walked.len() && walked[j].1 > depth {
                shown[j] = true;
                j += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    // A folder shows when something right inside it does (from the end: its children are
    // settled before it).
    for i in (0..walked.len()).rev() {
        let (node, depth) = walked[i];
        if !matches!(node, Node::Folder(_)) || shown[i] {
            continue;
        }
        let inside = walked[i + 1..].iter().take_while(|(_, d)| *d > depth);
        shown[i] = inside.zip(&shown[i + 1..]).any(|(_, s)| *s);
    }
    shown
}

#[cfg(test)]
#[path = "../tests/unit/outline.rs"]
mod tests;
