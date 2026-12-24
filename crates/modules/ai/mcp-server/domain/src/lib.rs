//! The `mcp-server` module's domain: the port through which it reaches the world outside it
//! ([`Outside`]): a server listening on the loopback for the agents, and an agent's set-up
//! step run. The protocol's answers are `mcp`'s; the wire is the module's `infra/`.

use kernel::Failure;
use serde_json::Value;
use std::sync::Arc;

/// What answers a message (`None`: nothing to answer, a notification).
pub type Handler = Arc<dyn Fn(&Value) -> Option<Value> + Send + Sync>;

/// A server listening; stopped when dropped.
pub trait Listening: Send + std::fmt::Debug {
    /// The port it listens on.
    fn port(&self) -> u16;
    /// Its address, as a client is configured with it.
    fn url(&self) -> String;
}

/// What the module asks of the world outside it: a port, answered by the local system in its
/// `infra/` (`mcp_transport::Local`), by a fake in a test.
pub trait Outside: Send + Sync + std::fmt::Debug {
    /// Listening on the loopback at `port` (`0`: one the system picks), needing `token`.
    fn listen(
        &self,
        port: u16,
        token: String,
        handler: Handler,
    ) -> Result<Box<dyn Listening>, Failure>;
    /// An agent's set-up step run (its program, its folder, its environment): whether it went.
    fn run_step(&self, launch: &agents::Launch) -> bool;
}
