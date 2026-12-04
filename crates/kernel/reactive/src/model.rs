//! A module's model: its state, what it does with what arrives, what follows from a change.

use std::time::Instant;

use kernel::work::Work;
use kernel::{DomainEvent, EventBus};

use crate::{Generation, Write};

/// How many times a poll applies what a model's effects sent (the effects run once more after
/// the last, to see it): past this many, the rest waits for the next poll (an effect that
/// always writes never holds the UI thread).
pub const EFFECT_PASSES: usize = 3;

/// A module's model: its state (plain fields, the ones views read [`crate::Tracked`]) and
/// what it does with what arrives.
pub trait Model: Send + 'static {
    /// What arrives: a view's action, a worker's result, an event heard. Owned data, so a
    /// model could one day live in another process.
    type Message: Send + 'static;

    /// Its name (ours, static): in the probes and in what's told of it.
    const NAME: &'static str;

    /// Applies one message: writes only, never I/O, never a call out.
    fn apply(&mut self, message: Self::Message, write: &mut Write);

    /// After a batch changed something: what follows from the new state (by comparing
    /// stamps — it isn't told which field moved). What it sends is applied at the next
    /// pass, never during a write.
    fn effects(&mut self, run: &mut Effects<'_, Self::Message>) {
        let _ = run;
    }

    /// Lets go of what can be made again ("Clear and Rebuild Caches").
    fn purge(&mut self) {}
}

/// Work an effect asked for: run on `work`'s pool, its result back as a message — applied
/// only while `key` is still the one wanted for its slot.
pub(crate) struct Started<M> {
    pub work: Work,
    /// Its slot (what it's for: `"sorted"`, `"diff"`) and its version (the stamps it's made
    /// from, as one number): a newer version replaces it.
    pub key: (&'static str, u64),
    pub job: Box<dyn FnOnce() -> M + Send>,
    /// Started only once this has passed (a quiet before its work), if given.
    pub after: Option<std::time::Duration>,
    /// A write: neither the store's drop nor a newer version cancels it (its result, if it
    /// comes for a version no longer wanted, is still dropped).
    pub kept: bool,
    /// What the model is told if the job gives up (it fell): `None`, nothing.
    pub gave: Option<M>,
}

/// An event an effect publishes on the project's bus, once the effects ran.
pub(crate) type Publish = Box<dyn FnOnce(&EventBus) + Send>;

/// Work started after a quiet: how long it waits, then where it runs.
#[derive(Debug, Clone)]
pub struct Later {
    pub delay: std::time::Duration,
    pub work: Work,
}

/// What a model's effects may do: send itself a message, start work, publish an event.
pub struct Effects<'a, M> {
    pub(crate) again: &'a mut Vec<M>,
    pub(crate) started: &'a mut Vec<Started<M>>,
    pub(crate) published: &'a mut Vec<Publish>,
    pub(crate) generation: Generation,
    pub(crate) now: Instant,
}

impl<M> std::fmt::Debug for Effects<'_, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Effects").field("generation", &self.generation).finish_non_exhaustive()
    }
}

impl<M: Send + 'static> Effects<'_, M> {
    /// The store's generation the effects run for.
    pub fn generation(&self) -> Generation {
        self.generation
    }

    /// The time now (the store's runner's: a test's clock in the tests).
    pub fn now(&self) -> Instant {
        self.now
    }

    /// A message to the model itself, applied at the next pass.
    pub fn send(&mut self, message: M) {
        self.again.push(message);
    }

    /// `job` run on `work`'s pool, its result coming back as a message. `key`: its slot and
    /// its version. The same key still running isn't started again; a newer version for the
    /// slot cancels the older (if it hasn't begun) and drops its result (if it comes).
    pub fn start(
        &mut self,
        work: Work,
        key: (&'static str, u64),
        job: impl FnOnce() -> M + Send + 'static,
    ) {
        self.started.push(Started {
            work,
            key,
            job: Box::new(job),
            after: None,
            kept: false,
            gave: None,
        });
    }

    /// As [`Self::start`], with what's told instead of its result if the job falls (a
    /// panic): `(job, gave)`. A wait that always ends, never a "loading" for ever.
    pub fn start_or(
        &mut self,
        work: Work,
        key: (&'static str, u64),
        (job, gave): (impl FnOnce() -> M + Send + 'static, M),
    ) {
        let job = Box::new(job);
        self.started.push(Started { work, key, job, after: None, kept: false, gave: Some(gave) });
    }

    /// As [`Self::start_kept`], with what's told instead of its result if the job falls:
    /// `(job, gave)` (a write that fell still ends its wait).
    pub fn start_kept_or(
        &mut self,
        work: Work,
        key: (&'static str, u64),
        (job, gave): (impl FnOnce() -> M + Send + 'static, M),
    ) {
        let job = Box::new(job);
        self.started.push(Started { work, key, job, after: None, kept: true, gave: Some(gave) });
    }

    /// As [`Self::start`], for a write that must run even if nobody waits for it any more
    /// (a commit, a file staged, a setting saved): the view closing never cancels it.
    pub fn start_kept(
        &mut self,
        work: Work,
        key: (&'static str, u64),
        job: impl FnOnce() -> M + Send + 'static,
    ) {
        self.started.push(Started {
            work,
            key,
            job: Box::new(job),
            after: None,
            kept: true,
            gave: None,
        });
    }

    /// As [`Self::start`], once `later`'s delay has passed (on the process's clock: no thread
    /// held meanwhile): requests close together taken as one. A newer version for the slot
    /// replaces it, its wait included.
    pub fn start_after(
        &mut self,
        later: Later,
        key: (&'static str, u64),
        job: impl FnOnce() -> M + Send + 'static,
    ) {
        let Later { delay, work } = later;
        self.started.push(Started {
            work,
            key,
            job: Box::new(job),
            after: Some(delay),
            kept: false,
            gave: None,
        });
    }

    /// `event` published on the project's bus once the effects ran (never during a write).
    pub fn publish<E: DomainEvent>(&mut self, event: E) {
        self.published.push(Box::new(move |bus: &EventBus| bus.publish(&event)));
    }
}
