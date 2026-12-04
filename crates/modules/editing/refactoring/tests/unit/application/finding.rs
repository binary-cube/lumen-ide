//! A refactoring's search as a model, on a pool the test runs: the newest wins, an older one
//! stopped; one that stopped leaves an empty result.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

/// Searched twice: the first is stopped and let go, the second's answer shown.
#[test]
fn the_newest_search_wins() {
    let manual = Arc::new(Manual::new());
    let mut store =
        Store::run_by(Finding::<Vec<u32>>::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(FindingMessage::Find("t", Box::new(|_| Some(vec![1]))));
    store.drain();
    store.send(FindingMessage::Find("t", Box::new(|_| Some(vec![2]))));
    store.drain();
    assert!(store.model().found.get().is_none(), "searching");
    assert_eq!(manual.run_all(), 1, "the first never began");
    store.drain();
    assert_eq!(store.model().found.get().as_deref(), Some(&[2][..]));
    // A search that stopped: empty, not searched for ever.
    store.send(FindingMessage::Find("t", Box::new(|_| None)));
    store.drain();
    manual.run_all();
    store.drain();
    assert_eq!(store.model().found.get().as_deref(), Some(&[][..]));
}
