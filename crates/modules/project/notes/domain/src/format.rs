//! The files' format: `notebook.toml` (the folders, the order, the labels, the pins) and a
//! note's `note.toml` (its metadata), read tolerantly — a file edited by hand, merged badly
//! or cut short gives what can be read of it, never an error that loses the rest — and
//! written back whole.
//!
//! What's read is then reconciled with the notes on disk ([`reconciled`]): a note the
//! notebook doesn't name shows at the top, one it names that's gone is let go, a folder
//! under a folder that isn't there goes to the top, a loop is broken.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::ids::{FolderId, LabelId, NoteId};
use crate::note::NoteMeta;
use crate::notebook::{Folder, Label, MAX_LABELS, MAX_NODES, Node, Notebook, Placed, tidy_name};

/// The format's version written (a later one is read as far as it's understood).
pub const VERSION: u32 = 1;
/// The largest file read (bytes): past it, a hostile file isn't parsed.
pub const MAX_FILE: usize = 8 * 1024 * 1024;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct NotebookFile {
    version: u32,
    pinned: Vec<String>,
    labels: Vec<LabelEntry>,
    entries: Vec<Entry>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LabelEntry {
    id: String,
    name: String,
    color: String,
}

/// A node in its place: `kind` `folder` (with its `name`) or `note`; `parent` a folder's
/// identity (left out: the top).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    kind: String,
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct NoteFile {
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    labels: Vec<String>,
    main: String,
    created: i64,
    updated: i64,
}

/// A notebook read from `text` (what can't be read left out; nothing readable: empty).
/// Whether `text` is a notebook's file that reads (one that doesn't would be read empty: kept
/// aside before a save writes over it).
pub fn notebook_readable(text: &str) -> bool {
    text.len() <= MAX_FILE && toml::from_str::<NotebookFile>(text).is_ok()
}

pub fn read_notebook(text: &str) -> Notebook {
    if text.len() > MAX_FILE {
        return Notebook::default();
    }
    let Ok(file) = toml::from_str::<NotebookFile>(text) else { return Notebook::default() };
    let mut nb = Notebook::default();
    for l in file.labels.into_iter().take(MAX_LABELS) {
        let Some(id) = LabelId::parse(&l.id) else { continue };
        let name = tidy_name(&l.name);
        let color = crate::note::tidy_color(&l.color).unwrap_or_default();
        if !name.is_empty() && nb.label(id).is_none() {
            nb.labels.push(Label { id, name, color });
        }
    }
    for e in file.entries.into_iter().take(MAX_NODES) {
        let parent = e.parent.as_deref().and_then(FolderId::parse);
        let node = match e.kind.as_str() {
            "folder" => {
                let Some(id) = FolderId::parse(&e.id) else { continue };
                let name = tidy_name(e.name.as_deref().unwrap_or_default());
                nb.folders
                    .push(Folder { id, name: if name.is_empty() { "…".into() } else { name } });
                Node::Folder(id)
            }
            "note" => match NoteId::parse(&e.id) {
                Some(id) => Node::Note(id),
                None => continue,
            },
            _ => continue,
        };
        nb.placed.push(Placed { node, parent });
    }
    nb.pinned = file.pinned.iter().filter_map(|p| NoteId::parse(p)).collect();
    nb
}

/// `notebook` as its file's text.
pub fn write_notebook(notebook: &Notebook) -> String {
    let entries = notebook
        .placed
        .iter()
        .map(|p| {
            let (kind, id, name) = match p.node {
                Node::Folder(id) => {
                    ("folder", id.to_string(), notebook.folder(id).map(|f| f.name.clone()))
                }
                Node::Note(id) => ("note", id.to_string(), None),
            };
            Entry { kind: kind.into(), id, parent: p.parent.map(|f| f.to_string()), name }
        })
        .collect();
    let file = NotebookFile {
        version: VERSION,
        pinned: notebook.pinned.iter().map(ToString::to_string).collect(),
        labels: notebook
            .labels
            .iter()
            .map(|l| LabelEntry {
                id: l.id.to_string(),
                name: l.name.clone(),
                color: l.color.clone(),
            })
            .collect(),
        entries,
    };
    toml::to_string(&file).unwrap_or_default()
}

/// A note's metadata read from `text`; `None`: nothing readable (its folder still is a
/// note: it shows untitled).
pub fn read_meta(text: &str) -> Option<NoteMeta> {
    if text.len() > MAX_FILE {
        return None;
    }
    let file = toml::from_str::<NoteFile>(text).ok()?;
    let meta = NoteMeta {
        title: file.title,
        color: file.color,
        labels: file.labels.iter().filter_map(|l| LabelId::parse(l)).collect(),
        main: file.main,
        created: file.created,
        updated: file.updated,
    };
    Some(meta.tidied())
}

/// `meta` as its file's text.
pub fn write_meta(meta: &NoteMeta) -> String {
    let file = NoteFile {
        title: meta.title.clone(),
        color: meta.color.clone(),
        labels: meta.labels.iter().map(ToString::to_string).collect(),
        main: meta.main.clone(),
        created: meta.created,
        updated: meta.updated,
    };
    toml::to_string(&file).unwrap_or_default()
}

/// `notebook` made to agree with the notes on disk (`on_disk`) and with itself: every node
/// placed once (the first place kept), every note there, every folder named and placed
/// under a folder that is, no folder inside itself, the notes on disk it didn't name added
/// at the top (in `on_disk`'s order), pins and labels without the gone and the doubles.
pub fn reconciled(mut notebook: Notebook, on_disk: &[NoteId]) -> Notebook {
    let present: HashSet<NoteId> = on_disk.iter().copied().collect();
    let mut folder_ids = HashSet::new();
    notebook.folders.retain(|f| folder_ids.insert(f.id));
    let mut seen = HashSet::new();
    notebook.placed.retain(|p| {
        let there = match p.node {
            Node::Note(id) => present.contains(&id),
            Node::Folder(id) => folder_ids.contains(&id),
        };
        there && seen.insert(p.node)
    });
    // Folders defined but placed nowhere: at the top.
    for f in &notebook.folders {
        if !seen.contains(&Node::Folder(f.id)) {
            notebook.placed.push(Placed { node: Node::Folder(f.id), parent: None });
        }
    }
    // A parent that isn't a folder here, or a loop: the top.
    for i in 0..notebook.placed.len() {
        let Some(parent) = notebook.placed[i].parent else { continue };
        if !folder_ids.contains(&parent) || loops(&notebook.placed, i) {
            notebook.placed[i].parent = None;
        }
    }
    let placed: HashSet<Node> = notebook.placed.iter().map(|p| p.node).collect();
    for id in on_disk {
        if !placed.contains(&Node::Note(*id)) && notebook.placed.len() < MAX_NODES {
            notebook.placed.push(Placed { node: Node::Note(*id), parent: None });
        }
    }
    let mut pins = HashSet::new();
    notebook.pinned.retain(|id| present.contains(id) && pins.insert(*id));
    notebook
}

/// Entry `i`'s parents lead back to itself (or deeper than any notebook goes).
fn loops(placed: &[Placed], i: usize) -> bool {
    let Node::Folder(start) = placed[i].node else { return false };
    let mut parent = placed[i].parent;
    for _ in 0..crate::notebook::MAX_DEPTH {
        let Some(at) = parent else { return false };
        if at == start {
            return true;
        }
        parent = placed.iter().find(|p| p.node == Node::Folder(at)).and_then(|p| p.parent);
    }
    true
}

#[cfg(test)]
#[path = "../tests/unit/format.rs"]
mod tests;
