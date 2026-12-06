//! A tree made one way, said once (a factory method): a view whose tree has a look of its own
//! (its rows' height, its indentation, a filter field) names a preset, and its field is a
//! [`Preset`] — `Default` (so the view derives it) and read as the tree it is (`Deref`) —
//! never a wrapper of its own written again.

use std::hash::Hash;
use std::marker::PhantomData;

use super::TreeView;

/// How a tree of `K` keys is made (its look, its filter).
pub trait TreePreset<K> {
    fn made() -> TreeView<K>;
}

/// A tree made by preset `P` (see the module's doc).
pub struct Preset<K, P> {
    tree: TreeView<K>,
    made_by: PhantomData<fn() -> P>,
}

impl<K: Clone + Eq + Hash, P: TreePreset<K>> Default for Preset<K, P> {
    fn default() -> Self {
        Self { tree: P::made(), made_by: PhantomData }
    }
}

impl<K, P> std::ops::Deref for Preset<K, P> {
    type Target = TreeView<K>;
    fn deref(&self) -> &TreeView<K> {
        &self.tree
    }
}

impl<K, P> std::ops::DerefMut for Preset<K, P> {
    fn deref_mut(&mut self) -> &mut TreeView<K> {
        &mut self.tree
    }
}

impl<K: std::fmt::Debug, P> std::fmt::Debug for Preset<K, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.tree.fmt(f)
    }
}
