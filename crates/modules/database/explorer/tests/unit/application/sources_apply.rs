//! The passwords kept after Apply: waited for, told once when they fail, the window closed
//! once they're kept when OK asked; a late outcome of an Apply before is let go.

use super::*;
use reactive::Store;

fn applied(store: &mut Store<SourcesApply>, secrets: bool) -> u64 {
    let n = store.model().next();
    store.send(ApplyMessage::Applied { n, secrets });
    store.drain();
    n
}

#[test]
fn ok_closes_once_the_passwords_are_kept() {
    let mut store = Store::new(SourcesApply::default());
    let n = applied(&mut store, true);
    store.send(ApplyMessage::CloseWhenKept);
    store.drain();
    assert!(!*store.model().close_now.get(), "still being kept");
    store.send(ApplyMessage::Kept(n, Ok(())));
    store.drain();
    assert!(*store.model().close_now.get());
}

#[test]
fn without_passwords_ok_closes_at_once() {
    let mut store = Store::new(SourcesApply::default());
    applied(&mut store, false);
    store.send(ApplyMessage::CloseWhenKept);
    store.drain();
    assert!(*store.model().close_now.get());
}

#[test]
fn a_failure_is_told_once_and_keeps_the_window_open() {
    let mut store = Store::new(SourcesApply::default());
    let n = applied(&mut store, true);
    store.send(ApplyMessage::CloseWhenKept);
    store.send(ApplyMessage::Kept(n, Err("locked".into())));
    store.drain();
    assert_eq!(store.model().untold(), Some("locked"));
    assert!(!*store.model().close_now.get(), "the failure stays shown");
    store.send(ApplyMessage::Told);
    store.drain();
    assert_eq!(store.model().untold(), None);
    assert_eq!(store.model().failure(), Some("locked"));
}

#[test]
fn a_late_outcome_of_an_apply_before_is_let_go() {
    let mut store = Store::new(SourcesApply::default());
    let first = applied(&mut store, true);
    applied(&mut store, true);
    store.send(ApplyMessage::Kept(first, Err("old".into())));
    store.drain();
    assert_eq!(store.model().failure(), None);
}
