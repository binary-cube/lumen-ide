//! The `language-servers` module's domain: its models and rules, pure (only `kernel`, `reactive`
//! and the common domains). It holds nothing yet: the module has no rule of its own apart from its
//! views, and one added later has its place and its bounds here.

use std::io;
use std::path::{Path, PathBuf};

/// A folder moved: from where, to where, and how it went.
pub type Moved = (std::path::PathBuf, std::path::PathBuf, std::io::Result<()>);

/// What the module asks of the world outside it (the disk, programs): a port, answered by
/// the local system in its `infra/` (`language_servers_infra::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// `path`'s text.
    fn read_text(&self, path: &Path) -> io::Result<String>;
    /// `dir` made, with what's above it.
    fn make_dir(&self, dir: &Path) -> io::Result<()>;
    /// `dir` removed with what it holds (nothing there: done).
    fn remove_tree(&self, dir: &Path) -> io::Result<()>;
    /// `dir` removed if it's empty.
    fn remove_if_empty(&self, dir: &Path);
    /// What's in `dir` (none if it can't be read).
    fn entries(&self, dir: &Path) -> Vec<PathBuf>;
    /// Each folder of `from` moved into `to` (made if missing); one already there takes the
    /// versions it lacks, one by one.
    fn move_into(&self, from: &Path, to: &Path) -> Vec<Moved>;
    /// `path` is a file.
    fn is_file(&self, path: &Path) -> bool;
    /// `path` is a folder.
    fn is_dir(&self, path: &Path) -> bool;
    /// Something is at `path`.
    fn exists(&self, path: &Path) -> bool;
}
