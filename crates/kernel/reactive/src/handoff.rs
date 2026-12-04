//! A result handed to the UI thread once: taken out, never copied (a decoded image's
//! pixels, a database's structure). A model keeps it in a `Tracked`; the view takes it when
//! the stamp moves. Only the UI thread reads a model's state, so it needs no lock.

use std::cell::Cell;

pub struct Handoff<T>(Cell<Option<T>>);

impl<T> std::fmt::Debug for Handoff<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handoff")
    }
}

impl<T> Handoff<T> {
    pub fn new(value: T) -> Self {
        Self(Cell::new(Some(value)))
    }

    /// The value, the first time it's asked.
    pub fn take(&self) -> Option<T> {
        self.0.take()
    }
}
