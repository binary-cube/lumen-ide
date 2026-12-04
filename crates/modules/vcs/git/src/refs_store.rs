//! A repository's references as every view shows them — its branches and tags, each local
//! branch against what it tracks, its remotes, the current branch's state, its stashes and
//! submodules: read once in the background, held once for every view of the repository (the
//! log's branches panel, the commit screen's places), read again when they may have moved
//! (a push, a fetch, a pull, a commit, a checkout, a branch or tag made: [`moved`]) — every
//! view following the same copy shows the change at once.
//!
//! A view holds its repository's [`Refs`] while it's open; the last one let go, the copy goes.

use kernel::sync::Locked;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use reactive::{Inbox, Shared};
use version_control::Repository;

pub(crate) use crate::application::refs::RepoRefs;
use crate::application::refs::{RefsMessage, RefsRead};

/// A repository's references, shared by its views: their model, what reaches it from any
/// thread (its inbox), the views' windows woken when a read comes.
pub(crate) struct Refs {
    repo: Arc<dyn Repository>,
    set: Shared<RefsRead>,
    inbox: Inbox<RefsMessage>,
    /// Each view's window followed, while the copy lives.
    // shared with workers: the views' windows added on the UI thread, kept with the copy.
    woken: Mutex<Vec<(kernel::Wake, kernel::Subscription)>>,
}

impl std::fmt::Debug for Refs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Refs").field("root", &self.repo.root()).finish_non_exhaustive()
    }
}

/// The repositories' shared references (held weakly: by their views), by repository (the
/// project's one, which every view of it is given; its root tells [`moved`] which).
// process-wide: each repository's references, held weakly: gone with their views.
static HELD: Mutex<Vec<(usize, PathBuf, Weak<Refs>)>> = Mutex::new(Vec::new());

/// Which repository `repo` is (the same one for each view of a project).
fn identity(repo: &Arc<dyn Repository>) -> usize {
    Arc::as_ptr(repo).cast::<()>() as usize
}

/// `repo`'s shared references (made, and read, if no view holds them yet); `wake` is told
/// when a read comes.
pub(crate) fn of(repo: &Arc<dyn Repository>, wake: Option<kernel::Wake>) -> Arc<Refs> {
    let (id, root) = (identity(repo), repo.root().to_path_buf());
    let refs = {
        let mut held = HELD.locked();
        held.retain(|(.., w)| w.strong_count() > 0);
        match held.iter().find(|(i, ..)| *i == id).and_then(|(.., w)| w.upgrade()) {
            Some(refs) => refs,
            None => {
                let set = Shared::new(RefsRead::new(Arc::clone(repo)));
                let refs = Arc::new(Refs {
                    repo: Arc::clone(repo),
                    inbox: set.inbox(),
                    set,
                    woken: Mutex::new(Vec::new()),
                });
                held.push((id, root, Arc::downgrade(&refs)));
                refs.refresh();
                refs
            }
        }
    };
    if let Some(wake) = wake {
        refs.follow(wake);
    }
    refs
}

/// The references of the repository at `root` may have moved: every view holding them shows
/// them read again.
pub(crate) fn moved(root: &Path) {
    let held: Vec<Arc<Refs>> = HELD
        .locked()
        .iter()
        .filter(|(_, r, _)| r == root)
        .filter_map(|(.., w)| w.upgrade())
        .collect();
    for refs in held {
        refs.refresh();
    }
}

impl Refs {
    /// The last read and its number (`(0, None)`: not read yet), what came taken in first
    /// (the UI thread's).
    pub fn current(&self) -> (u64, Option<Arc<RepoRefs>>) {
        self.set.drain();
        self.set.read(|s| (s.model().reads, s.model().read.get().clone()))
    }

    /// A read is going on (what's shown may change soon).
    pub fn reading(&self) -> bool {
        self.set.read(|s| s.model().reading)
    }

    /// Wakes `wake` too when a read comes.
    pub fn follow(&self, wake: kernel::Wake) {
        let mut woken = self.woken.locked();
        if !woken.iter().any(|(w, _)| Arc::ptr_eq(w, &wake)) {
            let subscription = self.set.add_waker(Arc::clone(&wake));
            woken.push((wake, subscription));
        }
    }

    /// Read again, in the background (one read at a time: one more if asked meanwhile);
    /// from any thread.
    pub fn refresh(&self) {
        self.inbox.send(RefsMessage::Read);
    }
}

#[cfg(test)]
#[path = "../tests/unit/refs_store.rs"]
mod tests;
