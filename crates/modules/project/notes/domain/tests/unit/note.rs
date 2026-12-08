use super::*;

#[test]
fn metadata_is_tidied() {
    let meta = NoteMeta {
        title: "  Plan\nof the week \u{200b} ".into(),
        color: Some(" Red ".into()),
        labels: vec![LabelId::of(1), LabelId::of(1), LabelId::of(2)],
        main: "../escape.md".into(),
        created: 1,
        updated: 2,
    }
    .tidied();
    assert_eq!(meta.title, "Plan of the week");
    assert_eq!(meta.color.as_deref(), Some("red"));
    assert_eq!(meta.labels, vec![LabelId::of(1), LabelId::of(2)]);
    assert_eq!(meta.main, crate::MAIN_PAGE);
    assert_eq!(tidy_color("#ff0000"), None);
}

#[test]
fn a_note_without_a_title_says_so() {
    let note = Note {
        id: NoteId::of(1),
        meta: NoteMeta::new("", 0),
        pages: vec![crate::MAIN_PAGE.into()],
        excerpt: String::new(),
        attachments: Vec::new(),
    };
    assert_eq!(note.title_or("Untitled"), "Untitled");
    assert_eq!(note.main_path(), "00000000-0000-0000-0000-000000000001/pages/index.md");
}
