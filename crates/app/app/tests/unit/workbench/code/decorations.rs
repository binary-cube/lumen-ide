//! The project's repository looked for again while it has none: `git init` (or a clone)
//! after the project opened is found as its folder is heard, or as the window is back.

use super::*;
use crate::workbench::tree::tests::{opened_with, support, until};

/// `git init` in `dir`, reading none of the machine's settings (a template, hooks, its
/// default branch): the branch is `start`.
fn git_init(dir: &Path) {
    let made = std::process::Command::new("git")
        .args(["-c", "init.defaultBranch=start", "init", "-q"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join(".no-config"))
        .status();
    assert!(made.is_ok_and(|s| s.success()), "git init in a scratch folder");
}

/// A project without a repository, opened through `watching`, its search for one over.
fn opened_without_repository(
    name: &str,
    watching: &crate::workbench::tests::FakeWatching,
) -> (Workbench, PathBuf) {
    let ports = Ports { watching: Arc::new(watching.clone()), ..Ports::local() };
    let (mut wb, dir) = opened_with(name, support(), ports);
    assert!(until(&mut wb, |wb| {
        wb.poll_decorations();
        wb.repository_known()
    }));
    assert!(workbench_model::WorkbenchHost::repository(&wb).is_none(), "no repository yet");
    (wb, dir)
}

/// The project's repository is found and its branch shown beside the project's name.
fn found_with_branch(wb: &mut Workbench) -> bool {
    until(wb, |wb| {
        wb.poll_decorations();
        workbench_model::WorkbenchHost::repository(wb).is_some()
            && wb.chrome.project_label.as_deref() == Some("start")
    })
}

/// A project opened without a repository finds the one made in its folder afterwards
/// (`git init`), as soon as the watcher hears the repository's folder: the repository is
/// the project's, its branch shown beside its name.
#[test]
fn a_repository_made_after_the_project_opened_is_found() {
    let watching = crate::workbench::tests::FakeWatching::default();
    let (mut wb, dir) = opened_without_repository("late-repository", &watching);
    git_init(&dir);
    watching.vcs_changed();
    assert!(found_with_branch(&mut wb), "the repository made afterwards was never found");
}

/// The same, unheard (the watcher silent): found when the window is back.
#[test]
fn a_repository_made_while_away_is_found_when_the_window_is_back() {
    let watching = crate::workbench::tests::FakeWatching::default();
    let (mut wb, dir) = opened_without_repository("late-repository-away", &watching);
    git_init(&dir);
    wb.refresh_vcs();
    assert!(found_with_branch(&mut wb), "the repository made while away was never found");
}
