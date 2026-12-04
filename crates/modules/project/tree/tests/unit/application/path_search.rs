use super::*;

/// An older search's answer is let go, a cancelled one's too: only the newest is taken,
/// once.
#[test]
fn only_the_newest_answer_is_taken() {
    let mut store = Store::new(PathFinding::default());
    store.send(FindMessage::Cancel);
    store.drain();
    let before = store.model().found.stamp();
    store.send(FindMessage::Found(0, PathResults::default()));
    store.drain();
    assert_eq!(store.model().found.stamp(), before, "cancelled meanwhile");
    store.send(FindMessage::Found(1, PathResults::default()));
    store.drain();
    assert!(store.model().found.get().is_some());

    let mut search = PathSearch::default();
    assert!(search.take().is_none(), "nothing asked");
}
