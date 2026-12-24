//! What the domain asks of the world: a place's template files (a repository: the disk today,
//! a team's store tomorrow, the domain unchanged).

use std::path::Path;

use kernel::Failure;

use crate::template::{FileProblem, Scope};

/// A templates' file to write: its name and its text.
#[derive(Debug, Clone, Copy)]
pub struct TemplateFile<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

/// Where templates are kept.
pub trait TemplateStore: Send + Sync {
    /// The files of `scope` (name, text), in their names' order, and those that couldn't be
    /// read (too long, not text). A place it doesn't have (no project): none.
    fn files(&self, scope: Scope) -> (Vec<(String, String)>, Vec<FileProblem>);

    /// File `file` (its name, its text) of `scope` written (made if new). `Err`: why it couldn't
    /// be (a place it doesn't have: `Missing`, a name that isn't a plain file's: `Invalid`, the
    /// disk's).
    fn write(&self, scope: Scope, file: TemplateFile<'_>) -> Result<(), Failure>;

    /// File `file` of `scope` taken away (nothing left in it).
    fn remove(&self, scope: Scope, file: &str) -> Result<(), Failure>;

    /// A file given from elsewhere (to be imported), read with the templates' limits. `Err`:
    /// why it couldn't be (`TooLarge`, `NotText`, the disk's).
    fn read_given(&self, path: &Path) -> Result<String, Failure>;

    /// Templates exported to `path` (`text`, made anew or written over).
    fn write_given(&self, path: &Path, text: &str) -> Result<(), Failure>;
}
