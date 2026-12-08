use super::*;
use crate::views::panel::tests::{note_titled, panel};
use ui_components::ToolPanel as _;

#[test]
fn the_filters_menu_writes_into_the_search() {
    let (mut panel, _runner, _disk, _events) = panel();
    panel.command_of_menu("f-pinned");
    panel.command_of_menu("f-color:red");
    assert_eq!(panel.tree.filter(), "is:pinned color:red");
    panel.command_of_menu("f-color:red");
    assert_eq!(panel.tree.filter(), "is:pinned");
    let checked = panel.filter_menu();
    assert!(matches!(&checked[0], ViewMenuEntry::Item { look, .. } if look.checked));
    panel.command_of_menu("f-clear");
    assert_eq!(panel.tree.filter(), "");
}

#[test]
fn a_note_is_colored_labeled_and_pinned_from_its_menu() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = panel.live.clone().unwrap();
    let id = note_titled(&live, "Ideas");
    let line = Line::Node(Node::Note(id));
    for command in ["color:teal", "label:00000000-0000-0000-0000-000000000014", "pin"] {
        panel.menu_target = Some(line);
        assert!(panel.command_of_menu(command));
    }
    crate::application::tests::settle(&live, &runner);
    live.notes.read(|s| {
        let model = s.model();
        let meta = &model.note(id).unwrap().meta;
        assert_eq!(meta.color.as_deref(), Some("teal"));
        assert_eq!(meta.labels, vec![LabelId::of(20)]);
        assert!(model.notebook.get().is_pinned(id));
    });
}

#[test]
fn a_deleted_label_leaves_its_notes() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = panel.live.clone().unwrap();
    panel.menu_target = Some(Line::Label(LabelId::of(20)));
    panel.command_of_menu("delete");
    crate::application::tests::settle(&live, &runner);
    let crash = note_titled(&live, "Login crash");
    live.notes.read(|s| {
        assert!(s.model().notebook.get().labels.is_empty());
        assert!(s.model().note(crash).unwrap().meta.labels.is_empty());
    });
}

#[test]
fn deleting_asks_first() {
    let (mut panel, _runner, _disk, _events) = panel();
    let live = panel.live.clone().unwrap();
    let id = note_titled(&live, "Ideas");
    panel.menu_target = Some(Line::Node(Node::Note(id)));
    panel.command_of_menu("delete");
    assert!(matches!(panel.take_action(), Some(ToolPanelAction::View(ViewerAction::WithHost(_)))));
    assert!(live.notes.read(|s| s.model().note(id).is_some()), "nothing deleted before the answer");
}
