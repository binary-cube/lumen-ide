//! What the Git module contributes as it activates.

use super::*;

impl GitModule {
    /// What the Git module contributes as it activates.
    pub(super) fn contribute(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its threads: their CPU counts on its row in the Task Manager.
        ctx.contribute(workbench_model::ModuleThreads(&[
            "git-status",
            "git-log",
            "git-commit",
            "git-input",
            "git-output",
            "git-conflicts",
        ]));
        ctx.contribute(workbench_model::ModuleCounters { disk: Some(&DISK), traffic: None });
        ctx.contribute::<Arc<dyn VcsProvider>>(Arc::new(GitProvider));
        // What Git knows of a menu's targets (plan 108): changed, new.
        ctx.contribute::<Arc<dyn workbench_model::ContextProvider>>(Arc::new(facts::GitFacts));
        // Its own things the others' menus may be asked about (plan 108): a commit.
        ctx.contribute(workbench_model::TargetKindSpec {
            kind: crate::COMMIT_KIND,
            sample: crate::sample_commit,
        });
        ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(GitPrograms));
        // The editor's changed lines and blame annotations, and the branch.
        ctx.contribute::<Arc<dyn workbench_model::LineDecorator>>(Arc::new(
            decorations::GitDecorator,
        ));
        ctx.contribute::<Arc<dyn workbench_model::ResourceReporter>>(Arc::new(
            decorations::DecorationsCost,
        ));
        // A click on a change bar: its actions (revert, compare).
        ctx.contribute(GutterAction { mark: GutterMark::Change, command: CHANGE_ACTIONS });
        // A click on an annotation: its commit in the log.
        ctx.contribute(GutterAction { mark: GutterMark::Annotation, command: ANNOTATED_COMMIT });
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(CommitProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(log_view::LogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(changes_view::ChangesProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(conflicts_view::ConflictsProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(ref_dialog::RefDialogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(push_dialog::PushDialogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(switch_dialog::SwitchDialogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(stash_dialog::StashDialogProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(branch_picker::BranchPickerProvider));
        // The top bar's branch: a list to switch it.
        ctx.contribute(workbench_model::TopBarLabelAction {
            command: SWITCH_BRANCH,
            tooltip: "git.switch_branch_tip",
        });
        // The changed files, followed per project (the button's count, the Changes tab).
        ctx.contribute::<Arc<dyn ProjectService>>(Arc::new(status::ChangesService));
        let keyed = |id, label, icon, keys: &'static [&'static str], handler| CommandContribution {
            spec: CommandSpec { id, label, menu: None, shortcuts: keys },
            icon: Some(icon),
            handler,
        };
        let command = |id, label, icon, handler: Arc<dyn CommandHandler>| {
            keyed(id, label, icon, &[], handler)
        };
        for contribution in [
            command(COMMIT, "Commit…", "git-commit", Arc::new(OpenCommit)),
            keyed(PULL, "Pull", "arrow-down", &["CmdOrCtrl+T"], Arc::new(sync::Sync(SyncOp::Pull))),
            keyed(
                PUSH,
                "Push",
                "arrow-up",
                &["CmdOrCtrl+Shift+K"],
                Arc::new(sync::Sync(SyncOp::Push)),
            ),
            command(PUSH_TO, "Push…", "arrow-up", Arc::new(push_dialog::OpenPush)),
            command(FETCH, "Fetch", "download", Arc::new(sync::Sync(SyncOp::Fetch))),
            keyed(SHOW_LOG, "Show Git Log", "git-branch", &["Alt+9"], Arc::new(log_view::ShowLog)),
            command(SHOW_CHANGES, "Show Changes", "file-pen", Arc::new(ShowChanges)),
            keyed(
                REVERT_CHANGE,
                "Revert Change",
                "rotate-ccw",
                &["CmdOrCtrl+Alt+Z"],
                Arc::new(changes::RevertChange),
            ),
            command(
                CHANGE_ACTIONS,
                "Change Actions",
                "git-commit",
                Arc::new(changes::ChangeActions),
            ),
            command(
                ANNOTATED_COMMIT,
                "Show Annotated Commit",
                "git-commit",
                Arc::new(log_view::ShowAnnotatedCommit),
            ),
            command(FILE_HISTORY, "Show History", "clock", Arc::new(log_view::ShowFileHistory)),
            keyed(
                ROLLBACK,
                "Rollback…",
                "rotate-ccw",
                &["CmdOrCtrl+Alt+Shift+Z"],
                Arc::new(Rollback),
            ),
            command(COMPARE_HEAD, "Compare with Last Commit", "git-commit", Arc::new(CompareHead)),
            command(
                COMPARE_REVISION,
                "Compare with Revision…",
                "git-commit",
                Arc::new(ChooseRevision),
            ),
            command(COMPARE_BRANCH, "Compare with Branch…", "git-branch", Arc::new(ChooseBranch)),
            command(ANNOTATE, "Annotate with Git Blame", "file-pen", Arc::new(Annotate)),
            command(
                NEW_BRANCH,
                "New Branch…",
                "git-branch",
                Arc::new(ref_dialog::AskRef(ref_dialog::new_branch)),
            ),
            command(
                RENAME_BRANCH,
                "Rename Branch…",
                "file-pen",
                Arc::new(ref_dialog::AskRef(ref_dialog::rename_branch)),
            ),
            command(NEW_TAG, "New Tag…", "tag", Arc::new(ref_dialog::AskRef(ref_dialog::new_tag))),
            command(SHOW_CONFLICTS, "Resolve Conflicts…", "compare", Arc::new(ShowConflicts)),
            command(
                SWITCH_BRANCH,
                "Switch Branch…",
                "arrow-left-right",
                Arc::new(branch_picker::SwitchBranch),
            ),
            keyed(
                STASH,
                "Stash Changes…",
                "archive-down",
                &[],
                Arc::new(stash_dialog::StashChanges),
            ),
            command(
                POP_SWITCH_STASH,
                "Bring Back the Work Put Aside",
                "archive-up",
                Arc::new(switch::PopSwitchStash),
            ),
            command(
                CONTINUE_OPERATION,
                "Continue",
                "play",
                Arc::new(operation::Proceed(OperationStep::Continue)),
            ),
            command(
                SKIP_OPERATION,
                "Skip Commit",
                "arrow-right-to-line",
                Arc::new(operation::Proceed(OperationStep::Skip)),
            ),
            command(
                ABORT_OPERATION,
                "Abort",
                "rotate-ccw",
                Arc::new(operation::Proceed(OperationStep::Abort)),
            ),
        ] {
            let mut contribution = contribution;
            contribution.spec.menu = menu_place(contribution.spec.id);
            // A project in a repository; the file's (and its lines') a file on disk too.
            let file = [FILE, LINE, COMPARE]
                .iter()
                .any(|s| contribution.spec.menu.is_some_and(|m| m.section == *s));
            let requires: &'static [Requires] = if file {
                &[Requires::Project, Requires::Repository, Requires::FileOnDisk]
            } else {
                &[Requires::Project, Requires::Repository]
            };
            contribution.handler = workbench_model::Requiring::new(requires, contribution.handler);
            ctx.contribute(contribution);
        }
        // ⌘⇧K is the jetbrains preset's Push; vscode, zed and sublime have none (⌘⇧K deletes
        // the line).
        for preset in ["vscode", "zed", "sublime"] {
            ctx.contribute(command_model::bindings::PresetShortcuts {
                preset,
                command: PUSH,
                shortcuts: &[],
            });
        }
        ctx.contribute(command_model::TopMenuSpec {
            id: MENU,
            after: workbench_model::menus::bar::REFACTOR,
            label_key: "menu.git",
            label: "Git",
            icon: "git-branch",
        });
        for (id, order) in [(REPOSITORY, 10), (SYNC, 20), (FILE, 30), (LINE, 40)] {
            ctx.contribute(MenuSectionSpec::new(id, MENU, order));
        }
        ctx.contribute(SubmenuSpec {
            id: COMPARE_WITH,
            at: MenuAt::new(FILE, 30),
            label_key: "menu.compare_with",
            label: "Compare With",
            icon: Some("compare"),
        });
        ctx.contribute(MenuSectionSpec::new(COMPARE, COMPARE_WITH, 10));
        ctx.contribute(SubmenuSpec {
            id: BRANCHES_AND_TAGS,
            at: MenuAt::new(REPOSITORY, 40),
            label_key: "menu.git_branches_and_tags",
            label: "Branches and Tags",
            icon: Some("git-branch"),
        });
        ctx.contribute(MenuSectionSpec::new(BRANCHES, BRANCHES_AND_TAGS, 10));
        ctx.contribute(SubmenuSpec {
            id: IN_PROGRESS,
            at: MenuAt::new(REPOSITORY, 50),
            label_key: "menu.git_in_progress",
            label: "In Progress",
            icon: Some("compare"),
        });
        ctx.contribute(MenuSectionSpec::new(OPERATION, IN_PROGRESS, 10));
        ctx.contribute(git_menu());
        // What it offers the agents (through whichever MCP server runs).
        ctx.contribute(Arc::new(agent_tools::GitStatus) as Arc<dyn mcp::McpTool>);
        ctx.contribute(Arc::new(agent_tools::GitHeadText) as Arc<dyn mcp::McpTool>);
        // Its window at the bottom (shown in a repository): the Log and the Changes as its
        // first, fixed tabs, then the files' histories; its button opens it on the Log.
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(ToolWindow {
            id: "git",
            icon: "git-branch",
            title_key: "tooltip.git",
            dock: Dock::Bottom,
            // The last of its group: the strip's bottom corner.
            order: 30,
            strip_end: false,
            group: "",
            toggle: None,
            content: ToolContent::Views { command: SHOW_LOG.0, new: None },
        }));
        // Committing from the message (↵ makes a new line there).
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: COMMIT_NOW,
                label: "Commit Now",
                menu: None,
                shortcuts: &["CmdOrCtrl+Enter"],
            },
            icon: Some("git-commit"),
            handler: Arc::new(ViewAction { view: "git.commit", action: "commit" }),
        });
        // Reloading the log (its key never reached it at the bottom: it does now).
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: RELOAD_LOG,
                label: "Reload Log",
                menu: None,
                shortcuts: &["r"],
            },
            icon: None,
            handler: Arc::new(ViewAction { view: log_view::VIEW, action: "reload" }),
        });
        Ok(())
    }
}
