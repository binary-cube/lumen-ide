//! A log's history as a model, on a pool the test runs: the first page at once, the next one
//! when asked (never two at once), a page for an earlier source let go.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

use crate::fake::{FakeRepository, entry};

/// A line of `count` commits, newest first (`c{count-1}` … `c0`).
fn line(count: usize) -> Source {
    let ids: Vec<String> = (0..count).rev().map(|i| format!("c{i}")).collect();
    let log = ids
        .iter()
        .enumerate()
        .map(|(at, id)| {
            let parent: Vec<&str> = ids.get(at + 1).map(String::as_str).into_iter().collect();
            entry(id, &parent)
        })
        .collect();
    let repo: Arc<dyn Repository> = Arc::new(FakeRepository { log, ..Default::default() });
    Source { repo, path: None, filter: LogFilter::default() }
}

fn store() -> (Store<History>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let store = Store::run_by(History::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    (store, manual)
}

/// What the pool holds run, what came applied (as the view's polls do).
fn settle(store: &mut Store<History>, manual: &Manual) {
    for _ in 0..3 {
        manual.run_all();
        store.drain();
    }
}

/// A short history is read whole with its first page.
#[test]
fn a_short_history_is_read_whole_at_once() {
    let (mut store, manual) = store();
    store.send(HistoryMessage::Reset(Some(line(3))));
    store.drain();
    assert!(store.model().reading());
    settle(&mut store, &manual);
    let rows: Vec<&str> =
        store.model().rows.get().iter().map(|r| r.entry.commit.id.as_str()).collect();
    assert_eq!(rows, ["c2", "c1", "c0"]);
    assert!(*store.model().complete.get() && !store.model().reading());
}

/// A long one a page at a time: the next only when asked, and asked twice while it's read,
/// read once.
#[test]
fn the_next_page_is_read_when_asked_and_once() {
    let (mut store, manual) = store();
    store.send(HistoryMessage::Reset(Some(line(PAGE + 5))));
    settle(&mut store, &manual);
    assert_eq!(store.model().rows.get().len(), PAGE);
    assert!(!*store.model().complete.get());
    assert!(!store.model().reading(), "nothing more until it's asked");
    store.send(HistoryMessage::More);
    store.send(HistoryMessage::More);
    store.drain();
    assert_eq!(manual.run_all(), 1, "one page read");
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().rows.get().len(), PAGE + 5);
    assert!(*store.model().complete.get());
    store.send(HistoryMessage::More);
    store.drain();
    assert_eq!(manual.run_all(), 0, "nothing left to read");
}

/// Read anew while a page is out: that page is let go, the rows are the new source's.
#[test]
fn a_page_for_an_earlier_source_is_let_go() {
    let (mut store, manual) = store();
    store.send(HistoryMessage::Reset(Some(line(3))));
    store.drain();
    store.send(HistoryMessage::Reset(Some(line(2))));
    settle(&mut store, &manual);
    let rows: Vec<&str> =
        store.model().rows.get().iter().map(|r| r.entry.commit.id.as_str()).collect();
    assert_eq!(rows, ["c1", "c0"]);
    store.send(HistoryMessage::Reset(None));
    store.drain();
    assert!(store.model().rows.get().is_empty() && !store.model().reading());
}
