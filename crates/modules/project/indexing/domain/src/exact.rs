//! Every occurrence of what's searched, as the field's options ask (`Cc`, `W`, `.*`): the
//! project's files (in the folder searched in) read in the background and matched line by
//! line, sent in batches as they're found, at most [`LIMIT`]. A newer search stops this one;
//! so does dropping it (the view closed).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use document::{LineMatch, Matcher};
use workbench_model::ProjectQueries;
use workspace::{FileFilter, FileMask};

/// The occurrences listed at most (past them, the search says there are more).
pub const LIMIT: usize = 2000;
/// The lines found sent together (fewer wakes of the window).
const BATCH: usize = 64;

/// An exact search's state: still reading the files; stopped at its limit (there are more).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactState {
    pub done: bool,
    pub capped: bool,
}

/// The files searched: under a folder (relative, without a trailing `/`; `None`: all of
/// them), those a mask keeps.
#[derive(Debug, Clone, Default)]
pub struct Files {
    pub under: Option<String>,
    pub mask: FileMask,
}

/// A line found: its file (relative, with `/`) and the line with its matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: String,
    pub line: LineMatch,
}

/// A search to run: in the project's `files`, every match of `matcher`, until `stop`.
pub struct Scan {
    pub queries: Arc<dyn ProjectQueries>,
    pub matcher: Matcher,
    pub files: Files,
    pub stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for Scan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scan").field("files", &self.files).finish_non_exhaustive()
    }
}

impl Scan {
    /// The files read in order, the lines found handed to `found` in batches as they fill:
    /// whether it stopped at [`LIMIT`] (`None`: stopped, or `found` refused more).
    pub fn run(self, mut found: impl FnMut(Vec<Found>) -> bool) -> Option<bool> {
        let Self { queries, matcher, files, stop } = self;
        let root = queries.root();
        let filter = FileFilter { extensions: &[], dependencies: false, under: files.under };
        let (mut batch, mut total) = (Vec::new(), 0);
        for path in queries.files(&filter) {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let Ok(relative) = path.strip_prefix(&root) else { continue };
            let name = relative_name(relative);
            if !files.mask.accepts(&name) {
                continue;
            }
            let Some(text) = queries.read_source(relative) else { continue };
            for line in matcher.lines_matching(&text, LIMIT - total) {
                total += line.ranges.len();
                batch.push(Found { path: name.clone(), line });
            }
            if batch.len() >= BATCH && !found(std::mem::take(&mut batch)) {
                return None;
            }
            if total >= LIMIT {
                break;
            }
        }
        if !batch.is_empty() && !found(batch) {
            return None;
        }
        Some(total >= LIMIT)
    }
}

/// What every occurrence is replaced with: the lines found and what found them, the text put
/// in (a regular expression's `$1`, `${name}` filled in when `regex`), the files' root.
#[derive(Clone, Copy)]
pub struct Replace<'a> {
    pub found: &'a [Found],
    pub matcher: &'a Matcher,
    pub with: &'a str,
    pub regex: bool,
    pub root: &'a Path,
}

impl std::fmt::Debug for Replace<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Replace").field("found", &self.found.len()).finish_non_exhaustive()
    }
}

/// The places found as a refactoring's plan: each occurrence replaced, checked again before
/// it's written (the text may have changed since), undone as any refactoring.
pub fn replace_plan(replace: &Replace<'_>) -> refactor::Plan {
    let Replace { found, matcher, with, regex, root } = *replace;
    let mut plan = refactor::Plan::default();
    for f in found {
        let path = root.join(&f.path);
        if plan.files.last().is_none_or(|last| last.path != path) {
            plan.files.push(refactor::FilePlan { path, occurrences: Vec::new() });
        }
        let Some(file) = plan.files.last_mut() else { continue };
        let line = &f.line;
        for range in &line.ranges {
            let Some(original) = line.text.get(range.clone()) else { continue };
            file.occurrences.push(refactor::Occurrence {
                range: line.start + range.start..line.start + range.end,
                original: original.to_owned(),
                replacement: matcher.replacement(original, with, regex),
                certainty: refactor::Certainty::Certain,
                chosen: true,
                line: line.line,
                line_text: line.text.clone(),
                in_line: range.clone(),
            });
        }
    }
    plan
}

/// A path relative to the project, with `/` (on Windows too).
fn relative_name(relative: &Path) -> String {
    relative.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "../tests/unit/exact.rs"]
mod tests;
