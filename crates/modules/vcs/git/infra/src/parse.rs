//! What git prints, read: the status and the staged files, a change's kind, a log entry, a commit's details, the counts between two points, an operation's arguments.

use super::*;

/// The commits reachable from `from` and not from `hidden`, counted up to the limit.
pub(super) fn count_between(
    repo: &gix::Repository,
    from: gix::ObjectId,
    hidden: gix::ObjectId,
) -> usize {
    repo.rev_walk([from])
        .with_hidden([hidden])
        .all()
        .map(|walk| walk.take(COUNT_LIMIT).filter(Result::is_ok).count())
        .unwrap_or(0)
}

/// A tree change as a changed file (directories left out).
pub(super) fn file_change(change: &gix::object::tree::diff::ChangeDetached) -> Option<FileChange> {
    use gix::object::tree::diff::ChangeDetached as Change;
    if change.entry_mode().is_tree() {
        return None;
    }
    let path = change.location().to_str_lossy().into_owned();
    let (state, old_path) = match change {
        Change::Addition { .. } => (FileState::Added, None),
        Change::Deletion { .. } => (FileState::Deleted, None),
        Change::Modification { .. } => (FileState::Modified, None),
        Change::Rewrite { source_location, copy, .. } => {
            let state = if *copy { FileState::Added } else { FileState::Renamed };
            (state, Some(source_location.to_str_lossy().into_owned()))
        }
    };
    Some(FileChange { path, old_path, state })
}

/// The entries of `git status --porcelain=v1 -z` (`XY path`, NUL-separated; a rename is
/// followed by its old path).
pub fn parse_status(output: &str) -> Vec<FileStatus> {
    let mut entries = output.split('\0').filter(|e| !e.is_empty());
    let mut found = Vec::new();
    while let Some(entry) = entries.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else { continue };
        let (x, y) = (code.as_bytes()[0], code.as_bytes()[1]);
        let state = match (x, y) {
            (b'?', b'?') => FileState::Untracked,
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => FileState::Conflicted,
            (b'R', _) | (b'C', _) => {
                // The old path follows.
                entries.next();
                FileState::Renamed
            }
            (b'D', _) | (_, b'D') => FileState::Deleted,
            (b'A', _) => FileState::Added,
            _ => FileState::Modified,
        };
        found.push(FileStatus { path: path.to_owned(), state });
    }
    found
}

/// `git status --porcelain=v1 -z`'s output, split by the staging area.
pub fn parse_staged(output: &str) -> Vec<StagedFile> {
    let state = |code: u8| match code {
        b'A' => Some(FileState::Added),
        b'D' => Some(FileState::Deleted),
        b'R' | b'C' => Some(FileState::Renamed),
        b'M' | b'T' => Some(FileState::Modified),
        _ => None,
    };
    let mut entries = output.split('\0').filter(|e| !e.is_empty());
    let mut found = Vec::new();
    while let Some(entry) = entries.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else { continue };
        let (x, y) = (code.as_bytes()[0], code.as_bytes()[1]);
        if matches!(x, b'R' | b'C') {
            // The old path follows.
            entries.next();
        }
        let (staged, unstaged) = match (x, y) {
            (b'?', b'?') => (None, Some(FileState::Untracked)),
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => {
                (None, Some(FileState::Conflicted))
            }
            _ => (state(x), state(y)),
        };
        found.push(StagedFile { path: path.to_owned(), staged, unstaged });
    }
    found
}

/// The index's stage holding `stage`'s version of a conflicted file.
pub(super) fn index_stage(stage: Stage) -> gix::index::entry::Stage {
    match stage {
        Stage::Base => gix::index::entry::Stage::Base,
        Stage::Ours => gix::index::entry::Stage::Ours,
        Stage::Theirs => gix::index::entry::Stage::Theirs,
    }
}

/// The `git` command doing `step` with an operation of `kind` (`None`: it has no such step).
/// A merge is continued by committing it (its prepared message kept).
pub fn operation_args(kind: OperationKind, step: OperationStep) -> Option<&'static [&'static str]> {
    use OperationKind::{ApplyMailbox, Bisect, CherryPick, Merge, Rebase, Revert};
    use OperationStep::{Abort, Continue, Skip};
    if !kind.allows(step) {
        return None;
    }
    Some(match (kind, step) {
        (Merge, Continue) => &["commit", "--no-edit"],
        (Merge, _) => &["merge", "--abort"],
        (Bisect, _) => &["bisect", "reset"],
        (Rebase, Continue) => &["rebase", "--continue"],
        (Rebase, Skip) => &["rebase", "--skip"],
        (Rebase, Abort) => &["rebase", "--abort"],
        (CherryPick, Continue) => &["cherry-pick", "--continue"],
        (CherryPick, Skip) => &["cherry-pick", "--skip"],
        (CherryPick, Abort) => &["cherry-pick", "--abort"],
        (Revert, Continue) => &["revert", "--continue"],
        (Revert, Skip) => &["revert", "--skip"],
        (Revert, Abort) => &["revert", "--abort"],
        (ApplyMailbox, Continue) => &["am", "--continue"],
        (ApplyMailbox, Skip) => &["am", "--skip"],
        (ApplyMailbox, Abort) => &["am", "--abort"],
    })
}

/// The blob id of `path` in commit `id`'s tree.
pub(super) fn blob_in(
    repo: &gix::Repository,
    id: gix::ObjectId,
    path: &str,
) -> Option<gix::ObjectId> {
    let commit = repo.find_commit(id).ok()?;
    let entry = commit.tree().ok()?.lookup_entry_by_path(path).ok()??;
    Some(entry.object_id())
}

/// Commit `id` (with `parents`) as the log shows it, if `filter` lets it through (`text`:
/// its text filter compiled).
pub(super) fn log_entry(
    (repo, labels): (&gix::Repository, &HashMap<gix::ObjectId, Vec<RefLabel>>),
    (filter, text): (&LogFilter, Option<&TextMatcher>),
    (id, parents): (gix::ObjectId, &[gix::ObjectId]),
) -> Option<LogEntry> {
    let commit = commit_info(repo, id)?;
    if !filter.keeps_every_commit() {
        let object = repo.find_commit(id).ok()?;
        let email =
            object.author().ok().map(|a| a.email.to_str_lossy().into_owned()).unwrap_or_default();
        let message = object.message_raw_sloppy().to_str_lossy().into_owned();
        if !filter.matches((text, &commit), (&email, &message))
            || (!filter.paths.is_empty()
                && !changes_any(repo, (id, parents.first()), &filter.paths))
        {
            return None;
        }
    }
    Some(LogEntry {
        commit,
        parents: parents.iter().map(ToString::to_string).collect(),
        refs: labels.get(&id).cloned().unwrap_or_default(),
    })
}

/// Commit `id` changed one of `paths` (a file, or anything in a folder) against its first
/// parent (`None`: a root commit, which adds them).
pub(super) fn changes_any(
    repo: &gix::Repository,
    (id, parent): (gix::ObjectId, Option<&gix::ObjectId>),
    paths: &[String],
) -> bool {
    let tree = |c: gix::ObjectId| repo.find_commit(c).ok()?.tree().ok();
    let Some(mine) = tree(id) else { return false };
    let theirs = parent.and_then(|p| tree(*p));
    let at = |tree: &gix::Tree<'_>, path: &str| {
        tree.lookup_entry_by_path(path).ok().flatten().map(|e| e.object_id())
    };
    paths.iter().any(|path| {
        let path = path.trim_end_matches('/');
        let here = at(&mine, path);
        let before = theirs.as_ref().and_then(|t| at(t, path));
        here != before
    })
}

pub(super) fn commit_info(repo: &gix::Repository, id: gix::ObjectId) -> Option<Commit> {
    let commit = repo.find_commit(id).ok()?;
    let author =
        commit.author().ok().map(|a| a.name.to_str_lossy().into_owned()).unwrap_or_default();
    let time = commit.time().map(|t| t.seconds).unwrap_or_default();
    let summary =
        commit.message().map(|m| m.summary().to_str_lossy().into_owned()).unwrap_or_default();
    Some(Commit { id: id.to_string(), author, time, summary })
}
