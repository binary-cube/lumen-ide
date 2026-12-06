//! Where a list's rows come from and which are shown: the owner's rows as the list reads
//! them ([`ListSource`], an adapter over whatever the owner keeps), the rows shown in order
//! ([`Shape`], a strategy: every row for a list, the open folders' for a tree) and the rows as
//! the keys see them ([`Keyed`]).

use super::{Row, RowKind};
use crate::row_keys::Rows;

/// The rows a list shows, kept by its owner: asked for only what's in view. An adapter: the
/// owner's own rows (files, branches, connections) read where they are, nothing copied.
pub trait ListSource {
    /// A row's identity: it survives the rows being listed again, sorted, filtered.
    type Key: Clone + PartialEq;
    /// Changes whenever the rows do (a listing, a rename): what's worked out from them is kept
    /// until then.
    fn generation(&self) -> u64;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn key(&self, i: usize) -> Self::Key;
    /// Row `i`'s key is `key`: what painting asks of every row shown, so a source whose keys
    /// own text (a path, a name) compares in place instead of making one.
    fn is_key(&self, i: usize, key: &Self::Key) -> bool {
        self.key(i) == *key
    }
    /// What row `i` shows.
    fn row(&self, i: usize) -> Row<'_>;
    /// How many rows at its start stay at the top while the rest scrolls (All branches,
    /// HEAD); a tree's are top-level leaves.
    fn pinned(&self) -> usize {
        0
    }
}

/// The rows shown, in order: which source row each is, its depth, whether it folds and is
/// open (a list's: every row, flat; a tree's: those whose folders are open). A strategy: the
/// list's keys, paint and mouse walk either alike.
pub trait Shape {
    /// Changes whenever the rows shown do (the source's generation, a fold).
    fn stamp(&self) -> u64;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The source row shown `n`th.
    fn source(&self, n: usize) -> usize;
    fn depth(&self, n: usize) -> usize;
    /// It folds, and is open; `None`: a leaf.
    fn folder(&self, n: usize) -> Option<bool>;
}

/// A list's shape: every row, flat (its length, the source's generation).
pub(crate) struct Flat(pub usize, pub u64);

impl Flat {
    /// The shape of all of `source`'s rows.
    pub(crate) fn of<S: ListSource + ?Sized>(source: &S) -> Self {
        Self(source.len(), source.generation())
    }
}

impl Shape for Flat {
    fn stamp(&self) -> u64 {
        self.1
    }
    fn len(&self) -> usize {
        self.0
    }
    fn source(&self, n: usize) -> usize {
        n
    }
    fn depth(&self, _: usize) -> usize {
        0
    }
    fn folder(&self, _: usize) -> Option<bool> {
        None
    }
}

/// The rows as the keys see them (a shape over a source).
pub(crate) struct Keyed<'a, S: ListSource + ?Sized> {
    pub(crate) source: &'a S,
    pub(crate) shape: &'a dyn Shape,
    /// Titles that fold are chosen too (`HeaderLook::chosen`).
    pub(crate) titles: bool,
}

impl<S: ListSource + ?Sized> Rows for Keyed<'_, S> {
    fn len(&self) -> usize {
        self.shape.len()
    }
    fn depth(&self, n: usize) -> usize {
        self.shape.depth(n)
    }
    fn folder(&self, n: usize) -> Option<bool> {
        self.shape.folder(n)
    }
    fn name(&self, n: usize) -> &str {
        self.source.row(self.shape.source(n)).label
    }
    fn selectable(&self, n: usize) -> bool {
        match self.source.row(self.shape.source(n)).kind {
            RowKind::Item => true,
            RowKind::Header => self.titles && self.shape.folder(n).is_some(),
            RowKind::Note => false,
        }
    }
}

/// The first rows `(i, j)` whose keys `is_key` compares otherwise than `key` does: what a
/// source overriding `is_key` checks in its tests (`None`: they agree on every pair).
pub fn keys_disagree<S: ListSource + ?Sized>(source: &S) -> Option<(usize, usize)> {
    let n = source.len();
    (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .find(|&(i, j)| source.is_key(i, &source.key(j)) != (source.key(i) == source.key(j)))
}
