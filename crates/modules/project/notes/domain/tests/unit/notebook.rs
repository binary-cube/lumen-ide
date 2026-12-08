use super::*;

fn note(n: u128) -> NoteId {
    NoteId::of(n)
}

fn folder(n: u128) -> FolderId {
    FolderId::of(1000 + n)
}

/// A notebook: folder A (note 1, folder B (note 2)), note 3 at the top.
fn sample() -> Notebook {
    let mut nb = Notebook::default();
    nb.apply(Change::AddFolder { id: folder(1), name: "A".into(), at: Place::Into(None) }).unwrap();
    nb.apply(Change::AddNote { id: note(1), at: Place::Into(Some(folder(1))) }).unwrap();
    nb.apply(Change::AddFolder {
        id: folder(2),
        name: "B".into(),
        at: Place::Into(Some(folder(1))),
    })
    .unwrap();
    nb.apply(Change::AddNote { id: note(2), at: Place::Into(Some(folder(2))) }).unwrap();
    nb.apply(Change::AddNote { id: note(3), at: Place::Into(None) }).unwrap();
    nb
}

#[test]
fn the_walk_is_in_pre_order_with_depths() {
    let walked = sample().walk();
    assert_eq!(
        walked,
        vec![
            (Node::Folder(folder(1)), 0),
            (Node::Note(note(1)), 1),
            (Node::Folder(folder(2)), 1),
            (Node::Note(note(2)), 2),
            (Node::Note(note(3)), 0),
        ]
    );
}

#[test]
fn a_folder_cant_go_into_itself_or_a_folder_inside_it() {
    let mut nb = sample();
    let before = nb.clone();
    let into_child =
        Change::Move { nodes: vec![Node::Folder(folder(1))], to: Place::Into(Some(folder(2))) };
    assert_eq!(nb.apply(into_child), Err(Refused::IntoItself));
    let into_self =
        Change::Move { nodes: vec![Node::Folder(folder(1))], to: Place::Into(Some(folder(1))) };
    assert_eq!(nb.apply(into_self), Err(Refused::IntoItself));
    assert_eq!(nb, before, "a refused change changes nothing");
}

#[test]
fn a_move_before_and_after_keeps_the_order_given() {
    let mut nb = sample();
    // Notes 3 then 2, just before note 1 (inside A).
    nb.apply(Change::Move {
        nodes: vec![Node::Note(note(3)), Node::Note(note(2))],
        to: Place::Before(Node::Note(note(1))),
    })
    .unwrap();
    assert_eq!(
        nb.children(Some(folder(1))),
        vec![
            Node::Note(note(3)),
            Node::Note(note(2)),
            Node::Note(note(1)),
            Node::Folder(folder(2))
        ]
    );
    assert_eq!(nb.children(Some(folder(2))), Vec::<Node>::new());
    nb.apply(Change::Move {
        nodes: vec![Node::Note(note(1))],
        to: Place::After(Node::Folder(folder(1))),
    })
    .unwrap();
    assert_eq!(nb.children(None), vec![Node::Folder(folder(1)), Node::Note(note(1))]);
}

#[test]
fn a_folder_removed_takes_its_notes_or_lifts_them() {
    let mut kept = sample();
    kept.apply(Change::Pin { id: note(2), pinned: true }).unwrap();
    kept.apply(Change::Remove { nodes: vec![Node::Folder(folder(1))], keep_contents: true })
        .unwrap();
    assert_eq!(
        kept.children(None),
        vec![Node::Note(note(1)), Node::Folder(folder(2)), Node::Note(note(3))]
    );
    assert!(kept.is_pinned(note(2)));

    let mut gone = sample();
    gone.apply(Change::Pin { id: note(2), pinned: true }).unwrap();
    assert_eq!(gone.notes_within(Node::Folder(folder(1))), vec![note(1), note(2)]);
    gone.apply(Change::Remove { nodes: vec![Node::Folder(folder(1))], keep_contents: false })
        .unwrap();
    assert_eq!(gone.walk(), vec![(Node::Note(note(3)), 0)]);
    assert!(gone.folders.is_empty());
    assert!(!gone.is_pinned(note(2)), "a note gone is no longer pinned");
}

#[test]
fn names_are_tidied_and_never_empty() {
    let mut nb = sample();
    assert_eq!(
        nb.apply(Change::RenameFolder { id: folder(1), name: " \n\t ".into() }),
        Err(Refused::EmptyName)
    );
    nb.apply(Change::RenameFolder { id: folder(1), name: "  Sprint\n12  ".into() }).unwrap();
    assert_eq!(nb.folder(folder(1)).unwrap().name, "Sprint 12");
}

#[test]
fn a_label_is_put_by_its_identity() {
    let mut nb = Notebook::default();
    let id = LabelId::of(7);
    nb.apply(Change::PutLabel(Label { id, name: "bug".into(), color: "red".into() })).unwrap();
    nb.apply(Change::PutLabel(Label { id, name: "defect".into(), color: "orange".into() }))
        .unwrap();
    assert_eq!(nb.labels.len(), 1);
    assert_eq!(nb.label(id).unwrap().name, "defect");
    assert_eq!(nb.known_labels(&[id, LabelId::of(8)]), vec![id]);
    nb.apply(Change::RemoveLabel(id)).unwrap();
    assert!(nb.known_labels(&[id]).is_empty());
}

#[test]
fn an_identity_taken_or_unknown_is_refused() {
    let mut nb = sample();
    assert_eq!(
        nb.apply(Change::AddNote { id: note(1), at: Place::Into(None) }),
        Err(Refused::Taken)
    );
    assert_eq!(
        nb.apply(Change::AddNote { id: note(9), at: Place::Into(Some(folder(9))) }),
        Err(Refused::Unknown)
    );
    assert_eq!(nb.apply(Change::Pin { id: note(9), pinned: true }), Err(Refused::Unknown));
}

#[test]
fn a_move_is_judged_as_it_would_be_applied() {
    let mut nb = Notebook::default();
    let (a, b) = (FolderId::of(1), FolderId::of(2));
    let n = Node::Note(NoteId::of(3));
    nb.apply(Change::AddFolder { id: a, name: "A".into(), at: Place::Into(None) }).unwrap();
    nb.apply(Change::AddFolder { id: b, name: "B".into(), at: Place::Into(Some(a)) }).unwrap();
    nb.apply(Change::AddNote { id: NoteId::of(3), at: Place::Into(None) }).unwrap();
    let cases = [
        (Node::Folder(a), Place::Into(Some(b))),
        (Node::Folder(a), Place::Into(Some(a))),
        (Node::Folder(a), Place::Before(Node::Folder(b))),
        (Node::Folder(b), Place::Into(None)),
        (n, Place::Into(Some(b))),
        (n, Place::After(Node::Folder(b))),
        (n, Place::Into(Some(FolderId::of(9)))),
        (Node::Note(NoteId::of(8)), Place::Into(None)),
    ];
    for (node, place) in cases {
        let applied = nb.clone().apply(Change::Move { nodes: vec![node], to: place }).is_ok();
        assert_eq!(nb.can_move(node, place), applied, "{node:?} to {place:?}");
    }
}
