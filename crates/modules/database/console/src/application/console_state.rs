//! What a console's runner shows, as a model (the component rule): its bar's state, its
//! results' tabs, each result's rows and each plan as their views read them, its profiles.
//!
//! The runner is the engine: its workers run the statements on the console's connection.
//! They never write what the paint reads: each change of theirs is published here through
//! the model's inbox (a [`Publication`], only what changed), and the views read the model
//! on the UI thread — the bar, the Services window's nodes and tabs, a result's grid, a
//! profile. Its stamps say what changed; the views draw again only then.

use std::collections::HashMap;
use std::sync::Arc;

use database::profile::{ProfileId, ProfileReport};
use reactive::{Model, Tracked, Write};
use ui_components::ServiceId;

use crate::profile::store::ProfileBrief;
use crate::results::PlanSet;
use crate::runner::{ResultTab, ResultView, Snapshot};

/// A result as its view reads it: its rows, or a plan.
#[derive(Debug, Clone)]
pub enum Shown {
    Rows(Arc<ResultView>),
    Plan(Arc<PlanSet>),
}

impl Shown {
    pub fn generation(&self) -> u64 {
        match self {
            Self::Rows(view) => view.generation,
            Self::Plan(plan) => plan.generation,
        }
    }
}

/// The profiles kept: as "Compare ▾" lists them, and each one's report.
#[derive(Debug, Clone, Default)]
pub struct Profiles {
    pub list: Vec<ProfileBrief>,
    pub reports: HashMap<ProfileId, Arc<ProfileReport>>,
    /// What's known of each one's tables (their statistics once read).
    pub facts: HashMap<ProfileId, Arc<database::profile::rules::Facts>>,
}

/// What changed in the runner: its bar's state; the tabs and the results that changed (those
/// gone are the ones the tabs no longer list); the profiles when they changed.
#[derive(Debug, Default)]
pub struct Publication {
    pub snapshot: Snapshot,
    pub tabs: Option<Vec<ResultTab>>,
    pub results: Vec<(ServiceId, Shown)>,
    pub profiles: Option<Profiles>,
}

/// The model's state.
#[derive(Debug, Default)]
pub struct ConsoleState {
    pub snapshot: Tracked<Snapshot>,
    pub tabs: Tracked<Vec<ResultTab>>,
    pub results: Tracked<HashMap<ServiceId, Shown>>,
    pub profiles: Tracked<Profiles>,
}

/// What changes it.
#[derive(Debug)]
pub enum StateMessage {
    Published(Box<Publication>),
}

impl ConsoleState {
    /// Result `id`'s rows (`None`: gone, or a plan).
    pub fn result(&self, id: ServiceId) -> Option<&Arc<ResultView>> {
        match self.results.get().get(&id)? {
            Shown::Rows(view) => Some(view),
            Shown::Plan(_) => None,
        }
    }

    /// Plan `id` (`None`: gone, or rows).
    pub fn plan(&self, id: ServiceId) -> Option<&Arc<PlanSet>> {
        match self.results.get().get(&id)? {
            Shown::Plan(plan) => Some(plan),
            Shown::Rows(_) => None,
        }
    }

    /// Result (or plan) `id`'s generation (`None`: it's gone).
    pub fn result_generation(&self, id: ServiceId) -> Option<u64> {
        self.results.get().get(&id).map(Shown::generation)
    }
}

impl Model for ConsoleState {
    type Message = StateMessage;
    const NAME: &'static str = "db-console-state";

    fn apply(&mut self, message: StateMessage, write: &mut Write) {
        let StateMessage::Published(publication) = message;
        let Publication { snapshot, tabs, results, profiles } = *publication;
        self.snapshot.set(write, snapshot);
        if let Some(tabs) = tabs {
            let listed: Vec<ServiceId> = tabs.iter().map(|t| t.id).collect();
            if !results.is_empty() || self.results.get().keys().any(|id| !listed.contains(id)) {
                self.results.update(write, |shown| {
                    shown.retain(|id, _| listed.contains(id));
                    shown.extend(results);
                });
            }
            self.tabs.set_if_changed(write, tabs);
        } else if !results.is_empty() {
            self.results.update(write, |shown| shown.extend(results));
        }
        if let Some(profiles) = profiles {
            self.profiles.set(write, profiles);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/console_state.rs"]
mod tests;
