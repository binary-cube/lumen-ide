//! The Commit view's state as a model, on a pool the test runs: the status and the shown
//! file's changes read, a job and a commit run (and read again after), a question answered
//! no doing nothing, amending bringing the last message in and back.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

use crate::fake::FakeRepository;

fn store() -> (Store<Staging>, Arc<Manual>, Arc<FakeRepository>) {
    let manual = Arc::new(Manual::new());
    let repo = Arc::new(FakeRepository {
        last_message: Some("the last one".into()),
        pushed: true,
        ..Default::default()
    });
    let mut store = Store::run_by(Staging::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(StagingMessage::Repository(Some(Arc::clone(&repo) as Arc<dyn Repository>)));
    store.drain();
    (store, manual, repo)
}

/// What the pool holds run, what came applied (as the view's polls do).
fn settle(store: &mut Store<Staging>, manual: &Manual) {
    for _ in 0..4 {
        manual.run_all();
        store.drain();
    }
}

/// The status read: the branch, the files; the first unstaged one shown, its changes read.
#[test]
fn the_status_is_read_and_the_first_file_shown() {
    let (mut store, manual, _) = store();
    assert!(store.model().reading());
    settle(&mut store, &manual);
    let model = store.model();
    assert_eq!(model.branch.get().as_deref(), Some("main"));
    let paths: Vec<&str> = model.files.get().iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.php", "b.php"]);
    // The new file first (its group comes first), from the unstaged list.
    assert_eq!(
        model.selected.get().as_ref().map(|(p, s)| (p.as_str(), *s)),
        Some(("b.php", false))
    );
    assert_eq!(model.diff.get().as_ref().map(|d| d.path.as_str()), Some("b.php"));
    assert!(!model.busy());
}

/// A job runs (even with the store gone, as a write), then the files are read again; its
/// end is counted.
#[test]
fn a_job_runs_then_the_files_are_read_again() {
    let (mut store, manual, repo) = store();
    settle(&mut store, &manual);
    let ended = *store.model().ended.get();
    store.send(StagingMessage::Act(Act::new(|r| r.stage(&["a.php".to_owned()]))));
    settle(&mut store, &manual);
    assert_eq!(*store.model().ended.get(), ended + 1);
    assert_eq!(store.model().staged_paths(), ["a.php"]);
    store.send(StagingMessage::Act(Act::new(|r| r.stage(&["b.php".to_owned()]))));
    store.drain();
    drop(store);
    manual.run_all();
    assert_eq!(*repo.staged.lock().unwrap(), ["a.php", "b.php"], "a write runs to its end");
}

/// A question answered no: nothing is done, nothing waits.
#[test]
fn a_question_answered_no_does_nothing() {
    let (mut store, manual, repo) = store();
    settle(&mut store, &manual);
    store.send(StagingMessage::Asking);
    store.drain();
    assert!(*store.model().asking.get());
    drop(Answer::new(store.inbox()));
    settle(&mut store, &manual);
    assert!(!*store.model().asking.get());
    assert!(repo.staged.lock().unwrap().is_empty());
    let yes = Answer::new(store.inbox());
    yes.yes(Act::new(|r| r.stage(&["a.php".to_owned()])));
    settle(&mut store, &manual);
    assert_eq!(*repo.staged.lock().unwrap(), ["a.php"]);
}

/// Amending brings the last message in (and whether it was pushed); off, the one before
/// comes back. A commit empties the message and ends amending.
#[test]
fn amending_and_committing() {
    let (mut store, manual, repo) = store();
    settle(&mut store, &manual);
    store.send(StagingMessage::Amend { on: true, message: "draft".into() });
    settle(&mut store, &manual);
    assert_eq!(store.model().message.get(), "the last one");
    assert!(store.model().amend.get().pushed);
    store.send(StagingMessage::Amend { on: false, message: String::new() });
    store.drain();
    assert_eq!(store.model().message.get(), "draft");
    store.send(StagingMessage::Act(Act::new(|r| r.stage(&["a.php".to_owned()]))));
    settle(&mut store, &manual);
    let commit = Commit { paths: store.model().staged_paths(), message: "a change".into() };
    store.send(StagingMessage::Commit(commit));
    assert!(store.model().committing() || store.drain().changed);
    settle(&mut store, &manual);
    assert_eq!(*store.model().committed.get(), 1);
    assert_eq!(store.model().message.get(), "");
    assert_eq!(
        repo.committed.lock().unwrap().as_slice(),
        [(vec!["a.php".to_owned()], "a change".to_owned())]
    );
    assert!(store.model().outcome.get().as_ref().is_some_and(|(_, error)| !error));
}
