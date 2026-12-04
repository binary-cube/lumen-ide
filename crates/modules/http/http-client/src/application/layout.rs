//! A file's text laid out as a model (the component rule): the text as last given (the tab's,
//! or the editor's at a Play), and what it lays out to, worked out on a worker. The newest
//! text wins (an older layout is let go); the one shown stays till the new one is ready.

use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool its layouts run on (its threads named so in the Task Manager).
pub const POOL: &str = "http-graph";

/// What lays a text out.
pub type Lay<G> = fn(&str) -> G;

/// The model's state.
pub struct Layout<G> {
    /// The text as last given.
    pub text: Tracked<Option<Arc<str>>>,
    /// What the newest text lays out to (`None`: not yet).
    pub laid: Tracked<Option<Arc<G>>>,
    asked: Option<Lay<G>>,
    layouts: u64,
}

impl<G> Default for Layout<G> {
    fn default() -> Self {
        Self { text: Tracked::default(), laid: Tracked::default(), asked: None, layouts: 0 }
    }
}

impl<G> std::fmt::Debug for Layout<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Layout").field("layouts", &self.layouts).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum LayoutMessage<G> {
    /// A text to lay out, and how (the same text again: nothing).
    Lay(Arc<str>, Lay<G>),
    Laid(u64, G),
}

impl<G> std::fmt::Debug for LayoutMessage<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Lay(..) => "Lay",
            Self::Laid(..) => "Laid",
        })
    }
}

impl<G: Send + Sync + 'static> Model for Layout<G> {
    type Message = LayoutMessage<G>;
    const NAME: &'static str = "http-layout";

    fn apply(&mut self, message: LayoutMessage<G>, write: &mut Write) {
        match message {
            LayoutMessage::Lay(text, lay) => {
                if self.text.get().as_deref() == Some(&*text) && self.laid.get().is_some() {
                    return;
                }
                self.text.set(write, Some(text));
                self.layouts += 1;
                self.asked = Some(lay);
            }
            LayoutMessage::Laid(number, laid) => {
                if number == self.layouts {
                    self.laid.set(write, Some(Arc::new(laid)));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, LayoutMessage<G>>) {
        let Some(lay) = self.asked.take() else { return };
        let Some(text) = self.text.get().clone() else { return };
        let number = self.layouts;
        run.start(Work::on(POOL), ("lay", number), move || LayoutMessage::Laid(number, lay(&text)));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/layout.rs"]
mod tests;
