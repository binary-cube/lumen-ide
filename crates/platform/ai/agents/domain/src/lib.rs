//! AI agents on the user's machine (Claude Code; later others), as the editor hosts them —
//! never as an agent of its own: what one of their sessions is, how a program is started
//! for one ([`Launch`]), and the port each agent's module implements ([`AgentProvider`]).
//!
//! Pure: what a session file says is read by the agent's module (on a worker); here only
//! the shapes every module agrees on, so that the sessions' panel, the graphical face and
//! the MCP server know no agent.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How a program is started: the program, its arguments, what's added to its environment,
/// where (`None`: the project's folder).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
}

impl Launch {
    /// `program` with `args`, in `cwd`.
    pub fn new(program: impl Into<String>, args: &[&str], cwd: Option<&Path>) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            env: Vec::new(),
            cwd: cwd.map(Path::to_path_buf),
        }
    }

    /// The command as a person would type it (shown, never run through a shell): each
    /// part with spaces quoted.
    pub fn display(&self) -> String {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|part| {
                if part.is_empty() || part.contains(char::is_whitespace) {
                    format!("\"{part}\"")
                } else {
                    part.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An agent found on the machine: where its program is, its version when it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentInstall {
    pub program: PathBuf,
    pub version: Option<String>,
}

/// One of an agent's sessions (a conversation it keeps on disk and can take up again).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSession {
    /// The agent's id ([`AgentProvider::id`]).
    pub agent: &'static str,
    /// The session's own id (what resuming it names).
    pub id: String,
    /// What it's called: the name given to it, else its first request, shortened.
    pub title: String,
    /// The folder it works in.
    pub folder: PathBuf,
    /// When it started and when it was last active (seconds since the epoch).
    pub started: Option<i64>,
    pub active: i64,
    /// The file it's kept in (shown, revealed; never written by the editor).
    pub file: Option<PathBuf>,
}

/// An agent on the machine, offered by its own module: the sessions' panel, the graphical
/// face and the MCP server reach it only through this. Every method that reads the disk or
/// runs a program is called on a worker, never on the UI thread.
pub trait AgentProvider: Send + Sync + Debug {
    /// Its id, saved in the settings and in [`AgentSession::agent`] (`claude`): never a
    /// name that could change.
    fn id(&self) -> &'static str;
    /// Its name, as shown (translated where it has words).
    fn name(&self) -> String;
    /// Its icon (one its module contributes).
    fn icon(&self) -> &'static str;
    /// On a worker: whether it's installed, and where.
    fn detect(&self) -> Option<AgentInstall>;
    /// Whether it was found the last time it was looked for ([`Self::detect`]): cheap, asked
    /// as a button is drawn.
    fn installed(&self) -> bool {
        true
    }
    /// On a worker: its sessions working in `root`, the most recently active first, at most
    /// `limit`.
    fn sessions(&self, root: &Path, limit: usize) -> Vec<AgentSession>;
    /// A new session in `root`.
    fn new_session(&self, root: &Path) -> Launch;
    /// `session` taken up again.
    fn resume(&self, session: &AgentSession) -> Launch;
    /// On a worker: how its graphical face's adapter (an Agent Client Protocol server)
    /// starts in `root`; `None`: it has none here (not installed).
    fn acp(&self, root: &Path) -> Option<Launch> {
        let _ = root;
        None
    }
    /// On a worker, once the session doesn't run (a running agent writes the title it keeps
    /// in memory over its files): session `id`, working in `folder`, named `title` in the
    /// agent's own files, as its own rename does. The title's already one line, its length
    /// bounded. `Err`: it can't be (no such session, not this agent's way).
    fn rename_session(&self, folder: &Path, id: &str, title: &str) -> Result<(), kernel::Failure> {
        let _ = (folder, id, title);
        Err(kernel::Failure::new(kernel::FailureKind::Denied)
            .detail("this agent's sessions can't be renamed"))
    }
    /// Whether its sessions can be renamed ([`Self::rename_session`]): cheap, asked as a
    /// menu is made.
    fn can_rename(&self) -> bool {
        false
    }
    /// On a worker: the commands that add the editor's MCP server (at `url`) to this agent's
    /// own configuration, in order (an old entry removed first); empty: it can't be
    /// configured so. `headers` is a shell command that prints, as a JSON object, the headers
    /// the agent sends (its token: never in these commands nor in the agent's files).
    fn mcp_setup(&self, url: &str, headers: &str) -> Vec<Launch> {
        let _ = (url, headers);
        Vec::new()
    }
    /// On a worker: how that adapter is installed (shown to the user, run in a terminal only
    /// on their word); `None`: no way known.
    fn acp_install(&self) -> Option<Launch> {
        None
    }
}

/// A load's agents, one per id (the last kept), in the order they came: whoever needs the
/// agents is given this list and never names their modules.
pub fn by_id(providers: Vec<Arc<dyn AgentProvider>>) -> Vec<Arc<dyn AgentProvider>> {
    let mut kept: Vec<Arc<dyn AgentProvider>> = Vec::with_capacity(providers.len());
    for provider in providers {
        kept.retain(|p| p.id() != provider.id());
        kept.push(provider);
    }
    kept
}

/// An agent the editor knows of but doesn't host yet: shown among the agents (greyed out,
/// with its icon) so it's known what will come; one an [`AgentProvider`] offers is that
/// provider's instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannedAgent {
    /// Its id, as its provider will have it (`codex`).
    pub id: &'static str,
    pub name: &'static str,
    /// Its icon (one its module contributes).
    pub icon: &'static str,
}

/// The agents not hosted yet among `planned` (one per id, the last kept): those no provider
/// of `providers` offers.
pub fn planned(
    planned: Vec<PlannedAgent>,
    providers: &[Arc<dyn AgentProvider>],
) -> Vec<PlannedAgent> {
    let mut kept: Vec<PlannedAgent> = Vec::with_capacity(planned.len());
    for agent in planned {
        kept.retain(|p| p.id != agent.id);
        kept.push(agent);
    }
    kept.retain(|p| providers.iter().all(|o| o.id() != p.id));
    kept
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
