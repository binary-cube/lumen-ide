use super::*;
use notes_domain::{Change, FolderId, LabelId, NoteMeta, Place};

#[test]
fn rows_are_prepared_with_their_counts_labels_and_pins() {
    let mut notebook = Notebook::default();
    let f = FolderId::of(1);
    let n = NoteId::of(2);
    notebook
        .apply(Change::AddFolder { id: f, name: "Work".into(), at: Place::Into(None) })
        .unwrap();
    notebook.apply(Change::AddNote { id: n, at: Place::Into(Some(f)) }).unwrap();
    notebook.apply(Change::Pin { id: n, pinned: true }).unwrap();
    let label = notes_domain::Label { id: LabelId::of(3), name: "bug".into(), color: "red".into() };
    notebook.apply(Change::PutLabel(label)).unwrap();
    let mut meta = NoteMeta::new("", 0);
    meta.labels = vec![LabelId::of(3)];
    let note = Note {
        id: n,
        meta,
        pages: vec!["index.md".into()],
        excerpt: "first words".into(),
        attachments: Vec::new(),
    };
    let notes = HashMap::from([(n, note)]);
    let mut items = Items::default();
    let filter = Filter::default();
    items.prepare(&Prepared {
        notebook: &notebook,
        notes: &notes,
        filter: &filter,
        untitled: "Untitled",
    });
    let labels: Vec<&str> = items.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels.len(), 6, "pinned title, pinned note, folder, note, labels' title, label");
    assert_eq!(items.rows[1].label, "Untitled");
    assert_eq!(items.rows[2].count, 1);
    assert_eq!(items.rows[3].labels, vec![("bug".to_owned(), "red".to_owned())]);
    assert!(items.rows[3].pinned);
    let source = Source::bare(&items);
    assert!(source.is_folder(2) && source.open(2).is_none());
    let row = source.row(3);
    assert_eq!(row.subtitle, Some("first words"));
}
