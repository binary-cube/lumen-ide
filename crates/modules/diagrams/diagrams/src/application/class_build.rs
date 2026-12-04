//! A type's class diagram as a model (the component rule): the type centered, the ones
//! centered before (← goes back), the diagram built for it, and whether there's none (the
//! type isn't indexed).
//!
//! Building is its effect, on the `diagram` pool, through the project's queries (the symbol
//! index): a newer type's build replaces one not begun, and an older answer is let go. One
//! that falls is shown as none, as when nothing is found.

use std::sync::Arc;

use code_intelligence::ClassDiagram;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use ui_components::diagram::History;
use workbench_model::ProjectQueries;

/// The pool diagrams are built on.
const POOL: &str = "diagram";

/// The model's state.
#[derive(Default)]
pub struct ClassBuild {
    queries: Option<Arc<dyn ProjectQueries>>,
    /// The type centered.
    pub fqn: Tracked<String>,
    /// The types centered before.
    pub history: History<String>,
    /// The diagram built last (`None`: none yet, or none for the type).
    pub built: Tracked<Option<Arc<ClassDiagram>>>,
    /// Nothing to show: the type isn't indexed.
    pub missing: bool,
    /// A build to start; builds counted (the newest one's answer is kept).
    asked: bool,
    builds: u64,
}

impl std::fmt::Debug for ClassBuild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClassBuild").field("fqn", self.fqn.get()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ClassMessage {
    /// Opened on a type, with the project's queries.
    Open { queries: Arc<dyn ProjectQueries>, fqn: String },
    /// Another type centered (the current one goes in the history).
    Refocus(String),
    /// Back to the type centered before.
    Back,
    /// Build `n`'s answer.
    Built(u64, Option<ClassDiagram>),
    /// A diagram shown as given (tests, snapshots).
    Show(Option<ClassDiagram>),
}

impl ClassBuild {
    fn build(&mut self, fqn: String, write: &mut Write) {
        self.fqn.set(write, fqn);
        self.builds += 1;
        self.asked = self.queries.is_some();
    }

    fn show(&mut self, diagram: Option<ClassDiagram>, write: &mut Write) {
        self.missing = diagram.is_none();
        self.built.set(write, diagram.map(Arc::new));
    }
}

impl Model for ClassBuild {
    type Message = ClassMessage;
    const NAME: &'static str = "class-diagram";

    fn apply(&mut self, message: ClassMessage, write: &mut Write) {
        match message {
            ClassMessage::Open { queries, fqn } => {
                self.queries = Some(queries);
                self.history.clear();
                self.build(fqn, write);
            }
            ClassMessage::Refocus(fqn) => {
                if fqn.eq_ignore_ascii_case(self.fqn.get()) {
                    return;
                }
                // Nothing centered yet: nothing to go back to.
                let current = self.fqn.get().clone();
                if !current.is_empty() {
                    self.history.push(current);
                }
                self.build(fqn, write);
            }
            ClassMessage::Back => {
                let Some(previous) = self.history.pop() else { return };
                self.build(previous, write);
            }
            ClassMessage::Built(n, diagram) => {
                if n == self.builds {
                    self.show(diagram, write);
                }
            }
            ClassMessage::Show(diagram) => self.show(diagram, write),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ClassMessage>) {
        if !std::mem::take(&mut self.asked) {
            return;
        }
        let Some(queries) = self.queries.clone() else { return };
        let (fqn, n) = (self.fqn.get().clone(), self.builds);
        let job = move || ClassMessage::Built(n, queries.class_diagram(&fqn));
        run.start_or(Work::on(POOL), ("build", n), (job, ClassMessage::Built(n, None)));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/class_build.rs"]
mod tests;
