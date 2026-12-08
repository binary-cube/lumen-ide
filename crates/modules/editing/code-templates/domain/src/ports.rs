//! What the domain asks of the world: a place's template files (a repository: the disk today,
//! a team's store tomorrow, the domain unchanged).

use crate::template::{FileProblem, Scope};

/// Where templates are kept.
pub trait TemplateStore: Send + Sync {
    /// The files of `scope` (name, text), in their names' order, and those that couldn't be
    /// read (too long, not text). A place it doesn't have (no project): none.
    fn files(&self, scope: Scope) -> (Vec<(String, String)>, Vec<FileProblem>);

    /// File `file` (its name, its text) of `scope` written (made if new). `Err`: why it couldn't be (a
    /// place it doesn't have, a name that isn't a plain file's, the disk).
    fn write(&self, scope: Scope, file: (&str, &str)) -> Result<(), String>;

    /// File `file` of `scope` taken away (nothing left in it).
    fn remove(&self, scope: Scope, file: &str) -> Result<(), String>;
}
