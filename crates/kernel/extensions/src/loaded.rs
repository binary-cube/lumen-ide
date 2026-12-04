//! What a load of the modules shares with whoever lists it (plan 102f): every contribution
//! the app doesn't take for itself (the Services panel's providers, the MCP server's tools,
//! the agents…), kept by its type without the app naming it. The app makes it at its load
//! from what's left; the panels and views get it through `set_data`
//! (`contracts::loaded::LoadedData`), the modules through [`crate::Module::joined`]. A module the load hasn't has nothing there, so turning one
//! off leaves nothing of it behind — never a registry in a `static`.

use std::any::{Any, TypeId};
use std::collections::HashMap;

use crate::{Contribution, Contributions, ModuleId};

/// A load's contributions that no part of the app took for itself, by type: whoever reads a
/// kind lists it here, the app never names it.
#[derive(Default)]
pub struct Loaded {
    kinds: HashMap<TypeId, Vec<Contribution>>,
}

impl From<Contributions> for Loaded {
    /// What's left of a load's contributions once the app took the kinds it uses itself.
    fn from(contributions: Contributions) -> Self {
        Self { kinds: contributions.items }
    }
}

impl Loaded {
    /// One more contribution of type `T`, from `module` (the app's own: under its own id).
    pub fn add<T: Any + Send + Sync>(&mut self, module: ModuleId, item: T) {
        self.kinds.entry(TypeId::of::<T>()).or_default().push((module, Box::new(item)));
    }

    /// The contributions of type `T` replaced by `items` (a test's, a snapshot's own).
    pub fn keep<T: Any + Send + Sync>(&mut self, items: Vec<T>) {
        let module = ModuleId::new_static("kept");
        let kept = items.into_iter().map(|item| (module.clone(), Box::new(item) as _)).collect();
        self.kinds.insert(TypeId::of::<T>(), kept);
    }

    /// Whether module `module` gave anything to this load (a load without it: never).
    pub fn has_module(&self, module: &str) -> bool {
        self.kinds.values().flatten().any(|(id, _)| id.as_str() == module)
    }

    /// The contributions of type `T`, in the order the modules gave them (none: an empty
    /// list). What a kind's readers do with them (one per id, by their order) is theirs.
    pub fn all<T: Clone + 'static>(&self) -> Vec<T> {
        self.kinds
            .get(&TypeId::of::<T>())
            .map(|items| {
                items.iter().filter_map(|(_, item)| item.downcast_ref::<T>()).cloned().collect()
            })
            .unwrap_or_default()
    }
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Loaded").field("kinds", &self.kinds.len()).finish()
    }
}

#[cfg(test)]
#[path = "../tests/unit/loaded.rs"]
mod tests;
