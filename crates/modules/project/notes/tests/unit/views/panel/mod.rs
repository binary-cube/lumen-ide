use super::*;
use crate::application::fake::FakeStore;
use crate::application::tests::{manual, settle};
use notes_domain::{Change, Label, LabelId, NoteId, NotesStore as _, Place};
use ui_components::ViewerAction;

/// A panel on notes in memory: two notes (one in a folder, labeled), and what runs them.
pub(crate) fn panel() -> (NotesPanel, Arc<kernel::work::Manual>, Arc<FakeStore>, kernel::EventBus) {
    let events = kernel::EventBus::new();
    let disk = Arc::new(FakeStore::default());
    let (live, runner) = manual(disk.clone(), &events);
    let live = Arc::new(live);
    settle(&live, &runner);
    let f = FolderId::of(10);
    let bug = LabelId::of(20);
    live.notes.send(NotesMessage::Apply(Change::AddFolder {
        id: f,
        name: "Work".into(),
        at: Place::Into(None),
    }));
    live.notes.send(NotesMessage::Apply(Change::PutLabel(Label {
        id: bug,
        name: "bug".into(),
        color: "red".into(),
    })));
    live.notes.send(NotesMessage::Create {
        request: 0,
        title: "Login crash".into(),
        at: Place::Into(Some(f)),
        text: "steps".into(),
    });
    live.notes.send(NotesMessage::Create {
        request: 0,
        title: "Ideas".into(),
        at: Place::Into(None),
        text: String::new(),
    });
    settle(&live, &runner);
    let crash = note_titled(&live, "Login crash");
    let mut meta = live.notes.read(|s| s.model().note(crash).unwrap().meta.clone());
    meta.labels = vec![bug];
    live.notes.send(NotesMessage::SetMeta(crash, meta));
    settle(&live, &runner);
    let mut panel = NotesPanel::default();
    panel.on(live);
    panel.poll();
    (panel, runner, disk, events)
}

pub(crate) fn note_titled(live: &Live, title: &str) -> NoteId {
    live.notes.read(|s| {
        s.model().notes.get().values().find(|n| n.meta.title == title).map(|n| n.id).unwrap()
    })
}

pub(crate) fn labels(panel: &NotesPanel) -> Vec<String> {
    panel.items.rows.iter().map(|r| r.label.clone()).collect()
}

#[test]
fn the_rows_follow_the_notes_and_the_search() {
    let (mut panel, _runner, _disk, _events) = panel();
    assert_eq!(labels(&panel), vec!["Work", "Login crash", "Ideas", "Labels", "bug"]);
    panel.tree.set_field_text("#bug");
    panel.poll();
    assert_eq!(labels(&panel)[..2], ["Work".to_owned(), "Login crash".to_owned()]);
    assert!(!labels(&panel).contains(&"Ideas".to_owned()));
    panel.tree.set_field_text("ide");
    panel.poll();
    assert_eq!(panel.items.rows[0].label, "Ideas");
    assert_eq!(panel.items.rows[0].found, vec![0, 1, 2]);
}

#[test]
fn a_note_named_in_its_place_is_made_and_opened() {
    let (mut panel, runner, disk, _events) = panel();
    panel.header_action("new-note");
    assert!(panel.wants_text());
    panel.text_input("Plan");
    panel.edit_key(ViewerKey::Enter);
    let live = panel.live.clone().unwrap();
    settle(&live, &runner);
    panel.poll();
    let made = note_titled(&live, "Plan");
    assert!(disk.notes.lock().unwrap().contains_key(&made));
    let page = disk.page_file(made, "index.md");
    assert!(
        matches!(panel.take_action(), Some(ToolPanelAction::View(ViewerAction::Open(o))) if o.path == page),
        "opened once it's there"
    );
}

#[test]
fn a_hidden_panel_lets_its_notes_go() {
    let (mut panel, _runner, _disk, _events) = panel();
    let weak = Arc::downgrade(panel.live.as_ref().unwrap());
    panel.parked();
    assert!(weak.upgrade().is_none());
    assert!(panel.items.rows.is_empty());
}

#[test]
fn a_folder_named_in_its_place_is_shown() {
    let (mut panel, runner, _disk, _events) = panel();
    panel.header_action("new-folder");
    assert!(panel.wants_text());
    panel.text_input("Archive");
    panel.edit_key(ViewerKey::Enter);
    let live = panel.live.clone().unwrap();
    settle(&live, &runner);
    panel.poll();
    assert!(labels(&panel).contains(&"Archive".to_owned()), "{:?}", labels(&panel));
}

/// A folder's name left by a press elsewhere (below the rows) or the keyboard going away is
/// kept, as ↵ keeps it.
#[test]
fn a_folder_named_then_left_is_made() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = panel.live.clone().unwrap();
    panel.header_action("new-folder");
    panel.text_input("Archive");
    panel.press(Point::new(50.0, 5000.0), 1);
    panel.release();
    assert!(!panel.wants_text(), "the field closed");
    settle(&live, &runner);
    panel.poll();
    assert!(labels(&panel).contains(&"Archive".to_owned()), "{:?}", labels(&panel));
    panel.header_action("new-folder");
    panel.text_input("Drafts");
    panel.focus_lost();
    settle(&live, &runner);
    panel.poll();
    assert!(labels(&panel).contains(&"Drafts".to_owned()), "{:?}", labels(&panel));
}

#[test]
fn what_s_made_into_a_folded_folder_opens_it() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = panel.live.clone().unwrap();
    let work = Line::Node(Node::Folder(FolderId::of(10)));
    // The folder folded (a click on its chevron), then a note's row in it chosen.
    panel.tree.set_folded(work, true);
    panel.current = Some(FolderId::of(10));
    panel.header_action("new-folder");
    panel.text_input("Inside");
    panel.edit_key(ViewerKey::Enter);
    settle(&live, &runner);
    panel.poll();
    assert!(labels(&panel).contains(&"Inside".to_owned()));
    assert!(!panel.tree.is_folded(&work), "the folder it went into is opened");
}
