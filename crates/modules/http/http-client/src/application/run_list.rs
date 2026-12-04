//! A project's runs as a model (plan 104u): the runs kept (the oldest past [`KEPT`] let go),
//! their numbers, the one just begun (to show), the environment chosen per file — and the
//! memory budget of their responses, applied as each one ends (the oldest bodies left in
//! their files past [`IN_MEMORY`]). What changes it is a message; what it holds is read by
//! the bars, the editors, Services and a chain's next step (see [`crate::runs`], which holds
//! it under its lock: a chain's step reads the responses before it on its worker).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use reactive::{Model, Tracked, Write};

use crate::runs::{IN_MEMORY, Outcome, Run, RunId, RunState};

/// The most runs kept (the oldest go first).
pub const KEPT: usize = 50;

/// A project's runs.
#[derive(Debug)]
pub struct RunList {
    /// The runs, oldest first.
    pub runs: Tracked<Vec<Run>>,
    /// The environment chosen per file (`None`: none, `$shared` only).
    pub environments: Tracked<HashMap<PathBuf, Option<String>>>,
    counter: u32,
    /// The run just begun (to show), until it's taken.
    pub(crate) reveal: Option<RunId>,
    /// The most bytes of bodies held in memory.
    budget: usize,
}

impl Default for RunList {
    fn default() -> Self {
        Self::with_budget(IN_MEMORY)
    }
}

/// What changes a project's runs.
#[derive(Debug)]
pub enum RunMessage {
    /// A run begun: numbered, shown.
    Begun(Box<Run>),
    /// Run `id` ended so: the bodies past the budget left in their files.
    Ended(RunId, RunState),
    /// Run `id` let go (one going was stopped first).
    Removed(RunId),
    /// Every finished run let go.
    ClearedFinished,
    /// Run `id`, the one just begun, was shown (one begun since stays to be shown).
    Revealed(RunId),
    /// `file`'s environment chosen (`None`: none).
    Environment(PathBuf, Option<String>),
}

impl RunList {
    /// Runs whose responses hold at most `budget` bytes in memory.
    pub fn with_budget(budget: usize) -> Self {
        Self {
            runs: Tracked::default(),
            environments: Tracked::default(),
            counter: 0,
            reveal: None,
            budget,
        }
    }

    /// What its responses hold in memory.
    pub fn memory(&self) -> u64 {
        crate::application::runs_query::memory(self.runs.get())
    }
}

impl Model for RunList {
    type Message = RunMessage;
    const NAME: &'static str = "http-runs";

    fn apply(&mut self, message: RunMessage, write: &mut Write) {
        match message {
            RunMessage::Begun(mut run) => {
                self.counter += 1;
                run.number = self.counter;
                self.reveal = Some(run.id);
                self.runs.update(write, |runs| {
                    runs.push(*run);
                    let extra = runs.len().saturating_sub(KEPT);
                    runs.drain(..extra);
                });
            }
            RunMessage::Ended(id, outcome) => {
                if !self.runs.get().iter().any(|r| r.id == id) {
                    return;
                }
                let budget = self.budget;
                self.runs.update(write, |runs| {
                    if let Some(run) = runs.iter_mut().find(|r| r.id == id) {
                        run.state = outcome;
                    }
                    lighten(runs, budget);
                });
            }
            RunMessage::Removed(id) => {
                if self.runs.get().iter().any(|r| r.id == id) {
                    self.runs.update(write, |runs| runs.retain(|r| r.id != id));
                }
            }
            RunMessage::ClearedFinished => {
                let running = |r: &Run| matches!(r.state, RunState::Running);
                if !self.runs.get().iter().all(running) {
                    self.runs.update(write, |runs| runs.retain(running));
                }
            }
            RunMessage::Revealed(id) => {
                if self.reveal == Some(id) {
                    self.reveal = None;
                }
            }
            RunMessage::Environment(file, environment) => {
                self.environments.update(write, |e| {
                    e.insert(file, environment);
                });
            }
        }
    }
}

/// What a run's state holds in memory.
fn held_by(state: &RunState) -> usize {
    match state {
        RunState::Done(outcome) => outcome.held(),
        RunState::Running | RunState::Failed(_) => 0,
    }
}

/// The oldest runs' bodies left in their files until `runs` hold at most `budget` bytes in
/// memory (the newest ones stay: what's looked at, chained, completed from).
fn lighten(runs: &mut [Run], budget: usize) {
    let mut held: usize = runs.iter().map(|r| held_by(&r.state)).sum();
    for run in runs.iter_mut() {
        if held <= budget {
            break;
        }
        let RunState::Done(outcome) = &run.state else { continue };
        if let Some(light) = outcome.lightened() {
            held -= outcome.held();
            run.state = RunState::Done(Arc::new(light));
        }
    }
    // Still over it: the bodies that have no file to be left in (a `# @no-log` one under its
    // private copy's size) let go of their JSON read (four times their bytes; read again
    // from the body when asked), oldest first.
    for run in runs.iter_mut() {
        if held <= budget {
            break;
        }
        let RunState::Done(outcome) = &run.state else { continue };
        if outcome.json.is_none() {
            continue;
        }
        let light = Outcome {
            request: outcome.request.clone(),
            response: outcome.response.clone(),
            saved: outcome.saved.clone(),
            kept: outcome.kept.clone(),
            json: None,
            script: outcome.script.clone(),
        };
        held -= outcome.held() - light.held();
        run.state = RunState::Done(Arc::new(light));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/run_list.rs"]
mod tests;
