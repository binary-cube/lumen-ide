//! The project's search as a model, on a pool the test runs: the newest search wins; every
//! occurrence comes in batches, then its end; a newer request lets an older scan's lines go.

use super::*;
use workspace::FileMatch;

use kernel::work::{Manual, Runner};
use reactive::Store;

use indexing_domain::fakes::Memory;

fn store() -> (Arc<Manual>, Store<Search>) {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(Search::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let queries: Arc<dyn ProjectQueries> =
        Arc::new(Memory(vec![("src/Cart.php", "class Cart {}\nnew Cart();\n".into())]));
    let inbox = store.inbox();
    store.send(SearchMessage::Open(queries, inbox));
    store.drain();
    (manual, store)
}

fn matcher(text: &str) -> document::Matcher {
    let query = document::SearchQuery {
        pattern: text.into(),
        whole_word: false,
        case_sensitive: true,
        regex: false,
    };
    document::Matcher::new(&query).unwrap().unwrap()
}

/// Two searches asked: only the newest one's answer is shown; `name:line` keeps its place.
#[test]
fn the_newest_search_wins() {
    let (_, mut store) = store();
    store.send(SearchMessage::Search(Asked { query: "Cart.php:3".into(), ..Asked::default() }));
    store.send(SearchMessage::Search(Asked { query: "Cart".into(), ..Asked::default() }));
    store.drain();
    assert!(store.model().busy());
    assert_eq!(*store.model().place.get(), None, "the newest has no line");
    store.send(SearchMessage::Searched(1, Searched::default()));
    store.drain();
    assert!(store.model().results.get().is_none(), "an older one's answer is let go");
    let named = vec![FileMatch { path: "src/Cart.php".into(), score: 1, name_positions: vec![] }];
    store.send(SearchMessage::Searched(2, Searched { named, ..Searched::default() }));
    store.drain();
    assert_eq!(store.model().results.get().as_ref().map(|r| r.named.len()), Some(1));
    assert!(!store.model().busy());
}

/// Every occurrence: found by the scan in batches, then done; a search asked after lets its
/// lines go.
#[test]
fn every_occurrence_comes_then_its_end() {
    let (manual, mut store) = store();
    store.send(SearchMessage::Exact(matcher("Cart"), Files::default()));
    store.drain();
    assert_eq!(*store.model().exact.get(), Some(ExactState { done: false, capped: false }));
    manual.run_all();
    store.drain();
    assert_eq!(store.model().found.get().len(), 2);
    assert_eq!(*store.model().exact.get(), Some(ExactState { done: true, capped: false }));
    assert!(store.model().matcher.is_some() && !store.model().busy());
    store.send(SearchMessage::Search(Asked { query: "Cart".into(), ..Asked::default() }));
    store.drain();
    assert!(store.model().found.get().is_empty() && store.model().exact.get().is_none());
    assert!(store.model().matcher.is_none());
}
