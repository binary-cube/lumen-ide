//! A session with its agent as a model, on a pool the test runs: started (here: failed, or
//! missing), nothing sent without a process, taken to a terminal, looked for again.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

#[test]
fn the_agent_s_phases_follow_what_starting_came_to() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(Chat::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    assert!(matches!(store.model().phase.get(), Phase::Idle));
    store.send(ChatMessage::Started(Started::Missing(None)));
    store.drain();
    assert!(matches!(store.model().phase.get(), Phase::Missing(None)));
    // No process: nothing typed, nothing sent.
    store.send(ChatMessage::Send("hello".into()));
    store.drain();
    assert!(store.model().conversation.get().items.is_empty() && !store.model().ready());
    store.send(ChatMessage::Again);
    store.drain();
    assert!(matches!(store.model().phase.get(), Phase::Idle));
    store.send(ChatMessage::Started(Started::Failed("gone".into())));
    store.drain();
    assert!(matches!(store.model().phase.get(), Phase::Failed(why) if why == "gone"));
    store.send(ChatMessage::Moved);
    store.drain();
    assert!(matches!(store.model().phase.get(), Phase::Moved));
    assert_eq!(manual.waiting(), 0, "nothing started without a Begin");
}
