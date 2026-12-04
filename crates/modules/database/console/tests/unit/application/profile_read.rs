//! What a profile's view reads and waits on: the severity's filter chosen and let go (the
//! findings shown again), the export written to its end and told once.

use super::*;
use kernel::work::{Manual, Runner};
use reactive::Store;

fn store() -> (Arc<Manual>, Store<ProfileRead>) {
    let manual = Arc::new(Manual::new());
    let store = Store::run_by(ProfileRead::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    (manual, store)
}

#[test]
fn a_severity_chosen_again_lists_every_finding() {
    let (_manual, mut store) = store();
    let before = store.model().shown_generation;
    store.send(ProfileMessage::Severity(Some(Level::Critical)));
    store.drain();
    assert_eq!(store.model().severity, Some(Level::Critical));
    assert!(store.model().shown_generation > before, "the findings listed again");
    store.send(ProfileMessage::Severity(Some(Level::Critical)));
    store.drain();
    assert_eq!(store.model().severity, None, "chosen again: all of them");
}

#[test]
fn an_export_is_written_and_told_once() {
    let (manual, mut store) = store();
    let report = crate::profile::sample::report("SELECT 1");
    let dir = std::env::temp_dir().join(format!("profile-export-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("profile.json");
    store.send(ProfileMessage::Export(report, path.clone()));
    store.drain();
    assert_eq!(manual.run_all(), 1, "written on the pool, not here");
    store.drain();
    let told = store.model().exported.get().as_ref().and_then(Handoff::take);
    assert_eq!(told, Some(Ok(path.clone())));
    assert!(store.model().exported.get().as_ref().and_then(Handoff::take).is_none(), "once");
    assert!(std::fs::read_to_string(&path).unwrap().starts_with('{'));
    kernel::scratch::remove_all(&dir);
}
