//! What a view was given (`Viewer::set_data`, `ToolPanel::set_data`), read by its type
//! fluently: each [`Given::on`] tries one type and the first that matches runs, in place of a
//! chain of `if let Some(x) = data.downcast_ref::<X>() … else if …`. The types a view takes
//! are read in one place, one line each.
//!
//! ```ignore
//! Given::of(data)
//!     .on(|view: &ProjectView| self.set_project(view))
//!     .on(|sizes: &LayoutSizes| self.sizes = Some(sizes.clone()))
//!     .on(|TabCommand(id)| self.command(id));
//! ```

use std::any::Any;

/// Data being read by its type; done once one type matched.
pub struct Given<'a> {
    data: &'a dyn Any,
    taken: bool,
}

impl std::fmt::Debug for Given<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Given").field("taken", &self.taken).finish_non_exhaustive()
    }
}

impl<'a> Given<'a> {
    /// `data` to be read.
    pub fn of(data: &'a dyn Any) -> Self {
        Self { data, taken: false }
    }

    /// `then` with the data, when it's a `T` and no type before matched (what it gives back
    /// is let go: a handler's own answer doesn't stop the chain).
    pub fn on<T: Any, R>(mut self, then: impl FnOnce(&'a T) -> R) -> Self {
        if !self.taken
            && let Some(value) = self.data.downcast_ref::<T>()
        {
            self.taken = true;
            let _ = then(value);
        }
        self
    }

    /// Whether some type matched.
    pub fn taken(self) -> bool {
        self.taken
    }
}

#[cfg(test)]
#[path = "../tests/unit/given.rs"]
mod tests;
