//! A refactoring's plan applied to the window's files, and undone: as one batch of changes
//! (whoever follows the files takes them as one), what was done said, the index told of
//! the files changed. The rules are the refactor domain's; the window is reached through
//! [`RefactorWindow`] (its open tabs, its disk, its bus, its index), so nothing here knows
//! a tab.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use code_intelligence::{FileSymbols, LanguageIntelligence, SymbolIndex};
use refactor::Plan;
use refactor::applying::{Applied, ProjectFiles, Undo};
use workbench_model::Notification;

/// What a refactoring needs of the window it's applied in, beyond its files.
pub trait RefactorWindow: ProjectFiles {
    /// The project's bus (the batch, the refactoring announced there).
    fn events(&self) -> kernel::EventBus;
    /// Something told to the user (what was done, what was skipped).
    fn notify(&mut self, notification: Notification);
    /// `path` is a folder now (a renamed one: its indexed files follow).
    fn is_directory(&self, path: &Path) -> bool;
    /// The project's index.
    fn symbols(&self) -> Arc<RwLock<SymbolIndex>>;
    /// Every language's intelligence (an open file's declarations extracted from its text).
    fn intelligence(&self) -> Vec<Arc<dyn LanguageIntelligence>>;
    /// The open documents' declarations are to be read again (their text changed).
    fn symbols_changed(&mut self);
}

/// Applies `plan`'s chosen changes as one batch; what was done kept in `undo` (the last
/// refactoring's). Returns how many places changed; `Err`: nothing could be (the plan is
/// stale).
pub fn apply(
    window: &mut dyn RefactorWindow,
    plan: &Plan,
    undo: &mut Option<Undo>,
) -> Result<usize, String> {
    as_one_batch(window, |window| apply_plan(window, plan, undo))
}

/// Undoes the last refactoring (taken from `undo`) as one batch: the renames back, every
/// file's text as it was — except the files changed since (their work is kept): how many
/// those were.
pub fn undo(window: &mut dyn RefactorWindow, undo: &mut Option<Undo>) -> Option<usize> {
    let last = undo.take()?;
    as_one_batch(window, |window| {
        let undone = refactor::applying::undo_plan(last, window);
        for problem in &undone.problems {
            tracing::warn!(%problem, "a refactoring's change wasn't undone");
        }
        // What changed back (for the index): the files at their names again.
        reindex_changed(window, undone.files, &undone.renames);
        Some(undone.skipped)
    })
}

/// Runs `f` announced as one batch of changes: whoever follows the files (the index, the
/// checkers, Git, the local copy's uploads) waits for its end and takes them as one,
/// instead of reacting to each file.
fn as_one_batch<R>(
    window: &mut dyn RefactorWindow,
    f: impl FnOnce(&mut dyn RefactorWindow) -> R,
) -> R {
    let id = uuid::Uuid::new_v4().as_u128();
    let events = window.events();
    events.publish(&workspace::events::BulkChangeStarted { id });
    let result = f(window);
    events.publish(&workspace::events::BulkChangeEnded { id });
    result
}

fn apply_plan(
    window: &mut dyn RefactorWindow,
    plan: &Plan,
    kept: &mut Option<Undo>,
) -> Result<usize, String> {
    let applied = refactor::applying::apply_plan(plan, window);
    for problem in &applied.problems {
        tracing::warn!(%problem, "a refactoring's change wasn't made");
    }
    if applied.changed_nothing() {
        return Err(i18n::t("refactor.stale"));
    }
    let Applied { places, files, skipped, undo, .. } = applied;
    reindex_changed(window, undo.files(), undo.renames());
    let message = match undo.renames() {
        // A plain move: what moved.
        [(_, to)] if places == 0 => {
            let name = kernel::paths::file_name(to);
            i18n::tr!("refactor.moved", name = name.as_str())
        }
        _ => i18n::tr!("refactor.applied", places = places, files = files),
    };
    *kept = Some(undo);
    let notification = if skipped > 0 {
        Notification::warning(message).with_detail(i18n::tr!("refactor.skipped", count = skipped))
    } else {
        Notification::success(message)
    };
    window.notify(notification);
    Ok(places)
}

/// The refactored files: the open ones' declarations from their text at once, the others
/// announced (`RefactoringApplied`: the index takes them without waiting for quiet).
fn reindex_changed(
    window: &mut dyn RefactorWindow,
    files: Vec<PathBuf>,
    renames: &[(PathBuf, PathBuf)],
) {
    let symbols = window.symbols();
    // A moved folder: each indexed file in it, moved.
    let mut renamed = Vec::new();
    if let Ok(index) = symbols.read() {
        for (from, to) in renames {
            if !window.is_directory(to) {
                renamed.push((from.clone(), to.clone()));
                continue;
            }
            for (path, _) in index.files() {
                if let Some(new) = workspace::clipboard::moved_path(path, from, to) {
                    renamed.push((path.to_path_buf(), new));
                }
            }
        }
    }
    // Edited files under their name after the renames.
    let now = |path: &PathBuf| {
        renamed.iter().find(|(from, _)| from == path).map_or(path, |(_, to)| to).clone()
    };
    let changed: Vec<PathBuf> = files.iter().map(now).collect();
    // The open files were edited in their tabs (unsaved): their declarations from their
    // text, at once (a few files); the index reads the others from disk (and these once
    // saved) — it would read the old text for these.
    let open: Vec<(PathBuf, String)> =
        changed.iter().filter_map(|path| Some((path.clone(), window.open_text(path)?))).collect();
    // Extracted first: the index is locked only to put them in.
    let intelligence = window.intelligence();
    let extracted: Vec<(&PathBuf, FileSymbols)> = open
        .iter()
        .filter_map(|(path, text)| {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let intel = intelligence
                .iter()
                .find(|i| i.extensions().iter().any(|e| e.eq_ignore_ascii_case(ext)))?;
            let mut extracted = intel.extract(text);
            extracted.language = intel.language().to_string().into();
            Some((path, extracted))
        })
        .collect();
    if let Ok(mut index) = symbols.write() {
        for (path, extracted) in extracted {
            index.set_file(path, extracted);
        }
    }
    let unsaved = open.into_iter().map(|(path, _)| path).collect();
    window.symbols_changed();
    let event = refactor::events::RefactoringApplied { changed, unsaved, renamed };
    window.events().publish(&event);
}
