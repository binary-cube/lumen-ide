//! A request's block in its file as a model, on a pool the test runs: read; a change written
//! after the wait into its block; a send told once written.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

#[test]
fn a_change_is_written_into_its_block_then_sent() {
    let dir = std::env::temp_dir().join(format!("http-request-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("api.http");
    std::fs::write(&file, "### one\nGET https://e.com/a\n").unwrap();
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(
        RequestFile::new(http_client_domain::Files(Arc::new(http_files::LocalFiles))),
        Arc::clone(&manual) as Arc<dyn Runner>,
    );
    let runs = Runs::of(Some(kernel::ProjectId::new()), None);
    store.send(RequestMessage::Open(EditorData { runs, file: file.clone(), index: Some(0) }));
    store.drain();
    manual.run_all();
    store.drain();
    let mut draft = store.model().loaded.get().clone().expect("read");
    assert!(
        store.model().place.get().block.is_some() && store.model().environments.get().is_some()
    );
    draft.url = "https://e.com/b".into();
    store.send(RequestMessage::Edited(draft));
    store.send(RequestMessage::SaveNow { send: true });
    store.drain();
    manual.run_all();
    store.drain();
    assert!(std::fs::read_to_string(&file).unwrap().contains("e.com/b"));
    assert_eq!(*store.model().sent.get(), 1, "told: run it now");
    assert!(!store.model().unsaved());
    kernel::scratch::remove_all(&dir);
}
