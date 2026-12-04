//! The module's commands: showing the changes, the conflicts, a commit; comparing with a revision or a branch; the rollback; the annotations; the version control errors in the user's words.

use super::*;

/// The "Commit" view, in a tab.
#[derive(Debug)]
pub(crate) struct CommitProvider;

impl ViewerProvider for CommitProvider {
    fn id(&self) -> &'static str {
        "git.commit"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == commit_view::EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(commit_view::CommitView::default()))
    }
}

/// The Git tool window's "Changes" tab.
pub(crate) struct ShowChanges;

impl CommandHandler for ShowChanges {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        log_view::open_fixed_tabs(host);
        show_changes(host)
    }
}

/// The Changes tab shown (made if it isn't open). `false` without a repository.
pub(crate) fn show_changes(host: &mut dyn WorkbenchHost) -> bool {
    let (Some(repo), Some(project)) = (host.repository(), host.project_id()) else {
        return false;
    };
    let data = changes_view::ChangesData { project, repo, queries: host.queries() };
    let title = t("git.changes_tab");
    host.show_in_panel_keyed(
        log_view::TOOL,
        (changes_view::KEY, &title),
        (changes_view::EXTENSION, &data),
    )
}

/// The Commit tab shown (made if it isn't open): the commit screen with the repository's
/// places beside it. `false` without a repository.
pub(crate) fn show_commit(host: &mut dyn WorkbenchHost) -> bool {
    let Some(repo) = host.repository() else { return false };
    let data = commit_view::CommitData { repo, project: host.project_id(), docked: true };
    let title = t("git.commit_title");
    host.show_in_panel_keyed(
        log_view::TOOL,
        (commit_view::KEY, &title),
        (commit_view::EXTENSION, &data),
    )
}

/// The Git tool window's "Conflicts" tab (while there are conflicts or an operation is in
/// progress).
pub(crate) struct ShowConflicts;

impl CommandHandler for ShowConflicts {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        let Some(changes) = host.project_id().and_then(status::changes) else { return false };
        host.repository().is_some()
            && (changes.operation().is_some() || !changes.conflicted().is_empty())
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let (Some(repo), Some(project)) = (host.repository(), host.project_id()) else {
            return false;
        };
        log_view::open_fixed_tabs(host);
        let data = conflicts_view::ConflictsData { project, repo, queries: host.queries() };
        let title = t("git.conflicts_tab");
        host.show_in_panel_keyed(
            log_view::TOOL,
            (conflicts_view::KEY, &title),
            (conflicts_view::EXTENSION, &data),
        )
    }
}

pub(crate) struct OpenCommit;

impl CommandHandler for OpenCommit {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some()
    }

    /// The Git window's Commit tab (no longer a tab over the editor).
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        log_view::open_fixed_tabs(host);
        show_commit(host)
    }
}

/// Opens git repositories.
#[derive(Debug)]
pub(crate) struct GitProvider;

impl VcsProvider for GitProvider {
    fn id(&self) -> &'static str {
        "git"
    }

    fn open(&self, dir: &Path) -> Option<Arc<dyn Repository>> {
        git::GitRepository::discover(dir).map(|r| Arc::new(r) as Arc<dyn Repository>)
    }

    fn metadata_dir(&self) -> Option<&'static str> {
        Some(".git")
    }
}

/// The file a command acts on: the one its menu was opened on (a file in the project's
/// tree), else the active one.
pub(crate) fn target(host: &dyn WorkbenchHost) -> Option<std::path::PathBuf> {
    host.target_path().or_else(|| host.active_path())
}

/// `then` with the file a command acts on ([`target`]): the active one as the editor has it
/// (unsaved changes included), another open one the same, a closed one read on a worker
/// first (never on the UI thread). `false`: no file.
pub(crate) fn with_target_file(
    host: &mut dyn WorkbenchHost,
    then: impl FnOnce(&mut dyn WorkbenchHost, ActiveFile) + Send + 'static,
) -> bool {
    let Some(path) = target(host) else { return false };
    if let Some(file) = host.active_file().filter(|f| f.path == path) {
        then(host, file);
        return true;
    }
    let file = |path: std::path::PathBuf, text: String| ActiveFile {
        path,
        text: Arc::from(text),
        line: 0,
        cursor: 0,
        selection: None,
    };
    match host.file_text_later(&path) {
        workbench_model::FileText::Open(text) => then(host, file(path, text)),
        workbench_model::FileText::Read(read) => host.spawn(Box::new(move || {
            let text = read();
            Box::new(move |host: &mut dyn WorkbenchHost| match text {
                Some(text) => then(host, file(path, text)),
                None => host.notify(workbench_model::Notification::info(t("git.unreadable"))),
            }) as Completion
        })),
        workbench_model::FileText::Missing => return false,
    }
    true
}

/// The file a command acts on ([`target`]) compared with its version at `revision`
/// (called `label`).
pub(crate) fn compare(host: &mut dyn WorkbenchHost, revision: &Revision, label: &str) -> bool {
    let (revision, label) = (revision.clone(), label.to_owned());
    with_target_file(host, move |host, file| {
        compare_file(host, &file, (&revision, &label));
    })
}

/// `file` compared with its version at `revision`: the version read from the repository in
/// the background (never on the UI thread), the comparison opened once it's there.
pub(crate) fn compare_file(
    host: &mut dyn WorkbenchHost,
    file: &ActiveFile,
    (revision, label): (&Revision, &str),
) -> bool {
    let Some(repo) = host.repository() else { return false };
    let (path, text) = (file.path.clone(), Arc::clone(&file.text));
    let (revision, label) = (revision.clone(), label.to_owned());
    host.spawn(Box::new(move || {
        let input = compare_with((repo.as_ref(), &path), (&text, &revision, &label));
        Box::new(move |host: &mut dyn WorkbenchHost| {
            let Some(input) = input else {
                host.notify(workbench_model::Notification::info(t("git.not_in_repository")));
                return;
            };
            let name = kernel::paths::file_name(&path);
            host.compare(input, &format!("{name} ↔ {label}"));
        }) as Completion
    }));
    true
}

/// The name of the file a command acts on (the subject of the lists).
pub(crate) fn file_name(host: &dyn WorkbenchHost) -> String {
    target(host).map(|p| kernel::paths::file_name(&p)).unwrap_or_default()
}

/// Brings the active file back to its last commit (one undo step).
pub(crate) struct Rollback;

impl CommandHandler for Rollback {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        // The committed text first (in memory): without it, the file isn't asked for.
        let Some(base) = decorations::committed_text(host) else { return false };
        host.active_file().is_some_and(|file| *file.text != *base.replace("\r\n", "\n"))
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let (Some(file), Some(base)) = (host.active_file(), decorations::committed_text(host))
        else {
            return false;
        };
        let base = base.replace("\r\n", "\n");
        let done = host.edit_active(0..file.text.len(), &base);
        if done {
            host.notify(workbench_model::Notification::success(t("git.rolled_back")));
        }
        done
    }
}

/// Enabled when the project is in a repository and there's a file to act on (the menu's or
/// the active one).
pub(crate) fn applies(host: &dyn WorkbenchHost) -> bool {
    host.repository().is_some() && target(host).is_some()
}

/// [`applies`], and someone shows comparisons.
pub(crate) fn can_compare(host: &dyn WorkbenchHost) -> bool {
    applies(host) && workbench_model::presence::compare()
}

pub(crate) struct CompareHead;

impl CommandHandler for CompareHead {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        can_compare(host)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        compare(host, &Revision::Head, "HEAD")
    }
}

pub(crate) struct ChooseRevision;

impl CommandHandler for ChooseRevision {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        can_compare(host)
    }

    /// The history is read in the background (a long one takes a moment), then listed.
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(repo) = host.repository() else { return false };
        with_target_file(host, move |host, file| {
            host.spawn(Box::new(move || {
                let commits = file_history(repo.as_ref(), &file.path, HISTORY);
                Box::new(move |host: &mut dyn WorkbenchHost| show_history(host, file, commits))
                    as Completion
            }));
        })
    }
}

pub(crate) fn show_history(
    host: &mut dyn WorkbenchHost,
    file: ActiveFile,
    commits: Vec<version_control::Commit>,
) {
    if commits.is_empty() {
        host.notify(workbench_model::Notification::info(t("git.no_history")));
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let items = commits
        .iter()
        .map(|c| ChoiceItem {
            icon: "git-commit",
            label: c.summary.clone(),
            detail: format!("{} · {} · {}", c.short(), c.author, i18n::ago(now - c.time)),
        })
        .collect();
    let list = ChoiceList {
        title: t("git.compare_revision"),
        subject: kernel::paths::file_name(&file.path),
        icon: "git-commit",
        action: t("git.compare_action"),
        items,
    };
    host.choose(
        list,
        Box::new(move |i, host| {
            if let Some(c) = commits.get(i) {
                compare_file(host, &file, (&Revision::Named(c.id.clone()), c.short()));
            }
        }),
    );
}

pub(crate) struct ChooseBranch;

impl CommandHandler for ChooseBranch {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        can_compare(host)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(repo) = host.repository() else { return false };
        with_target_file(host, move |host, file| {
            host.spawn(Box::new(move || {
                let current = repo.branch();
                let branches: Vec<String> =
                    repo.branches().into_iter().filter(|b| Some(b) != current.as_ref()).collect();
                Box::new(move |host: &mut dyn WorkbenchHost| {
                    offer_branches(host, file, branches);
                }) as Completion
            }));
        })
    }
}

/// The other branches offered to compare `file` with (none: says so).
pub(crate) fn offer_branches(
    host: &mut dyn WorkbenchHost,
    file: ActiveFile,
    branches: Vec<String>,
) {
    if branches.is_empty() {
        host.notify(workbench_model::Notification::info(t("git.no_other_branch")));
        return;
    }
    let items = branches
        .iter()
        .map(|b| ChoiceItem {
            icon: "git-branch",
            label: b.clone(),
            detail: t("git.branch_detail"),
        })
        .collect();
    let list = ChoiceList {
        title: t("git.compare_branch"),
        subject: kernel::paths::file_name(&file.path),
        icon: "git-branch",
        action: t("git.compare_action"),
        items,
    };
    host.choose(
        list,
        Box::new(move |i, host| {
            if let Some(branch) = branches.get(i) {
                compare_file(host, &file, (&Revision::Named(branch.clone()), branch));
            }
        }),
    );
}

pub(crate) struct Annotate;

impl CommandHandler for Annotate {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        applies(host)
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        decorations::toggle_annotations(host)
    }
}

/// A version control error, for the user.
pub fn error_message(error: &version_control::VcsError) -> String {
    use version_control::VcsError;
    match error {
        VcsError::ToolMissing(tool) => tr!("git.tool_missing", tool = tool.as_str()),
        VcsError::NoRemote => t("git.no_remote"),
        VcsError::Authentication(message) => tr!("git.authentication", message = message.as_str()),
        VcsError::TimedOut => t("git.timed_out"),
        VcsError::Failed(message) => message.clone(),
        VcsError::Untrusted(_) => t("git.untrusted"),
    }
}
