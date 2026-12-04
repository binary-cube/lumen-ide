use super::*;

use reactive::Store;

fn tick(generation: u64) -> Tick {
    Tick { generation, now: Arc::new(Frame::default()), history: None }
}

fn number(store: &Store<Listing>) -> u64 {
    store.model().look.get().number
}

/// A look is shown as it comes; paused, the last one waits and is shown when resumed.
#[test]
fn paused_the_last_look_waits_until_resumed() {
    let mut store = Store::new(Listing::default());
    store.send(ListingMessage::Look(tick(1)));
    store.drain();
    assert_eq!(number(&store), 1);
    store.send(ListingMessage::Pause(true));
    store.send(ListingMessage::Look(tick(2)));
    store.send(ListingMessage::Look(tick(3)));
    store.drain();
    assert_eq!(number(&store), 1, "what's shown stays");
    assert_eq!(store.model().waiting().map(|t| t.generation), Some(3), "the last one waits");
    store.send(ListingMessage::Pause(false));
    store.drain();
    assert_eq!(number(&store), 3);
    assert!(store.model().waiting().is_none());
}

/// A choice moves the state's stamp, never the look's; one that changes nothing moves none.
#[test]
fn a_choice_moves_only_the_state() {
    let mut store = Store::new(Listing::default());
    store.send(ListingMessage::Look(tick(1)));
    store.drain();
    let (look, state) = (store.model().look.stamp(), store.model().state.stamp());
    store.send(ListingMessage::Sort(Column::Cpu));
    store.drain();
    assert_eq!(store.model().state.get().sort, (Column::Cpu, false), "again: the other way");
    assert_eq!(store.model().look.stamp(), look);
    assert_ne!(store.model().state.stamp(), state);
    store.send(ListingMessage::Sort(Column::Name));
    store.drain();
    assert_eq!(store.model().state.get().sort, (Column::Name, false), "names: A to Z");
    let before = store.model().state.stamp();
    store.send(ListingMessage::Filter(String::new()));
    store.send(ListingMessage::Group(store.model().state.get().grouping));
    store.drain();
    assert_eq!(store.model().state.stamp(), before, "nothing changed: nothing made again");
    store.send(ListingMessage::Expand("terminal".into()));
    store.send(ListingMessage::Fold(GroupKey::Operations));
    store.drain();
    let state = store.model().state.get();
    assert!(state.expanded.contains("terminal") && state.folded.contains(&GroupKey::Operations));
    store.send(ListingMessage::Expand("terminal".into()));
    store.drain();
    assert!(!store.model().state.get().expanded.contains("terminal"), "again: closed");
}
