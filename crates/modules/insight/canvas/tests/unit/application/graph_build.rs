//! The canvas's graph as a model, on a pool the test runs: with no project nothing is asked;
//! an older build's answer is let go, one that came with nothing ends the wait.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

#[test]
fn only_the_newest_build_is_kept() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(GraphBuild::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(GraphMessage::Request(PathBuf::from("/p/a.php"), None));
    store.drain();
    assert!(!store.model().building, "no project: nothing asked");
    assert_eq!(manual.waiting(), 0);
    // An answer for a request no longer the newest: let go.
    store.send(GraphMessage::Built(7, (0, 0), Some(DepGraph::default())));
    store.drain();
    assert!(store.model().built.get().is_none());
}
