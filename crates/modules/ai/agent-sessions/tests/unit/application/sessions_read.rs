use super::*;
use kernel::work::Manual;
use reactive::Store;

/// An older read's answer is let go; the newest ends the read.
#[test]
fn an_older_read_is_let_go() {
    // Nothing runs by itself: the answers are the test's.
    let mut store = Store::run_by(SessionsRead::default(), Arc::new(Manual::default()));
    let asked = ReadAsked { agents: Vec::new(), root: "/p".into(), limit: 20, project: None };
    store.send(ReadMessage::Read(asked.clone()));
    store.send(ReadMessage::Read(asked));
    store.drain();
    assert_eq!(store.model().reading, Some(20));
    store.send(ReadMessage::Found(1, Found::default()));
    store.drain();
    assert!(store.model().found.get().is_none(), "read 1 isn't the newest");
    store.send(ReadMessage::Found(2, Found { more: true, ..Found::default() }));
    store.drain();
    assert_eq!(store.model().reading, None);
    assert!(store.model().found.get().as_ref().is_some_and(|f| f.more));
}
