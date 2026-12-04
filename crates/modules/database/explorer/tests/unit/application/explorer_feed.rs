//! What the database window hears: the changes merged until it takes them (each once, in
//! the order first heard), the failed marks set and cleared, nothing read without sessions.

use super::*;
use reactive::Store;

fn feed() -> Store<ExplorerFeed> {
    let mut store = Store::new(ExplorerFeed::default());
    store.send(FeedMessage::Project(None, Arc::new(|| {})));
    store.drain();
    store
}

#[test]
fn what_is_heard_is_merged_until_taken() {
    let mut store = feed();
    let source = DataSourceId::new();
    let inbox = store.inbox();
    for change in [Change::Sources, Change::Structure(source), Change::Sources] {
        let _ = inbox.send(FeedMessage::Heard(change));
    }
    store.drain();
    let taken = store.model().take_came();
    assert_eq!(taken.changed, [Change::Sources, Change::Structure(source)]);
    assert!(taken.reads.is_empty());
    assert!(store.model().take_came().changed.is_empty(), "taken once");
}

#[test]
fn a_failed_session_is_marked_until_it_opens() {
    let mut store = feed();
    let source = DataSourceId::new();
    store.send(FeedMessage::Connection { source, failed: true, open: false });
    store.drain();
    assert!(store.model().failed.get().contains(&source));
    // Closed without failing: still marked.
    store.send(FeedMessage::Connection { source, failed: false, open: false });
    store.drain();
    assert!(store.model().failed.get().contains(&source));
    store.send(FeedMessage::Connection { source, failed: false, open: true });
    store.drain();
    assert!(!store.model().failed.get().contains(&source));
}

#[test]
fn without_sessions_nothing_is_read() {
    let mut store = feed();
    store.send(FeedMessage::Ask(vec![Need::Tables(DataSourceId::new())]));
    store.drain();
    assert!(store.model().reading_none());
    assert!(store.model().take_unreachable().is_empty());
}
