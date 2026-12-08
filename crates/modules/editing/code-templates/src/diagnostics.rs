//! What's wrong in a project's template files, told as diagnostics on its bus
//! (`DiagnosticsFound`): a file that can't be read, or a template that can't be used, gets
//! its error on its line in the editor (the others still work); a file mended or gone is
//! cleared. Told once per reading, at the service's poll (the UI thread).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use code_templates_domain::{FileProblem, Scope};
use kernel::EventBus;
use workbench_model::{Diagnostic, DiagnosticsFound, DiagnosticsScope, Severity};

/// The source the diagnostics are told under.
pub const SOURCE: &str = "code-templates";

/// Where a place's files are: the global templates' folder and the project's.
#[derive(Debug, Clone, Default)]
pub struct Folders {
    pub global: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

/// A project's template files' diagnostics: what was told, to clear it when mended.
#[derive(Debug)]
pub struct Reporter {
    root: PathBuf,
    folders: Folders,
    events: EventBus,
    /// The reading last told (its generation's number).
    seen: Option<u64>,
    told: BTreeSet<PathBuf>,
}

impl Reporter {
    /// The project at `root`'s, told on `events`.
    pub fn new((root, events): (&Path, &EventBus), folders: Folders) -> Self {
        Self {
            root: root.to_path_buf(),
            folders,
            events: events.clone(),
            seen: None,
            told: BTreeSet::new(),
        }
    }

    /// `problems` (as read by reading `reading`) told, once per reading: each broken file's
    /// errors, the files mended since cleared.
    pub fn report(&mut self, (reading, problems): (u64, &[(Scope, FileProblem)])) {
        if self.seen.replace(reading) == Some(reading) {
            return;
        }
        let found = found(problems, (&self.folders, &self.root));
        for gone in self.told.iter().filter(|p| !found.contains_key(*p)) {
            self.publish(gone.clone(), Vec::new());
        }
        self.told = found.keys().cloned().collect();
        for (path, diagnostics) in found {
            self.publish(path, diagnostics);
        }
    }

    fn publish(&self, path: PathBuf, diagnostics: Vec<Diagnostic>) {
        let scope = DiagnosticsScope::File(path);
        self.events.publish(&DiagnosticsFound { source: SOURCE.to_owned(), scope, diagnostics });
    }
}

/// Each broken file's diagnostics, by its path (relative to `root` when it's in the project,
/// else where it is).
pub fn found(
    problems: &[(Scope, FileProblem)],
    (folders, root): (&Folders, &Path),
) -> BTreeMap<PathBuf, Vec<Diagnostic>> {
    let mut found: BTreeMap<PathBuf, Vec<Diagnostic>> = BTreeMap::new();
    for (scope, problem) in problems {
        let dir = match scope {
            Scope::Global => folders.global.as_ref(),
            Scope::Project => folders.project.as_ref(),
            Scope::BuiltIn => None,
        };
        let Some(dir) = dir else { continue };
        let full = dir.join(&problem.file);
        let path = full.strip_prefix(root).map_or_else(|_| full.clone(), Path::to_path_buf);
        let line = u32::try_from(problem.line.saturating_sub(1)).unwrap_or(u32::MAX);
        found.entry(path.clone()).or_default().push(Diagnostic {
            path,
            line,
            column: None,
            end: None,
            severity: Severity::Error,
            message: problem.message.clone(),
            source: SOURCE.to_owned(),
            rule: None,
        });
    }
    found
}

#[cfg(test)]
#[path = "../tests/unit/diagnostics.rs"]
mod tests;
