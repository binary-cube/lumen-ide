//! Locks taken the one way the app takes them: a lock whose holder panicked is used as it
//! was left (the panic is already logged; the data is still the best there is), never a
//! second panic in whoever comes next.

use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A mutex taken whatever its last holder did.
pub trait Locked<T: ?Sized> {
    /// The guard, poisoned or not.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A read-write lock taken whatever its last writer did.
pub trait RwLocked<T: ?Sized> {
    /// Read access, poisoned or not.
    fn read_locked(&self) -> RwLockReadGuard<'_, T>;
    /// Write access, poisoned or not.
    fn write_locked(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T: ?Sized> RwLocked<T> for RwLock<T> {
    fn read_locked(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write_locked(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A gate threads pass while it's open and wait at while it's shut (a slow disk a test holds
/// still, then lets go): a signal, never a loop of sleeps.
#[derive(Debug, Default)]
pub struct Gate {
    shut: std::sync::Mutex<bool>,
    opened: std::sync::Condvar,
}

impl Gate {
    /// Shut: whoever comes waits.
    pub fn shut(&self) {
        *self.shut.locked() = true;
    }

    /// Open: whoever waits goes on.
    pub fn open(&self) {
        *self.shut.locked() = false;
        self.opened.notify_all();
    }

    /// Through, once it's open.
    pub fn pass(&self) {
        let mut shut = self.shut.locked();
        while *shut {
            shut = self.opened.wait(shut).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/sync.rs"]
mod tests;
