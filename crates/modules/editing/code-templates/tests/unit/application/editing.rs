use kernel::sync::Locked;
use kernel::work::Manual;
use reactive::Store;

use super::*;
use crate::application::catalog::tests::{FakeStore, file};

/// A manager over `store` on a clock of its own, read once.
fn manager(store: &Arc<FakeStore>) -> (Store<Manager>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let built_in = vec![Entry {
        key: EntryKey { scope: Scope::BuiltIn, file: "lang.html".into(), index: 0 },
        data: TemplateData {
            abbreviations: vec!["doc".into()],
            body: "<html>".into(),
            ..TemplateData::default()
        },
        problem: None,
    }];
    let mut store = Store::run_by(Manager::new(store.clone(), built_in), runner);
    store.send(ManagerMessage::Stale);
    settle(&mut store, &manual);
    (store, manual)
}

/// Its work run until there's none left (the clock moved past the pause).
fn settle(store: &mut Store<Manager>, manual: &Manual) {
    for _ in 0..10 {
        store.drain();
        manual.advance(SAVE_PAUSE * 2);
        if manual.run_all() == 0 && manual.waiting() == 0 {
            store.drain();
            return;
        }
    }
}

fn labels(store: &Store<Manager>) -> Vec<String> {
    store.model().listed.get().iter().map(|e| e.data.abbreviations[0].clone()).collect()
}

#[test]
fn every_template_is_listed_the_built_in_ones_first() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "x"));
    files.project.locked().push(file("dd", "y"));
    let (store, _) = manager(&files);
    assert_eq!(labels(&store), ["doc", "log", "dd"]);
}

#[test]
fn a_new_template_is_saved_once_valid_after_the_pause() {
    let files = Arc::new(FakeStore::default());
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::New(Scope::Global, Some("php".into())));
    store.drain();
    let draft = store.model().draft.get().clone().unwrap();
    assert!(matches!(draft.problem, Some(Problem::Template(_))), "no abbreviation yet");
    let mut data = draft.data;
    data.abbreviations = vec!["fn".into()];
    data.body = "function $1() {$0}".into();
    store.send(ManagerMessage::Edit(data.clone()));
    store.drain();
    assert_eq!(*store.model().saving.get(), Saving::Waiting);
    assert_eq!(manual.run_all(), 0, "nothing written before the pause");
    assert!(files.global.locked().is_empty());
    settle(&mut store, &manual);
    assert_eq!(*store.model().saving.get(), Saving::Saved);
    let written = files.global.locked().clone();
    assert_eq!(written[0].0, "php.toml", "its first language's file");
    assert!(written[0].1.contains("function $1() {$0}"));
    assert_eq!(labels(&store), ["doc", "fn"], "read again");
    let key = store.model().draft.get().as_ref().unwrap().key.clone().unwrap();
    assert_eq!((key.file.as_str(), key.index), ("php.toml", 0));
    // Changed again: the same template rewritten, not another.
    data.body = "function $1() {}".into();
    store.send(ManagerMessage::Edit(data));
    settle(&mut store, &manual);
    let read = code_intelligence::templates::read(&files.global.locked()[0].1).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].body, "function $1() {}");
}

#[test]
fn a_built_in_one_is_duplicated_to_be_changed() {
    let files = Arc::new(FakeStore::default());
    let (mut store, manual) = manager(&files);
    let built_in = store.model().listed.get()[0].key.clone();
    store.send(ManagerMessage::Choose(built_in.clone()));
    store.drain();
    assert!(!store.model().draft.get().as_ref().unwrap().editable());
    store.send(ManagerMessage::Edit(TemplateData::default()));
    store.drain();
    assert_eq!(*store.model().saving.get(), Saving::Saved, "a built-in one isn't changed");
    store.send(ManagerMessage::Duplicate(built_in));
    settle(&mut store, &manual);
    let read = code_intelligence::templates::read(&files.global.locked()[0].1).unwrap();
    assert_eq!(read[0].abbreviations, ["doc"], "the same name: it hides the built-in one");
    assert!(read[0].id.is_some());
}

#[test]
fn an_abbreviation_taken_in_its_place_keeps_it_from_being_saved() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "x"));
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::New(Scope::Global, None));
    store.drain();
    let mut data = store.model().draft.get().as_ref().unwrap().data.clone();
    data.abbreviations = vec!["log".into()];
    store.send(ManagerMessage::Edit(data));
    settle(&mut store, &manual);
    let draft = store.model().draft.get().clone().unwrap();
    assert_eq!(draft.problem, Some(Problem::Taken("log".into())));
    assert_eq!(files.global.locked().len(), 1, "not written");
}

#[test]
fn moved_and_deleted() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "x"));
    let (mut store, manual) = manager(&files);
    let key = store.model().listed.get()[1].key.clone();
    store.send(ManagerMessage::Choose(key));
    store.send(ManagerMessage::Move(Scope::Project));
    settle(&mut store, &manual);
    assert!(files.global.locked().is_empty(), "its file had nothing else: gone");
    assert_eq!(files.project.locked()[0].0, "all.toml");
    let key = store.model().listed.get()[1].key.clone();
    assert_eq!(key.scope, Scope::Project);
    store.send(ManagerMessage::Delete(key));
    settle(&mut store, &manual);
    assert!(files.project.locked().is_empty());
    assert!(store.model().draft.get().is_none());
    assert_eq!(labels(&store), ["doc"]);
}

#[test]
fn closing_saves_at_once() {
    let files = Arc::new(FakeStore::default());
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::New(Scope::Global, None));
    store.drain();
    let mut data = store.model().draft.get().as_ref().unwrap().data.clone();
    data.abbreviations = vec!["x".into()];
    store.send(ManagerMessage::Edit(data));
    store.send(ManagerMessage::Flush);
    store.drain();
    manual.run_all();
    assert_eq!(files.global.locked().len(), 1, "written without waiting the pause");
}

/// Another template chosen before the pause ends: the change waiting is written to the one
/// it was made in, and the one chosen is left as it was.
#[test]
fn a_change_waiting_goes_to_its_own_template_when_another_is_chosen() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("aa", "first"));
    files.global.locked().push(file("bb", "second"));
    let (mut store, manual) = manager(&files);
    let key = |store: &Store<Manager>, name: &str| {
        let listed = store.model().listed.get();
        listed.iter().find(|e| e.data.abbreviations[0] == name).unwrap().key.clone()
    };
    store.send(ManagerMessage::Choose(key(&store, "aa")));
    store.drain();
    let mut data = store.model().draft.get().clone().unwrap().data;
    data.body = "first, changed".into();
    store.send(ManagerMessage::Edit(data));
    store.drain();
    store.send(ManagerMessage::Choose(key(&store, "bb")));
    settle(&mut store, &manual);
    let text = |name: &str| {
        let all = files.global.locked();
        all.iter().find(|(f, _)| f == &format!("{name}.toml")).unwrap().1.clone()
    };
    assert!(text("aa").contains("first, changed"), "{}", text("aa"));
    assert!(text("bb").contains("second") && !text("bb").contains("first"), "{}", text("bb"));
    let draft = store.model().draft.get().clone().unwrap();
    assert_eq!(draft.data.abbreviations, ["bb"]);
    assert_eq!(draft.key.map(|k| k.file).as_deref(), Some("bb.toml"), "its own place kept");
}

/// A file of the place that couldn't be read (too long, not text) is never written over:
/// the save is refused and said, the file left as it is.
#[test]
fn a_file_that_can_t_be_read_is_never_written_over() {
    let files = Arc::new(FakeStore::default());
    files.unread.locked().push(code_templates_domain::FileProblem {
        file: "php.toml".into(),
        line: 0,
        message: "longer than allowed".into(),
    });
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::New(Scope::Global, Some("php".into())));
    store.drain();
    let mut data = store.model().draft.get().clone().unwrap().data;
    data.abbreviations = vec!["fn".into()];
    data.body = "function $1() {}".into();
    store.send(ManagerMessage::Edit(data));
    settle(&mut store, &manual);
    assert!(files.global.locked().is_empty(), "nothing written over it");
    assert!(matches!(store.model().saving.get(), Saving::Failed(_)), "the refusal said");
}

/// The global templates' bodies, in their files' order.
fn bodies(store: &Store<Manager>) -> Vec<String> {
    let listed = store.model().listed.get();
    listed.iter().filter(|e| e.key.scope == Scope::Global).map(|e| e.data.body.clone()).collect()
}

#[test]
fn the_chosen_templates_are_exported_to_a_file() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "x"));
    let (mut store, manual) = manager(&files);
    let keys: Vec<EntryKey> = store.model().listed.get().iter().map(|e| e.key.clone()).collect();
    let path = std::path::PathBuf::from("shared.toml");
    store.send(ManagerMessage::Export(keys, path));
    settle(&mut store, &manual);
    assert_eq!(store.model().exchange.get(), &Some(Exchange::Exported(2)));
    let given = files.given.locked().clone();
    let read = code_intelligence::templates::read(&given[0].1).unwrap();
    assert_eq!(read.len(), 2, "the built-in one too");
    store.send(ManagerMessage::Seen);
    store.drain();
    assert_eq!(store.model().exchange.get(), &None);
}

#[test]
fn a_file_without_clashes_comes_straight_in() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "x"));
    let path = std::path::PathBuf::from("given.toml");
    files.given.locked().push((path.clone(), file("dump", "y").1));
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::Import(path, Scope::Global));
    settle(&mut store, &manual);
    let how = store.model().exchange.get().clone();
    assert_eq!(how, Some(Exchange::Imported { added: 1, left_out: 0 }));
    assert_eq!(labels(&store), ["doc", "dump", "log"], "in its file, `all.toml`");
}

#[test]
fn a_clash_is_asked_then_settled_as_chosen() {
    let files = Arc::new(FakeStore::default());
    files.global.locked().push(file("log", "mine"));
    let path = std::path::PathBuf::from("given.toml");
    files.given.locked().push((path.clone(), file("log", "theirs").1));
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::Import(path.clone(), Scope::Global));
    settle(&mut store, &manual);
    let Some(Exchange::Asking { incoming, .. }) = store.model().exchange.get().clone() else {
        panic!("asked: {:?}", store.model().exchange.get());
    };
    assert_eq!(incoming.clashing, [0]);
    store.send(ManagerMessage::Settle(Some(Clash::Replace)));
    settle(&mut store, &manual);
    assert_eq!(bodies(&store), ["theirs"], "replaced");
    // Asked again, let go: nothing changes.
    store.send(ManagerMessage::Import(path, Scope::Global));
    settle(&mut store, &manual);
    store.send(ManagerMessage::Settle(None));
    settle(&mut store, &manual);
    assert_eq!(store.model().exchange.get(), &None);
    assert_eq!(bodies(&store), ["theirs"]);
}

#[test]
fn a_file_that_can_t_be_brought_in_says_why() {
    let files = Arc::new(FakeStore::default());
    let (mut store, manual) = manager(&files);
    store.send(ManagerMessage::Import("missing.toml".into(), Scope::Global));
    settle(&mut store, &manual);
    assert!(matches!(store.model().exchange.get(), Some(Exchange::Failed(_))));
    assert_eq!(store.model().saving.get(), &Saving::Saved, "the draft's saving untouched");
}
