//! A model with its generation and its inbox: messages applied in batches at the poll.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use kernel::sync::Locked;
use kernel::work::{Cancel, Pools, Runner};
use kernel::{EventBus, Wake};

use crate::model::{Publish, Started};
use crate::{EFFECT_PASSES, Effects, Generation, Model, Write};

/// What comes through the inbox: a message, or the result of work an effect started (kept
/// only while its key is still the one wanted).
enum Incoming<M> {
    Message(M),
    Done {
        slot: &'static str,
        version: u64,
        result: M,
    },
    /// Its job ended without a result (it panicked, or its owner cancelled it): the slot is
    /// free again.
    Gave {
        slot: &'static str,
        version: u64,
    },
}

/// Tells the store when a job ends without sending its result (dropped unsent).
struct Ending<M> {
    inbox: Inbox<M>,
    slot: &'static str,
    version: u64,
    sent: bool,
    /// What the model is told instead if the job gives up (it fell, it was let go).
    gave: Option<M>,
}

impl<M> Drop for Ending<M> {
    fn drop(&mut self) {
        if self.sent {
            return;
        }
        let (slot, version) = (self.slot, self.version);
        match self.gave.take() {
            Some(result) => self.inbox.arrive(Incoming::Done { slot, version, result }),
            None => self.inbox.arrive(Incoming::Gave { slot, version }),
        };
    }
}

/// What a [`Store::drain`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drained {
    /// The generation moved: something a view may read changed (ask for a frame).
    pub changed: bool,
    /// Effects kept sending past [`EFFECT_PASSES`]: the rest waits for the next poll (tell
    /// it, by the model's name).
    pub left: bool,
}

/// How an [`Inbox`]'s senders and its store meet.
#[derive(Default)]
struct Arrivals {
    /// Something came since the last drain: a drain with nothing new is one load of it.
    arrived: AtomicBool,
    /// Who to wake when the first message of a batch comes: the one set ([`Store::set_waker`],
    /// at 0) and those added ([`Store::add_waker`], each window sharing the store).
    wake: Mutex<Vec<(u64, Wake)>>,
    next_waker: std::sync::atomic::AtomicU64,
}

/// How workers and listeners reach a store, from any thread; cloned freely. The window is
/// woken once per batch, however many messages come.
pub struct Inbox<M> {
    tx: Sender<Incoming<M>>,
    arrivals: Arc<Arrivals>,
}

impl<M> Clone for Inbox<M> {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone(), arrivals: Arc::clone(&self.arrivals) }
    }
}

impl<M> std::fmt::Debug for Inbox<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inbox").finish_non_exhaustive()
    }
}

impl<M> Inbox<M> {
    /// `message` sent to the store; `false` once it's gone (a worker then stops). The first
    /// message since the last drain wakes the window.
    pub fn send(&self, message: M) -> bool {
        self.arrive(Incoming::Message(message))
    }

    fn arrive(&self, incoming: Incoming<M>) -> bool {
        if self.tx.send(incoming).is_err() {
            return false;
        }
        if !self.arrivals.arrived.swap(true, Ordering::AcqRel) {
            // Called with the lock let go.
            let wakes: Vec<Wake> =
                self.arrivals.wake.locked().iter().map(|(_, w)| Arc::clone(w)).collect();
            for wake in wakes {
                wake();
            }
        }
        true
    }
}

/// A model with its generation and its inbox. Owned by the UI thread: only it applies
/// messages and reads the state; workers get owned data and an [`Inbox`], never the state.
pub struct Store<M: Model> {
    model: M,
    generation: Generation,
    /// What the UI thread and the effects sent, applied at the next drain.
    queued: VecDeque<M::Message>,
    rx: Receiver<Incoming<M::Message>>,
    inbox: Inbox<M::Message>,
    /// The generation the effects last ran for.
    effects_ran: Generation,
    /// How work starts and what time it is (the pools; a test's [`kernel::work::Manual`]).
    runner: Arc<dyn Runner>,
    /// Where the effects publish (the project's bus), if anywhere.
    bus: Option<EventBus>,
    /// The work running, by slot: its version and its cancel.
    running: HashMap<&'static str, (u64, Cancel)>,
    /// The work waiting for its delay, by slot (dropped: it never starts).
    waiting: HashMap<&'static str, kernel::work::Deadline>,
    /// The version each slot's work last came back for: a start for it (or an older one)
    /// isn't run again.
    done: HashMap<&'static str, u64>,
    /// Results that came for a version no longer wanted (dropped).
    stale: u64,
}

impl<M: Model> Drop for Store<M> {
    /// The work it started and that hasn't begun doesn't run.
    fn drop(&mut self) {
        for (_, cancel) in self.running.values() {
            cancel.cancel();
        }
    }
}

impl<M: Model> std::fmt::Debug for Store<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("model", &M::NAME)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// A model as it starts, its work run on the process's pools (a view made by `Default`).
impl<M: Model + Default> Default for Store<M> {
    fn default() -> Self {
        Self::new(M::default())
    }
}

impl<M: Model> Store<M> {
    /// `model`, its work run on the process's pools.
    pub fn new(model: M) -> Self {
        Self::run_by(model, Arc::new(Pools))
    }

    /// `model`, its work run by `runner` (a test's manual one).
    pub fn run_by(model: M, runner: Arc<dyn Runner>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            model,
            generation: Generation::ZERO,
            queued: VecDeque::new(),
            rx,
            inbox: Inbox { tx, arrivals: Arc::default() },
            effects_ran: Generation::ZERO,
            runner,
            bus: None,
            running: HashMap::new(),
            waiting: HashMap::new(),
            done: HashMap::new(),
            stale: 0,
        }
    }

    /// Its effects publish on `bus` (the project's).
    pub fn publish_on(&mut self, bus: EventBus) {
        self.bus = Some(bus);
    }

    /// Results dropped so far: they came for a version no longer wanted.
    pub fn stale(&self) -> u64 {
        self.stale
    }

    /// Work it started still running (or waiting to).
    pub fn running(&self) -> usize {
        self.running.len()
    }

    /// The state, to read (a view's poll and paint).
    pub fn model(&self) -> &M {
        &self.model
    }

    /// The generation now: moved once per batch that wrote something.
    pub fn generation(&self) -> Generation {
        self.generation
    }

    /// A message from the UI thread (a view's action), applied at the next drain.
    pub fn send(&mut self, message: M::Message) {
        self.queued.push_back(message);
    }

    /// How workers and listeners reach it.
    pub fn inbox(&self) -> Inbox<M::Message> {
        self.inbox.clone()
    }

    /// Who's woken when a message comes from another thread (the latest given: a view's
    /// paint gives its window's).
    pub fn set_waker(&self, waker: &Option<Wake>) {
        let Some(waker) = waker else { return };
        let mut wakes = self.inbox.arrivals.wake.locked();
        match wakes.iter_mut().find(|(id, _)| *id == 0) {
            Some((_, w)) if Arc::ptr_eq(w, waker) => {}
            Some((_, w)) => *w = Arc::clone(waker),
            None => wakes.push((0, Arc::clone(waker))),
        }
    }

    /// `wake` woken too, while the subscription returned lives (each window following a
    /// store shared by several).
    pub fn add_waker(&self, wake: Wake) -> kernel::Subscription {
        let arrivals = Arc::clone(&self.inbox.arrivals);
        let id = arrivals.next_waker.fetch_add(1, Ordering::Relaxed) + 1;
        arrivals.wake.locked().push((id, wake));
        kernel::Subscription::on_end(move || arrivals.wake.locked().retain(|(w, _)| *w != id))
    }

    /// What came since the last drain, applied in one batch (one generation, however many
    /// messages); then, if it changed something, the effects (at most [`EFFECT_PASSES`]
    /// times). With nothing new, one atomic load and back.
    pub fn drain(&mut self) -> Drained {
        let (drained, published) = self.drain_held();
        self.publish(published);
        drained
    }

    /// As [`Self::drain`], the events the effects published kept to be published once the
    /// caller let go of what it holds (a [`crate::Shared`]'s lock: a listener may read the
    /// store).
    pub(crate) fn drain_held(&mut self) -> (Drained, Vec<Publish>) {
        let mut held = Vec::new();
        if self.queued.is_empty() && !self.inbox.arrivals.arrived.load(Ordering::Acquire) {
            return (Drained::default(), held);
        }
        // Cleared before reading: one sent from now on is seen at the next drain.
        self.inbox.arrivals.arrived.store(false, Ordering::Release);
        let start = self.generation;
        let mut arrived: Vec<M::Message> = self.queued.drain(..).collect();
        for incoming in self.rx.try_iter().collect::<Vec<_>>() {
            match incoming {
                Incoming::Message(message) => arrived.push(message),
                Incoming::Gave { slot, version } => {
                    if self.running.get(slot).is_some_and(|(wanted, _)| *wanted == version) {
                        self.running.remove(slot);
                        self.waiting.remove(slot);
                        kernel::probe::count(M::NAME, "gave", 1);
                    }
                }
                Incoming::Done { slot, version, result } => {
                    if self.running.get(slot).is_some_and(|(wanted, _)| *wanted == version) {
                        self.running.remove(slot);
                        self.waiting.remove(slot);
                        self.done.insert(slot, version);
                        arrived.push(result);
                    } else {
                        self.stale += 1;
                        kernel::probe::count(M::NAME, "stale", 1);
                    }
                }
            }
        }
        self.apply(arrived);
        let mut left = false;
        let mut passes = 0;
        while self.effects_ran != self.generation {
            self.effects_ran = self.generation;
            let (mut again, mut started, mut published) = (Vec::new(), Vec::new(), Vec::new());
            self.model.effects(&mut Effects {
                again: &mut again,
                started: &mut started,
                published: &mut published,
                generation: self.generation,
                now: self.runner.now(),
            });
            self.start(started);
            held.extend(published);
            if again.is_empty() {
                break;
            }
            if passes == EFFECT_PASSES {
                self.queued.extend(again);
                left = true;
                break;
            }
            self.apply(again);
            passes += 1;
        }
        (Drained { changed: self.generation != start, left }, held)
    }

    /// Lets go of what can be made again.
    pub fn purge(&mut self) {
        self.model.purge();
    }

    /// The work the effects asked for: one whose key still runs, or whose version (or a
    /// newer one) already came back, isn't started again; a newer version cancels the older.
    fn start(&mut self, started: Vec<Started<M::Message>>) {
        for Started { work, key: (slot, version), job, after, kept, gave } in started {
            if self.running.get(slot).is_some_and(|(running, _)| *running == version)
                || self.done.get(slot).is_some_and(|done| *done >= version)
            {
                continue;
            }
            let cancel = Cancel::new();
            if let Some((_, older)) = self.running.insert(slot, (version, cancel.clone())) {
                older.cancel();
            }
            let inbox = self.inbox.clone();
            // Cancelled by its owner too (a project closed): not run; by the store, not run.
            let theirs = work.cancel.clone();
            // A write is never cancelled by the store: its cancel isn't the work's.
            let work = if kept { work } else { work.cancelled_by(&cancel) };
            let job: kernel::work::Job = Box::new(move || {
                let mut ending = Ending { inbox, slot, version, sent: false, gave };
                if theirs.is_some_and(|c| c.is_cancelled()) {
                    return;
                }
                let result = job();
                ending.sent = true;
                ending.inbox.arrive(Incoming::Done { slot, version, result });
            });
            // An older one's wait, if any, let go: it never starts.
            self.waiting.remove(slot);
            match after {
                None => self.runner.start(work, job),
                Some(delay) => {
                    if let Some(deadline) = self.runner.after(delay, work, job) {
                        self.waiting.insert(slot, deadline);
                    }
                }
            }
        }
    }

    /// The events the effects published, on the bus (if any).
    fn publish(&self, published: Vec<Publish>) {
        publish_on(self.bus.as_ref(), published);
    }

    /// Its bus (where its effects publish), if any.
    pub(crate) fn bus(&self) -> Option<&EventBus> {
        self.bus.as_ref()
    }

    /// `messages` applied in one batch.
    fn apply(&mut self, messages: Vec<M::Message>) {
        let mut write = Write::new(self.generation.next());
        for message in messages {
            self.model.apply(message, &mut write);
        }
        if write.wrote {
            self.generation = write.next;
        }
    }
}

/// `published` on `bus` (none: dropped).
pub(crate) fn publish_on(bus: Option<&EventBus>, published: Vec<Publish>) {
    let Some(bus) = bus else { return };
    for publish in published {
        publish(bus);
    }
}

#[cfg(test)]
#[path = "../tests/unit/store.rs"]
mod tests;
