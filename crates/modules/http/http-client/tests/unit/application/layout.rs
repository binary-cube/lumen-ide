//! A text laid out as a model, on a pool the test runs: the newest text wins; the same text
//! again lays nothing out.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

fn length(text: &str) -> usize {
    text.len()
}

#[test]
fn the_newest_text_is_laid_out() {
    let manual = Arc::new(Manual::new());
    let mut store =
        Store::run_by(Layout::<usize>::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(LayoutMessage::Lay("ab".into(), length));
    store.drain();
    store.send(LayoutMessage::Lay("abcd".into(), length));
    store.drain();
    assert_eq!(manual.run_all(), 1, "the older never began");
    store.drain();
    assert_eq!(store.model().laid.get().as_deref(), Some(&4));
    store.send(LayoutMessage::Lay("abcd".into(), length));
    store.drain();
    assert_eq!(manual.waiting(), 0, "the same text: nothing to do");
}
