//! A project's runs as the views read them (the component rule): the runs, the environment
//! chosen per file, and counts of what else the views redo their work for (a run asking
//! something of the app, what came to a run going).
//!
//! The runs are the engine's ([`crate::runs`]): a run begins and ends on its worker, and a
//! chain's step reads the responses before it there, under the engine's lock. Each change
//! of theirs is published here through the model's inbox; the bars, the editors, the
//! Services window and a response's view read the model on the UI thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use reactive::{Model, Tracked, Write};

use crate::runs::Run;

/// The model's state.
#[derive(Debug, Default)]
pub struct RunsShown {
    pub runs: Tracked<Vec<Run>>,
    pub environments: Tracked<HashMap<PathBuf, Option<String>>>,
    /// A run asked something of the app; something came to a run going.
    pub asks: Tracked<u64>,
    pub live: Tracked<u64>,
}

/// What changes it.
#[derive(Debug)]
pub enum ShownMessage {
    /// The runs and the environments as they are now.
    Published(Vec<Run>, HashMap<PathBuf, Option<String>>),
    Asked,
    Live,
}

impl RunsShown {
    /// What the views follow: the runs, the environments, what was asked.
    pub fn generation(&self) -> u64 {
        [self.runs.stamp(), self.environments.stamp(), self.asks.stamp()]
            .iter()
            .fold(0u64, |sum, stamp| sum.wrapping_add(stamp.get()))
    }

    /// `file`'s environment chosen (`None`: none).
    pub fn environment(&self, file: &Path) -> Option<String> {
        self.environments.get().get(file).cloned().flatten()
    }
}

impl Model for RunsShown {
    type Message = ShownMessage;
    const NAME: &'static str = "http-runs-shown";

    fn apply(&mut self, message: ShownMessage, write: &mut Write) {
        match message {
            ShownMessage::Published(runs, environments) => {
                self.runs.set(write, runs);
                self.environments.set_if_changed(write, environments);
            }
            ShownMessage::Asked => self.asks.update(write, |n| *n += 1),
            ShownMessage::Live => self.live.update(write, |n| *n += 1),
        }
    }
}
