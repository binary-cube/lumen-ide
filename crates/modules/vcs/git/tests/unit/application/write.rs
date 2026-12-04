//! A dialog's write as a model, on a pool the test runs: one at a time, then what came of it.

use super::*;

use std::sync::Arc;

use kernel::work::{Manual, Runner};
use reactive::Store;

/// Asked twice: run once; done, it says what it made; failed, what git said.
#[test]
fn a_write_runs_once_then_says_what_came() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(GitWrite::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(WriteMessage::Run("git-commit", Box::new(|| Ok(1))));
    store.send(WriteMessage::Run("git-commit", Box::new(|| Ok(2))));
    store.drain();
    assert!(store.model().running());
    assert_eq!(manual.run_all(), 1, "the second waits for nothing: it was refused");
    store.drain();
    assert_eq!(*store.model().phase.get(), Phase::Done(1));
    store.send(WriteMessage::Run("git-commit", Box::new(|| Err(VcsError::NoRemote))));
    store.drain();
    manual.run_all();
    store.drain();
    assert!(store.model().failed().is_some() && !store.model().running());
}
