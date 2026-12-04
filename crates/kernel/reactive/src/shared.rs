//! A store a project's service and its views share: owned by the UI thread, which alone
//! writes to it (checked in tests and debug builds: the first drain's thread is its owner).

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::ThreadId;

use kernel::Wake;
use kernel::sync::Locked;

use crate::{Drained, Inbox, Model, Store};

/// A [`Store`] held by several parts on the UI thread (a service and its views: `Viewer`
/// is `Send`, so the store is behind a lock that's never contended). Cloned cheaply.
pub struct Shared<M: Model> {
    store: Arc<Mutex<Store<M>>>,
    /// The thread of the first drain: the only one that writes.
    owner: Arc<OnceLock<ThreadId>>,
}

impl<M: Model> Clone for Shared<M> {
    fn clone(&self) -> Self {
        Self { store: Arc::clone(&self.store), owner: Arc::clone(&self.owner) }
    }
}

impl<M: Model> std::fmt::Debug for Shared<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared").field("model", &M::NAME).finish_non_exhaustive()
    }
}

impl<M: Model> Shared<M> {
    pub fn new(model: M) -> Self {
        Self::from_store(Store::new(model))
    }

    /// `store` shared (one made with its runner, its bus).
    pub fn from_store(store: Store<M>) -> Self {
        Self { store: Arc::new(Mutex::new(store)), owner: Arc::default() }
    }

    /// Reads the store (its state, its generation).
    pub fn read<R>(&self, read: impl FnOnce(&Store<M>) -> R) -> R {
        read(&self.lock())
    }

    /// A message from the UI thread, applied at the next drain.
    pub fn send(&self, message: M::Message) {
        self.writing();
        self.lock().send(message);
    }

    /// What came, applied (see [`Store::drain`]).
    pub fn drain(&self) -> Drained {
        self.writing();
        let (drained, published, bus) = {
            let mut store = self.lock();
            let (drained, published) = store.drain_held();
            (drained, published, store.bus().cloned())
        };
        // Published with the lock let go: a listener may read the store, or send to it.
        crate::store::publish_on(bus.as_ref(), published);
        drained
    }

    pub fn inbox(&self) -> Inbox<M::Message> {
        self.lock().inbox()
    }

    pub fn set_waker(&self, waker: &Option<Wake>) {
        self.lock().set_waker(waker);
    }

    /// `wake` called too when something arrives (one of several parts reading the store:
    /// each view its own), until the subscription is dropped.
    pub fn add_waker(&self, wake: Wake) -> kernel::Subscription {
        self.lock().add_waker(wake)
    }

    pub fn purge(&self) {
        self.lock().purge();
    }

    fn lock(&self) -> MutexGuard<'_, Store<M>> {
        self.store.locked()
    }

    /// The first write's thread is the owner; one from another thread is a bug (found by
    /// the tests, not by the user).
    fn writing(&self) {
        let here = std::thread::current().id();
        let owner = *self.owner.get_or_init(|| here);
        debug_assert_eq!(owner, here, "{}'s store written from another thread", M::NAME);
    }
}

#[cfg(test)]
#[path = "../tests/unit/shared.rs"]
mod tests;
