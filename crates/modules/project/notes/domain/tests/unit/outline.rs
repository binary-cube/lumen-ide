use super::*;
use crate::filter::{Query, parse};
use crate::ids::FolderId;
use crate::note::NoteMeta;
use crate::notebook::{Change, Place};

fn sample() -> (Notebook, HashMap<NoteId, Note>) {
    let mut nb = Notebook::default();
    let (a, b) = (FolderId::of(100), FolderId::of(200));
    nb.apply(Change::AddFolder { id: a, name: "Work".into(), at: Place::Into(None) }).unwrap();
    nb.apply(Change::AddNote { id: NoteId::of(1), at: Place::Into(Some(a)) }).unwrap();
    nb.apply(Change::AddFolder { id: b, name: "Old".into(), at: Place::Into(Some(a)) }).unwrap();
    nb.apply(Change::AddNote { id: NoteId::of(2), at: Place::Into(Some(b)) }).unwrap();
    nb.apply(Change::AddNote { id: NoteId::of(3), at: Place::Into(None) }).unwrap();
    nb.apply(Change::Pin { id: NoteId::of(3), pinned: true }).unwrap();
    let notes = [(1, "Login crash"), (2, "Archive"), (3, "Plan")]
        .into_iter()
        .map(|(n, t)| {
            let id = NoteId::of(n);
            (
                id,
                Note {
                    id,
                    meta: NoteMeta::new(t, 0),
                    pages: Vec::new(),
                    excerpt: String::new(),
                    attachments: Vec::new(),
                },
            )
        })
        .collect();
    (nb, notes)
}

fn lines(rows: &[Row]) -> Vec<(Line, usize)> {
    rows.iter().map(|r| (r.line, r.depth)).collect()
}

#[test]
fn everything_shows_unfiltered_the_pinned_first() {
    let (nb, notes) = sample();
    let mut nb = nb;
    nb.apply(Change::PutLabel(crate::notebook::Label {
        id: crate::ids::LabelId::of(7),
        name: "bug".into(),
        color: "red".into(),
    }))
    .unwrap();
    let rows = outline(&nb, &notes, &Filter::default());
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[8].line, Line::Label(crate::ids::LabelId::of(7)));
    assert_eq!(rows[0].line, Line::PinnedTitle);
    assert_eq!(rows[1].line, Line::Pinned(NoteId::of(3)));
    assert_eq!((rows[2].line, rows[2].depth), (Line::Node(Node::Folder(FolderId::of(100))), 0));
}

#[test]
fn a_note_found_shows_with_its_folders() {
    let (nb, notes) = sample();
    let f = Filter::of(&parse("archive"), (&[], &[], false), &nb);
    assert_eq!(
        lines(&outline(&nb, &notes, &f)),
        vec![
            (Line::Node(Node::Folder(FolderId::of(100))), 0),
            (Line::Node(Node::Folder(FolderId::of(200))), 1),
            (Line::Node(Node::Note(NoteId::of(2))), 2),
        ]
    );
}

#[test]
fn a_folder_named_shows_all_it_holds() {
    let (nb, notes) = sample();
    let f = Filter::of(&parse("old"), (&[], &[], false), &nb);
    assert_eq!(outline(&nb, &notes, &f).len(), 3, "Work, Old and its note");
    let nothing = Filter::of(
        &Query { words: vec!["zzz".into()], ..Query::default() },
        (&[], &[], false),
        &nb,
    );
    assert!(outline(&nb, &notes, &nothing).is_empty());
}
