//! The terminal's shell started: on a worker (a program's start, its PTY opened, are never
//! the UI thread's), taken at the next paint or poll; its session then set up as before.

use super::*;

/// The pool starting the shells.
const STARTING: &str = "terminal-start";

/// A shell's start, back from the worker: its session (or why it didn't start), the profile
/// it was started from and the grid's size then.
pub(super) type Started =
    (std::io::Result<pty::PtySession>, terminal_session::ShellProfile, TermSize);

impl TerminalView {
    /// The shell, started on the first paint (the waker and the size known then).
    pub(super) fn start(&mut self, waker: Option<std::sync::Arc<dyn Fn() + Send + Sync>>) {
        // Started on the worker since: taken now.
        if let Some(started) = self.starting.take() {
            self.started(started);
        }
        if self.session.is_some() || self.failed.is_some() || self.held || self.starting.is_busy() {
            return;
        }
        // The shell chosen in the settings (by default the user's own, a login shell).
        let profile = match &self.launch {
            Some(launch) => crate::config::launched(launch, self.cwd.clone()),
            None => {
                // In a project (opened at its root): its own history.
                let project = self._live.as_ref().and_then(|l| l.0).and(self.cwd.as_deref());
                crate::config::profile(&self.config(), self.cwd.clone(), project)
            }
        };
        let size = self.term_size();
        // Starting a program (a fork, the PTY opened) is the worker's: its first frame shows
        // the empty screen, as it does until the shell's first output anyway. Without a
        // window to wake (tests, snapshots), at once.
        let Some(waker) = waker else {
            let wake: kernel::Wake = std::sync::Arc::new(|| {});
            let session = pty::spawn(&profile, size, wake);
            self.started((session, profile, size));
            return;
        };
        self.starting.set_waker(&Some(std::sync::Arc::clone(&waker)));
        self.starting.start(STARTING, move || {
            let session = pty::spawn(&profile, size, waker);
            (session, profile, size)
        });
    }

    /// The shell started on the worker (or failed to): its session taken, or its failure
    /// shown.
    pub(super) fn started(&mut self, (session, profile, size): Started) {
        match session {
            Ok(session) => {
                let project = self.project;
                let watch = session.watch();
                self.watch.clone_from(&watch);
                // Noted for the next start, should the app end without stopping it (plan 83).
                if let Some(pid) = session.pid() {
                    let program = profile.program.as_deref().unwrap_or(&profile.name);
                    let agent = self.launch.is_some();
                    process::launched::shell(
                        (pid, program.as_ref()),
                        (profile.cwd.as_deref(), agent),
                    );
                }
                self.shell = session.pid().map(|pid| ShellPid::new(Shell { pid, project, watch }));
                if let Some(slot) = &self.renamed {
                    let project = {
                        let mut asked = asked(slot);
                        asked.pid = session.pid();
                        asked.started = Some(kernel::time::now());
                        asked.running = true;
                        asked.watch.clone_from(&self.watch);
                        asked.typed = false;
                        asked.project
                    };
                    if let Some(part) = &self.sleep {
                        let quiet = self.watch.clone().map(|w| {
                            Arc::new(WatchQuiet(w)) as Arc<dyn ui_components::sleep::Quiet>
                        });
                        part.started(quiet);
                    }
                    crate::sleep::tell_veto(slot);
                    // Its window asks soon how it resumes, quiet or not.
                    crate::sleep::follow_start(slot, project);
                }
                self.typed = 0;
                // A new session: the options and colors are told to it at its first paint; its
                // screen at the bottom, where the program goes on.
                self.options = None;
                self.smooth.reset();
                self.pending_scroll = 0;
                self.selection = None;
                self.answered = None;
                let mut session: Box<dyn TerminalSession> = Box::new(session);
                session.set_spill(pty::spill::store(self.root.as_deref()));
                self.session = Some(session);
                self.size = size;
                // Woken from a sleep: its last screen stays until the new one settles.
                self.resuming = std::mem::take(&mut self.asleep);
                if let Some(part) = &mut self.sleep {
                    part.waking(self.resuming);
                }
                if self.launch.is_some() {
                    let now = kernel::time::now();
                    self.settling = Some(Settling { started: now, last: now });
                }
            }
            Err(e) => {
                tracing::error!(error = %e, "the terminal didn't start");
                self.failed = Some(e.to_string());
                // Woken and not started: no longer asleep (its failure shows instead; no key
                // is taken to wake it, nobody's told it sleeps).
                self.asleep = false;
                self.held = false;
                if let Some(part) = &mut self.sleep {
                    part.waking(false);
                }
            }
        }
    }
}
