//! A store's clock and its batches: every write in a batch bears the batch's generation; a
//! reader keeps the one it saw ([`Seen`]) and compares.

/// A store's clock: moved once per batch of writes that wrote something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Generation(u64);

impl Generation {
    /// Before anything was written.
    pub const ZERO: Self = Self(0);

    /// Its number (a log's field, a cache's key).
    pub fn get(self) -> u64 {
        self.0
    }

    pub(crate) fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// A batch of writes: every value written in it bears the same, next generation. Only a
/// [`crate::Store`] makes one (a model writes only while applying a message).
#[derive(Debug)]
pub struct Write {
    pub(crate) next: Generation,
    pub(crate) wrote: bool,
}

impl Write {
    pub(crate) fn new(next: Generation) -> Self {
        Self { next, wrote: false }
    }

    /// The generation its writes bear.
    pub fn generation(&self) -> Generation {
        self.next
    }

    /// Whether anything was written in it so far.
    pub fn wrote(&self) -> bool {
        self.wrote
    }
}

/// What a view or an effect saw last of a value (or of a store).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Seen(Option<Generation>);

impl Seen {
    /// Nothing seen yet: the first look tells a change.
    pub fn new() -> Self {
        Self(None)
    }

    /// Whether `stamp` differs from what was seen; it's seen from now on.
    pub fn changed(&mut self, stamp: Generation) -> bool {
        let changed = self.0 != Some(stamp);
        self.0 = Some(stamp);
        changed
    }

    /// Whether `stamp` differs from what was seen, without seeing it.
    pub fn differs(&self, stamp: Generation) -> bool {
        self.0 != Some(stamp)
    }
}
