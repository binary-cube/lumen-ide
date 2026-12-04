use super::*;
use diagram_files_domain::Unwired;
use kernel::work::AtOnce;
use reactive::Store;
use std::path::Path;

/// A disk listing one diagram and making each asked.
#[derive(Debug, Default)]
struct Fake;

impl DiagramDisk for Fake {
    fn list(&self, dir: &Path) -> Vec<Entry> {
        let path = dir.join("a.drawio");
        vec![Entry { path, name: "a.drawio".into(), depth: 0, is_dir: false }]
    }

    fn new_diagram(&self, _: &Path, dir: &Path) -> std::io::Result<PathBuf> {
        Ok(dir.join("Untitled.drawio"))
    }

    fn new_folder(&self, _: &Path, dir: &Path) -> std::io::Result<PathBuf> {
        Ok(dir.join("New folder"))
    }

    fn trash(&self, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::other("no trash"))
    }
}

fn settle(store: &mut Store<DiagramFiles>) {
    for _ in 0..4 {
        store.drain();
    }
}

/// Listed when asked; a change made is said, and the folder listed again.
#[test]
fn listed_and_changed() {
    let mut store = Store::run_by(DiagramFiles::new(Arc::new(Fake)), Arc::new(AtOnce));
    store.send(FilesMessage::Show("/p/d".into()));
    store.send(FilesMessage::List);
    settle(&mut store);
    assert!(!store.model().listing);
    assert_eq!(store.model().entries.get().len(), 1);
    let (root, dir) = (PathBuf::from("/p"), PathBuf::from("/p/d"));
    store.send(FilesMessage::Run(Job::NewDiagram { root, dir }));
    store.send(FilesMessage::Run(Job::Trash("/p/d/a.drawio".into())));
    settle(&mut store);
    let done = store.model().done.get();
    assert_eq!(done.len(), 2);
    assert!(done.contains(&Done::Made { path: "/p/d/Untitled.drawio".into(), folder: false }));
    assert!(done.contains(&Done::Failed("no trash".into())));
    assert!(!store.model().listing, "listed again");
}

/// No folder: nothing listed; no disk: a change fails, said.
#[test]
fn without_a_folder_or_a_disk() {
    let mut store = Store::run_by(DiagramFiles::new(Arc::new(Unwired)), Arc::new(AtOnce));
    store.send(FilesMessage::List);
    settle(&mut store);
    assert!(!store.model().listing);
    store.send(FilesMessage::Run(Job::Trash("/x".into())));
    settle(&mut store);
    assert!(matches!(store.model().done.get().first(), Some(Done::Failed(_))));
}
