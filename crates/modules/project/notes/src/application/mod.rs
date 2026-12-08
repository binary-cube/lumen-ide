//! What the module's views read, kept apart from how they draw it: each open project's
//! notes ([`notes`]), made at the first view that asks for them and let go with the last.
//!
//! The project's service only notes where the project is and its events ([`attach`]): no
//! file is read, nothing is held until the Notes window or a note's page shows. A view
//! holds a [`Live`] (the model and its following of the disk's changes); the registry holds
//! it weakly, so it goes with the last view.

mod leftover;
pub mod notes;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use kernel::{EventBus, ProjectId, Subscription};
use notes_domain::NotesStore;
use reactive::Shared;
use workbench_model::PerProject;

pub use notes::{Done, NotesMessage, NotesModel};

/// A project's notes while some view shows them: the model, and its subscriptions to the
/// project's events (what changes on disk under the notes' folder is read again).
pub struct Live {
    pub notes: Shared<NotesModel>,
    _following: Vec<Subscription>,
}

impl Drop for Live {
    /// The last view gone: the writes the model hadn't started yet are finished without it.
    fn drop(&mut self) {
        if let Some(left) = self.notes.read(|s| s.model().leftover()) {
            left.finish();
        }
    }
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Live").finish_non_exhaustive()
    }
}

/// An open project, as its service noted it: where it is, its events, its notes while shown.
struct Project {
    root: PathBuf,
    events: EventBus,
    live: Mutex<Weak<Live>>,
}

/// Makes the disk's port for a project's root (the one place naming the infrastructure is
/// the module's root).
pub type MakeStore = fn(&Path) -> Arc<dyn NotesStore>;

// process-wide: each open project's place and events, held weakly (gone with its service's
// subscription when the project closes).
static OPEN: PerProject<Project> = PerProject::new();

/// Project `id` noted (its service attaching): nothing read yet. The subscription returned
/// keeps it until the project closes.
pub(crate) fn attach(id: ProjectId, (root, events): (&Path, &EventBus)) -> Subscription {
    let project = Arc::new(Project {
        root: root.to_path_buf(),
        events: events.clone(),
        live: Mutex::new(Weak::new()),
    });
    OPEN.insert(id, &project);
    Subscription::on_end(move || {
        drop(project);
        OPEN.remove(id);
    })
}

/// Project `id`'s notes, made now if no view holds them (`store` makes the disk's port).
pub(crate) fn live(id: ProjectId, store: MakeStore) -> Option<Arc<Live>> {
    let project = OPEN.get(id)?;
    let mut slot = project.live.lock().ok()?;
    if let Some(live) = slot.upgrade() {
        return Some(live);
    }
    let made = Arc::new(start(store(&project.root), &project.events));
    *slot = Arc::downgrade(&made);
    Some(made)
}

/// A model on `store`, following `events`, its first read asked.
pub(crate) fn start(store: Arc<dyn NotesStore>, events: &EventBus) -> Live {
    live_on(Shared::new(NotesModel::new(store)), events)
}

/// `notes` following `events`, its first read asked.
pub(crate) fn live_on(notes: Shared<NotesModel>, events: &EventBus) -> Live {
    notes.send(NotesMessage::Load);
    let dir = notes.read(|s| s.model().store().dir());
    let following = follow(&notes, (&dir, events));
    Live { notes, _following: following }
}

/// The project's events about the notes' folder, sent to the model as paths changed.
fn follow(notes: &Shared<NotesModel>, (dir, events): (&Path, &EventBus)) -> Vec<Subscription> {
    let relevant = {
        let dir = dir.to_path_buf();
        move |paths: &mut dyn Iterator<Item = &PathBuf>| -> Vec<PathBuf> {
            paths.filter(|p| p.starts_with(&dir) || dir.starts_with(p)).cloned().collect()
        }
    };
    let send = move |inbox: &reactive::Inbox<NotesMessage>, paths: Vec<PathBuf>| {
        if !paths.is_empty() {
            inbox.send(NotesMessage::Changed(paths));
        }
    };
    let (inbox, pick) = (notes.inbox(), relevant.clone());
    let changed = events.subscribe(move |e: &workspace::events::EntriesChanged| {
        send(&inbox, pick(&mut e.paths.iter()));
    });
    let (inbox, pick) = (notes.inbox(), relevant.clone());
    let written = events.subscribe(move |e: &workspace::events::FilesWritten| {
        send(&inbox, pick(&mut e.paths.iter()));
    });
    let (inbox, pick) = (notes.inbox(), relevant.clone());
    let deleted = events.subscribe(move |e: &workspace::events::EntriesDeleted| {
        send(&inbox, pick(&mut e.paths.iter()));
    });
    let (inbox, pick) = (notes.inbox(), relevant);
    let renamed = events.subscribe(move |e: &workspace::events::FileRenamed| {
        send(&inbox, pick(&mut [&e.from, &e.to].into_iter()));
    });
    vec![changed, written, deleted, renamed]
}

#[cfg(test)]
#[path = "../../tests/unit/application/mod.rs"]
pub(crate) mod tests;

/// A disk in memory, for the tests of the model and the views.
#[cfg(test)]
#[path = "../../tests/unit/application/fake_store.rs"]
pub(crate) mod fake;
