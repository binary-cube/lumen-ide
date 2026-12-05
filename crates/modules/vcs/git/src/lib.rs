//! Git module: opens the project's repository (with gitoxide: no `git` installed needed,
//! Windows too), decorates the editor's documents (the gutter's changed lines, the blame
//! annotations: `decorations`) and shows the branch beside the project's name, and brings the Git menu: compare the active file with the last commit, with a
//! version from its history or with a branch, the blame annotations, commit, fetch / pull /
//! push, revert a change (or the gutter bar's menu), and the log with its graph. Its
//! button counts the working tree's changed files (read in the background as they change),
//! and opens its window: the Log and the Commit, fixed tabs. Conflicts (a rebase, a merge
//! stopped on them, here or in another program) are told, and listed in their own tab with
//! the operation's steps (continue, skip, abort).
//!
//! The commands only use the workbench port ([`WorkbenchHost`]) and the version control
//! use cases (`version_control::application`). Each piece loads when used: the views are made
//! when opened (the log reads its commits page by page, in the background) and let
//! everything go when their tab closes; the remote operations run in the background.
//! Without `git` installed, reading works and the operations that need it say so.

mod agent_tools;
mod application;
mod branches;
mod changes;
mod contributions;
mod decorations;
mod facts;
mod gutter_diff;
mod ignored;
mod local_time;
mod operation;
mod ref_menu;
mod refs_store;
mod stash;
mod stash_menu;
mod status;
mod switch;
mod sync;
mod views;
// The views and their parts, named as the crate's own (its files see them so).
use views::{
    branch_picker, changes_view, commit_view, conflicts_view, log_view, push_dialog, ref_dialog,
    stash_dialog, switch_dialog,
};

use std::path::Path;
use std::sync::Arc;

use command_model::{CommandId, CommandSpec, MenuAt, MenuSectionSpec, Requires, SubmenuSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::{t, tr};
use ui_components::{
    Dock, ToolContent, ToolWindow, ToolWindowProvider, Viewer, ViewerKind, ViewerProvider,
};
use version_control::application::{SyncOp, compare_with, file_history};
use version_control::{OperationStep, Repository, Revision, VcsProvider};
use workbench_model::{
    ActiveFile, ChoiceItem, ChoiceList, CommandContribution, CommandHandler, Completion,
    EVERYWHERE, GutterAction, GutterMark, MenuContribution, MenuPlace, MenuRow, Needs,
    ProjectService, ViewAction, WorkbenchHost, kinds,
};

/// What its views read of the project's files (a change compared): the Task Manager's disk
/// column, on the module's row.
pub(crate) static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("vcs.git"),
    name: "Git",
    description: "Lines changed since the last commit, comparisons with revisions and branches, blame, commits",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "git", ..extensions::ModuleInfo::BUILT_IN },
};

/// The pool the dialogs' git writes run on (a branch, a tag, a stash, a switch).
pub(crate) const WRITE_POOL: &str = "git-commit";

pub const COMPARE_HEAD: CommandId = CommandId("git.compare_head");
pub const COMPARE_REVISION: CommandId = CommandId("git.compare_revision");
pub const COMPARE_BRANCH: CommandId = CommandId("git.compare_branch");
pub const ANNOTATE: CommandId = CommandId("git.annotate");
pub const COMMIT: CommandId = CommandId("git.commit");
pub const FETCH: CommandId = CommandId("git.fetch");
pub const PULL: CommandId = CommandId("git.pull");
pub const PUSH: CommandId = CommandId("git.push");
pub const PUSH_TO: CommandId = CommandId("git.push_to");
pub const SHOW_LOG: CommandId = CommandId("git.log");
pub const SHOW_CHANGES: CommandId = CommandId("git.changes");
pub const REVERT_CHANGE: CommandId = CommandId("git.revert_change");
/// The actions of the change at the cursor (a click on a gutter bar).
pub const CHANGE_ACTIONS: CommandId = CommandId("git.change_actions");
/// The commit of the active line's annotation, in the log (a click on a blame annotation).
pub const ANNOTATED_COMMIT: CommandId = CommandId("git.annotated_commit");
pub const FILE_HISTORY: CommandId = CommandId("git.file_history");
pub const ROLLBACK: CommandId = CommandId("git.rollback");
pub const NEW_BRANCH: CommandId = CommandId("git.new_branch");
pub const RENAME_BRANCH: CommandId = CommandId("git.rename_branch");
pub const NEW_TAG: CommandId = CommandId("git.new_tag");
pub const SHOW_CONFLICTS: CommandId = CommandId("git.conflicts");
pub const CONTINUE_OPERATION: CommandId = CommandId("git.continue_operation");
pub const SKIP_OPERATION: CommandId = CommandId("git.skip_operation");
pub const ABORT_OPERATION: CommandId = CommandId("git.abort_operation");
/// The work put aside to switch branches brought back (the switch's notification).
pub const POP_SWITCH_STASH: CommandId = CommandId("git.pop_switch_stash");
pub const STASH: CommandId = CommandId("git.stash");
pub const SWITCH_BRANCH: CommandId = CommandId("git.switch_branch");

/// The menu bar's Git menu (its sections name it).
const MENU: &str = "git";

/// Git's domain (plan 108): its context menu's id, what its whole-repository rows need, and
/// what its views say they're about.
pub(crate) const DOMAIN: &str = "git";

/// A commit, as Git's views give it to the others' menus (plan 108): the repository's, by its
/// hash. Declared with an example ([`workbench_model::TargetKindSpec`]): the menus' matrix asks
/// every module what it offers on one.
pub const COMMIT_KIND: workbench_model::TargetKind = workbench_model::TargetKind("git.commit");

/// A commit of the repository at `root`, known by `hash`.
pub(crate) fn commit_target(root: std::path::PathBuf, hash: String) -> workbench_model::Target {
    workbench_model::Target::thing(COMMIT_KIND, root, hash)
}

/// A commit, as an example of its kind (made from nothing).
pub(crate) fn sample_commit() -> workbench_model::Target {
    commit_target("/repository".into(), "0123456789abcdef".into())
}

/// The menu bar's Git menu: its sections (the module's own, as its context menu groups
/// them) and Compare With ›.
const REPOSITORY: &str = "git.repository";
/// In Progress ›: the operation in progress' conflicts and steps.
const IN_PROGRESS: &str = "git.in_progress";
const OPERATION: &str = "git.operation";
const SYNC: &str = "git.sync";
const FILE: &str = "git.file";
const LINE: &str = "git.line";
const COMPARE_WITH: &str = "git.compare_with";
const COMPARE: &str = "git.compare";
/// Branches and Tags ›: New Branch…, Rename Branch…, New Tag….
const BRANCHES_AND_TAGS: &str = "git.branches_and_tags";
const BRANCHES: &str = "git.branches";
/// Where a command is in the Git menu: the repository's, its syncing, the file's, the
/// cursor's line.
fn menu_place(id: CommandId) -> Option<MenuAt> {
    let (section, order) = match id {
        COMMIT => (REPOSITORY, 10),
        SHOW_CHANGES => (REPOSITORY, 20),
        SHOW_LOG => (REPOSITORY, 30),
        STASH => (BRANCHES, 50),
        SHOW_CONFLICTS => (OPERATION, 10),
        CONTINUE_OPERATION => (OPERATION, 20),
        SKIP_OPERATION => (OPERATION, 30),
        ABORT_OPERATION => (OPERATION, 40),
        SWITCH_BRANCH => (BRANCHES, 5),
        NEW_BRANCH => (BRANCHES, 10),
        RENAME_BRANCH => (BRANCHES, 20),
        NEW_TAG => (BRANCHES, 30),
        PULL => (SYNC, 10),
        PUSH => (SYNC, 20),
        PUSH_TO => (BRANCHES, 40),
        FETCH => (SYNC, 30),
        ANNOTATE => (FILE, 10),
        FILE_HISTORY => (FILE, 20),
        ROLLBACK => (FILE, 40),
        COMPARE_HEAD => (COMPARE, 10),
        COMPARE_REVISION => (COMPARE, 20),
        COMPARE_BRANCH => (COMPARE, 30),
        REVERT_CHANGE => (LINE, 10),
        CHANGE_ACTIONS => (LINE, 20),
        ANNOTATED_COMMIT => (LINE, 30),
        _ => return None,
    };
    Some(MenuAt::new(section, order))
}

/// How many commits the history list shows at most.
const HISTORY: usize = 200;

#[derive(Debug, Default)]
pub struct GitModule;

impl Module for GitModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        self.contribute(ctx)
    }
}

/// Commits what the commit view has chosen (remappable; its key there, ⌘ / Ctrl+↵).
pub const COMMIT_NOW: CommandId = CommandId("git.commit_now");

/// Reads the log again (remappable; its key in the log, `r`).
pub const RELOAD_LOG: CommandId = CommandId("git.reload_log");

/// The Git menu in the editor's and the tree's right-click menus (`Git ›`) and behind the
/// tool strip's button (plan 108): what concerns the file chosen where there is one; the
/// repository's operations only where Git is the subject (its button, the project's root),
/// never on a file, a folder or another module's view.
fn git_menu() -> MenuContribution {
    const EDITOR: &[MenuPlace] = &[MenuPlace::Editor];
    // A file with a history: not one new to the repository, never added.
    const A_FILE: Needs = Needs::kinds(&[kinds::FILE]).not(&[facts::UNTRACKED]).one();
    // The editor's file, with a history (a blame, a change rolled back).
    const ITS_TEXT: Needs = A_FILE.places(EDITOR);
    // Files or folders with a history, one or many (the history of all of them).
    const PATHS: Needs = Needs::kinds(&[kinds::FILE, kinds::FOLDER]).not(&[facts::UNTRACKED]);
    const REPOSITORY: Needs = Needs::global(DOMAIN);
    MenuContribution {
        id: DOMAIN,
        label_key: "git.menu",
        icon: "git-branch",
        places: EVERYWHERE,
        rows: vec![
            MenuRow::Needs(SHOW_LOG, REPOSITORY),
            MenuRow::Needs(SHOW_CONFLICTS, REPOSITORY),
            MenuRow::Needs(COMMIT, REPOSITORY),
            MenuRow::Needs(NEW_BRANCH, REPOSITORY),
            MenuRow::Needs(NEW_TAG, REPOSITORY),
            MenuRow::Separator,
            MenuRow::Needs(ANNOTATE, ITS_TEXT),
            MenuRow::Needs(COMPARE_HEAD, A_FILE),
            MenuRow::Needs(COMPARE_REVISION, A_FILE),
            MenuRow::Needs(COMPARE_BRANCH, A_FILE),
            MenuRow::Needs(FILE_HISTORY, PATHS),
            MenuRow::Needs(REVERT_CHANGE, ITS_TEXT),
            MenuRow::Needs(ROLLBACK, ITS_TEXT),
            MenuRow::Separator,
            MenuRow::Needs(PULL, REPOSITORY),
            MenuRow::Needs(PUSH, REPOSITORY),
            MenuRow::Needs(PUSH_TO, REPOSITORY),
            MenuRow::Needs(FETCH, REPOSITORY),
        ],
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;

/// The `git`s running (fetch, pull, push, commit…): their CPU, memory and disk, with the
/// module's threads.
#[derive(Debug)]
struct GitPrograms;

impl workbench_model::ResourceReporter for GitPrograms {
    fn report(&self) -> Vec<workbench_model::ResourceUse> {
        let running = git::running();
        // No git running and no project to run it for: nothing to show.
        if running.is_empty() && !decorations::any_project() {
            return Vec::new();
        }
        let mut part =
            workbench_model::ResourceUse::new(i18n::t("tasks.git_programs"), MANIFEST.id.as_str());
        part.threads = vec!["git-status", "git-log", "git-commit"];
        part.group = workbench_model::resources::PROGRAMS;
        part.processes = running;
        part.detail = i18n::tr!("tasks.programs_detail", count = part.processes.len());
        // No actions: a git stopped midway leaves its `index.lock` (and a half-written
        // repository) behind.
        vec![part]
    }

    /// Its fetches, pulls and pushes running (asked about before closing).
    fn running(&self) -> Vec<workbench_model::RunningWork> {
        sync::running()
    }
}

/// A repository in memory, for the module's tests.
#[cfg(test)]
#[path = "../tests/unit/fake.rs"]
mod fake;
mod handlers;
pub use handlers::*;

/// The working tree on the local disk (the module's infrastructure): the one place it's named.
pub(crate) fn tree() -> vcs_git_domain::Tree {
    vcs_git_domain::Tree(std::sync::Arc::new(git::LocalTree { disk: &DISK }))
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();
