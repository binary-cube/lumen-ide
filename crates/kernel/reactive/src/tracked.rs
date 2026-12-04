//! A value with the generation it was last written at.

use crate::{Generation, Write};

/// A value a model holds, with when it was last written (its stamp): a view or a derived
/// value compares the stamp it saw with this one.
#[derive(Debug, Clone, Default)]
pub struct Tracked<T> {
    value: T,
    written: Generation,
}

impl<T> Tracked<T> {
    /// Its first value (written at [`Generation::ZERO`]).
    pub fn new(value: T) -> Self {
        Self { value, written: Generation::ZERO }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    /// When it was last written.
    pub fn stamp(&self) -> Generation {
        self.written
    }

    /// Written in `write`'s batch.
    pub fn set(&mut self, write: &mut Write, value: T) {
        self.value = value;
        self.mark(write);
    }

    /// Written only if it differs: an equal value moves nothing.
    pub fn set_if_changed(&mut self, write: &mut Write, value: T)
    where
        T: PartialEq,
    {
        if self.value != value {
            self.set(write, value);
        }
    }

    /// Changed in place (a list pushed to), in `write`'s batch.
    pub fn update(&mut self, write: &mut Write, change: impl FnOnce(&mut T)) {
        change(&mut self.value);
        self.mark(write);
    }

    fn mark(&mut self, write: &mut Write) {
        self.written = write.next;
        write.wrote = true;
    }
}

#[cfg(test)]
#[path = "../tests/unit/tracked.rs"]
mod tests;
