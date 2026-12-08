use super::*;
use crate::views::panel::NotesPanel;
use crate::views::panel::tests::{labels, note_titled, panel};
use notes_domain::NotesStore as _;
use ui_components::ToolPanel as _;

fn notes_of(panel: &NotesPanel) -> std::sync::Arc<crate::application::Live> {
    panel.live.clone().unwrap()
}

#[test]
fn a_note_renamed_in_its_row_gets_its_title() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = notes_of(&panel);
    let id = note_titled(&live, "Ideas");
    panel.act((
        ListEvent::Renamed { key: Line::Node(Node::Note(id)), name: " Big ideas ".into() },
        Opening::Kept,
    ));
    crate::application::tests::settle(&live, &runner);
    panel.poll();
    assert!(labels(&panel).contains(&"Big ideas".to_owned()));
}

#[test]
fn a_note_dropped_into_a_folder_moves_there_never_a_folder_into_itself() {
    let (mut panel, runner, _disk, _events) = panel();
    let live = notes_of(&panel);
    let id = note_titled(&live, "Ideas");
    let work = Line::Node(Node::Folder(FolderId::of(10)));
    assert!(accepts(&live.notes, (&Line::Node(Node::Note(id)), &DropInto::Folder(work))));
    assert!(!accepts(&live.notes, (&work, &DropInto::Folder(work))));
    assert!(!accepts(&live.notes, (&Line::Pinned(id), &DropInto::Top)), "a pinned row stays");
    panel.act((
        ListEvent::Dropped { from: Line::Node(Node::Note(id)), into: DropInto::Folder(work) },
        Opening::Kept,
    ));
    crate::application::tests::settle(&live, &runner);
    let parent = live.notes.read(|s| s.model().notebook.get().parent(Node::Note(id)));
    assert_eq!(parent, Some(FolderId::of(10)));
}

#[test]
fn a_label_opened_goes_into_the_search_and_out_again() {
    let (mut panel, _runner, _disk, _events) = panel();
    let label = Line::Label(LabelId::of(20));
    panel.act((ListEvent::Opened(label), Opening::Kept));
    assert_eq!(panel.tree.filter(), "#bug");
    panel.act((ListEvent::Opened(label), Opening::Kept));
    assert_eq!(panel.tree.filter(), "");
}

#[test]
fn a_new_label_is_named_in_its_row() {
    let (mut panel, runner, _disk, _events) = panel();
    panel.new_label();
    crate::application::tests::settle(&notes_of(&panel), &runner);
    panel.poll();
    assert!(panel.tree.list().is_editing());
}

#[test]
fn a_note_s_attachments_are_listed_under_it_folded_opened_and_deleted() {
    let (mut panel, runner, disk, _events) = panel();
    let live = notes_of(&panel);
    let id = note_titled(&live, "Ideas");
    let items = vec![notes_domain::Attachment::File("/elsewhere/build.zip".into())];
    live.notes.send(crate::application::NotesMessage::Attach { request: 0, id, items });
    crate::application::tests::settle(&live, &runner);
    panel.poll();
    let folder = Line::Attachments(id);
    let file = Line::Attachment(id, 0);
    let names = labels(&panel);
    let at = names.iter().position(|n| n == "build.zip").expect("listed");
    assert_eq!(panel.items.rows[at - 1].line, folder, "under their folder");
    assert_eq!(panel.items.rows[at].line, file);
    assert!(panel.tree.is_folded(&folder), "folded at first");
    // Opened in a tab.
    let opened = panel.act((ListEvent::Opened(file), Opening::Kept));
    let page = disk.attachment_file(id, "build.zip");
    assert!(matches!(
        opened,
        Some(ToolPanelAction::View(ui_components::ViewerAction::Open(o))) if o.path == page
    ));
    // Deleted for good: gone from the disk and from the rows.
    live.notes
        .send(crate::application::NotesMessage::DeleteAttachment { id, name: "build.zip".into() });
    crate::application::tests::settle(&live, &runner);
    panel.poll();
    assert!(disk.notes.lock().unwrap()[&id].attachments.is_empty());
    assert!(!labels(&panel).contains(&"build.zip".to_owned()));
    assert!(panel.items.get(&folder).is_none(), "no folder left without attachments");
}

fn painted(panel: &mut NotesPanel, bounds: kernel::Rect) {
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (text_layout::TextSystem::new(), render_api::Scene::default());
    panel.paint(ui_components::ViewerPaint {
        bounds,
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
}

/// An attachment's row pressed and dragged out of the panel: the panel says its file (the
/// app shows where it would go in a page's text), then gives the drag up.
#[test]
fn an_attachment_dragged_out_of_the_panel_is_its_file() {
    let (mut panel, runner, disk, _events) = panel();
    let live = notes_of(&panel);
    let id = note_titled(&live, "Ideas");
    let items = vec![notes_domain::Attachment::File("/elsewhere/build.zip".into())];
    live.notes.send(crate::application::NotesMessage::Attach { request: 0, id, items });
    crate::application::tests::settle(&live, &runner);
    panel.poll();
    panel.tree.set_folded(Line::Attachments(id), false);
    let bounds = kernel::Rect::new((0.0, 0.0), (300.0, 600.0));
    painted(&mut panel, bounds);
    painted(&mut panel, bounds);
    let file = Line::Attachment(id, 0);
    let y = row_y(&panel, file).expect("its row shown");
    let at = kernel::Point::new(100.0, y);
    panel.press(at, 1);
    panel.drag(kernel::Point::new(120.0, y + 20.0));
    panel.drag(kernel::Point::new(500.0, y + 20.0));
    assert_eq!(panel.dragged_files(), vec![disk.attachment_file(id, "build.zip")]);
    panel.give_up_drag();
    assert!(panel.dragged_files().is_empty());
    // Their folder's row: every file in it.
    let folder = Line::Attachments(id);
    let y = row_y(&panel, folder).expect("their folder shown");
    panel.press(kernel::Point::new(100.0, y), 1);
    panel.drag(kernel::Point::new(120.0, y + 20.0));
    panel.drag(kernel::Point::new(500.0, y + 20.0));
    assert_eq!(panel.dragged_files(), vec![disk.attachment_file(id, "build.zip")]);
}

/// Where `line`'s row is shown (its first pixel down).
fn row_y(panel: &NotesPanel, line: Line) -> Option<f32> {
    let source = crate::views::panel::rows::Source::bare(&panel.items);
    (0..600)
        .map(|y| y as f32)
        .find(|&y| panel.tree.key_at(kernel::Point::new(100.0, y), &source) == Some(line))
}
