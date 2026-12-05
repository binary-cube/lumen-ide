//! The Git log's commands: the log, a file's history, the annotated commit — each in the
//! Git window, whose first two tabs are always the Log and the Commit (fixed: made the
//! first time the window opens, in this order, before any history).

use super::*;

/// The Git window's fixed tabs: the Log, then the Commit. The Changes is no longer one (the
/// Commit screen shows the same, with staging): it opens on demand ("Show Changes").
const FIXED: &[workbench_model::FixedTab] = &[
    workbench_model::FixedTab { key: LOG_KEY, show: show_log },
    workbench_model::FixedTab { key: crate::views::commit_view::KEY, show: crate::show_commit },
];

/// The Git window's fixed tabs made if they aren't open yet (an open one is left as it is).
pub(crate) fn open_fixed_tabs(host: &mut dyn WorkbenchHost) {
    workbench_model::open_fixed_tabs(host, TOOL, FIXED);
}

/// The Git window's fixed tabs a session lacked (saved before one was fixed, or one not
/// made again), made behind the one shown: Log and Commit always there, nothing shown
/// changes.
pub(crate) fn add_missing_fixed_tabs(host: &mut dyn WorkbenchHost) {
    let Some(repo) = host.repository() else { return };
    if !host.in_panel(TOOL, LOG_KEY) {
        let data = LogData {
            repo: Arc::clone(&repo),
            path: None,
            commit: None,
            queries: host.queries(),
            reference: None,
            paths: Vec::new(),
        };
        host.add_to_panel_keyed(TOOL, (LOG_KEY, &t("git.log_tab")), (EXTENSION, &data));
    }
    if !host.in_panel(TOOL, crate::views::commit_view::KEY) {
        let data = crate::views::commit_view::CommitData {
            repo,
            project: host.project_id(),
            docked: true,
        };
        let title = t("git.commit_title");
        host.add_to_panel_keyed(
            TOOL,
            (crate::views::commit_view::KEY, &title),
            (crate::views::commit_view::EXTENSION, &data),
        );
    }
}

/// What a fixed tab made again at a start asks, once: the other fixed tabs there too.
pub(crate) fn missing_fixed_tabs() -> ui_components::ViewerAction {
    ui_components::ViewerAction::WithHost(ui_components::WithHost::once(add_missing_fixed_tabs))
}

/// The whole log shown (made if it isn't open). `false` without a repository.
fn show_log(host: &mut dyn WorkbenchHost) -> bool {
    show_log_of(host, None)
}

/// The log shown, `reference`'s history only when there's one (as chosen in its branches
/// pane), the Git window's other fixed tabs made too.
pub(crate) fn show_log_of(host: &mut dyn WorkbenchHost, reference: Option<String>) -> bool {
    let Some(repo) = host.repository() else { return false };
    let data = LogData {
        repo,
        path: None,
        commit: None,
        queries: host.queries(),
        reference,
        paths: Vec::new(),
    };
    host.show_in_panel_keyed(TOOL, (LOG_KEY, &t("git.log_tab")), (EXTENSION, &data))
}

impl CommandHandler for ShowFileHistory {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some() && !targets(host).is_empty()
    }

    /// The history of what the command acts on (the menu's targets, else the active file):
    /// one file's in a tab of its own (its versions compared there); a folder's, or several
    /// files' and folders', in the log with its Paths filter set (shown, cleared there).
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(repo) = host.repository() else { return false };
        let chosen = targets(host);
        let relative: Vec<(String, bool)> = chosen
            .iter()
            .filter_map(|(path, dir)| {
                version_control::relative_path(repo.root(), path).map(|p| (p, *dir))
            })
            .collect();
        if relative.is_empty() {
            host.notify(workbench_model::Notification::info(t("git.not_in_repository")));
            return false;
        }
        open_fixed_tabs(host);
        let queries = host.queries();
        if let [(path, false)] = relative.as_slice() {
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            let data = LogData {
                repo,
                path: Some(path.clone()),
                commit: None,
                queries,
                reference: None,
                paths: Vec::new(),
            };
            let title = tr!("git.file_history_tab", name = name.as_str());
            return host.show_in_panel((TOOL, &title), (EXTENSION, &data));
        }
        let title = match relative.as_slice() {
            [(path, _)] => {
                let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                tr!("git.file_history_tab", name = name.as_str())
            }
            many => tr!("git.paths_history_tab", count = many.len()),
        };
        let paths = relative.into_iter().map(|(p, _)| p).collect();
        let data = LogData { repo, path: None, commit: None, queries, reference: None, paths };
        host.show_in_panel((TOOL, &title), (EXTENSION, &data))
    }
}

/// What a history is asked of: the context's files and folders (the menu's, else the
/// active file), each with whether it's a folder.
fn targets(host: &dyn WorkbenchHost) -> Vec<(std::path::PathBuf, bool)> {
    let context = host.context();
    let listed: Vec<(std::path::PathBuf, bool)> = context
        .targets
        .iter()
        .filter(|t| t.id.is_none())
        .map(|t| (t.path.clone(), t.is_dir))
        .collect();
    if !listed.is_empty() {
        return listed;
    }
    crate::handlers::target(host).map(|p| (p, false)).into_iter().collect()
}

impl CommandHandler for ShowLog {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        open_fixed_tabs(host);
        show_log(host)
    }
}

impl CommandHandler for ShowAnnotatedCommit {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some() && crate::decorations::annotated_commit(host).is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let (Some(repo), Some(commit)) =
            (host.repository(), crate::decorations::annotated_commit(host))
        else {
            return false;
        };
        open_fixed_tabs(host);
        let data = LogData {
            repo,
            path: None,
            commit: Some(commit),
            queries: host.queries(),
            reference: None,
            paths: Vec::new(),
        };
        host.show_in_panel_keyed(TOOL, (LOG_KEY, &t("git.log_tab")), (EXTENSION, &data))
    }
}
