//! A project's templates as last read (the global ones and its own), its model: asked to read
//! again when its folder changes, read on the `templates-io` pool through the store's port,
//! the newest reading kept. No I/O here: the store does it, on the worker.

use std::sync::Arc;

use code_templates_domain::{Catalog, FileProblem, Scope, TemplateStore, read_scope};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool the templates are read on.
pub const POOL: &str = "templates-io";

/// A project's templates.
pub struct TemplatesModel {
    store: Arc<dyn TemplateStore>,
    /// The global ones and the project's, resolved (the built-in ones are the load's).
    pub catalog: Tracked<Arc<Catalog>>,
    /// What's wrong in their files (by the place they're in), as last read.
    pub problems: Tracked<Arc<Vec<(Scope, FileProblem)>>>,
    /// Readings asked (each change asks one more: tracked, so its effects run) and the one
    /// last come.
    asked: Tracked<u64>,
    read: u64,
    /// The reading asked last that was started.
    started: u64,
}

impl std::fmt::Debug for TemplatesModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TemplatesModel")
            .field("asked", self.asked.get())
            .field("read", &self.read)
            .finish()
    }
}

/// What reaches it.
#[derive(Debug)]
pub enum TemplatesMessage {
    /// Their files may have changed: read them again.
    Stale,
    /// A reading came (its number; `None`: it fell, nothing changes).
    Read(u64, Option<(Catalog, Vec<(Scope, FileProblem)>)>),
}

impl TemplatesModel {
    pub fn new(store: Arc<dyn TemplateStore>) -> Self {
        Self {
            store,
            catalog: Tracked::new(Arc::new(Catalog::default())),
            problems: Tracked::new(Arc::new(Vec::new())),
            asked: Tracked::new(0),
            read: 0,
            started: 0,
        }
    }

    /// A reading is asked or going on.
    pub fn busy(&self) -> bool {
        self.read < *self.asked.get()
    }
}

impl Model for TemplatesModel {
    type Message = TemplatesMessage;
    const NAME: &'static str = "code-templates";

    fn apply(&mut self, message: TemplatesMessage, write: &mut Write) {
        match message {
            TemplatesMessage::Stale => self.asked.update(write, |n| *n += 1),
            TemplatesMessage::Read(n, read) => {
                // An older reading than one already come: let go.
                if n <= self.read {
                    return;
                }
                self.read = n;
                if let Some((catalog, problems)) = read {
                    self.catalog.set(write, Arc::new(catalog));
                    self.problems.set(write, Arc::new(problems));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, TemplatesMessage>) {
        let n = *self.asked.get();
        if self.started >= n {
            return;
        }
        self.started = n;
        let store = Arc::clone(&self.store);
        let job = move || TemplatesMessage::Read(n, Some(read_all(store.as_ref())));
        run.start_or(Work::on(POOL), ("read", n), (job, TemplatesMessage::Read(n, None)));
    }
}

/// The global templates and the project's, resolved, and what's wrong in their files (by
/// the place they're in).
pub fn read_all(store: &dyn TemplateStore) -> (Catalog, Vec<(Scope, FileProblem)>) {
    let mut templates = Vec::new();
    let mut problems = Vec::new();
    for scope in [Scope::Global, Scope::Project] {
        let (files, unread) = store.files(scope);
        let (read, wrong) = read_scope(scope, &files);
        templates.extend(read);
        problems.extend(unread.into_iter().chain(wrong).map(|p| (scope, p)));
    }
    (Catalog::new(templates), problems)
}

#[cfg(test)]
#[path = "../../tests/unit/application/catalog.rs"]
pub(crate) mod tests;
