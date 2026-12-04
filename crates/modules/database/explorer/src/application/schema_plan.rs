//! What the structure's window asks of its source's worker (the component rule): the plan of
//! the form's changes (only the newest asked waited for; one no longer shown cancelled), the
//! structure of each table a key points to (asked once), the run of what was shown and how it
//! ended.
//!
//! The worker is an actor: the model sends it requests through its client (a channel, never
//! I/O of its own) and takes its replies when the window is woken (`Take`). A run that fails
//! says why and is planned again (the structure may have changed); one that ends is handed to
//! the window once. Dropped, what's still asked isn't waited for (a run goes on).

use std::collections::HashMap;

use database::transaction::AlterPreview;
use database::{Applied, DbError, SchemaChange, Structure, TableRef};
use reactive::{Effects, Handoff, Model, Tracked, Write};

use crate::worker::{Client, Request, Response, Ticket};

/// The plan of the changes last asked, as the worker gave it.
pub type Planned = (Vec<SchemaChange>, Result<Option<AlterPreview>, DbError>);

/// How a run ended well: the changes applied (with what they did), or a catalog's change.
#[derive(Debug, Clone)]
pub enum Finished {
    Applied(Applied),
    Catalog,
}

/// The model's state.
#[derive(Default)]
pub struct SchemaPlan {
    client: Option<Client>,
    asked: Option<(Vec<SchemaChange>, Ticket)>,
    pub planned: Tracked<Option<Planned>>,
    /// The tables keys point to, as read; those asked.
    pub structures: Tracked<HashMap<TableRef, Structure>>,
    structure_tickets: HashMap<Ticket, TableRef>,
    /// What's lost was confirmed (for the plan shown).
    pub confirmed: Tracked<bool>,
    running: Option<Ticket>,
    pub run_going: Tracked<bool>,
    /// Why the run failed (nothing changed), as shown.
    pub failed: Tracked<Option<String>>,
    /// The run ended well (taken once).
    pub finished: Tracked<Option<Handoff<Finished>>>,
}

impl std::fmt::Debug for SchemaPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SchemaPlan").field("running", &self.running).finish_non_exhaustive()
    }
}

impl Drop for SchemaPlan {
    fn drop(&mut self) {
        // What's still asked isn't waited for (a run goes on: the client's going drops only
        // what waits).
        if let (Some(client), Some((_, ticket))) = (&self.client, &self.asked) {
            client.cancel(*ticket);
        }
    }
}

/// What changes it.
pub enum PlanMessage {
    /// The worker's client (its replies wake the window).
    Connect(Client),
    /// The form's changes now (or why not yet) and the tables its keys point to.
    Want { changes: Result<Vec<SchemaChange>, String>, pointed: Vec<TableRef> },
    /// A catalog's change planned here (no worker asked); `None`: the form isn't complete.
    PlannedHere(Option<AlterPreview>),
    /// What's lost confirmed, or not.
    Confirm(bool),
    /// Runs this (what was shown).
    Run(Request),
    /// The worker's replies taken.
    Take,
    /// A plan as given (tests).
    #[cfg(test)]
    Planned(Box<Planned>),
}

impl SchemaPlan {
    /// The plan of `changes` (none while it's asked, or for other changes).
    pub fn plan_of(
        &self,
        changes: &[SchemaChange],
    ) -> Option<&Result<Option<AlterPreview>, DbError>> {
        self.planned.get().as_ref().filter(|(c, _)| c == changes).map(|(_, p)| p)
    }

    /// Something is asked or running.
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.asked.is_some()
    }

    fn want(
        &mut self,
        (changes, pointed): (Result<Vec<SchemaChange>, String>, Vec<TableRef>),
        write: &mut Write,
    ) {
        let Some(client) = &self.client else { return };
        for target in pointed {
            if !self.structures.get().contains_key(&target)
                && !self.structure_tickets.values().any(|t| *t == target)
            {
                let ticket = client.send(Request::Structure(target.clone()));
                self.structure_tickets.insert(ticket, target);
            }
        }
        let Ok(changes) = changes else {
            if let Some((_, ticket)) = self.asked.take() {
                client.cancel(ticket);
            }
            return;
        };
        let same = |c: &Vec<SchemaChange>| *c == changes;
        if self.asked.as_ref().is_some_and(|(c, _)| same(c))
            || self.planned.get().as_ref().is_some_and(|(c, _)| same(c))
        {
            return;
        }
        if let Some((_, ticket)) = self.asked.take() {
            client.cancel(ticket);
        }
        let ticket = client.send(Request::PlanAlter(changes.clone()));
        self.asked = Some((changes, ticket));
        self.confirmed.set_if_changed(write, false);
    }

    fn take(&mut self, write: &mut Write) {
        let Some(client) = &self.client else { return };
        for reply in client.poll() {
            if let Some(table) = self.structure_tickets.remove(&reply.ticket) {
                if let Ok(Response::Structure(s)) = reply.result {
                    self.structures.update(write, |all| {
                        all.insert(table, s);
                    });
                }
                continue;
            }
            if self.asked.as_ref().is_some_and(|(_, t)| *t == reply.ticket) {
                let Some((changes, _)) = self.asked.take() else { continue };
                match reply.result {
                    Ok(Response::Plan(plan)) => self.planned.set(write, Some((changes, Ok(plan)))),
                    Err(DbError::Cancelled) | Ok(_) => {}
                    Err(e) => self.planned.set(write, Some((changes, Err(e)))),
                }
                continue;
            }
            if self.running == Some(reply.ticket) {
                self.running = None;
                self.run_going.set(write, false);
                let finished = match reply.result {
                    Ok(Response::Applied(applied)) => Finished::Applied(applied),
                    Ok(Response::CatalogDone) => Finished::Catalog,
                    Ok(_) => continue,
                    Err(e) => {
                        let why = crate::grid_source::message(&e);
                        self.failed
                            .set(write, Some(i18n::tr!("schema.failed", why = why.as_str())));
                        // Planned again: the structure may have changed.
                        self.planned.set(write, None);
                        continue;
                    }
                };
                self.finished.set(write, Some(Handoff::new(finished)));
            }
        }
    }
}

impl Model for SchemaPlan {
    type Message = PlanMessage;
    const NAME: &'static str = "database-schema-plan";

    fn apply(&mut self, message: PlanMessage, write: &mut Write) {
        match message {
            PlanMessage::Connect(client) => self.client = Some(client),
            PlanMessage::Want { changes, pointed } => self.want((changes, pointed), write),
            PlanMessage::PlannedHere(preview) => {
                self.planned.set(write, preview.map(|p| (Vec::new(), Ok(Some(p)))));
            }
            PlanMessage::Confirm(confirmed) => self.confirmed.set_if_changed(write, confirmed),
            PlanMessage::Run(request) => {
                let Some(client) = &self.client else { return };
                self.running = Some(client.send(request));
                self.run_going.set(write, true);
                self.failed.set_if_changed(write, None);
            }
            PlanMessage::Take => self.take(write),
            #[cfg(test)]
            PlanMessage::Planned(planned) => self.planned.set(write, Some(*planned)),
        }
    }

    fn effects(&mut self, _run: &mut Effects<'_, PlanMessage>) {}
}

#[cfg(test)]
#[path = "../../tests/unit/application/schema_plan.rs"]
mod tests;
