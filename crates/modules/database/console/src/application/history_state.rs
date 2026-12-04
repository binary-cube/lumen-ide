//! A project's query histories as the views read them (the component rule): each source's
//! entries read so far, newest first.
//!
//! The histories are the engine: they're read and written on the consoles' pool, recorded on
//! a runner's thread. Each change of theirs is published here through the model's inbox;
//! the history window reads the model on the UI thread, never the engine's locks.

use std::collections::HashMap;
use std::sync::Arc;

use database::DataSourceId;
use database::history::HistoryEntry;
use reactive::{Model, Tracked, Write};

/// Each source's entries read so far, newest first.
pub type Entries = HashMap<DataSourceId, Arc<Vec<HistoryEntry>>>;

/// The model's state.
#[derive(Debug, Default)]
pub struct HistoryState {
    pub entries: Tracked<Entries>,
}

/// What changes it.
#[derive(Debug)]
pub enum HistoryMessage {
    /// The histories read, as they are now.
    Published(Entries),
}

impl Model for HistoryState {
    type Message = HistoryMessage;
    const NAME: &'static str = "db-console-history";

    fn apply(&mut self, message: HistoryMessage, write: &mut Write) {
        let HistoryMessage::Published(entries) = message;
        self.entries.set(write, entries);
    }
}
