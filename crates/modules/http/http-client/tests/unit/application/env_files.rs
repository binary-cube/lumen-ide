//! A folder's environment files as a model, on a pool the test runs: read, then a change
//! written once its wait is over (a newer change replacing the wait), one write at a time.

use super::*;

use std::sync::Arc;

use kernel::work::{Manual, Runner};
use reactive::Store;

fn table(name: &str) -> Table {
    Table { name: name.into(), rows: Vec::new(), was: None }
}

/// Opened: read. Changed twice: one wait, the newer change's; the wait over: one write.
#[test]
fn a_change_is_written_after_the_last_one() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(
        EnvFiles::new(http_client_domain::Files(Arc::new(http_files::LocalFiles))),
        Arc::clone(&manual) as Arc<dyn Runner>,
    );
    let dir = std::env::temp_dir().join(format!("http-envfiles-{:x}", kernel::id::new_uuid()));
    store.send(EnvMessage::Open(EnvData { file: dir.join("api.http"), root: None }));
    store.drain();
    manual.run_all();
    store.drain();
    assert!(store.model().folder.get().is_some(), "read");
    store.send(EnvMessage::Edited(vec![table("dev")]));
    store.drain();
    store.send(EnvMessage::Edited(vec![table("prod")]));
    store.drain();
    assert!(store.model().unsaved());
    assert_eq!(manual.run_all(), 0, "nothing before the wait");
    manual.advance(SAVE_AFTER);
    assert_eq!(manual.run_all(), 1, "one wait: the newer change's");
    store.drain();
    assert_eq!(manual.run_all(), 1, "one write");
    store.drain();
    assert_eq!(*store.model().written.get(), ["prod"]);
    assert!(!store.model().unsaved());
    kernel::scratch::remove_all(&dir);
}

/// Saved now while a write runs (the view closing): what's waiting is handed to that write,
/// which writes it after its own — the model gone by then or not.
#[test]
fn a_change_saved_at_closing_is_never_lost() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(
        EnvFiles::new(http_client_domain::Files(Arc::new(http_files::LocalFiles))),
        Arc::clone(&manual) as Arc<dyn Runner>,
    );
    let dir = std::env::temp_dir().join(format!("http-envfiles-{:x}", kernel::id::new_uuid()));
    store.send(EnvMessage::Open(EnvData { file: dir.join("api.http"), root: None }));
    store.drain();
    manual.run_all();
    store.drain();
    store.send(EnvMessage::Edited(vec![table("dev")]));
    store.drain();
    manual.advance(SAVE_AFTER);
    manual.run_all();
    store.drain();
    assert!(store.model().unsaved(), "the write going, not run yet");
    store.send(EnvMessage::Edited(vec![table("prod")]));
    store.send(EnvMessage::SaveNow);
    store.drain();
    drop(store);
    manual.run_all();
    let public = std::fs::read_to_string(dir.join(http_requests::env::PUBLIC)).unwrap();
    assert!(public.contains("prod"), "{public}");
    kernel::scratch::remove_all(&dir);
}
