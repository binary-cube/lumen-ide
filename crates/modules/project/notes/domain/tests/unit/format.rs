use super::*;
use crate::notebook::{Change, Place};

#[test]
fn a_notebook_is_written_and_read_back() {
    let mut nb = Notebook::default();
    let (f, n) = (FolderId::of(10), NoteId::of(1));
    nb.apply(Change::AddFolder { id: f, name: "Sprint \"12\"".into(), at: Place::Into(None) })
        .unwrap();
    nb.apply(Change::AddNote { id: n, at: Place::Into(Some(f)) }).unwrap();
    nb.apply(Change::Pin { id: n, pinned: true }).unwrap();
    nb.apply(Change::PutLabel(Label {
        id: LabelId::of(3),
        name: "bug".into(),
        color: "red".into(),
    }))
    .unwrap();
    let text = write_notebook(&nb);
    assert_eq!(read_notebook(&text), nb);
}

#[test]
fn metadata_is_written_and_read_back() {
    let mut meta = NoteMeta::new("Plan", 5);
    meta.color = Some("teal".into());
    meta.labels = vec![LabelId::of(3)];
    assert_eq!(read_meta(&write_meta(&meta)), Some(meta));
    assert_eq!(read_meta("not = [toml"), None);
}

#[test]
fn what_cant_be_read_is_left_out() {
    let text = r#"
version = 9
pinned = ["nope"]
unknown = 1
[[labels]]
id = "bad"
name = "x"
[[entries]]
kind = "note"
id = "00000000-0000-0000-0000-000000000001"
[[entries]]
kind = "planet"
id = "00000000-0000-0000-0000-000000000002"
"#;
    let nb = read_notebook(text);
    assert_eq!(nb.placed.len(), 1);
    assert!(nb.labels.is_empty() && nb.pinned.is_empty());
    assert_eq!(read_notebook("{{{"), Notebook::default());
}

#[test]
fn the_notebook_agrees_with_the_disk() {
    let (a, b) = (FolderId::of(10), FolderId::of(20));
    let (gone, kept, new) = (NoteId::of(1), NoteId::of(2), NoteId::of(3));
    let nb = Notebook {
        folders: vec![Folder { id: a, name: "A".into() }, Folder { id: b, name: "B".into() }],
        placed: vec![
            // A loop: A in B, B in A.
            Placed { node: Node::Folder(a), parent: Some(b) },
            Placed { node: Node::Folder(b), parent: Some(a) },
            Placed { node: Node::Note(gone), parent: None },
            Placed { node: Node::Note(kept), parent: Some(FolderId::of(99)) },
            Placed { node: Node::Note(kept), parent: Some(a) },
        ],
        labels: Vec::new(),
        pinned: vec![gone, kept, kept],
    };
    let fixed = reconciled(nb, &[kept, new]);
    assert!(!fixed.holds(Node::Note(gone)));
    assert_eq!(fixed.parent(Node::Note(kept)), None, "an unknown parent: the top");
    assert!(fixed.holds(Node::Note(new)));
    assert_eq!(fixed.pinned, vec![kept]);
    // The loop is broken: the walk reaches both folders.
    let walked: Vec<Node> = fixed.walk().into_iter().map(|(n, _)| n).collect();
    assert!(walked.contains(&Node::Folder(a)) && walked.contains(&Node::Folder(b)));
    assert_eq!(walked.len(), fixed.placed.len());
}
