//! What a rename needs: what is renamed and the ports answering for the project (its files,
//! what a found name refers to, what a new name would clash with).

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::NameStyle;

/// Where a renamed symbol can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere in the project (a class, a function, a method, a CSS class…).
    Project,
    /// Only in `path`, within `range` (a local variable, a parameter).
    Local { path: PathBuf, range: Range<usize> },
}

/// What is renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameTarget {
    /// The name as written (`$total` for a PHP variable, `card` for a CSS class).
    pub name: String,
    pub style: NameStyle,
    pub scope: Scope,
    /// The file named after the symbol (a PHP class, PSR-4), renamed with it.
    pub file: Option<PathBuf>,
}

/// The project's files.
pub trait Sources {
    /// The project's root (paths are shown relative to it).
    fn root(&self) -> Option<&Path> {
        None
    }
    /// The files that may use the symbol (by language).
    fn candidates(&self) -> Vec<PathBuf>;
    /// A file's text: the editor's when it's open (unsaved changes included).
    fn read(&self, path: &Path) -> Option<String>;
}

/// What a name found in a file refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// The renamed symbol.
    Target,
    /// Another symbol with the same name: left alone.
    Other,
    /// Unknown (e.g. a method called on a value of unknown type).
    Unknown,
}

/// Says what a name at `range` of a file's `text` refers to.
pub trait Resolver {
    fn resolve(&self, path: &Path, text: &str, range: Range<usize>) -> Resolution;
}

/// Something already named like the new name, where the renamed symbol lives (another
/// function in the namespace, a method of the same class, a variable in the function…):
/// renaming would clash with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: PathBuf,
    /// 0-based.
    pub line: u32,
    /// The clashing line, trimmed (`function bla()`).
    pub line_text: String,
}

/// Finds what a new name would clash with (cheap: asked as the name is typed).
pub trait ConflictCheck {
    fn conflicts(&self, new_name: &str) -> Vec<Conflict>;
}

/// A rename ready to be planned on a background thread: what is renamed and the ports
/// answering for the project (snapshots: they don't borrow the editor).
#[derive(Clone)]
pub struct RenameContext {
    pub target: RenameTarget,
    pub sources: Arc<dyn Sources + Send + Sync>,
    pub resolver: Arc<dyn Resolver + Send + Sync>,
    pub conflicts: Arc<dyn ConflictCheck + Send + Sync>,
}

impl std::fmt::Debug for RenameContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenameContext").field("target", &self.target).finish_non_exhaustive()
    }
}
