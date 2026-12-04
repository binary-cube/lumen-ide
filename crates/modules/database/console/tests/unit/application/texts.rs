//! The consoles' texts as a model, on a pool the test runs: read once, one by one.

use super::*;

use std::sync::Arc;

use kernel::work::{Manual, Runner};
use reactive::Store;

#[test]
fn the_texts_not_known_are_read_once() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(ConsoleTexts::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(TextsMessage::Open(vec![Some("open".into()), None]));
    let missing = std::env::temp_dir().join(format!("console-{:x}.sql", kernel::id::new_uuid()));
    let inbox = store.inbox();
    store.send(TextsMessage::Read(vec![(1, missing.clone())], inbox.clone()));
    store.send(TextsMessage::Read(vec![(1, missing)], inbox));
    store.drain();
    assert!(store.model().reading && !store.model().all_read());
    assert_eq!(manual.run_all(), 1, "read once");
    store.drain();
    assert!(store.model().all_read() && !store.model().reading);
    assert_eq!(store.model().texts.get()[1].as_deref(), Some(""), "a file not read: empty");
}
