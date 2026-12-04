//! What Git knows of a menu's targets, said as facts (plan 108): a file changed in the
//! working tree, or new and never added. Read from the changes the module already keeps for
//! the project (its last `git status`), through a map the read makes on its worker: nothing is
//! asked of git, and nothing is built, when a menu opens. Until it's been read once, no fact is
//! said, and the rows that care show as they did before.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use version_control::{FileState, FileStatus};

use crate::status;

/// A file the working tree changed (edited, added, deleted, renamed, in conflict).
pub const CHANGED: &str = "git.changed";

/// A file new to the repository, never added: it has no history to compare with.
pub const UNTRACKED: &str = "git.untracked";

/// Git's facts of the targets.
#[derive(Debug)]
pub(crate) struct GitFacts;

impl workbench_model::ContextProvider for GitFacts {
    fn add_facts(
        &self,
        project: Option<(kernel::ProjectId, &Path)>,
        context: &mut workbench_model::ActionContext,
    ) {
        let Some((id, _)) = project else { return };
        let Some(lookup) = status::changes(id).and_then(|c| c.lookup()) else { return };
        for path in context.paths() {
            if let Some(fact) = lookup.fact_of(&path) {
                context.add(&path, fact);
            }
        }
    }
}

/// What the last status says of each file, by its path under the repository's root.
#[derive(Debug, Default)]
pub(crate) struct Lookup {
    /// The repository's working tree (the status's paths are under it).
    root: PathBuf,
    /// Each listed file's state, by its path in the repository.
    states: HashMap<PathBuf, FileState>,
}

impl Lookup {
    /// The map of `files` (a status of the repository at `root`).
    pub(crate) fn new(root: &Path, files: &[FileStatus]) -> Self {
        let states = files.iter().map(|f| (PathBuf::from(&f.path), f.state)).collect();
        Self { root: root.to_path_buf(), states }
    }

    /// What the status says of `path`: changed, new, or nothing (unchanged, or outside the
    /// repository).
    pub(crate) fn fact_of(&self, path: &Path) -> Option<&'static str> {
        let under = path.strip_prefix(&self.root).ok()?;
        Some(match self.states.get(under)? {
            FileState::Untracked => UNTRACKED,
            _ => CHANGED,
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/facts.rs"]
mod tests;
