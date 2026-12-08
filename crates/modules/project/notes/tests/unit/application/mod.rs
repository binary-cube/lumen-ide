use super::*;
use crate::application::fake::FakeStore;

fn fake(_: &Path) -> Arc<dyn NotesStore> {
    Arc::new(FakeStore::default())
}

#[test]
fn the_notes_are_made_when_asked_and_let_go_with_the_last_view() {
    let id = ProjectId::new();
    let events = EventBus::new();
    assert!(live(id, fake).is_none(), "not attached: nothing");
    let attached = attach(id, (Path::new("/project"), &events));
    let first = live(id, fake).unwrap();
    let second = live(id, fake).unwrap();
    assert!(Arc::ptr_eq(&first, &second), "one per project while held");
    let weak = Arc::downgrade(&first);
    drop((first, second));
    assert!(weak.upgrade().is_none(), "let go with the last view");
    drop(attached);
    assert!(live(id, fake).is_none(), "the project closed");
}

/// A live model on `disk`, its work run when the test says.
pub(crate) fn manual(disk: Arc<FakeStore>, events: &EventBus) -> (Live, Arc<kernel::work::Manual>) {
    let runner = Arc::new(kernel::work::Manual::new());
    let store = reactive::Store::run_by(NotesModel::new(disk), runner.clone());
    (live_on(Shared::from_store(store), events), runner)
}

/// The model's work run until nothing's left.
pub(crate) fn settle(live: &Live, runner: &kernel::work::Manual) {
    for _ in 0..20 {
        live.notes.drain();
        if runner.run_all() == 0 {
            live.notes.drain();
            return;
        }
    }
}

#[test]
fn changes_under_the_notes_folder_reach_the_model() {
    let events = EventBus::new();
    let disk = Arc::new(FakeStore::default());
    let (live, runner) = manual(disk.clone(), &events);
    settle(&live, &runner);
    assert!(live.notes.read(|s| *s.model().loaded.get()));
    let folder = notes_domain::Change::AddFolder {
        id: notes_domain::FolderId::of(1),
        name: "A".into(),
        at: notes_domain::Place::Into(None),
    };
    disk.notebook.lock().unwrap().apply(folder).unwrap();
    events.publish(&workspace::events::FilesWritten {
        paths: vec![PathBuf::from("/elsewhere/a.md")],
    });
    live.notes.drain();
    assert_eq!(runner.run_all(), 0, "not the notes': nothing read");
    let dir = disk.dir();
    events.publish(&workspace::events::FilesWritten { paths: vec![dir.join("notebook.toml")] });
    settle(&live, &runner);
    assert_eq!(live.notes.read(|s| s.model().notebook.get().folders.len()), 1);
}

/// The writes queued when the last view lets the notes go are written all the same.
#[test]
fn writes_left_by_the_last_view_are_finished() {
    let events = EventBus::new();
    let disk = Arc::new(FakeStore::default());
    let (live, runner) = manual(disk.clone(), &events);
    settle(&live, &runner);
    for n in 1..=3 {
        live.notes.send(NotesMessage::Apply(notes_domain::Change::AddFolder {
            id: notes_domain::FolderId::of(n),
            name: format!("F{n}"),
            at: notes_domain::Place::Into(None),
        }));
        live.notes.send(NotesMessage::Create {
            request: u64::try_from(n).unwrap(),
            title: format!("N{n}"),
            at: notes_domain::Place::Into(None),
            text: String::new(),
        });
    }
    // The first write started, the rest waiting; the view goes.
    live.notes.drain();
    drop(live);
    runner.run_all();
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(10))
        .saying(|| "the writes left weren't finished".into())
        .surely(|| {
            let notebook = disk.notebook.lock().unwrap();
            disk.notes.lock().unwrap().len() == 3 && notebook.folders.len() == 3
        });
}
