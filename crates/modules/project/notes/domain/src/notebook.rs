//! The notebook, an aggregate: its folders (a tree), where each note and folder is placed
//! (in order), its labels' catalog and the notes pinned. It's changed only through a
//! [`Change`] (a command: data, logged, applied or refused whole), so its invariants always
//! hold — every node placed once, under a folder that exists, no folder inside itself.
//!
//! The places are one list in order (`placed`): a folder's children are the entries naming
//! it as their parent, in the list's order. A move takes an entry out and puts it back
//! where it goes; nothing else moves.

use std::collections::{HashMap, HashSet};

use crate::ids::{FolderId, LabelId, NoteId};

/// How deep folders go at most (a notebook edited by hand can't make a walk endless).
pub const MAX_DEPTH: usize = 32;
/// How many folders, notes and labels a notebook holds at most (a hostile file's are cut).
pub const MAX_NODES: usize = 20_000;
pub const MAX_LABELS: usize = 200;
/// The longest name of a folder or a label (characters).
pub const MAX_NAME: usize = 120;

/// A node of the tree: a folder or a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Node {
    Folder(FolderId),
    Note(NoteId),
}

/// A folder: its identity and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
}

/// Where a node is: its folder (`None`: the top).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub node: Node,
    pub parent: Option<FolderId>,
}

/// A label of the catalog: its name and its color (a tag color's name: `red`, `blue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub id: LabelId,
    pub name: String,
    pub color: String,
}

/// Where a node goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Last in this folder (`None`: the top).
    Into(Option<FolderId>),
    /// Just before this node, in its folder.
    Before(Node),
    /// Just after this node, in its folder.
    After(Node),
}

/// What's done to the notebook: a command, applied whole or refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A note made, placed at `at`.
    AddNote {
        id: NoteId,
        at: Place,
    },
    /// A folder made, named, placed at `at`.
    AddFolder {
        id: FolderId,
        name: String,
        at: Place,
    },
    /// Nodes moved to `to`, in the order given.
    Move {
        nodes: Vec<Node>,
        to: Place,
    },
    RenameFolder {
        id: FolderId,
        name: String,
    },
    /// Nodes taken out: a folder with what it holds, or (`keep_contents`) its contents
    /// going up to its own folder, where it was.
    Remove {
        nodes: Vec<Node>,
        keep_contents: bool,
    },
    /// A note pinned on top of the list (or not).
    Pin {
        id: NoteId,
        pinned: bool,
    },
    /// A label added to the catalog, or changed (by its identity).
    PutLabel(Label),
    RemoveLabel(LabelId),
}

/// Why a change was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A folder moved into itself or into a folder inside it.
    IntoItself,
    /// Something named isn't in the notebook (gone meanwhile).
    Unknown,
    /// Its identity is taken already.
    Taken,
    /// A name empty once tidied.
    EmptyName,
    /// More than a notebook holds.
    Full,
}

/// The notebook (see the module's doc).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notebook {
    pub folders: Vec<Folder>,
    pub placed: Vec<Placed>,
    pub labels: Vec<Label>,
    pub pinned: Vec<NoteId>,
}

/// A name of a folder or a label as kept: one line, no control characters, trimmed, cut.
pub fn tidy_name(name: &str) -> String {
    kernel::Text::of(name)
        .one_line()
        .without_controls()
        .without_invisible()
        .trim()
        .limit(MAX_NAME)
        .into_string()
}

impl Notebook {
    /// Folder `id`, if it's here.
    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    /// Label `id`, if it's in the catalog.
    pub fn label(&self, id: LabelId) -> Option<&Label> {
        self.labels.iter().find(|l| l.id == id)
    }

    /// Where `node` is (its entry's place in the list).
    fn place_of(&self, node: Node) -> Option<usize> {
        self.placed.iter().position(|p| p.node == node)
    }

    /// `node`'s folder (`None`: the top, or not placed).
    pub fn parent(&self, node: Node) -> Option<FolderId> {
        self.place_of(node).and_then(|i| self.placed[i].parent)
    }

    /// `node` is placed in the notebook.
    pub fn holds(&self, node: Node) -> bool {
        self.place_of(node).is_some()
    }

    pub fn is_pinned(&self, id: NoteId) -> bool {
        self.pinned.contains(&id)
    }

    /// The nodes directly in folder `parent` (`None`: the top), in order.
    pub fn children(&self, parent: Option<FolderId>) -> Vec<Node> {
        self.placed.iter().filter(|p| p.parent == parent).map(|p| p.node).collect()
    }

    /// Every node in pre-order with its depth (a folder before what it holds, in order);
    /// at most [`MAX_DEPTH`] deep.
    pub fn walk(&self) -> Vec<(Node, usize)> {
        let mut children: HashMap<Option<FolderId>, Vec<Node>> = HashMap::new();
        for p in &self.placed {
            children.entry(p.parent).or_default().push(p.node);
        }
        let mut out = Vec::with_capacity(self.placed.len());
        let mut stack: Vec<(Node, usize)> = children
            .get(&None)
            .map(|top| top.iter().rev().map(|n| (*n, 0)).collect())
            .unwrap_or_default();
        let mut seen = HashSet::new();
        while let Some((node, depth)) = stack.pop() {
            if !seen.insert(node) {
                continue;
            }
            out.push((node, depth));
            if let Node::Folder(id) = node
                && depth + 1 < MAX_DEPTH
                && let Some(inside) = children.get(&Some(id))
            {
                stack.extend(inside.iter().rev().map(|n| (*n, depth + 1)));
            }
        }
        out
    }

    /// `folder` and every folder inside it.
    fn folders_within(&self, folder: FolderId) -> HashSet<FolderId> {
        let mut within = HashSet::from([folder]);
        // The list holds parents before or after their children: walked until nothing new.
        loop {
            let before = within.len();
            for p in &self.placed {
                if let (Node::Folder(id), Some(parent)) = (p.node, p.parent)
                    && within.contains(&parent)
                {
                    within.insert(id);
                }
            }
            if within.len() == before || within.len() > MAX_NODES {
                return within;
            }
        }
    }

    /// The notes in `node` (itself, or everything a folder holds, however deep).
    pub fn notes_within(&self, node: Node) -> Vec<NoteId> {
        match node {
            Node::Note(id) => vec![id],
            Node::Folder(folder) => {
                let within = self.folders_within(folder);
                self.placed
                    .iter()
                    .filter_map(|p| match (p.node, p.parent) {
                        (Node::Note(id), Some(parent)) if within.contains(&parent) => Some(id),
                        _ => None,
                    })
                    .collect()
            }
        }
    }

    /// The folder `place` puts a node into.
    fn parent_of_place(&self, place: Place) -> Result<Option<FolderId>, Refused> {
        match place {
            Place::Into(parent) => match parent {
                Some(id) if self.folder(id).is_none() => Err(Refused::Unknown),
                _ => Ok(parent),
            },
            Place::Before(next) | Place::After(next) => {
                let i = self.place_of(next).ok_or(Refused::Unknown)?;
                Ok(self.placed[i].parent)
            }
        }
    }

    /// `node` could be moved to `place` (as `Change::Move` would): read only, nothing
    /// copied — asked at every step of a drag.
    pub fn can_move(&self, node: Node, place: Place) -> bool {
        if !self.holds(node) {
            return false;
        }
        let Ok(parent) = self.parent_of_place(place) else { return false };
        match (node, parent) {
            (Node::Folder(id), Some(into)) => !self.is_within(into, id),
            _ => true,
        }
    }

    /// `folder` is `ancestor` or somewhere inside it (its parents walked up).
    fn is_within(&self, folder: FolderId, ancestor: FolderId) -> bool {
        let mut at = Some(folder);
        for _ in 0..=MAX_NODES {
            match at {
                Some(id) if id == ancestor => return true,
                Some(id) => at = self.parent(Node::Folder(id)),
                None => return false,
            }
        }
        false
    }

    /// `node`'s entry put at `place` (taken out first if it was placed).
    fn put(&mut self, node: Node, place: Place) -> Result<(), Refused> {
        let parent = self.parent_of_place(place)?;
        if let (Node::Folder(id), Some(into)) = (node, parent)
            && self.folders_within(id).contains(&into)
        {
            return Err(Refused::IntoItself);
        }
        if matches!(place, Place::Before(n) | Place::After(n) if n == node) {
            return Ok(());
        }
        if let Some(i) = self.place_of(node) {
            self.placed.remove(i);
        }
        let entry = Placed { node, parent };
        let at = match place {
            Place::Into(_) => self.placed.len(),
            Place::Before(next) => self.place_of(next).ok_or(Refused::Unknown)?,
            Place::After(next) => self.place_of(next).ok_or(Refused::Unknown)? + 1,
        };
        self.placed.insert(at.min(self.placed.len()), entry);
        Ok(())
    }

    /// `change` applied: the notebook as it is after it, or why it was refused (nothing
    /// changed then).
    pub fn apply(&mut self, change: Change) -> Result<(), Refused> {
        let mut next = self.clone();
        next.apply_in_place(change)?;
        *self = next;
        Ok(())
    }

    fn apply_in_place(&mut self, change: Change) -> Result<(), Refused> {
        match change {
            Change::AddNote { id, at } => {
                if self.holds(Node::Note(id)) {
                    return Err(Refused::Taken);
                }
                self.check_room()?;
                self.put(Node::Note(id), at)
            }
            Change::AddFolder { id, name, at } => {
                if self.folder(id).is_some() {
                    return Err(Refused::Taken);
                }
                self.check_room()?;
                let name = tidy_name(&name);
                if name.is_empty() {
                    return Err(Refused::EmptyName);
                }
                self.folders.push(Folder { id, name });
                self.put(Node::Folder(id), at)
            }
            Change::Move { nodes, to } => self.move_nodes(nodes, to),
            Change::RenameFolder { id, name } => {
                let name = tidy_name(&name);
                if name.is_empty() {
                    return Err(Refused::EmptyName);
                }
                let folder =
                    self.folders.iter_mut().find(|f| f.id == id).ok_or(Refused::Unknown)?;
                folder.name = name;
                Ok(())
            }
            Change::Remove { nodes, keep_contents } => {
                for node in nodes {
                    self.remove(node, keep_contents);
                }
                Ok(())
            }
            Change::Pin { id, pinned } => {
                if !self.holds(Node::Note(id)) {
                    return Err(Refused::Unknown);
                }
                self.pinned.retain(|p| *p != id);
                if pinned {
                    self.pinned.push(id);
                }
                Ok(())
            }
            Change::PutLabel(label) => self.put_label(label),
            Change::RemoveLabel(id) => {
                self.labels.retain(|l| l.id != id);
                Ok(())
            }
        }
    }

    /// `nodes` moved to `to`, each after the one before it: the order given is kept.
    fn move_nodes(&mut self, nodes: Vec<Node>, to: Place) -> Result<(), Refused> {
        let mut place = to;
        for node in nodes {
            if !self.holds(node) {
                return Err(Refused::Unknown);
            }
            self.put(node, place)?;
            place = match to {
                Place::Into(_) => to,
                Place::Before(_) | Place::After(_) => Place::After(node),
            };
        }
        Ok(())
    }

    /// `label` kept (its name tidied), in place of the one with its id or added; refused
    /// past [`MAX_LABELS`].
    fn put_label(&mut self, label: Label) -> Result<(), Refused> {
        let name = tidy_name(&label.name);
        if name.is_empty() {
            return Err(Refused::EmptyName);
        }
        let label = Label { name, ..label };
        let full = self.labels.len() >= MAX_LABELS;
        match self.labels.iter_mut().find(|l| l.id == label.id) {
            Some(kept) => *kept = label,
            None if full => return Err(Refused::Full),
            None => self.labels.push(label),
        }
        Ok(())
    }

    fn check_room(&self) -> Result<(), Refused> {
        if self.placed.len() >= MAX_NODES { Err(Refused::Full) } else { Ok(()) }
    }

    /// `node` taken out: a note (unpinned), a folder with what it holds or its contents
    /// lifted to where it was.
    fn remove(&mut self, node: Node, keep_contents: bool) {
        let Some(i) = self.place_of(node) else { return };
        let parent = self.placed[i].parent;
        match node {
            Node::Note(id) => {
                self.placed.remove(i);
                self.pinned.retain(|p| *p != id);
            }
            Node::Folder(id) if keep_contents => {
                // Its children take its place, in their order.
                let children: Vec<Placed> = self
                    .placed
                    .iter()
                    .filter(|p| p.parent == Some(id))
                    .map(|p| Placed { node: p.node, parent })
                    .collect();
                self.placed.retain(|p| p.parent != Some(id) && p.node != node);
                let at = i.min(self.placed.len());
                self.placed.splice(at..at, children);
                self.folders.retain(|f| f.id != id);
            }
            Node::Folder(id) => {
                let within = self.folders_within(id);
                let gone: HashSet<NoteId> = self.notes_within(node).into_iter().collect();
                self.placed.retain(|p| {
                    let inside = p.parent.is_some_and(|f| within.contains(&f));
                    !inside && p.node != node
                });
                self.folders.retain(|f| !within.contains(&f.id));
                self.pinned.retain(|p| !gone.contains(p));
            }
        }
    }

    /// A label removed from the catalog no longer counts on a note: `labels` without it.
    pub fn known_labels(&self, labels: &[LabelId]) -> Vec<LabelId> {
        labels.iter().copied().filter(|l| self.label(*l).is_some()).collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/notebook.rs"]
mod tests;
