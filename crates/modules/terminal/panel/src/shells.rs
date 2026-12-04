//! The shells: their views made for the terminal's tabs, and what they cost and run, told to the Task Manager.

use super::*;

/// The Task Manager's action closing a session.
pub(crate) const CLOSE_SESSION: &str = "close-session";

/// The shells' views, and what they cost.
#[derive(Debug)]
pub(crate) struct Shells;

impl ViewerProvider for Shells {
    fn id(&self) -> &'static str {
        VIEWER
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(TerminalView::new()))
    }
}

impl workbench_model::ResourceReporter for Shells {
    fn report(&self) -> Vec<workbench_model::ResourceUse> {
        let count = view::LIVE.load(Ordering::Relaxed);
        let shells = view::shell_pids();
        // No session: nothing to show (the row would say only that).
        let asleep = ui_components::sleep::asleep_count(sleep::SESSIONS.id);
        if count == 0 && shells.is_empty() && asleep == 0 {
            return Vec::new();
        }
        let mut part =
            workbench_model::ResourceUse::new(i18n::t("tasks.terminal"), MANIFEST.id.as_str());
        part.threads = vec!["PTY reader", "pty-"];
        part.group = workbench_model::resources::TERMINALS;
        part.detail = i18n::tr!("tasks.terminal_detail", count = count);
        // Its sleeping sessions said too (their programs stopped: no row of their own).
        if asleep > 0 {
            let sleeping = i18n::tr!("tasks.terminal_asleep", count = asleep);
            part.detail = format!("{} · {sleeping}", part.detail);
        }
        // Each program another module runs called by its tab (two sessions told apart).
        part.process_titles = view::program_titles();
        // The shells, and what runs in them.
        part.processes = shells;
        // Each one's project, said on its row (the part is every project's).
        part.process_projects = view::shell_projects();
        // Each session can be closed (asked first: what runs in it ends).
        part.actions = part
            .processes
            .iter()
            .map(|pid| {
                workbench_model::PartAction::new(
                    CLOSE_SESSION,
                    workbench_model::ActionKind::Close,
                    workbench_model::ActionTarget::Process(*pid),
                )
                .confirmed()
            })
            .collect();
        vec![part]
    }

    /// The shells with a program running in them (not those at their prompt): what closes
    /// with them is lost, so asked first; stopped by closing the session.
    fn running(&self) -> Vec<workbench_model::RunningWork> {
        let shells = view::SHELLS.lock().map(|s| s.clone()).unwrap_or_default();
        running_programs(&shells)
    }

    /// A session closed: its view ends, its tab and its shell with it.
    fn act(
        &self,
        _part: &workbench_model::PartRef,
        action: &str,
        target: workbench_model::ActionTarget,
    ) -> workbench_model::ActOutcome {
        match (action, target) {
            (CLOSE_SESSION, workbench_model::ActionTarget::Process(pid))
                if view::close_shell(pid) =>
            {
                workbench_model::ActOutcome::Done
            }
            _ => workbench_model::ActOutcome::Unsupported,
        }
    }
}

/// The programs running in `shells` (each one's foreground, asked now), as work a closing
/// would stop.
pub(crate) fn running_programs(shells: &[view::Shell]) -> Vec<workbench_model::RunningWork> {
    use terminal_session::history::Foreground;
    use workbench_model::running::{StopVia, WorkKind};
    let part = workbench_model::PartRef {
        owner: MANIFEST.id.as_str().to_owned(),
        name: i18n::t("tasks.terminal"),
        project: None,
    };
    shells
        .iter()
        .filter_map(|shell| {
            let watch = shell.watch.as_ref()?;
            let Foreground::Program(age) = watch.foreground() else { return None };
            let program = watch.program();
            let title = program
                .clone()
                .or_else(|| watch.title())
                .unwrap_or_else(|| i18n::t("running.terminal_program"));
            let mut work = workbench_model::RunningWork::new(
                (WorkKind::Program, title),
                (MANIFEST.id.as_str(), shell.project, workbench_model::StopImpact::LosesWork),
            );
            // The shell's title says more (the command line), when the program is named.
            work.detail = watch
                .title()
                .filter(|t| program.as_ref().is_some_and(|p| t != p))
                .unwrap_or_else(|| i18n::t("running.terminal_detail"));
            work.since = std::time::Instant::now().checked_sub(age);
            work.stop = Some(StopVia {
                part: part.clone(),
                action: CLOSE_SESSION,
                target: workbench_model::ActionTarget::Process(shell.pid),
            });
            Some(work)
        })
        .collect()
}

/// The next shell's tab title in `project`: "Local", "Local (2)"… — past every shell open
/// in it (reopened ones included), from 1 again once all are closed; another project's
/// shells don't count.
pub(crate) fn next_title(project: Option<kernel::ProjectId>) -> String {
    let live = view::live_in(project) as u32;
    let n = NUMBER.lock().map_or(live + 1, |mut all| {
        // A project without shells starts from 1 again: its number isn't kept.
        all.retain(|p, _| *p == project || view::live_in(*p) > 0);
        let last = all.entry(project).or_default();
        if live == 0 {
            *last = 0;
        }
        *last = (*last).max(live) + 1;
        *last
    });
    match n {
        1 => i18n::t("terminal.local"),
        n => i18n::tr!("terminal.local_n", n = n),
    }
}

/// One of its window's switches: the setting as it stands, turned the other way.
pub(crate) struct Switch(pub(crate) &'static Setting<bool>);

impl CommandHandler for Switch {
    fn switched(&self, host: &dyn WorkbenchHost) -> Option<bool> {
        Some(host.user_settings().map_or_else(|| self.0.default_value(), |s| s.get(self.0)))
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        settings::flip(user, self.0);
        true
    }
}

/// [`SLEEP_ON`]: idle sessions put to sleep from now on.
pub(crate) struct SleepOn;

impl CommandHandler for SleepOn {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(user) = host.user_settings() else { return false };
        settings::enable_sleep(user);
        true
    }
}

/// [`SETTINGS`]: the settings, at its page.
pub(crate) struct OpenSettings;

impl CommandHandler for OpenSettings {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        host.open_settings_page("terminal")
    }
}

/// Another shell, in the project's directory (or the active file's), its window shown.
pub(crate) struct NewShell;

impl CommandHandler for NewShell {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let cwd = host
            .project_root()
            .or_else(|| host.active_file().and_then(|f| f.path.parent().map(Path::to_path_buf)));
        let project = host.project_id();
        let title = next_title(project);
        let root = host.project_root();
        let start = TerminalStart { cwd, project, root, ..TerminalStart::default() };
        host.show_in_panel((TOOL, &title), (EXTENSION, &start))
    }
}
