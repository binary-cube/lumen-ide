use super::*;
use crate::application::fake::FakeStore;
use kernel::work::Manual;
use notes_domain::{FolderId, Place};
use reactive::Store;

/// A model on a disk in memory, its work run when the test says.
fn model() -> (Store<NotesModel>, Arc<Manual>, Arc<FakeStore>) {
    let disk = Arc::new(FakeStore::default());
    let runner = Arc::new(Manual::new());
    let mut store = Store::run_by(NotesModel::new(disk.clone()), runner.clone());
    store.send(NotesMessage::Load);
    settle(&mut store, &runner);
    (store, runner, disk)
}

/// Everything run until nothing's left (the work started by results too).
fn settle(store: &mut Store<NotesModel>, runner: &Manual) {
    for _ in 0..20 {
        store.drain();
        if runner.run_all() == 0 {
            store.drain();
            return;
        }
    }
}

#[test]
fn a_note_made_is_shown_at_once_written_behind_and_told() {
    let (mut store, runner, disk) = model();
    assert!(*store.model().loaded.get());
    store.send(NotesMessage::Create {
        request: 7,
        title: "Plan".into(),
        at: Place::Into(None),
        text: "# Plan".into(),
    });
    store.drain();
    assert_eq!(store.model().notes.get().len(), 1, "shown before it's written");
    settle(&mut store, &runner);
    let id = *store.model().notes.get().keys().next().unwrap();
    assert!(disk.notes.lock().unwrap().contains_key(&id));
    assert!(disk.notebook.lock().unwrap().holds(Node::Note(id)));
    assert!(matches!(store.model().done.get().last(), Some(Done::Created { request: 7, .. })));
}

#[test]
fn a_refused_change_is_said_and_changes_nothing() {
    let (mut store, runner, _disk) = model();
    let f = FolderId::of(1);
    store.send(NotesMessage::Apply(Change::AddFolder {
        id: f,
        name: "A".into(),
        at: Place::Into(None),
    }));
    store.send(NotesMessage::Apply(Change::Move {
        nodes: vec![Node::Folder(f)],
        to: Place::Into(Some(f)),
    }));
    settle(&mut store, &runner);
    assert_eq!(store.model().notebook.get().parent(Node::Folder(f)), None);
    assert!(matches!(store.model().done.get().last(), Some(Done::Failed { request: 0, .. })));
}

#[test]
fn deleted_notes_go_to_the_trash_with_their_folder() {
    let (mut store, runner, disk) = model();
    let f = FolderId::of(1);
    store.send(NotesMessage::Apply(Change::AddFolder {
        id: f,
        name: "A".into(),
        at: Place::Into(None),
    }));
    store.send(NotesMessage::Create {
        request: 1,
        title: "x".into(),
        at: Place::Into(Some(f)),
        text: String::new(),
    });
    settle(&mut store, &runner);
    let id = *store.model().notes.get().keys().next().unwrap();
    store.send(NotesMessage::Delete { nodes: vec![Node::Folder(f)], keep_contents: false });
    settle(&mut store, &runner);
    assert!(store.model().notes.get().is_empty());
    assert_eq!(*disk.trashed.lock().unwrap(), vec![id]);
    assert!(disk.notebook.lock().unwrap().placed.is_empty());
}

#[test]
fn the_notebook_written_once_for_many_changes_waiting() {
    let (mut store, runner, disk) = model();
    for n in 1..=3 {
        let id = FolderId::of(n);
        store.send(NotesMessage::Apply(Change::AddFolder {
            id,
            name: format!("F{n}"),
            at: Place::Into(None),
        }));
    }
    store.drain();
    // One write started; the rest waits as one (its latest state).
    assert_eq!(runner.run_all(), 1);
    settle(&mut store, &runner);
    assert_eq!(disk.notebook.lock().unwrap().folders.len(), 3);
}

#[test]
fn a_change_on_disk_reads_what_it_belongs_to() {
    let (mut store, runner, disk) = model();
    store.send(NotesMessage::Create {
        request: 1,
        title: "x".into(),
        at: Place::Into(None),
        text: "old".into(),
    });
    settle(&mut store, &runner);
    let id = *store.model().notes.get().keys().next().unwrap();
    disk.notes
        .lock()
        .unwrap()
        .get_mut(&id)
        .unwrap()
        .pages
        .insert("index.md".into(), "new text".into());
    let page = disk.page_file(id, "index.md");
    store.send(NotesMessage::Changed(vec![page]));
    settle(&mut store, &runner);
    assert_eq!(store.model().note(id).unwrap().excerpt, "new text");
    // Gone from disk: gone from the notebook too.
    disk.notes.lock().unwrap().clear();
    store.send(NotesMessage::Changed(vec![disk.note_dir(id)]));
    settle(&mut store, &runner);
    assert!(store.model().note(id).is_none());
    assert!(!store.model().notebook.get().holds(Node::Note(id)));
}

#[test]
fn the_pages_are_searched_after_a_quiet() {
    let (mut store, runner, _disk) = model();
    store.send(NotesMessage::Create {
        request: 1,
        title: "x".into(),
        at: Place::Into(None),
        text: "deep word".into(),
    });
    settle(&mut store, &runner);
    store.send(NotesMessage::Search(vec!["deep".into()]));
    settle(&mut store, &runner);
    assert!(store.model().search.get().searching, "waits for the quiet");
    runner.advance(SEARCH_QUIET);
    settle(&mut store, &runner);
    let search = store.model().search.get();
    assert!(!search.searching);
    assert_eq!(search.hits.len(), 1);
}

#[test]
fn pages_and_attachments_come_back_to_who_asked() {
    let (mut store, runner, disk) = model();
    store.send(NotesMessage::Create {
        request: 1,
        title: "x".into(),
        at: Place::Into(None),
        text: String::new(),
    });
    settle(&mut store, &runner);
    let id = *store.model().notes.get().keys().next().unwrap();
    store.send(NotesMessage::AddPage { request: 5, id, name: "More".into(), text: "m".into() });
    store.send(NotesMessage::Attach {
        request: 6,
        id,
        items: vec![Attachment::File("/x/pic.png".into())],
    });
    settle(&mut store, &runner);
    let done = store.model().done.get();
    assert!(
        done.iter()
            .any(|d| matches!(d, Done::PageAdded { request: 5, name, .. } if name == "More.md"))
    );
    assert!(
        done.iter().any(
            |d| matches!(d, Done::Attached { request: 6, names, .. } if names == &["pic.png"])
        )
    );
    assert_eq!(store.model().note(id).unwrap().pages.len(), 2, "read again with its new page");
    assert_eq!(disk.notes.lock().unwrap()[&id].attachments, vec!["pic.png"]);
}

#[test]
fn changes_before_the_first_read_wait_for_it_and_keep_the_notebook() {
    let disk = Arc::new(FakeStore::default());
    let kept = FolderId::of(9);
    disk.notebook
        .lock()
        .unwrap()
        .apply(Change::AddFolder { id: kept, name: "Kept".into(), at: Place::Into(None) })
        .unwrap();
    let runner = Arc::new(Manual::new());
    let mut store = Store::run_by(NotesModel::new(disk.clone()), runner.clone());
    store.send(NotesMessage::Load);
    store.send(NotesMessage::Apply(Change::AddFolder {
        id: FolderId::of(1),
        name: "New".into(),
        at: Place::Into(None),
    }));
    settle(&mut store, &runner);
    assert_eq!(disk.notebook.lock().unwrap().folders.len(), 2, "the folder on disk kept");
}

#[test]
fn a_reread_older_than_a_deletion_doesnt_bring_the_note_back() {
    let (mut store, runner, disk) = model();
    store.send(NotesMessage::Create {
        request: 1,
        title: "x".into(),
        at: Place::Into(None),
        text: String::new(),
    });
    settle(&mut store, &runner);
    let id = *store.model().notes.get().keys().next().unwrap();
    store.send(NotesMessage::Changed(vec![disk.note_dir(id)]));
    store.drain();
    // The reread started; the note deleted before its result comes.
    store.send(NotesMessage::Delete { nodes: vec![Node::Note(id)], keep_contents: false });
    settle(&mut store, &runner);
    disk.notes.lock().unwrap().remove(&id);
    store.send(NotesMessage::Changed(vec![disk.note_dir(id)]));
    settle(&mut store, &runner);
    assert!(store.model().note(id).is_none());
    assert!(!store.model().notebook.get().holds(Node::Note(id)));
}

#[test]
fn a_note_new_on_disk_never_writes_over_a_notebook_changed_with_it() {
    let (mut store, runner, disk) = model();
    // A pull brings a folder in the notebook and a note at once.
    let kept = FolderId::of(5);
    let id = NoteId::of(kernel::id::new_uuid());
    disk.notebook
        .lock()
        .unwrap()
        .apply(Change::AddFolder { id: kept, name: "Pulled".into(), at: Place::Into(None) })
        .unwrap();
    disk.create_note(id, &NoteMeta::new("New", 1), "text").unwrap();
    store.send(NotesMessage::Changed(vec![disk.note_dir(id)]));
    settle(&mut store, &runner);
    assert!(disk.notebook.lock().unwrap().folder(kept).is_some(), "the pulled folder kept");
    assert!(store.model().notebook.get().holds(Node::Note(id)), "the new note placed");
    assert!(store.model().notebook.get().folder(kept).is_some());
}

#[test]
fn nothing_is_added_to_a_note_gone() {
    let (mut store, runner, disk) = model();
    let id = NoteId::of(kernel::id::new_uuid());
    store.send(NotesMessage::AddPage { request: 3, id, name: "p".into(), text: String::new() });
    store.send(NotesMessage::Attach { request: 4, id, items: Vec::new() });
    settle(&mut store, &runner);
    assert!(disk.notes.lock().unwrap().is_empty(), "nothing made again");
    let done = store.model().done.get();
    assert!(done.iter().any(|d| matches!(d, Done::Failed { request: 3, .. })));
    assert!(done.iter().any(|d| matches!(d, Done::Failed { request: 4, .. })));
}
