//! A project's changes as a model, on a clock the test moves: a quiet before each read, the
//! asks of the quiet taken as one, a batch holding the reads, others' changes to ignored
//! files reading nothing.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

fn store() -> (Store<ChangeSet>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(ChangeSet::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let repo: Arc<dyn Repository> = Arc::new(crate::fake::FakeRepository::default());
    store.send(ChangesMessage::Repository(repo));
    store.drain();
    (store, manual)
}

/// The quiet passed, its read run, what came applied (as the service's polls do).
fn settle(store: &mut Store<ChangeSet>, manual: &Manual) {
    for _ in 0..4 {
        manual.advance(QUIET);
        manual.run_all();
        store.drain();
    }
}

/// Asks close together wait for the quiet and are read once; one asked while reading is read
/// after.
#[test]
fn asks_close_together_are_read_once_after_the_quiet() {
    let (mut store, manual) = store();
    assert_eq!(store.model().reads, 0);
    for _ in 0..3 {
        store.send(ChangesMessage::Stale);
        store.drain();
    }
    assert_eq!(manual.run_all(), 0, "still quiet");
    assert!(store.model().busy());
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 1, "one read for the three asks");
    assert_eq!(store.model().files.get().len(), 2);
    // The menus' map came made with them (on the worker): each listed file has its fact.
    let model = store.model();
    for file in model.files.get().iter() {
        let path = std::path::Path::new("/p").join(&file.path);
        assert!(model.lookup.fact_of(&path).is_some(), "{}", file.path);
    }
    assert!(!store.model().busy());
    store.send(ChangesMessage::Stale);
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 2);
}

/// While a batch of changes runs nothing is read; at its end, one read. One whose end never
/// came holds them only so long.
#[test]
fn a_batch_holds_the_reads_until_it_ends() {
    let (mut store, manual) = store();
    store.send(ChangesMessage::Held(1, manual.now()));
    store.send(ChangesMessage::Stale);
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 0, "held");
    store.send(ChangesMessage::Released(1));
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 1);
    let long_ago = manual.now().checked_sub(HOLD_LIMIT + Duration::from_secs(1));
    let Some(long_ago) = long_ago else { return };
    store.send(ChangesMessage::Held(7, long_ago));
    store.send(ChangesMessage::Stale);
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 2, "a batch never ended lets the reads go");
}

/// Others' changes to files the repository ignores (still there) read nothing; one not
/// ignored does.
#[test]
fn others_changes_to_ignored_files_read_nothing() {
    let root = std::env::temp_dir().join(format!("git-changes-model-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("storage/sessions")).unwrap();
    std::fs::write(root.join(".gitignore"), "/storage/sessions/\n").unwrap();
    std::fs::write(root.join("storage/sessions/a1"), "").unwrap();
    let (mut store, manual) = store();
    store.send(ChangesMessage::Changed(vec![root.join("storage/sessions/a1")]));
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 0, "all ignored: not read");
    assert!(!store.model().busy());
    store.send(ChangesMessage::Changed(vec![root.join("src/Cart.php")]));
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 1, "a file not ignored: read");
    kernel::scratch::remove_all(&root);
}

/// Without a repository nothing is read, whatever is asked.
#[test]
fn without_a_repository_nothing_is_read() {
    let (mut store, manual) = store();
    store.send(ChangesMessage::NoRepository);
    store.send(ChangesMessage::Stale);
    store.drain();
    settle(&mut store, &manual);
    assert_eq!((store.model().reads, manual.waiting()), (0, 0));
}

/// A batch whose end never comes lets a read asked meanwhile go by itself, once its hold runs
/// out — nothing else needs to happen.
#[test]
fn a_hold_running_out_lets_the_read_go_by_itself() {
    let (mut store, manual) = store();
    store.send(ChangesMessage::Held(1, manual.now()));
    store.send(ChangesMessage::Stale);
    store.drain();
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 0, "held");
    manual.advance(HOLD_LIMIT);
    settle(&mut store, &manual);
    assert_eq!(store.model().reads, 1, "the hold ran out: read");
}

/// The repository gone mid-quiet: nothing is waited for any more.
#[test]
fn no_repository_ends_every_wait() {
    let (mut store, manual) = store();
    store.send(ChangesMessage::Stale);
    store.drain();
    manual.advance(QUIET);
    manual.run_all();
    store.send(ChangesMessage::NoRepository);
    store.drain();
    settle(&mut store, &manual);
    assert!(!store.model().busy());
}

/// Two merged files saved one after the other, the first still being looked at: the second
/// waits for it (none replaced, none dropped), and both are marked resolved.
#[test]
fn saves_close_together_are_each_looked_at() {
    let root =
        std::env::temp_dir().join(format!("git-changes-resolve-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&root).unwrap();
    let fake =
        Arc::new(crate::fake::FakeRepository { root: Some(root.clone()), ..Default::default() });
    let repo: Arc<dyn Repository> = Arc::clone(&fake) as Arc<dyn Repository>;
    let (mut store, manual) = store();
    for name in ["a.php", "b.php"] {
        let path = root.join(name);
        std::fs::write(&path, "merged\n").unwrap();
        store.send(ChangesMessage::Resolving(path.clone(), Arc::clone(&repo)));
        store.send(ChangesMessage::Saved(path));
        store.drain();
    }
    settle(&mut store, &manual);
    let mut resolved = fake.resolved.lock().unwrap().clone();
    resolved.sort();
    assert_eq!(resolved, [vec!["a.php".to_owned()], vec!["b.php".to_owned()]]);
    kernel::scratch::remove_all(&root);
}
