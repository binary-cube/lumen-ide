//! A file's changes as the commit view shows them, read in the background: its hunks, its
//! rows (a hunk's header, its lines), its lines colored, whether its hunks move one by one.
//! Made by the staging model's work, drawn by the view.

use vcs_git_domain::WorkingTree;
use version_control::staging::{DiffHunk, hunks};
use version_control::{FileState, Repository, Revision};

/// How many lines around a change a hunk shows.
const CONTEXT: usize = 3;
/// A file larger than this shows no hunks (it's still staged whole).
pub(crate) const MAX_DIFF_BYTES: usize = 4 * 1024 * 1024;

/// A row of the changes' pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiffRow {
    Hunk(usize),
    Line(usize, usize),
}

/// The selected file's changes, read in the background.
#[derive(Debug, Clone)]
pub(crate) struct FileDiff {
    pub(crate) path: String,
    pub(crate) staged: bool,
    pub(crate) hunks: Vec<DiffHunk>,
    pub(crate) rows: Vec<DiffRow>,
    /// Each hunk's lines, colored (empty: in the code's own color).
    pub(crate) colors: Vec<Vec<Vec<crate::application::syntax::Piece>>>,
    /// Its hunks can be moved one by one (a new, deleted or renamed file goes whole).
    pub(crate) partial: bool,
    /// Which reading of changes it is (never twice: what's kept for it, its wrapped rows,
    /// is never taken for another's).
    pub(crate) id: u64,
}

/// The changes' readings counted (each [`FileDiff`]'s id).
// process-wide: ids unique within the process.
static READINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A new reading's id.
pub(crate) fn reading_id() -> u64 {
    READINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl FileDiff {
    /// `path`'s changes when they couldn't be read: none (a new reading of its own).
    pub(crate) fn none(path: String, staged: bool) -> Self {
        let (hunks, rows, colors) = (Vec::new(), Vec::new(), Vec::new());
        Self { path, staged, hunks, rows, colors, partial: false, id: reading_id() }
    }
}

/// The text of a file on disk: empty if it's gone, `None` if it can't be shown (too large,
/// not text).
fn working_text(tree: &dyn WorkingTree, file: &std::path::Path) -> Option<String> {
    let Some(size) = tree.size(file) else { return Some(String::new()) };
    if usize::try_from(size).map_or(true, |len| len > MAX_DIFF_BYTES) {
        return None;
    }
    tree.read(file)
}

/// Which file's changes are read, and how it stands.
pub(crate) struct DiffAsked {
    pub path: String,
    /// Staged (from the last commit to the staging area) or not (from there to the file).
    pub staged: bool,
    pub state: Option<FileState>,
}

/// `path`'s changes, staged (from the last commit to the staging area) or not (from there to
/// the file on disk). A file too large or not text has no hunks.
pub(crate) fn read_diff(
    (repo, tree): (&dyn Repository, &dyn WorkingTree),
    asked: DiffAsked,
) -> FileDiff {
    let DiffAsked { path, staged, state } = asked;
    let old = repo.text_at(if staged { &Revision::Head } else { &Revision::Index }, &path);
    let new = if staged {
        Some(repo.text_at(&Revision::Index, &path).unwrap_or_default())
    } else {
        working_text(tree, &repo.root().join(&path))
    };
    let old = old.unwrap_or_default();
    let (found, colors) = match new {
        Some(new) if old.len().max(new.len()) <= MAX_DIFF_BYTES => {
            let found = hunks(&old, &new, CONTEXT);
            let colors = super::syntax::color_hunks(&path, (&old, &new), &found);
            (found, colors)
        }
        _ => (Vec::new(), Vec::new()),
    };
    let mut rows = Vec::new();
    for (h, hunk) in found.iter().enumerate() {
        rows.push(DiffRow::Hunk(h));
        rows.extend((0..hunk.lines.len()).map(|l| DiffRow::Line(h, l)));
    }
    let partial = state == Some(FileState::Modified);
    FileDiff { path, staged, hunks: found, rows, partial, colors, id: reading_id() }
}
