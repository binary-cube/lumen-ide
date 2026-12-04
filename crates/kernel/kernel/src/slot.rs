//! A value handed from one side to another: put by whoever answers (a modal another view
//! opened, a worker, the host's callback), taken once by whoever asked, at its poll. The
//! lock only moves the value in or out; nobody reads it under the lock. Its clones are the
//! same slot, and it's compared by identity (the question it belongs to).

use std::sync::{Arc, Mutex};

use crate::sync::Locked;

/// A value put once and taken once, wherever its clones are.
pub struct Slot<T>(Arc<Mutex<Option<T>>>);

impl<T> Slot<T> {
    /// A slot holding `value` already (what an answer will do, carried to who answers).
    pub fn holding(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    /// `value` put (an earlier one not taken yet is replaced).
    pub fn put(&self, value: T) {
        *self.0.locked() = Some(value);
    }

    /// The value, the first time it's asked for after it was put.
    pub fn take(&self) -> Option<T> {
        self.0.locked().take()
    }

    /// Nothing put yet (or it was taken).
    pub fn is_empty(&self) -> bool {
        self.0.locked().is_none()
    }

    /// Emptied (a new question asked with the same slot).
    pub fn clear(&self) {
        *self.0.locked() = None;
    }
}

impl<T: Clone> Slot<T> {
    /// The value put, copied out, left in place (an outcome shown until another comes).
    pub fn peek(&self) -> Option<T> {
        self.0.locked().clone()
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Slot<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> std::fmt::Debug for Slot<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slot").field("empty", &self.is_empty()).finish()
    }
}

#[cfg(test)]
#[path = "../tests/unit/slot.rs"]
mod tests;
