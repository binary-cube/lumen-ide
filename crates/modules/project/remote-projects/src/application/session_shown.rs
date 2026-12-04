//! A remote project's session as its views read it (the component rule): the transfers'
//! log, how many go, what the user sent and is going, what's to upload, whether a save
//! uploads at once.
//!
//! The session is the engine ([`crate::session::State`]): its transfers run on their own
//! threads, its listings and decisions on the session's. Each change of what its views show
//! is published here through the model's inbox; the log, the "To upload" list and a file's
//! upload bar read the model on the UI thread, never the engine's locks.

use std::collections::HashSet;
use std::sync::Arc;

use reactive::{Model, Tracked, Write};
use remote::application::Transfer;

use crate::outgoing::Rows;

/// The model's state.
#[derive(Debug, Default)]
pub struct SessionShown {
    /// The newest transfers last.
    pub log: Tracked<Arc<Vec<Transfer>>>,
    /// Transfers going on.
    pub busy: Tracked<usize>,
    /// What the user sent and hasn't ended yet (relative paths).
    pub sending: Tracked<HashSet<String>>,
    /// What's to upload as last read, and its read's count (0: not read yet).
    pub outgoing: Tracked<(u64, Rows)>,
    /// A save uploads at once.
    pub auto_upload: Tracked<bool>,
}

/// What changes it.
#[derive(Debug)]
pub enum SessionMessage {
    Log(Arc<Vec<Transfer>>),
    Busy(usize),
    Sending(HashSet<String>),
    Outgoing(u64, Rows),
    AutoUpload(bool),
}

impl SessionShown {
    /// One of `paths`, sent by the user, hasn't ended yet.
    pub fn sending_among<'a>(&self, mut paths: impl Iterator<Item = &'a str>) -> bool {
        let sending = self.sending.get();
        !sending.is_empty() && paths.any(|p| sending.contains(p))
    }
}

impl Model for SessionShown {
    type Message = SessionMessage;
    const NAME: &'static str = "remote-session-shown";

    fn apply(&mut self, message: SessionMessage, write: &mut Write) {
        match message {
            SessionMessage::Log(log) => self.log.set(write, log),
            SessionMessage::Busy(busy) => self.busy.set_if_changed(write, busy),
            SessionMessage::Sending(sending) => self.sending.set_if_changed(write, sending),
            SessionMessage::Outgoing(n, rows) => self.outgoing.set(write, (n, rows)),
            SessionMessage::AutoUpload(on) => self.auto_upload.set_if_changed(write, on),
        }
    }
}
