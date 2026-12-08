use super::*;
use notes_domain::{Change, Node, Place};

fn store() -> (kernel::Scratch, FsNotes) {
    let scratch = kernel::Scratch::new("notes-store");
    let store = FsNotes::new(scratch.path());
    (scratch, store)
}

#[test]
fn a_note_made_is_read_back_with_its_excerpt() {
    let (_scratch, store) = store();
    let id = NoteId::of(kernel::id::new_uuid());
    let meta = NoteMeta::new("Plan", 1);
    let made = store.create_note(id, &meta, "# Plan\n\nFirst **steps** here").unwrap();
    assert_eq!(made.excerpt, "Plan First steps here");
    let read = store.read_note(id).unwrap();
    assert_eq!(read, made);
    assert_eq!(read.pages, vec![MAIN_PAGE.to_owned()]);
    assert!(store.page_file(id, MAIN_PAGE).is_file());
}

#[test]
fn the_folder_loads_with_its_notebook_reconciled() {
    let (_scratch, store) = store();
    let a = NoteId::of(1);
    let b = NoteId::of(2);
    store.create_note(a, &NoteMeta::new("A", 1), "a").unwrap();
    store.create_note(b, &NoteMeta::new("B", 1), "b").unwrap();
    let mut nb = Notebook::default();
    nb.apply(Change::AddNote { id: b, at: Place::Into(None) }).unwrap();
    nb.apply(Change::AddNote { id: NoteId::of(9), at: Place::Into(None) }).unwrap();
    store.save_notebook(&nb).unwrap();
    // Something that isn't a note is left alone.
    std::fs::create_dir_all(store.dir().join("not-a-note")).unwrap();
    let loaded = store.load();
    assert_eq!(loaded.notes.len(), 2);
    let order: Vec<Node> = loaded.notebook.walk().into_iter().map(|(n, _)| n).collect();
    assert_eq!(order, vec![Node::Note(b), Node::Note(a)], "the gone left out, the new added after");
}

#[test]
fn pages_and_attachments_get_free_safe_names() {
    let (scratch, store) = store();
    let id = NoteId::of(3);
    store.create_note(id, &NoteMeta::new("N", 1), "").unwrap();
    assert_eq!(store.add_page(id, "API notes", "x").unwrap(), "API notes.md");
    assert_eq!(store.add_page(id, "api NOTES", "y").unwrap(), "api NOTES (2).md");
    let source = scratch.path().join("photo.png");
    std::fs::write(&source, b"png").unwrap();
    assert_eq!(store.attach(id, &Attachment::File(source.clone())).unwrap(), "photo.png");
    assert_eq!(store.attach(id, &Attachment::File(source)).unwrap(), "photo (2).png");
    let pasted = Attachment::Bytes { name: "../../evil.png".into(), bytes: vec![1, 2] };
    assert_eq!(store.attach(id, &pasted).unwrap(), "evil.png");
    assert!(store.note_dir(id).join(ATTACHMENTS).join("evil.png").is_file());
    assert_eq!(store.read_note(id).unwrap().pages.len(), 3);
    let pixels = Attachment::Pixels {
        name: "pasted.png".into(),
        width: 1,
        height: 1,
        rgba: vec![255, 0, 0, 255],
    };
    assert_eq!(store.attach(id, &pixels).unwrap(), "pasted.png");
    let written = std::fs::read(store.note_dir(id).join(ATTACHMENTS).join("pasted.png")).unwrap();
    assert!(written.starts_with(b"\x89PNG"));
    let wrong = Attachment::Pixels { name: "x.png".into(), width: 2, height: 2, rgba: vec![0; 3] };
    assert!(store.attach(id, &wrong).is_err());
}

#[test]
fn the_pages_are_searched_for_every_word() {
    let (_scratch, store) = store();
    let (a, b) = (NoteId::of(1), NoteId::of(2));
    store.create_note(a, &NoteMeta::new("A", 1), "Deploy steps\nrun the Migration first").unwrap();
    store.create_note(b, &NoteMeta::new("B", 1), "nothing here").unwrap();
    store.add_page(b, "more", "a migration, but no deploy").unwrap();
    let hits = store.search(&[a, b], &["migration".into(), "deploy".into()]);
    let ids: Vec<NoteId> = hits.iter().map(|h| h.id).collect();
    assert_eq!(ids, vec![a, b]);
    assert_eq!(hits[0].line, "run the Migration first");
}

#[test]
fn nothing_is_made_once_the_project_is_gone() {
    let (scratch, store) = store();
    let root = scratch.path().to_path_buf();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(store.save_notebook(&Notebook::default()).is_err());
    assert!(!root.exists());
}

#[test]
fn a_notebook_that_doesnt_read_is_kept_aside() {
    let scratch = kernel::Scratch::new("notes-broken");
    let store = FsNotes::new(scratch.path());
    std::fs::create_dir_all(store.dir()).unwrap();
    std::fs::write(store.dir().join(NOTEBOOK_FILE), "entries = [ broken").unwrap();
    let _ = store.load();
    let kept = std::fs::read_to_string(store.dir().join("notebook.broken.toml")).unwrap();
    assert_eq!(kept, "entries = [ broken");
}

#[test]
fn a_note_gone_isnt_made_again_by_a_page_or_a_file() {
    let (_scratch, store) = store();
    let id = NoteId::of(kernel::id::new_uuid());
    assert!(store.add_page(id, "p", "text").is_err());
    let bytes = Attachment::Bytes { name: "a.txt".into(), bytes: b"x".to_vec() };
    assert!(store.attach(id, &bytes).is_err());
    assert!(!store.note_dir(id).exists(), "no folder made for it");
}

#[test]
fn only_folders_named_as_ids_are_written_are_notes() {
    let id = NoteId::of(kernel::id::new_uuid());
    let written = id.to_string();
    assert_eq!(canonical_id(&written), Some(id));
    assert_eq!(canonical_id(&written.to_uppercase()), None);
    assert_eq!(canonical_id(&written.replace('-', "")), None);
}

#[test]
fn attachments_are_listed_with_their_sizes_and_deleted_only_from_their_folder() {
    let (_scratch, store) = store();
    let id = NoteId::of(kernel::id::new_uuid());
    store.create_note(id, &NoteMeta::new("A", 1), "a").unwrap();
    let bytes = Attachment::Bytes { name: "b.txt".into(), bytes: b"four".to_vec() };
    store.attach(id, &bytes).unwrap();
    let listed = store.read_note(id).unwrap().attachments;
    assert_eq!(listed, vec![AttachedFile { name: "b.txt".into(), bytes: 4 }]);
    for name in ["../note.toml", "../pages/index.md", ".", "..", ""] {
        assert!(store.delete_attachment(id, name).is_err(), "{name} refused");
    }
    assert!(store.page_file(id, MAIN_PAGE).is_file());
    store.delete_attachment(id, "b.txt").unwrap();
    assert!(store.read_note(id).unwrap().attachments.is_empty());
}
