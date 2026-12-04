//! What an action acts on, as every module sees it: where it was asked for (a menu's place,
//! a shortcut's) and its targets (the right-clicked entry, the tree's selection, the active
//! file), each with what is known of it — its facts. Whoever shows the targets (the tree, a
//! tab, the editor) builds it with what it knows (an entry's mark: absent, only here…);
//! modules add what only they know ([`ContextProvider`]: a remote project's excluded
//! paths…). Commands then decide from it whether they apply (`enabled`) and what they act
//! on (`run`): modules learn the context without knowing each other.

use std::path::{Path, PathBuf};

use crate::menus::MenuPlace;
use crate::needs::{TargetKind, kinds};

/// The facts known to every module (an entry's state in the tree); a module's own facts
/// are named after it (`remote.excluded`).
pub mod facts {
    /// Not on disk: known elsewhere (a remote project's file not brought yet).
    pub const ABSENT: &str = "entry.absent";
    /// Only here (never transferred).
    pub const ONLY_HERE: &str = "entry.only_here";
    /// Changed here since its last transfer.
    pub const CHANGED: &str = "entry.changed";
    /// Changed elsewhere since its last transfer.
    pub const BEHIND: &str = "entry.behind";
    /// Changed on both sides.
    pub const CONFLICT: &str = "entry.conflict";
}

/// One thing an action acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    pub is_dir: bool,
    /// What it is (a file, a folder, the project's root, a view, a module's own thing).
    pub kind: TargetKind,
    pub facts: Vec<&'static str>,
    /// A module's own thing's identity in its domain (a commit's hash, a table's name), its
    /// `path` where it belongs (the repository, the database's file): `None` for a file or a
    /// folder.
    pub id: Option<String>,
}

impl Target {
    /// A file or a folder of the disk.
    pub fn new(path: PathBuf, is_dir: bool) -> Self {
        let kind = if is_dir { kinds::FOLDER } else { kinds::FILE };
        Self { path, is_dir, kind, facts: Vec::new(), id: None }
    }

    /// A module's own thing: of `kind`, belonging at `path`, known by `id`.
    pub fn thing(kind: TargetKind, path: PathBuf, id: String) -> Self {
        Self { path, is_dir: false, kind, facts: Vec::new(), id: Some(id) }
    }

    /// The same target, of `kind` (the project's root, a view, a module's own).
    pub fn of_kind(self, kind: TargetKind) -> Self {
        Self { kind, ..self }
    }

    /// The fact of an entry's mark (none for an entry as it should be).
    pub fn with_mark(mut self, mark: workspace::Mark, absent: bool) -> Self {
        use workspace::Mark;
        let fact = match mark {
            _ if absent => Some(facts::ABSENT),
            Mark::None => None,
            Mark::Local => Some(facts::ONLY_HERE),
            Mark::Changed => Some(facts::CHANGED),
            Mark::Behind => Some(facts::BEHIND),
            Mark::Conflict => Some(facts::CONFLICT),
        };
        self.facts.extend(fact);
        self
    }

    pub fn has(&self, fact: &str) -> bool {
        self.facts.contains(&fact)
    }

    /// An entry of the disk (a file, a folder, the project's root): not a module's view in a
    /// tab, nor a module's own thing (a commit), whose path isn't a file to act on.
    pub fn of_disk(&self) -> bool {
        matches!(self.kind, kinds::FILE | kinds::FOLDER | kinds::ROOT)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionContext {
    pub place: MenuPlace,
    pub targets: Vec<Target>,
    /// The domain the menu is about, when it is one's own (its tool strip button's menu, a
    /// view of it): its whole-domain actions are offered there (`crate::Needs::global`).
    pub domain: Option<&'static str>,
}

impl ActionContext {
    pub fn new(place: MenuPlace, targets: Vec<Target>) -> Self {
        Self { place, targets, domain: None }
    }

    /// The menu is about `domain` (its own button's, one of its views).
    pub fn about(self, domain: &'static str) -> Self {
        Self { domain: Some(domain), ..self }
    }

    /// Nothing to act on (no file active, nothing selected).
    pub fn empty(place: MenuPlace) -> Self {
        Self::new(place, Vec::new())
    }

    /// The first target when it's a folder (as the tree knows it: the disk isn't asked).
    pub fn folder(&self) -> Option<&Path> {
        self.disk().filter(|t| t.is_dir).map(|t| t.path.as_path())
    }

    /// The first target when it's a file (as the tree knows it: the disk isn't asked).
    pub fn file(&self) -> Option<&Path> {
        self.disk().filter(|t| !t.is_dir).map(|t| t.path.as_path())
    }

    /// The first target's path (most actions take one): an entry of the disk only.
    pub fn path(&self) -> Option<&Path> {
        self.disk().map(|t| t.path.as_path())
    }

    /// The paths of the targets that are entries of the disk.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.targets.iter().filter(|t| t.of_disk()).map(|t| t.path.clone()).collect()
    }

    /// The first target, when it's an entry of the disk.
    fn disk(&self) -> Option<&Target> {
        self.targets.first().filter(|t| t.of_disk())
    }

    /// Adds `fact` to the target at `path` (a provider's).
    pub fn add(&mut self, path: &Path, fact: &'static str) {
        if let Some(target) = self.targets.iter_mut().find(|t| t.path == path)
            && !target.has(fact)
        {
            target.facts.push(fact);
        }
    }

    /// Some target has `fact`.
    pub fn any(&self, fact: &str) -> bool {
        self.targets.iter().any(|t| t.has(fact))
    }

    /// There are targets, and all have `fact`.
    pub fn all(&self, fact: &str) -> bool {
        !self.targets.is_empty() && self.targets.iter().all(|t| t.has(fact))
    }
}

/// A module's knowledge of the targets, added to every context built (a menu opening, a
/// shortcut): answered from what it holds — never waiting on the disk or the network.
pub trait ContextProvider: Send + Sync + std::fmt::Debug {
    /// Adds its facts to `context`'s targets (`project`: the open project — its identity,
    /// what a module keeps per project goes by it — and its root).
    fn add_facts(&self, project: Option<(kernel::ProjectId, &Path)>, context: &mut ActionContext);
}

#[cfg(test)]
#[path = "../tests/unit/context.rs"]
mod tests;
