//! The agent as the module reaches it: what it tells ([`Event`]), the ports to its running
//! process ([`AgentLink`]) and to starting one ([`AgentStarter`]). The process and its pipes
//! are the infrastructure's.

use std::sync::Arc;

use serde_json::Value;

/// What the agent's process said, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The session is open: its id (the agent's, which a later `load` names).
    Ready { session: String },
    /// A `session/update`'s `update` (a message's chunk, a tool, the plan…).
    Update(Value),
    /// A permission asked (`session/request_permission`): its request's id and parameters.
    Ask { id: Value, params: Value },
    /// The turn ended (`end_turn`, `cancelled`, `refusal`…).
    TurnEnded(String),
    /// Something failed (the agent refused a request, it couldn't start): said to the user.
    Failed(String),
    /// The session asked for couldn't be taken up again (the agent can't): a new one opened.
    NotResumed,
    /// The process ended.
    Exited,
}

/// An agent's running process, as the conversation talks with it.
pub trait AgentLink: Send + Sync {
    /// What came since the last call, in order.
    fn events(&self) -> Vec<Event>;
    /// Its errors' last lines (why it failed, when it says).
    fn errors(&self) -> Vec<String>;
    /// `text` sent as the next turn. `false`: the session isn't open yet.
    fn prompt(&self, text: &str) -> bool;
    /// The turn going on, cancelled (its answer still comes: `cancelled`).
    fn cancel(&self);
    /// Permission request `id` answered with option `chosen` (`None`: cancelled).
    fn answer(&self, id: &Value, chosen: Option<&str>);
}

/// What starting an agent is asked: how to launch it, where, the session to take up again,
/// who to wake as it speaks.
pub struct Start<'a> {
    pub launch: &'a agents::Launch,
    pub cwd: &'a str,
    pub resume: Option<&'a str>,
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Start<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Start")
            .field("cwd", &self.cwd)
            .field("resume", &self.resume)
            .finish_non_exhaustive()
    }
}

/// Starting an agent's process.
pub trait AgentStarter: Send + Sync {
    /// The agent started as `start` says, or why not.
    fn start(&self, start: Start<'_>) -> Result<Box<dyn AgentLink>, kernel::Failure>;
}

/// No processes (a view before the module wired it): no agent starts.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl AgentStarter for Unwired {
    fn start(&self, _: Start<'_>) -> Result<Box<dyn AgentLink>, kernel::Failure> {
        Err(kernel::Failure::new(kernel::FailureKind::Missing)
            .detail("no agent can be started here"))
    }
}
