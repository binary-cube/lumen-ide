//! A value made from others, kept until one of their stamps moves.

use kernel::Memo;
use kernel::cache::Purge;

/// A value made from tracked ones (a list filtered and sorted, texts formatted, columns'
/// widths), kept for the stamps it was made from (`S`: a small `Copy` tuple of
/// [`crate::Tracked::stamp`]s, written out by hand — no tracking at the reads, nothing kept
/// per thread). Made again only when they differ; lazy: at the first read after a change.
#[derive(Debug, Clone)]
pub struct Derived<S, V> {
    memo: Memo<S, V>,
}

impl<S, V> Default for Derived<S, V> {
    fn default() -> Self {
        Self { memo: Memo::default() }
    }
}

impl<S: PartialEq, V> Derived<S, V> {
    /// The value for `stamps`: made with `make` only if they differ from last time's.
    pub fn get(&mut self, stamps: S, make: impl FnOnce() -> V) -> &V {
        self.memo.get_or_update(stamps, make)
    }

    /// The value as last made, whatever moved since (`None`: never made, or let go): for a
    /// read that can't make it (from `&self`).
    pub fn last(&self) -> Option<&V> {
        self.memo.value()
    }
}

impl<S, V> Purge for Derived<S, V> {
    /// Let go: made again at the next read.
    fn purge(&mut self) {
        self.memo.purge();
    }
}

#[cfg(test)]
#[path = "../tests/unit/derived.rs"]
mod tests;
