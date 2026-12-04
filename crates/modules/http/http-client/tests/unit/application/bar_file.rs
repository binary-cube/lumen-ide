//! A `.http` file's bar as a model: the newest text read wins.

use super::*;
use kernel::work::{Manual, Runner};
use reactive::Store;

/// A big text asked, then a small one read at once: the big one's answer, late, is let go.
#[test]
fn a_late_read_never_replaces_a_newer_one() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(
        BarFile::new("/p/a.http".into(), None),
        Arc::clone(&manual) as Arc<dyn Runner>,
    );
    store.send(BarMessage::Parse(1, Arc::from("### A\nGET https://e.com/a\n")));
    store.drain();
    let small: Arc<str> = Arc::from("GET https://e.com/b\n");
    let parsed = Arc::new(http_requests::parse(&small));
    store.send(BarMessage::Parsed(None, (2, small, parsed)));
    store.drain();
    assert_eq!(manual.run_all(), 1, "the big one's read ran");
    store.drain();
    assert_eq!(store.model().parsed.get().0, 2, "the newer one stays");
}
