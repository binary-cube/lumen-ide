//! The sessions' read as a model (the component rule): the read asked (for how many) and
//! the one going, and what it found last.
//!
//! Reading is its effect, on the `agent-sessions` pool: each agent looks for itself again,
//! lists its sessions in the project, the project's favorites are found among them (or
//! marked missing). A newer read replaces one not begun, an older answer is let go; one that
//! falls answers what was found before, so the panel never stays loading.

use std::path::PathBuf;
use std::sync::Arc;

use agents::{AgentProvider, AgentSession};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool the sessions are read on.
const POOL: &str = "agent-sessions";
/// How many sessions a search (or a favorite looked for) reads through.
pub(crate) const SEARCHED: usize = 1_000;

/// A read asked: of which agents' sessions, in which folder, how many, for which project
/// (its favorites).
#[derive(Clone)]
pub struct ReadAsked {
    pub agents: Vec<Arc<dyn AgentProvider>>,
    pub root: PathBuf,
    pub limit: usize,
    pub project: Option<kernel::ProjectId>,
}

/// What a read found: the sessions (newest first), and whether there were more.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub sessions: Vec<AgentSession>,
    pub more: bool,
    /// Favorites newly found missing (their sessions gone): the user told once.
    pub told: Vec<crate::favorites::Favorite>,
}

/// The model's state.
#[derive(Default)]
pub struct SessionsRead {
    asked: Option<ReadAsked>,
    /// The read going on: for how many.
    pub reading: Option<usize>,
    /// What was found last.
    pub found: Tracked<Option<Found>>,
    /// Reads counted (the newest one's answer is kept).
    reads: Tracked<u64>,
}

impl std::fmt::Debug for SessionsRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionsRead").field("reading", &self.reading).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ReadMessage {
    Read(ReadAsked),
    /// Read `n`'s answer.
    Found(u64, Found),
}

impl Model for SessionsRead {
    type Message = ReadMessage;
    const NAME: &'static str = "agent-sessions";

    fn apply(&mut self, message: ReadMessage, write: &mut Write) {
        match message {
            ReadMessage::Read(asked) => {
                self.reading = Some(asked.limit);
                self.asked = Some(asked);
                self.reads.update(write, |n| *n += 1);
            }
            ReadMessage::Found(n, found) => {
                if n == *self.reads.get() {
                    self.reading = None;
                    self.found.set(write, Some(found));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ReadMessage>) {
        let Some(asked) = self.asked.take() else { return };
        let n = *self.reads.get();
        let before = self.found.get().clone().unwrap_or_default();
        let gave = ReadMessage::Found(n, Found { told: Vec::new(), ..before });
        run.start_or(
            Work::on(POOL),
            ("read", n),
            (move || ReadMessage::Found(n, gather(&asked)), gave),
        );
    }
}

/// Every agent's sessions in its root, the most recently active first, at most its limit (and
/// whether there were more).
pub fn gather(asked: &ReadAsked) -> Found {
    let ReadAsked { agents, root, limit, project } = asked;
    let (limit, project) = (*limit, *project);
    // Each agent looked for again first (installed meanwhile; its launches ready for a
    // click, which reads nothing).
    for agent in agents {
        let _ = agent.detect();
    }
    // The project's favorites: each found among all of its sessions (shown though older
    // than the list), or marked missing — one read for both, as many as either needs.
    let favorites = project.map_or_else(Vec::new, |project| {
        crate::favorites::load(project);
        crate::favorites::list(project).1
    });
    let want = if favorites.is_empty() { limit.saturating_add(1) } else { SEARCHED.max(limit + 1) };
    let mut all: Vec<AgentSession> = agents.iter().flat_map(|a| a.sessions(root, want)).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.active));
    let more = all.len() > limit;
    let mut told = Vec::new();
    if let Some(project) = project
        && !favorites.is_empty()
    {
        let found: Vec<(&str, &str)> = all.iter().map(|s| (s.agent, s.id.as_str())).collect();
        told = crate::favorites::seen(project, &found);
    }
    let older = all.split_off(limit.min(all.len()));
    let mut sessions = all;
    sessions.extend(
        older.into_iter().filter(|s| favorites.iter().any(|f| f.agent == s.agent && f.id == s.id)),
    );
    Found { sessions, more, told }
}

#[cfg(test)]
#[path = "../../tests/unit/application/sessions_read.rs"]
mod tests;
