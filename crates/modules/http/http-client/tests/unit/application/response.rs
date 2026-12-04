//! A run's response as a model, on a pool the test runs: running, then done, its part made
//! readable once; purged, what it made goes and an older answer is let go.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

use crate::views::response_view::tests::outcome;

#[test]
fn a_done_run_is_made_readable_once() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(
        Response::new(http_client_domain::Files(Arc::new(http_files::LocalFiles))),
        Arc::clone(&manual) as Arc<dyn Runner>,
    );
    store.send(ResponseMessage::Show(Part::Body));
    store.send(ResponseMessage::Run(Some(RunState::Running), Some("so far".into())));
    store.drain();
    assert!(matches!(store.model().shown.get(), Shown::Streaming(_)));
    let done = outcome(br#"{"a":1}"#);
    store.send(ResponseMessage::Run(Some(RunState::Done(Arc::clone(&done))), None));
    store.drain();
    store.send(ResponseMessage::Run(Some(RunState::Done(done)), None));
    store.drain();
    assert_eq!(manual.run_all(), 1, "made readable once");
    store.drain();
    assert!(matches!(store.model().shown.get(), Shown::Done { body: Some(_), .. }));
    // Purged: back to nothing; gone: said so.
    store.send(ResponseMessage::Purge);
    store.send(ResponseMessage::Run(None, None));
    store.drain();
    assert!(matches!(store.model().shown.get(), Shown::Failed(_)));
}
