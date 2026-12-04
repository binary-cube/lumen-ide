use super::*;
use reactive::Store;

/// Without the project's queries nothing is built, but the types centered are kept: the
/// first has nothing before it, the next goes back to it.
#[test]
fn the_history_follows_the_types_centered() {
    let mut store = Store::new(ClassBuild::default());
    store.send(ClassMessage::Refocus("App\\Repo".into()));
    store.send(ClassMessage::Refocus("app\\repo".into()));
    store.send(ClassMessage::Refocus("App\\Base".into()));
    store.drain();
    assert_eq!(store.model().history.items(), ["App\\Repo"], "the same type isn't centered twice");
    store.send(ClassMessage::Back);
    store.drain();
    assert_eq!(store.model().fqn.get(), "App\\Repo");
    assert!(store.model().history.is_empty());
}

/// An older build's answer is let go; none found is said as missing.
#[test]
fn an_older_build_is_let_go() {
    let mut store = Store::new(ClassBuild::default());
    store.send(ClassMessage::Refocus("App\\Repo".into()));
    store.drain();
    let before = store.model().built.stamp();
    store.send(ClassMessage::Built(0, None));
    store.drain();
    assert_eq!(store.model().built.stamp(), before);
    store.send(ClassMessage::Built(1, None));
    store.drain();
    assert!(store.model().missing);
}
