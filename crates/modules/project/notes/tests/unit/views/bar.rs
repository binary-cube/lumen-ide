use super::*;
use crate::application::NotesMessage;
use crate::application::fake::FakeStore;
use crate::application::tests::{manual, settle};
use notes_domain::Place;

/// A bar on the main page of a note "Plan" (and the notes it's on).
pub(crate) fn bar() -> (NoteBar, Arc<kernel::work::Manual>, Arc<FakeStore>) {
    let events = kernel::EventBus::new();
    let disk = Arc::new(FakeStore::default());
    let (live, runner) = manual(disk.clone(), &events);
    let live = Arc::new(live);
    live.notes.send(NotesMessage::Create {
        request: 0,
        title: "Plan".into(),
        at: Place::Into(None),
        text: String::new(),
    });
    live.notes.send(NotesMessage::Create {
        request: 0,
        title: "Other".into(),
        at: Place::Into(None),
        text: String::new(),
    });
    settle(&live, &runner);
    let id = crate::views::panel::tests::note_titled(&live, "Plan");
    let bar = NoteBar::new(live, (id, "index.md".into()), Arc::new(|| {}));
    (bar, runner, disk)
}

pub(crate) fn editor(text: &str, selection: std::ops::Range<usize>) -> EditorState {
    EditorState {
        text: text.into(),
        version: 1,
        cursor: selection.end,
        selection: (!selection.is_empty()).then_some(selection),
    }
}

#[test]
fn a_page_is_known_by_its_path() {
    let id = NoteId::of(5);
    assert_eq!(page_of(&format!("{id}/pages/more.md")), Some((id, "more.md".to_owned())));
    assert_eq!(page_of(&format!("{id}/attachments/a.png")), None);
    assert_eq!(page_of("notebook.toml"), None);
    let dir = std::path::Path::new("/Some/Project").join(kernel::brand::PROJECT_DIR).join("notes");
    assert_eq!(page_at(&dir.join(format!("{id}/pages/more.md"))), Some((id, "more.md".to_owned())));
    assert_eq!(page_at(&dir.join(format!("{id}/attachments/a.md"))), None);
    assert_eq!(page_at(std::path::Path::new("/x/notes/a/pages/b.md")), None);
}

#[test]
fn the_tab_carries_the_note() {
    let (mut bar, _runner, _disk) = bar();
    assert_eq!(bar.title().as_deref(), Some("Plan"));
    bar.page = "more.md".into();
    assert_eq!(bar.title().as_deref(), Some("Plan › more"));
    assert_eq!(bar.icon(), Some("note"));
}

#[test]
fn the_formats_at_the_cursor_are_lit() {
    let (mut bar, _runner, _disk) = bar();
    bar.sync_editor(&editor("a **bold** b", 5..5));
    assert!(bar.lit.contains(&Format::Bold));
    bar.sync_editor(&editor("- item", 3..3));
    assert_eq!(bar.lit, vec![Format::Bullets]);
}
