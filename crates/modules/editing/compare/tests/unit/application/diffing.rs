use super::*;
use kernel::work::AtOnce;
use reactive::Store;
use std::sync::Arc;

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// Asked, the differences come back found; a side saved comes back with them.
#[test]
fn the_differences_are_found_for_what_was_asked() {
    let mut store = Store::run_by(Diffing::default(), Arc::new(AtOnce));
    let saved = Some((Side::Right, lines("a\nc")));
    store.send(DiffMessage::Ask(DiffAsked {
        left: lines("a\nb"),
        right: lines("a\nc"),
        base: None,
        saved,
    }));
    for _ in 0..4 {
        store.drain();
    }
    let model = store.model();
    assert!(!model.busy);
    let found = model.found.get().clone().unwrap();
    assert_eq!(found.chunks.chunks, diff_lines(&lines("a\nb"), &lines("a\nc")));
    assert_eq!(found.saved.map(|(side, _)| side), Some(Side::Right));
}

/// An older request's answer is let go: the newest wins.
#[test]
fn an_older_answer_is_let_go() {
    let mut store = Store::run_by(Diffing::default(), Arc::new(AtOnce));
    store.send(DiffMessage::Ask(DiffAsked::default()));
    store.drain();
    store.send(DiffMessage::Found(0, Found::default()));
    store.drain();
    assert_eq!(store.model().found.get().as_ref().map(|f| f.chunks.chunks.len()), Some(0));
    let before = store.model().found.stamp();
    store.send(DiffMessage::Found(0, Found::default()));
    store.drain();
    assert_eq!(store.model().found.stamp(), before, "request 0 isn't the newest");
}
